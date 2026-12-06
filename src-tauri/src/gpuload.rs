//! Warns when the NVIDIA GPU is too busy for the mic clean-up to keep up.
//!
//! NVIDIA's noise, room echo and speaker echo removal run on the GPU. When a game takes nearly
//! all of it, NVIDIA's frames come back late; nvhost.rs then passes those frames on uncleaned,
//! and a voice switching between cleaned and uncleaned every 10 ms sounds robotic or choppy.
//!
//! Two things are watched, once a second, only while a mic uses NVIDIA's effects:
//! - how many of the mic's frames came back late (the direct sign the voice is affected), and
//! - how busy the NVIDIA GPU is, from NVIDIA's own driver library (nvml.dll), so Settings can
//!   warn before it gets that far.

use crate::LockExt;

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// GPU use (%) from which the clean-up may not get its share.
const BUSY_PERCENT: u32 = 95;
/// Seconds in a row at BUSY_PERCENT or more before warning.
const BUSY_SECONDS: usize = 5;
/// A second counts as bad when at least this share of frames (%) came back late…
const LATE_PERCENT: u32 = 2;
/// …and this many bad seconds within the last 10 mean the voice is affected.
const BAD_SECONDS: usize = 3;
/// A warning stays this long after the last sign of trouble, so it doesn't flicker.
const HOLD: Duration = Duration::from_secs(15);

static FRAMES: AtomicU32 = AtomicU32::new(0);
static LATE: AtomicU32 = AtomicU32::new(0);
static ACTIVE: AtomicBool = AtomicBool::new(false);
static WARNING: Mutex<String> = Mutex::new(String::new());

/// One NVIDIA frame for a mic: `late` when it didn't come back in time and went on uncleaned.
pub fn frame(late: bool) {
    FRAMES.fetch_add(1, Ordering::Relaxed);
    if late {
        LATE.fetch_add(1, Ordering::Relaxed);
    }
}

/// Mics are using NVIDIA's effects (or no longer are). Starts the watcher the first time.
pub fn set_active(on: bool) {
    ACTIVE.store(on, Ordering::Release);
    if !on {
        return;
    }
    static STARTED: std::sync::Once = std::sync::Once::new();
    STARTED.call_once(|| {
        let _ = std::thread::Builder::new()
            .name("nvidia-gpu-load".into())
            .spawn(watch);
    });
}

/// What to tell the user about the GPU being too busy, if anything.
pub fn warning() -> Option<String> {
    let w = WARNING.locked();
    (!w.is_empty()).then(|| w.clone())
}

#[derive(Default)]
struct State {
    /// Last 10 seconds: whether each was bad (too many late frames).
    bad: VecDeque<bool>,
    /// Last few seconds of GPU use (%), when NVIDIA's driver library answers.
    busy: VecDeque<u32>,
    dropping_until: Option<Instant>,
    busy_until: Option<Instant>,
    peak: u32,
}

impl State {
    /// Take one second's numbers; returns the warning to show ("" for none).
    fn second(&mut self, frames: u32, late: u32, util: Option<u32>, now: Instant) -> String {
        let bad = late >= 2 && late * 100 >= frames.max(1) * LATE_PERCENT;
        self.bad.push_back(bad);
        if self.bad.len() > 10 {
            self.bad.pop_front();
        }
        if self.bad.iter().filter(|b| **b).count() >= BAD_SECONDS {
            self.dropping_until = Some(now + HOLD);
        }
        match util {
            Some(u) => {
                self.busy.push_back(u);
                if self.busy.len() > BUSY_SECONDS {
                    self.busy.pop_front();
                }
            }
            None => self.busy.clear(),
        }
        if self.busy.len() == BUSY_SECONDS && self.busy.iter().all(|u| *u >= BUSY_PERCENT) {
            self.busy_until = Some(now + HOLD);
            self.peak = self.busy.iter().copied().max().unwrap_or(BUSY_PERCENT);
        }
        let at = |t: Option<Instant>| t.is_some_and(|t| now < t);
        let gpu = match util.filter(|u| *u >= BUSY_PERCENT) {
            Some(u) => format!("Your NVIDIA GPU is at {u}% use"),
            None if at(self.busy_until) => format!("Your NVIDIA GPU was at {}% use", self.peak),
            None => "Your NVIDIA GPU is very busy".into(),
        };
        if at(self.dropping_until) {
            format!(
                "{gpu}, so NVIDIA's clean-up can't keep up and your voice may sound robotic or choppy. \
                 Cap your game's frame rate or lower its graphics settings, or set Noise removal engine to \
                 CPU · RNNoise, which doesn't use the GPU."
            )
        } else if at(self.busy_until) {
            format!(
                "{gpu}, so NVIDIA's clean-up may not keep up. If your voice starts to sound robotic or \
                 choppy, cap your game's frame rate or set Noise removal engine to CPU · RNNoise."
            )
        } else {
            String::new()
        }
    }
}

fn watch() {
    let nvml = nvml::Nvml::open();
    if nvml.is_none() {
        log_info!("Mic clean-up: NVIDIA's GPU use isn't available; only late frames are watched");
    }
    let mut state = State::default();
    let mut warned = false;
    loop {
        if !ACTIVE.load(Ordering::Acquire) {
            state = State::default();
            WARNING.locked().clear();
            warned = false;
            FRAMES.store(0, Ordering::Relaxed);
            LATE.store(0, Ordering::Relaxed);
            std::thread::sleep(Duration::from_secs(2));
            continue;
        }
        std::thread::sleep(Duration::from_secs(1));
        let frames = FRAMES.swap(0, Ordering::Relaxed);
        let late = LATE.swap(0, Ordering::Relaxed);
        let util = nvml.as_ref().and_then(|n| n.busiest());
        let w = state.second(frames, late, util, Instant::now());
        if !w.is_empty() && !warned {
            log_warn!("Mic clean-up: {w} ({late} of {frames} frames late in the last second)");
        } else if w.is_empty() && warned {
            log_info!("Mic clean-up: the NVIDIA GPU has room for the clean-up again");
        }
        warned = !w.is_empty();
        *WARNING.locked() = w;
    }
}

#[cfg(windows)]
mod nvml {
    use libloading::Library;
    use std::ffi::c_void;

    type Device = *mut c_void;
    #[repr(C)]
    struct Utilization {
        gpu: u32,
        memory: u32,
    }
    type FnInit = unsafe extern "C" fn() -> i32;
    type FnCount = unsafe extern "C" fn(*mut u32) -> i32;
    type FnHandle = unsafe extern "C" fn(u32, *mut Device) -> i32;
    type FnUtil = unsafe extern "C" fn(Device, *mut Utilization) -> i32;

    pub struct Nvml {
        _lib: Library,
        devices: Vec<Device>,
        util: FnUtil,
    }

    // NVML's device handles are safe to use from any thread; only the watcher uses them.
    unsafe impl Send for Nvml {}

    impl Nvml {
        /// NVIDIA's driver puts nvml.dll in System32; older drivers in Program Files.
        /// Loaded by full path only, never from the search path.
        pub fn open() -> Option<Nvml> {
            let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
            let program_files =
                std::env::var_os("ProgramFiles").unwrap_or_else(|| "C:\\Program Files".into());
            let paths = [
                std::path::Path::new(&root).join("System32").join("nvml.dll"),
                std::path::Path::new(&program_files)
                    .join("NVIDIA Corporation")
                    .join("NVSMI")
                    .join("nvml.dll"),
            ];
            let lib = paths
                .iter()
                .filter(|p| p.is_file())
                .find_map(|p| unsafe { Library::new(p) }.ok())?;
            unsafe {
                let init = *lib.get::<FnInit>(b"nvmlInit_v2\0").ok()?;
                let count = *lib.get::<FnCount>(b"nvmlDeviceGetCount_v2\0").ok()?;
                let handle = *lib.get::<FnHandle>(b"nvmlDeviceGetHandleByIndex_v2\0").ok()?;
                let util = *lib.get::<FnUtil>(b"nvmlDeviceGetUtilizationRates\0").ok()?;
                if init() != 0 {
                    return None;
                }
                let mut n = 0;
                if count(&mut n) != 0 {
                    return None;
                }
                let devices: Vec<Device> = (0..n)
                    .filter_map(|i| {
                        let mut d = std::ptr::null_mut();
                        (handle(i, &mut d) == 0 && !d.is_null()).then_some(d)
                    })
                    .collect();
                (!devices.is_empty()).then_some(Nvml { _lib: lib, devices, util })
            }
        }

        /// The busiest NVIDIA GPU's use (%) over the last moment. With more than one, the
        /// clean-up's GPU can't be told apart, so the busiest is taken.
        pub fn busiest(&self) -> Option<u32> {
            self.devices
                .iter()
                .filter_map(|d| {
                    let mut u = Utilization { gpu: 0, memory: 0 };
                    (unsafe { (self.util)(*d, &mut u) } == 0).then_some(u.gpu.min(100))
                })
                .max()
        }
    }
}

#[cfg(not(windows))]
mod nvml {
    pub struct Nvml;
    impl Nvml {
        pub fn open() -> Option<Nvml> {
            None
        }
        pub fn busiest(&self) -> Option<u32> {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(s: &mut State, t0: Instant, secs: &[(u32, u32, Option<u32>)]) -> String {
        let mut w = String::new();
        for (i, (f, l, u)) in secs.iter().enumerate() {
            w = s.second(*f, *l, *u, t0 + Duration::from_secs(i as u64));
        }
        w
    }

    /// Needs an NVIDIA GPU: `cargo test gpuload -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn reads_nvidia_gpu_use() {
        let n = nvml::Nvml::open().expect("nvml.dll");
        let u = n.busiest().expect("GPU use");
        println!("NVIDIA GPU use: {u}%");
        assert!(u <= 100);
    }

    #[test]
    fn quiet_gpu_no_warning() {
        let mut s = State::default();
        let w = run(&mut s, Instant::now(), &[(100, 0, Some(60)); 12]);
        assert!(w.is_empty());
    }

    #[test]
    fn a_single_late_frame_is_not_a_warning() {
        let mut s = State::default();
        let w = run(&mut s, Instant::now(), &[(100, 1, None); 12]);
        assert!(w.is_empty());
    }

    #[test]
    fn late_frames_warn_that_the_voice_is_affected() {
        let mut s = State::default();
        let w = run(&mut s, Instant::now(), &[(100, 10, Some(99)); 3]);
        assert!(w.contains("robotic"), "{w}");
        assert!(w.contains("can't keep up"), "{w}");
        assert!(w.contains("99%"), "{w}");
    }

    #[test]
    fn busy_gpu_warns_ahead_after_five_seconds() {
        let mut s = State::default();
        let t0 = Instant::now();
        assert!(run(&mut s, t0, &[(100, 0, Some(98)); 4]).is_empty());
        let w = s.second(100, 0, Some(98), t0 + Duration::from_secs(4));
        assert!(w.contains("may not keep up"), "{w}");
        assert!(w.contains("98%"), "{w}");
    }

    #[test]
    fn warning_clears_after_the_gpu_calms_down() {
        let mut s = State::default();
        let t0 = Instant::now();
        assert!(!run(&mut s, t0, &[(100, 10, Some(99)); 3]).is_empty());
        // Still shown for a while, then gone.
        let soon = s.second(100, 0, Some(50), t0 + Duration::from_secs(5));
        assert!(!soon.is_empty());
        let mut w = soon;
        for i in 6..40 {
            w = s.second(100, 0, Some(50), t0 + Duration::from_secs(i));
        }
        assert!(w.is_empty(), "{w}");
    }
}
