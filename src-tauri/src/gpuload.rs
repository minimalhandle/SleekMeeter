//! Warns when the NVIDIA GPU is too busy for the mic clean-up to keep up, and can move noise
//! removal to the CPU until it has room again.
//!
//! NVIDIA's noise, room echo and speaker echo removal run on the GPU. When a game takes nearly
//! all of it, NVIDIA's frames come back late; nvhost.rs then passes those frames on uncleaned,
//! and a voice switching between cleaned and uncleaned every 10 ms sounds robotic or choppy.
//!
//! Two things are watched, once a second, while a mic uses NVIDIA's effects (or noise removal
//! has moved to the CPU because of this):
//! - how many of the mic's frames came back late (the direct sign the voice is affected), and
//! - how busy the NVIDIA GPU is, from NVIDIA's own driver library (nvml.dll), so Settings can
//!   warn before it gets that far, and so noise removal knows when it can go back.
//!
//! When frames come back late: a warning on the mic's strip, in Settings and on the volume
//! overlay (which shows over games), and an entry in Audio Event History. With "Move noise
//! removal to the CPU when the GPU is too busy" on, micfx.rs also runs noise removal on the CPU
//! (RNNoise) until the GPU has had room for a while.

use crate::LockExt;

use serde_json::{json, Value};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::AppHandle;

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
/// Noise removal stays on the CPU at least this long once moved…
const FALLBACK_MIN: Duration = Duration::from_secs(60);
/// …and goes back once the GPU has stayed under CALM_PERCENT this many seconds in a row…
const CALM_PERCENT: u32 = 85;
const CALM_SECONDS: u32 = 30;
/// …or, when the GPU's use can't be read, after this long (it moves again if still too busy).
const FALLBACK_BLIND: Duration = Duration::from_secs(180);
/// The overlay says it at most this often.
const OVERLAY_EVERY: Duration = Duration::from_secs(120);

static FRAMES: AtomicU32 = AtomicU32::new(0);
static LATE: AtomicU32 = AtomicU32::new(0);
static ACTIVE: AtomicBool = AtomicBool::new(false);
/// The user lets Sleekmeeter ease off the GPU, and a mic uses NVIDIA (micfx.rs sets this).
static FALLBACK_ALLOWED: AtomicBool = AtomicBool::new(false);
/// A mic has NVIDIA noise removal that could move to the CPU (else easing off starts at step 2).
static CAN_MOVE_NOISE: AtomicBool = AtomicBool::new(false);
/// Easing off the GPU right now: step 1 moves noise removal to the CPU…
static FALLBACK: AtomicBool = AtomicBool::new(false);
/// …step 2, if frames are still late after that, also takes NVIDIA's other effects off the GPU:
/// speaker echo removal moves to the CPU (echo.rs) and room echo removal, which has no CPU
/// version, pauses. Late frames go out without them anyway; this keeps the voice steady instead
/// of jumping between the two.
static PAUSE_NVIDIA: AtomicBool = AtomicBool::new(false);
/// What to tell the user, and whether it is serious (frames late, or noise removal moved) rather
/// than only a busy GPU, which many games cause all the time without the voice suffering.
static WARNING: Mutex<(String, bool)> = Mutex::new((String::new(), false));
static STATS: Mutex<Stats> = Mutex::new(Stats::new());
static APP: OnceLock<AppHandle> = OnceLock::new();

/// For the overlay and Audio Event History.
pub fn spawn(app: AppHandle) {
    let _ = APP.set(app);
}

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
    if on {
        start_watcher();
    }
}

fn start_watcher() {
    static STARTED: std::sync::Once = std::sync::Once::new();
    STARTED.call_once(|| {
        let _ = std::thread::Builder::new()
            .name("nvidia-gpu-load".into())
            .spawn(watch);
    });
}

/// Whether Sleekmeeter may ease off the GPU (the setting is on and a mic uses NVIDIA), and
/// whether a mic has NVIDIA noise removal that could move to the CPU.
pub fn allow_fallback(on: bool, can_move_noise: bool) {
    FALLBACK_ALLOWED.store(on, Ordering::Release);
    CAN_MOVE_NOISE.store(can_move_noise, Ordering::Release);
    if !on {
        FALLBACK.store(false, Ordering::Release);
        PAUSE_NVIDIA.store(false, Ordering::Release);
    }
}

/// Noise removal should run on the CPU for now, because the GPU is too busy.
pub fn cpu_fallback() -> bool {
    FALLBACK.load(Ordering::Acquire) && FALLBACK_ALLOWED.load(Ordering::Acquire)
}

/// NVIDIA's other effects (speaker echo and room echo removal) should pause for now, because
/// the GPU is still too busy after noise removal moved (or there was none to move).
pub fn pause_nvidia() -> bool {
    PAUSE_NVIDIA.load(Ordering::Acquire) && cpu_fallback()
}

/// What to tell the user about the GPU being too busy, if anything.
pub fn warning() -> Option<(String, bool)> {
    let w = WARNING.locked();
    (!w.0.is_empty()).then(|| w.clone())
}

/// NVIDIA's driver library, opened once and shared (None without an NVIDIA GPU).
fn shared_nvml() -> Option<&'static Mutex<nvml::Nvml>> {
    static NVML: OnceLock<Option<Mutex<nvml::Nvml>>> = OnceLock::new();
    NVML.get_or_init(|| nvml::Nvml::open().map(Mutex::new)).as_ref()
}

/// How busy the NVIDIA GPU is right now (%), for the go-live check.
pub fn gpu_use_now() -> Option<u32> {
    shared_nvml().and_then(|n| n.locked().busiest())
}

/// Audio Event History titles (written here) that mean NVIDIA's clean-up fell behind.
pub const EVENTS_BEHIND: [&str; 3] = [
    "NVIDIA mic clean-up falling behind",
    "Noise removal moved to the CPU",
    "NVIDIA echo removal paused",
];

/// For the Performance window and its report.
pub fn perf() -> Value {
    let s = STATS.locked();
    let watching = ACTIVE.load(Ordering::Acquire) || FALLBACK.load(Ordering::Acquire);
    let (frames, late) = s
        .minute
        .iter()
        .fold((0u64, 0u64), |(f, l), (a, b)| (f + *a as u64, l + *b as u64));
    json!({
        "watching": watching,
        "gpuPercent": if watching { s.util } else { None },
        "framesLastMinute": frames,
        "lateLastMinute": late,
        "framesSinceStart": s.frames_total,
        "lateSinceStart": s.late_total,
        "cpuFallback": cpu_fallback(),
        "nvidiaPaused": pause_nvidia(),
        "fallbacks": s.fallbacks,
    })
}

struct Stats {
    /// Last 60 seconds: (frames, late).
    minute: VecDeque<(u32, u32)>,
    frames_total: u64,
    late_total: u64,
    util: Option<u32>,
    fallbacks: u32,
}

impl Stats {
    const fn new() -> Stats {
        Stats {
            minute: VecDeque::new(),
            frames_total: 0,
            late_total: 0,
            util: None,
            fallbacks: 0,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Level {
    Fine,
    /// The GPU has been at BUSY_PERCENT or more: the clean-up may not keep up.
    Busy,
    /// Frames are coming back late: the voice is affected.
    Dropping,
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
    /// Since when Sleekmeeter is easing off the GPU, and the GPU's calm seconds in a row since.
    fallback_since: Option<Instant>,
    calm: u32,
    /// 0: not easing off; 1: noise removal on the CPU; 2: NVIDIA's other effects paused too.
    step: u8,
}

impl State {
    /// Take one second's numbers.
    fn second(&mut self, frames: u32, late: u32, util: Option<u32>, now: Instant) -> Level {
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
        if at(self.dropping_until) {
            Level::Dropping
        } else if at(self.busy_until) {
            Level::Busy
        } else {
            Level::Fine
        }
    }

    /// How far to ease off the GPU after this second (0, 1 or 2: see `step`). Frames still
    /// late after noise removal moved (or with no noise removal to move) take it to step 2.
    fn fallback(&mut self, level: Level, util: Option<u32>, allowed: bool, can_move: bool, now: Instant) -> u8 {
        if !allowed {
            self.fallback_since = None;
            self.step = 0;
            return 0;
        }
        if level == Level::Dropping && self.step < 2 {
            self.step = if self.step == 0 && can_move { 1 } else { 2 };
            self.fallback_since = Some(now);
            self.calm = 0;
            // Late frames from before this step mustn't take the next one straight after.
            self.bad.clear();
            self.dropping_until = None;
            return self.step;
        }
        let Some(since) = self.fallback_since else {
            return 0;
        };
        self.calm = match util {
            Some(u) if u < CALM_PERCENT => self.calm + 1,
            _ => 0,
        };
        let held = now.duration_since(since);
        let back = held >= FALLBACK_MIN
            && (self.calm >= CALM_SECONDS || (util.is_none() && held >= FALLBACK_BLIND));
        if back {
            self.fallback_since = None;
            self.step = 0;
        }
        self.step
    }

    fn text(&self, level: Level, fallback: bool, util: Option<u32>, now: Instant) -> String {
        // What eased off is said per mic by micfx.rs, which knows its effects.
        let gpu = match util.filter(|u| *u >= BUSY_PERCENT) {
            Some(u) => format!("Your NVIDIA GPU is at {u}% use"),
            None if self.busy_until.is_some_and(|t| now < t) => {
                format!("Your NVIDIA GPU was at {}% use", self.peak)
            }
            None => "Your NVIDIA GPU is very busy".into(),
        };
        if fallback {
            format!(
                "Your NVIDIA GPU is too busy, so Sleekmeeter is easing off it for now to keep your voice \
                 clear. NVIDIA's clean-up comes back once the GPU has had room for {CALM_SECONDS} seconds."
            )
        } else if level == Level::Dropping {
            format!(
                "{gpu}, so NVIDIA's clean-up can't keep up and your voice may sound robotic or choppy. \
                 Cap your game's frame rate or lower its graphics settings, or set Noise removal engine to \
                 CPU · RNNoise, which doesn't use the GPU."
            )
        } else if level == Level::Busy {
            format!(
                "{gpu}, so NVIDIA's clean-up may not keep up. If your voice starts to sound robotic or \
                 choppy, cap your game's frame rate or set Noise removal engine to CPU · RNNoise."
            )
        } else {
            String::new()
        }
    }
}

/// Tell the user over their game (volume overlay) and in Audio Event History.
fn announce(title: &str, overlay: Option<&str>, detail: &str, last_overlay: &mut Option<Instant>) {
    let Some(app) = APP.get() else {
        return;
    };
    crate::audio_events::record(app, "mic", title, detail, "NVIDIA mic clean-up");
    if let Some(text) = overlay {
        if last_overlay.is_none_or(|t| t.elapsed() >= OVERLAY_EVERY) {
            *last_overlay = Some(Instant::now());
            crate::show_osd_alert(app, "Mic clean-up", text, "mic");
        }
    }
}

fn watch() {
    let nvml = shared_nvml();
    if nvml.is_none() {
        log_info!("Mic clean-up: NVIDIA's GPU use isn't available; only late frames are watched");
    }
    let mut state = State::default();
    let mut was = (Level::Fine, 0u8);
    let mut last_overlay = None;
    loop {
        if !ACTIVE.load(Ordering::Acquire) && !FALLBACK.load(Ordering::Acquire) {
            state = State::default();
            was = (Level::Fine, 0);
            *WARNING.locked() = (String::new(), false);
            STATS.locked().util = None;
            FRAMES.store(0, Ordering::Relaxed);
            LATE.store(0, Ordering::Relaxed);
            std::thread::sleep(Duration::from_secs(2));
            continue;
        }
        std::thread::sleep(Duration::from_secs(1));
        let frames = FRAMES.swap(0, Ordering::Relaxed);
        let late = LATE.swap(0, Ordering::Relaxed);
        let util = nvml.and_then(|n| n.locked().busiest());
        let now = Instant::now();
        let level = state.second(frames, late, util, now);
        let step = state.fallback(
            level,
            util,
            FALLBACK_ALLOWED.load(Ordering::Acquire),
            CAN_MOVE_NOISE.load(Ordering::Acquire),
            now,
        );
        let fallback = step > 0;
        FALLBACK.store(fallback, Ordering::Release);
        PAUSE_NVIDIA.store(step == 2, Ordering::Release);
        let w = state.text(level, fallback, util, now);
        {
            let mut s = STATS.locked();
            s.minute.push_back((frames, late));
            if s.minute.len() > 60 {
                s.minute.pop_front();
            }
            s.frames_total += frames as u64;
            s.late_total += late as u64;
            s.util = util;
            if fallback && was.1 == 0 {
                s.fallbacks += 1;
            }
        }
        let gpu = util.map_or_else(|| "unknown".into(), |u| format!("{u}%"));
        if step == 2 && was.1 != 2 {
            log_warn!("Mic clean-up: GPU still too busy ({late} of {frames} frames late, GPU {gpu}); NVIDIA's echo removal eased off (speaker echo removal on the CPU, room echo removal paused)");
            // More important than whatever the overlay said a moment ago: say it now.
            last_overlay = None;
            announce(
                "NVIDIA echo removal paused",
                Some("GPU too busy: echo removal off the GPU"),
                &format!("Frames were still coming back late (GPU use {gpu})"),
                &mut last_overlay,
            );
        } else if step == 1 && was.1 == 0 {
            log_warn!("Mic clean-up: GPU too busy ({late} of {frames} frames late, GPU {gpu}); noise removal moved to the CPU");
            announce(
                "Noise removal moved to the CPU",
                Some("GPU too busy: noise removal moved to the CPU"),
                &format!("NVIDIA's clean-up was falling behind (GPU use {gpu})"),
                &mut last_overlay,
            );
        } else if !fallback && was.1 > 0 {
            log_info!("Mic clean-up: the GPU has room again (GPU {gpu}); NVIDIA's clean-up back on");
            announce(
                "NVIDIA mic clean-up back on",
                None,
                &format!("The GPU had room again (GPU use {gpu})"),
                &mut last_overlay,
            );
        } else if level == Level::Dropping && was.0 != Level::Dropping && !fallback {
            log_warn!("Mic clean-up: {w} ({late} of {frames} frames late in the last second)");
            announce(
                "NVIDIA mic clean-up falling behind",
                Some("GPU too busy: your voice may sound robotic"),
                &format!("Frames came back late (GPU use {gpu})"),
                &mut last_overlay,
            );
        } else if level == Level::Fine && was.0 != Level::Fine && !fallback {
            log_info!("Mic clean-up: the NVIDIA GPU has room for the clean-up again");
        }
        was = (level, step);
        *WARNING.locked() = (w, fallback || level == Level::Dropping);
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

    /// Runs seconds through the watcher's logic; returns the last (text, fallback).
    fn run(
        s: &mut State,
        t0: Instant,
        from: u64,
        secs: &[(u32, u32, Option<u32>)],
        allowed: bool,
    ) -> (String, bool) {
        let mut out = (String::new(), false);
        for (i, (f, l, u)) in secs.iter().enumerate() {
            let now = t0 + Duration::from_secs(from + i as u64);
            let level = s.second(*f, *l, *u, now);
            let fb = s.fallback(level, *u, allowed, true, now) > 0;
            out = (s.text(level, fb, *u, now), fb);
        }
        out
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
        let (w, fb) = run(&mut s, Instant::now(), 0, &[(100, 0, Some(60)); 12], true);
        assert!(w.is_empty());
        assert!(!fb);
    }

    #[test]
    fn a_single_late_frame_is_not_a_warning() {
        let mut s = State::default();
        let (w, _) = run(&mut s, Instant::now(), 0, &[(100, 1, None); 12], false);
        assert!(w.is_empty());
    }

    #[test]
    fn late_frames_warn_that_the_voice_is_affected() {
        let mut s = State::default();
        let (w, fb) = run(&mut s, Instant::now(), 0, &[(100, 10, Some(99)); 3], false);
        assert!(w.contains("robotic"), "{w}");
        assert!(w.contains("can't keep up"), "{w}");
        assert!(w.contains("99%"), "{w}");
        assert!(!fb, "not allowed to move");
    }

    #[test]
    fn busy_gpu_warns_ahead_after_five_seconds() {
        let mut s = State::default();
        let t0 = Instant::now();
        assert!(run(&mut s, t0, 0, &[(100, 0, Some(98)); 4], true).0.is_empty());
        let (w, fb) = run(&mut s, t0, 4, &[(100, 0, Some(98))], true);
        assert!(w.contains("may not keep up"), "{w}");
        assert!(w.contains("98%"), "{w}");
        assert!(!fb, "a busy GPU alone doesn't move noise removal");
    }

    #[test]
    fn warning_clears_after_the_gpu_calms_down() {
        let mut s = State::default();
        let t0 = Instant::now();
        assert!(!run(&mut s, t0, 0, &[(100, 10, Some(99)); 3], false).0.is_empty());
        // Still shown for a while, then gone.
        assert!(!run(&mut s, t0, 5, &[(100, 0, Some(50))], false).0.is_empty());
        let (w, _) = run(&mut s, t0, 6, &[(100, 0, Some(50)); 34], false);
        assert!(w.is_empty(), "{w}");
    }

    #[test]
    fn late_frames_move_noise_removal_to_the_cpu_until_the_gpu_has_room() {
        let mut s = State::default();
        let t0 = Instant::now();
        let (w, fb) = run(&mut s, t0, 0, &[(100, 10, Some(99)); 3], true);
        assert!(fb);
        assert!(w.contains("easing off"), "{w}");
        // The game keeps the GPU busy: stays on the CPU (no NVIDIA frames any more).
        assert!(run(&mut s, t0, 3, &[(0, 0, Some(99)); 120], true).1);
        // The GPU calms down: back after CALM_SECONDS.
        assert!(run(&mut s, t0, 123, &[(0, 0, Some(40)); 29], true).1);
        let (w, fb) = run(&mut s, t0, 152, &[(0, 0, Some(40))], true);
        assert!(!fb);
        assert!(w.is_empty(), "{w}");
    }

    #[test]
    fn stays_on_the_cpu_at_least_a_minute() {
        let mut s = State::default();
        let t0 = Instant::now();
        assert!(run(&mut s, t0, 0, &[(100, 10, Some(99)); 3], true).1);
        assert!(run(&mut s, t0, 3, &[(0, 0, Some(10)); 50], true).1);
        assert!(!run(&mut s, t0, 53, &[(0, 0, Some(10)); 20], true).1);
    }

    #[test]
    fn without_gpu_use_goes_back_after_three_minutes() {
        let mut s = State::default();
        let t0 = Instant::now();
        assert!(run(&mut s, t0, 0, &[(100, 10, None); 3], true).1);
        assert!(run(&mut s, t0, 3, &[(0, 0, None); 170], true).1);
        assert!(!run(&mut s, t0, 173, &[(0, 0, None); 10], true).1);
    }

    #[test]
    fn switching_the_option_off_goes_back_at_once() {
        let mut s = State::default();
        let t0 = Instant::now();
        assert!(run(&mut s, t0, 0, &[(100, 10, Some(99)); 3], true).1);
        assert!(!run(&mut s, t0, 3, &[(0, 0, Some(99))], false).1);
    }
}

#[cfg(test)]
mod step_tests {
    use super::*;

    fn second(s: &mut State, t0: Instant, at: u64, late: u32, util: u32, can_move: bool) -> u8 {
        let now = t0 + Duration::from_secs(at);
        let level = s.second(100, late, Some(util), now);
        s.fallback(level, Some(util), true, can_move, now)
    }

    #[test]
    fn still_late_after_moving_noise_removal_pauses_the_rest() {
        let mut s = State::default();
        let t0 = Instant::now();
        let mut step = 0;
        for i in 0..3 {
            step = second(&mut s, t0, i, 10, 97, true);
        }
        assert_eq!(step, 1, "noise removal moves first");
        // Speaker echo removal still on NVIDIA, still late (what happened in a real game).
        for i in 3..6 {
            step = second(&mut s, t0, i, 10, 97, true);
        }
        assert_eq!(step, 2, "then NVIDIA's other effects pause");
        // Nothing on NVIDIA any more: stays paused while the game keeps the GPU busy…
        for i in 6..200 {
            step = second(&mut s, t0, i, 0, 97, true);
        }
        assert_eq!(step, 2);
        // …and everything comes back once the GPU has had room.
        for i in 200..231 {
            step = second(&mut s, t0, i, 0, 40, true);
        }
        assert_eq!(step, 0);
    }

    #[test]
    fn with_no_noise_removal_to_move_it_pauses_straight_away() {
        let mut s = State::default();
        let t0 = Instant::now();
        let mut step = 0;
        for i in 0..3 {
            step = second(&mut s, t0, i, 10, 97, false);
        }
        assert_eq!(step, 2);
    }

    #[test]
    fn a_step_lasts_at_least_a_minute() {
        let mut s = State::default();
        let t0 = Instant::now();
        for i in 0..6 {
            second(&mut s, t0, i, 10, 97, true);
        }
        // Calm straight after step 2: still paused until a minute after it.
        let mut step = 0;
        for i in 6..64 {
            step = second(&mut s, t0, i, 0, 10, true);
        }
        assert_eq!(step, 2);
        for i in 64..70 {
            step = second(&mut s, t0, i, 0, 10, true);
        }
        assert_eq!(step, 0);
    }
}
