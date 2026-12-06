//! NVIDIA's mic clean-up (noise removal, room echo removal, speaker echo removal) runs in a
//! second Sleekmeeter process (`sleekmeeter.exe --nvidia-host <pid>`), the way VST3 plugins do
//! (pluginhost.rs).
//!
//! NVIDIA's runtime pulls CUDA, TensorRT and cuBLAS into whatever process loads it: hundreds of
//! megabytes that can't be unloaded again. In a helper process, all of that goes away when the
//! helper quits: 10 seconds after no mic uses NVIDIA's effects any more. A crash inside NVIDIA's
//! code also takes only the helper down; the mic carries on uncleaned while it starts again.
//!
//! Control goes over the helper's stdin/stdout as JSON lines: {"id","cmd",...} answered with
//! {"id","ok"} or {"id","err"}. Audio goes through shared memory, one block per mic (lane), with
//! both of a mic's effects (speaker echo removal, then noise or room echo removal) run on one
//! round trip per 10 ms frame.

use crate::LockExt;

use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const LANES: usize = crate::pluginhost::LANES;
/// Largest frame (samples). NVIDIA's models take 480 at 48 kHz.
const MAX: usize = 2048;
/// How long a worker waits for one frame before passing the mic on uncleaned.
const WAIT_MS: u64 = 8;
/// The helper quits this long after no mic needs it, and its memory goes with it.
const IDLE_STOP: Duration = Duration::from_secs(10);
/// Loading NVIDIA's models takes a few seconds, longer the first time after a driver update.
const CREATE_TIMEOUT: Duration = Duration::from_secs(90);

/* ---------- shared memory, one block per lane ---------- */

#[repr(C)]
struct Shm {
    /// Frames asked for and done; the samples are handed over with Release/Acquire on these.
    req: AtomicU32,
    done: AtomicU32,
    n: AtomicU32,
    /// f32 bits: how hard to clean (0..1).
    strength: AtomicU32,
    /// 0, or the error code NVIDIA's runtime gave for the last frame.
    status: AtomicI32,
    near: [f32; MAX],
    far: [f32; MAX],
    out: [f32; MAX],
}

struct Lane {
    shm: *mut Shm,
    req: isize,
    done: isize,
}

unsafe impl Send for Lane {}
unsafe impl Sync for Lane {}

fn open_lanes(parent: u32) -> Option<Vec<Lane>> {
    (0..LANES).map(|i| sys::lane(parent, i)).collect()
}

fn lanes() -> &'static [Lane] {
    static L: std::sync::OnceLock<Vec<Lane>> = std::sync::OnceLock::new();
    L.get_or_init(|| open_lanes(std::process::id()).unwrap_or_default())
}

/* ---------- Sleekmeeter's side ---------- */

struct Host {
    child: Mutex<Child>,
    stdin: Mutex<ChildStdin>,
    pending: Mutex<HashMap<u64, Sender<Result<Value, String>>>>,
    next: AtomicU64,
    stopping: AtomicBool,
    pid: u32,
}

static HOST: Mutex<Option<Arc<Host>>> = Mutex::new(None);
/// The helper is up (read every frame, so not behind a lock).
static ALIVE: AtomicBool = AtomicBool::new(false);
/// Counts helper starts, so a mic set up on an older helper knows to set itself up again.
static GENERATION: AtomicU64 = AtomicU64::new(0);
/// Mics using the helper right now.
static USERS: AtomicUsize = AtomicUsize::new(0);
static CRASHES: Mutex<Vec<Instant>> = Mutex::new(Vec::new());
static PROBLEM: Mutex<String> = Mutex::new(String::new());

/// What's wrong with NVIDIA's helper right now, for the mic's status in Settings.
pub fn problem() -> Option<String> {
    let p = PROBLEM.locked();
    (!p.is_empty()).then(|| p.clone())
}

fn helper_exe() -> Result<std::path::PathBuf, String> {
    #[cfg(test)]
    if let Some(p) = std::env::var_os("SLEEKMEETER_NVHOST_EXE") {
        return Ok(p.into());
    }
    std::env::current_exe().map_err(|e| e.to_string())
}

fn start() -> Result<Arc<Host>, String> {
    static START: Mutex<()> = Mutex::new(());
    let _starting = START.locked();
    if let Some(h) = HOST.locked().as_ref() {
        if ALIVE.load(Ordering::Acquire) {
            return Ok(h.clone());
        }
    }
    {
        let mut c = CRASHES.locked();
        c.retain(|t| t.elapsed() < Duration::from_secs(120));
        if c.len() >= 3 {
            return Err("NVIDIA's clean-up stopped 3 times in 2 minutes, so it's off for now. It tries again 2 minutes after the last time. Your mic carries on without it.".into());
        }
    }
    if lanes().len() != LANES {
        return Err("Couldn't set up audio for NVIDIA's clean-up".into());
    }
    for lane in lanes() {
        // A frame the last helper never finished would block the lane.
        let s = unsafe { &*lane.shm };
        s.done.store(s.req.load(Ordering::Acquire), Ordering::Release);
    }
    let mut cmd = Command::new(helper_exe()?);
    cmd.arg("--nvidia-host")
        .arg(std::process::id().to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Couldn't start NVIDIA's clean-up: {e}"))?;
    let stdin = child.stdin.take().ok_or("No pipe to NVIDIA's clean-up")?;
    let stdout = child.stdout.take().ok_or("No pipe from NVIDIA's clean-up")?;
    let host = Arc::new(Host {
        pid: child.id(),
        child: Mutex::new(child),
        stdin: Mutex::new(stdin),
        pending: Mutex::new(HashMap::new()),
        next: AtomicU64::new(1),
        stopping: AtomicBool::new(false),
    });
    *HOST.locked() = Some(host.clone());
    GENERATION.fetch_add(1, Ordering::AcqRel);
    ALIVE.store(true, Ordering::Release);
    log_info!("Mic clean-up: started NVIDIA's helper (process {})", host.pid);

    let reader = host.clone();
    std::thread::Builder::new()
        .name("nvidia-host-reader".into())
        .spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                let Ok(v) = serde_json::from_str::<Value>(&line) else {
                    continue;
                };
                if let Some(id) = v["id"].as_u64() {
                    if let Some(tx) = reader.pending.locked().remove(&id) {
                        let _ = tx.send(match v.get("err").and_then(Value::as_str) {
                            Some(e) => Err(e.to_string()),
                            None => Ok(v["ok"].clone()),
                        });
                    }
                }
            }
            // The pipe closed: the helper quit or crashed.
            let code = reader.child.locked().wait().ok().and_then(|s| s.code());
            if !reader.stopping.load(Ordering::Acquire) {
                log_warn!("Mic clean-up: NVIDIA's helper stopped (exit code {code:?}); starting it again");
                CRASHES.locked().push(Instant::now());
                *PROBLEM.locked() =
                    "NVIDIA's clean-up stopped unexpectedly and is starting again.".into();
            }
            if HOST.locked().as_ref().is_some_and(|h| Arc::ptr_eq(h, &reader)) {
                ALIVE.store(false, Ordering::Release);
            }
            for (_, tx) in reader.pending.locked().drain() {
                let _ = tx.send(Err("NVIDIA's clean-up stopped".into()));
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(host)
}

fn request_on(host: &Host, cmd: Value, timeout: Duration) -> Result<Value, String> {
    let id = host.next.fetch_add(1, Ordering::Relaxed);
    let (tx, rx) = channel();
    host.pending.locked().insert(id, tx);
    let mut msg = cmd;
    msg["id"] = json!(id);
    {
        let mut w = host.stdin.locked();
        if writeln!(w, "{msg}").and_then(|_| w.flush()).is_err() {
            host.pending.locked().remove(&id);
            return Err("NVIDIA's clean-up stopped".into());
        }
    }
    match rx.recv_timeout(timeout) {
        Ok(r) => r,
        Err(_) => {
            host.pending.locked().remove(&id);
            Err("NVIDIA's clean-up took too long to answer".into())
        }
    }
}

fn stop() {
    let Some(host) = HOST.locked().take() else {
        return;
    };
    host.stopping.store(true, Ordering::Release);
    if ALIVE.swap(false, Ordering::AcqRel) {
        let _ = request_on(&host, json!({ "cmd": "shutdown" }), Duration::from_secs(3));
    }
    let mut child = host.child.locked();
    let until = Instant::now() + Duration::from_secs(2);
    while Instant::now() < until {
        if matches!(child.try_wait(), Ok(Some(_))) {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = child.kill();
    log_info!("Mic clean-up: closed NVIDIA's helper and freed its memory");
}

/// Quitting Sleekmeeter.
pub fn shutdown() {
    stop();
}

/// The helper's memory (working set, MB) while it runs, for the Performance window.
pub fn memory_mb() -> Option<f64> {
    let host = HOST.locked().clone()?;
    if !ALIVE.load(Ordering::Acquire) {
        return None;
    }
    let child = host.child.locked();
    sys::memory_mb(&child)
}

/// One mic's NVIDIA effects, running in the helper. Dropping it unloads them there.
pub struct Chain {
    lane: usize,
    pub frame: usize,
    spec: Value,
    /// The helper generation this chain is set up on; 0 while it isn't.
    on: Arc<AtomicU64>,
    restarting: Arc<AtomicBool>,
    last_try: Instant,
}

impl Chain {
    /// Load `effect` (noise or room echo removal) and/or speaker echo removal for `lane` in the
    /// helper, starting it if needed. Takes a few seconds while NVIDIA's models load.
    pub fn start(
        lane: usize,
        effect: Option<&str>,
        aec: bool,
        rate: u32,
        frame: usize,
        strength: f32,
    ) -> Result<Chain, String> {
        if lane >= LANES {
            return Err("Too many mics for NVIDIA's clean-up".into());
        }
        let spec = json!({ "cmd": "create", "lane": lane, "effect": effect, "aec": aec,
                           "rate": rate, "frame": frame, "strength": strength });
        USERS.fetch_add(1, Ordering::AcqRel);
        crate::gpuload::set_active(true);
        let made = create(&spec);
        let (gen, frame) = match made {
            Ok(v) => v,
            Err(e) => {
                release();
                return Err(e);
            }
        };
        PROBLEM.locked().clear();
        Ok(Chain {
            lane,
            frame,
            spec,
            on: Arc::new(AtomicU64::new(gen)),
            restarting: Arc::new(AtomicBool::new(false)),
            last_try: Instant::now(),
        })
    }

    /// Run one frame: `near` is the mic, `far` what the speakers play (used only with speaker
    /// echo removal). On Err the caller passes the mic on uncleaned.
    pub fn run(
        &mut self,
        near: &[f32],
        far: &[f32],
        out: &mut [f32],
        strength: f32,
    ) -> Result<(), String> {
        let gen = GENERATION.load(Ordering::Acquire);
        if !ALIVE.load(Ordering::Acquire) || self.on.load(Ordering::Acquire) != gen {
            self.recover();
            return Err("NVIDIA's clean-up is starting again".into());
        }
        let n = near.len().min(MAX).min(out.len());
        let Some(l) = lanes().get(self.lane) else {
            return Err("No audio lane for NVIDIA's clean-up".into());
        };
        let s = unsafe { &mut *l.shm };
        // Still busy with an earlier frame (running late): don't queue another.
        if s.done.load(Ordering::Acquire) != s.req.load(Ordering::Acquire) {
            crate::gpuload::frame(true);
            return Err("NVIDIA's clean-up is running late".into());
        }
        s.near[..n].copy_from_slice(&near[..n]);
        let m = far.len().min(n);
        s.far[..m].copy_from_slice(&far[..m]);
        s.far[m..n].fill(0.0);
        s.n.store(n as u32, Ordering::Relaxed);
        s.strength.store(strength.to_bits(), Ordering::Relaxed);
        let seq = s.req.load(Ordering::Relaxed).wrapping_add(1);
        s.req.store(seq, Ordering::Release);
        sys::signal(l.req);
        let until = Instant::now() + Duration::from_millis(WAIT_MS);
        loop {
            if s.done.load(Ordering::Acquire) == seq {
                crate::gpuload::frame(false);
                let code = s.status.load(Ordering::Relaxed);
                if code != 0 {
                    return Err(crate::micfx::nv_error_text(code));
                }
                out[..n].copy_from_slice(&s.out[..n]);
                return Ok(());
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                crate::gpuload::frame(true);
                return Err("NVIDIA's clean-up is running late".into());
            }
            sys::wait(l.done, left.as_millis().max(1) as u32);
        }
    }

    /// Set this mic up again on a new helper, in the background (it takes seconds and the mic
    /// mustn't wait). At most every 3 seconds.
    fn recover(&mut self) {
        if self.restarting.load(Ordering::Acquire)
            || self.last_try.elapsed() < Duration::from_secs(3)
        {
            return;
        }
        self.last_try = Instant::now();
        self.restarting.store(true, Ordering::Release);
        let (spec, on, restarting) = (self.spec.clone(), self.on.clone(), self.restarting.clone());
        let lane = self.lane;
        std::thread::spawn(move || {
            match create(&spec) {
                Ok((gen, _)) => {
                    on.store(gen, Ordering::Release);
                    PROBLEM.locked().clear();
                    log_info!("Mic clean-up: NVIDIA's effects are back on mic lane {lane}");
                }
                Err(e) => *PROBLEM.locked() = e,
            }
            restarting.store(false, Ordering::Release);
        });
    }
}

fn create(spec: &Value) -> Result<(u64, usize), String> {
    let host = start()?;
    let gen = GENERATION.load(Ordering::Acquire);
    let v = request_on(&host, spec.clone(), CREATE_TIMEOUT)?;
    let frame = v["frame"].as_u64().unwrap_or(480) as usize;
    if frame == 0 || frame > MAX {
        return Err(format!("NVIDIA's effect asked for frames of {frame} samples"));
    }
    Ok((gen, frame))
}

/// One mic stopped using the helper; it quits once none has for IDLE_STOP.
fn release() {
    if USERS.fetch_sub(1, Ordering::AcqRel) != 1 {
        return;
    }
    // Unless another mic started using it in between.
    crate::gpuload::set_active(USERS.load(Ordering::Acquire) != 0);
    std::thread::spawn(|| {
        std::thread::sleep(IDLE_STOP);
        if USERS.load(Ordering::Acquire) == 0 {
            stop();
        }
    });
}

impl Drop for Chain {
    fn drop(&mut self) {
        let host = HOST.locked().clone();
        if let Some(h) = host {
            if ALIVE.load(Ordering::Acquire) {
                let _ = request_on(
                    &h,
                    json!({ "cmd": "destroy", "lane": self.lane }),
                    Duration::from_secs(5),
                );
            }
        }
        release();
    }
}

/* ---------- the helper process ---------- */

/// A mic's effects inside the helper.
struct Local {
    aec: Option<crate::micfx::nv::Effect>,
    fx: Option<crate::micfx::nv::Effect>,
    strength: u32,
}

/// `sleekmeeter.exe --nvidia-host <pid>`: run NVIDIA's effects for Sleekmeeter until it goes away
/// or says stop.
pub fn child_main(parent: u32) -> ! {
    log_info!("NVIDIA helper started for Sleekmeeter (process {parent})");
    let chains: Arc<Vec<Mutex<Option<Local>>>> =
        Arc::new((0..LANES).map(|_| Mutex::new(None)).collect());
    let Some(lanes) = open_lanes(parent) else {
        log_error!("NVIDIA helper: couldn't open the audio lanes");
        std::process::exit(2);
    };
    for (i, l) in lanes.into_iter().enumerate() {
        let chains = chains.clone();
        std::thread::Builder::new()
            .name(format!("nvidia-lane-{i}"))
            .spawn(move || {
                let l = l;
                crate::micfx::raise_thread_priority();
                let s = unsafe { &mut *l.shm };
                let mut mid = vec![0f32; MAX];
                let mut last = s.done.load(Ordering::Acquire);
                loop {
                    let r = s.req.load(Ordering::Acquire);
                    if r == last {
                        sys::wait(l.req, 500);
                        continue;
                    }
                    last = r;
                    let n = (s.n.load(Ordering::Relaxed) as usize).min(MAX);
                    let status = match chains[i].locked().as_mut() {
                        Some(c) => run_local(c, s, n, &mut mid),
                        None => 0,
                    };
                    if status != 0 || chains[i].locked().is_none() {
                        let (near, out) = (&s.near[..n], &mut s.out[..n]);
                        out.copy_from_slice(near);
                    }
                    s.status.store(status, Ordering::Relaxed);
                    s.done.store(r, Ordering::Release);
                    sys::signal(l.done);
                }
            })
            .ok();
    }

    let out = std::io::stdout();
    let send = |v: Value| {
        let mut o = out.lock();
        let _ = writeln!(o, "{v}");
        let _ = o.flush();
    };
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let Ok(req) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let id = req["id"].clone();
        let lane = req["lane"].as_u64().unwrap_or(u64::MAX) as usize;
        let r: Result<Value, String> = match req["cmd"].as_str().unwrap_or("") {
            "create" if lane < LANES => create_local(&req).map(|c| {
                let frame = c
                    .fx
                    .as_ref()
                    .or(c.aec.as_ref())
                    .map_or(480, |e| e.frame);
                *chains[lane].locked() = Some(c);
                json!({ "frame": frame })
            }),
            "destroy" if lane < LANES => {
                chains[lane].locked().take();
                Ok(Value::Null)
            }
            "shutdown" => {
                send(json!({ "id": id, "ok": null }));
                break;
            }
            other => Err(format!("Unknown request {other:?}")),
        };
        send(match r {
            Ok(v) => json!({ "id": id, "ok": v }),
            Err(e) => json!({ "id": id, "err": e }),
        });
    }
    for c in chains.iter() {
        c.locked().take();
    }
    log_info!("NVIDIA helper stopped");
    std::process::exit(0);
}

fn create_local(req: &Value) -> Result<Local, String> {
    let rate = req["rate"].as_u64().unwrap_or(48_000) as u32;
    let frame = req["frame"].as_u64().unwrap_or(480) as usize;
    let strength = req["strength"].as_f64().unwrap_or(1.0) as f32;
    let mut c = Local {
        aec: None,
        fx: None,
        strength: strength.to_bits(),
    };
    if req["aec"].as_bool().unwrap_or(false) {
        let mut e = crate::micfx::nv::Effect::new("aec", rate, frame)?;
        crate::micfx::warm_nv(&mut e, true)?;
        c.aec = Some(e);
    }
    if let Some(effect) = req["effect"].as_str() {
        let mut e = crate::micfx::nv::Effect::new(effect, rate, frame)?;
        e.set_strength(strength);
        crate::micfx::warm_nv(&mut e, false)?;
        c.fx = Some(e);
    }
    Ok(c)
}

fn run_local(c: &mut Local, s: &mut Shm, n: usize, mid: &mut [f32]) -> i32 {
    let bits = s.strength.load(Ordering::Relaxed);
    if bits != c.strength {
        c.strength = bits;
        if let Some(e) = &mut c.fx {
            e.set_strength(f32::from_bits(bits));
        }
    }
    let mid = &mut mid[..n];
    mid.copy_from_slice(&s.near[..n]);
    if let Some(a) = &mut c.aec {
        if let Err(code) = a.run_aec_code(mid, &s.far[..n], &mut s.out[..n]) {
            return code;
        }
        mid.copy_from_slice(&s.out[..n]);
    }
    if let Some(e) = &mut c.fx {
        if let Err(code) = e.run_code(mid, &mut s.out[..n]) {
            return code;
        }
    } else {
        s.out[..n].copy_from_slice(mid);
    }
    0
}

/* ---------- Windows ---------- */

#[cfg(windows)]
mod sys {
    use super::{Lane, Shm, LANES};
    use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows_sys::Win32::System::Memory::{
        CreateFileMappingW, MapViewOfFile, FILE_MAP_ALL_ACCESS, PAGE_READWRITE,
    };
    use windows_sys::Win32::System::Threading::{CreateEventW, SetEvent, WaitForSingleObject};

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// Create (or open, in the helper) one lane's shared block and events.
    pub fn lane(parent: u32, i: usize) -> Option<Lane> {
        debug_assert!(i < LANES);
        let base = format!("Local\\Sleekmeeter-{parent}-nvidia-{i}");
        let size = std::mem::size_of::<Shm>();
        unsafe {
            let map = CreateFileMappingW(
                INVALID_HANDLE_VALUE,
                std::ptr::null(),
                PAGE_READWRITE,
                0,
                size as u32,
                wide(&base).as_ptr(),
            );
            if map.is_null() {
                return None;
            }
            let view = MapViewOfFile(map, FILE_MAP_ALL_ACCESS, 0, 0, size);
            if view.Value.is_null() {
                return None;
            }
            let req = CreateEventW(std::ptr::null(), 0, 0, wide(&format!("{base}-req")).as_ptr());
            let done = CreateEventW(
                std::ptr::null(),
                0,
                0,
                wide(&format!("{base}-done")).as_ptr(),
            );
            if req.is_null() || done.is_null() {
                return None;
            }
            // The mapping and events stay open for the life of the process.
            Some(Lane {
                shm: view.Value as *mut Shm,
                req: req as isize,
                done: done as isize,
            })
        }
    }

    pub fn signal(h: isize) {
        unsafe { SetEvent(h as _) };
    }

    pub fn wait(h: isize, ms: u32) {
        unsafe { WaitForSingleObject(h as _, ms) };
    }

    pub fn memory_mb(child: &std::process::Child) -> Option<f64> {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::System::ProcessStatus::{
            GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
        };
        unsafe {
            let mut mem: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
            mem.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
            (GetProcessMemoryInfo(child.as_raw_handle() as _, &mut mem, mem.cb) != 0)
                .then(|| mem.WorkingSetSize as f64 / (1024.0 * 1024.0))
        }
    }
}

#[cfg(not(windows))]
mod sys {
    use super::Lane;
    pub fn lane(_parent: u32, _i: usize) -> Option<Lane> {
        None
    }
    pub fn signal(_h: isize) {}
    pub fn wait(_h: isize, ms: u32) {
        std::thread::sleep(std::time::Duration::from_millis(ms as u64));
    }
    pub fn memory_mb(_child: &std::process::Child) -> Option<f64> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Needs NVIDIA's runtime, an RTX GPU and a built exe:
    /// `cargo build && set SLEEKMEETER_NVHOST_EXE=target\debug\sleekmeeter.exe &&
    ///  cargo test nvhost -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn nvidia_runs_in_the_helper_and_the_helper_goes_away() {
        let mut c = Chain::start(0, Some("denoiser"), false, 48_000, 480, 1.0).expect("start");
        let frame = c.frame;
        let mut seed = 12345u32;
        let mut rnd = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 8) as f32 / (1u32 << 24) as f32 * 2.0 - 1.0
        };
        let (mut pin, mut pout, mut late) = (0f64, 0f64, 0);
        let mut out = vec![0f32; frame];
        let far = vec![0f32; frame];
        let t = Instant::now();
        let frames = 300;
        for k in 0..frames {
            let inp: Vec<f32> = (0..frame).map(|_| rnd() * 0.1).collect();
            if c.run(&inp, &far, &mut out, 1.0).is_err() {
                late += 1;
                continue;
            }
            if k > frames / 2 {
                pin += inp.iter().map(|v| (v * v) as f64).sum::<f64>();
                pout += out.iter().map(|v| (v * v) as f64).sum::<f64>();
            }
        }
        let per = t.elapsed().as_secs_f64() * 1000.0 / frames as f64;
        let db = 10.0 * (pout / pin).log10();
        println!("noise change {db:.1} dB, {per:.3} ms per frame round trip, {late} late");
        println!("helper memory {:?} MB", memory_mb());
        assert!(db < -10.0, "noise only changed by {db:.1} dB");
        assert!(late <= 2, "{late} frames were late");
        drop(c);
        std::thread::sleep(IDLE_STOP + Duration::from_secs(3));
        assert!(!ALIVE.load(Ordering::Acquire), "the helper should have quit");
    }

    /// Speaker echo removal and noise plus room echo removal on one mic, as most people use it.
    #[test]
    #[ignore]
    fn nvidia_echo_and_noise_removal_in_the_helper() {
        let mut c = Chain::start(1, Some("dereverb_denoiser"), true, 48_000, 480, 1.0)
            .expect("start");
        let frame = c.frame;
        let mut seed = 777u32;
        let mut rnd = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 8) as f32 / (1u32 << 24) as f32 * 2.0 - 1.0
        };
        let total = 4 * 48_000;
        let far: Vec<f32> = (0..total).map(|_| rnd() * 0.2).collect();
        let near: Vec<f32> = (0..total)
            .map(|k| if k >= 720 { far[k - 720] * 0.5 } else { 0.0 })
            .collect();
        let (mut pin, mut pout, mut late) = (0f64, 0f64, 0);
        let mut out = vec![0f32; frame];
        let t = Instant::now();
        let mut frames = 0;
        for (k, (n, f)) in near.chunks(frame).zip(far.chunks(frame)).enumerate() {
            if n.len() < frame {
                break;
            }
            frames += 1;
            if c.run(n, f, &mut out, 1.0).is_err() {
                late += 1;
                continue;
            }
            if k * frame > total / 2 {
                pin += n.iter().map(|v| (v * v) as f64).sum::<f64>();
                pout += out.iter().map(|v| (v * v) as f64).sum::<f64>();
            }
        }
        let per = t.elapsed().as_secs_f64() * 1000.0 / frames as f64;
        let db = 10.0 * (pout / pin).log10();
        println!("echo change {db:.1} dB, {per:.3} ms per frame round trip, {late} late, helper {:?} MB", memory_mb());
        assert!(db < -10.0, "echo only changed by {db:.1} dB");
        assert!(late <= 2, "{late} frames were late");
    }
}
