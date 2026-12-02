//! How long Sleekmeeter's own background work takes, for **Settings → System & backup → About →
//! Performance…** and the log. Each loop times its parts with a [`Laps`] and hands them over once
//! per pass, so measuring costs one short lock per pass.
//!
//! Two views of every part: the last 10–20 seconds ("now"), and everything since Sleekmeeter
//! started. A pass that takes longer than its loop's budget counts as slow.

use crate::LockExt;
use serde_json::{json, Value};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How long one "now" window lasts. "Now" is this window and the one before it.
const WINDOW: Duration = Duration::from_secs(10);
/// A summary goes in the log this often, but only if some passes were slow.
const LOG_EVERY: Duration = Duration::from_secs(10 * 60);

#[derive(Clone, Copy, Default)]
struct Stat {
    count: u64,
    total_us: u64,
    max_us: u64,
}

impl Stat {
    fn add(&mut self, us: u64) {
        self.count += 1;
        self.total_us += us;
        self.max_us = self.max_us.max(us);
    }
    fn merge(&self, other: &Stat) -> Stat {
        Stat {
            count: self.count + other.count,
            total_us: self.total_us + other.total_us,
            max_us: self.max_us.max(other.max_us),
        }
    }
    fn json(&self) -> Value {
        let avg = if self.count == 0 {
            0.0
        } else {
            self.total_us as f64 / self.count as f64 / 1000.0
        };
        json!({ "count": self.count, "avgMs": round2(avg), "maxMs": round2(self.max_us as f64 / 1000.0) })
    }
}

#[derive(Default)]
struct Part {
    name: &'static str,
    all: Stat,
    cur: Stat,
    prev: Stat,
}

struct Loop {
    name: &'static str,
    budget: Duration,
    parts: Vec<Part>,
    total: Part,
    slow_all: u64,
    slow_cur: u64,
    slow_prev: u64,
    slow_since_log: u64,
    window_start: Instant,
}

impl Loop {
    fn part(&mut self, name: &'static str) -> &mut Part {
        match self.parts.iter().position(|p| p.name == name) {
            Some(i) => &mut self.parts[i],
            None => {
                self.parts.push(Part {
                    name,
                    ..Default::default()
                });
                self.parts.last_mut().unwrap()
            }
        }
    }
    fn roll(&mut self, now: Instant) {
        if now.duration_since(self.window_start) < WINDOW {
            return;
        }
        // A gap of more than one window (Sleekmeeter was asleep): the old window is stale too.
        let stale = now.duration_since(self.window_start) >= WINDOW * 2;
        for p in self
            .parts
            .iter_mut()
            .chain(std::iter::once(&mut self.total))
        {
            p.prev = if stale { Stat::default() } else { p.cur };
            p.cur = Stat::default();
        }
        self.slow_prev = if stale { 0 } else { self.slow_cur };
        self.slow_cur = 0;
        self.window_start = now;
    }
}

struct Saves {
    written: u64,
    unchanged: u64,
    failed: u64,
    time: Stat,
}

struct Perf {
    started: Instant,
    loops: Vec<Loop>,
    saves: Saves,
    last_log: Instant,
    cpu: Option<(Instant, u64)>,
}

static PERF: Mutex<Option<Perf>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut Perf) -> R) -> R {
    let mut guard = PERF.locked();
    let p = guard.get_or_insert_with(|| Perf {
        started: Instant::now(),
        loops: Vec::new(),
        saves: Saves {
            written: 0,
            unchanged: 0,
            failed: 0,
            time: Stat::default(),
        },
        last_log: Instant::now(),
        cpu: None,
    });
    f(p)
}

/// Times one pass of a loop, part by part.
pub struct Laps {
    start: Instant,
    last: Instant,
    laps: [(&'static str, u32); 12],
    n: usize,
}

impl Laps {
    pub fn start() -> Laps {
        let now = Instant::now();
        Laps {
            start: now,
            last: now,
            laps: [("", 0); 12],
            n: 0,
        }
    }

    /// The part named `name` just finished (it ran since the previous mark).
    pub fn mark(&mut self, name: &'static str) {
        let now = Instant::now();
        let us = now
            .duration_since(self.last)
            .as_micros()
            .min(u32::MAX as u128) as u32;
        self.last = now;
        if self.n < self.laps.len() {
            self.laps[self.n] = (name, us);
            self.n += 1;
        }
    }

    /// Skip the time since the last mark (for example, a part that didn't run this pass).
    pub fn skip(&mut self) {
        self.last = Instant::now();
    }

    /// Hand the pass over. `budget`: a pass longer than this is slow.
    pub fn finish(self, loop_name: &'static str, budget: Duration) {
        let now = Instant::now();
        let total = now.duration_since(self.start).as_micros() as u64;
        let slow = total > budget.as_micros() as u64;
        with(|p| {
            let at = match p.loops.iter().position(|l| l.name == loop_name) {
                Some(i) => i,
                None => {
                    p.loops.push(Loop {
                        name: loop_name,
                        budget,
                        parts: Vec::new(),
                        total: Part {
                            name: "total",
                            ..Default::default()
                        },
                        slow_all: 0,
                        slow_cur: 0,
                        slow_prev: 0,
                        slow_since_log: 0,
                        window_start: now,
                    });
                    p.loops.len() - 1
                }
            };
            let l = &mut p.loops[at];
            l.budget = budget;
            l.roll(now);
            for &(name, us) in &self.laps[..self.n] {
                let part = l.part(name);
                part.all.add(us as u64);
                part.cur.add(us as u64);
            }
            l.total.all.add(total);
            l.total.cur.add(total);
            if slow {
                l.slow_all += 1;
                l.slow_cur += 1;
                l.slow_since_log += 1;
            }
            maybe_log(p, now);
        });
    }
}

/// A settings write: how long it took, or that it was skipped because nothing changed.
pub fn record_save(took: Option<Duration>, ok: bool) {
    with(|p| match took {
        None => p.saves.unchanged += 1,
        Some(d) if ok => {
            p.saves.written += 1;
            p.saves.time.add(d.as_micros() as u64);
        }
        Some(_) => p.saves.failed += 1,
    });
}

fn maybe_log(p: &mut Perf, now: Instant) {
    if now.duration_since(p.last_log) < LOG_EVERY {
        return;
    }
    p.last_log = now;
    let mut lines = Vec::new();
    for l in &mut p.loops {
        if l.slow_since_log == 0 {
            continue;
        }
        let worst = l
            .parts
            .iter()
            .max_by_key(|part| part.all.max_us)
            .map(|part| {
                format!(
                    ", slowest part {} at {:.1} ms",
                    part.name,
                    part.all.max_us as f64 / 1000.0
                )
            })
            .unwrap_or_default();
        lines.push(format!(
            "{}: {} slow passes (over {} ms) in the last {} minutes{worst}",
            l.name,
            l.slow_since_log,
            l.budget.as_millis(),
            LOG_EVERY.as_secs() / 60
        ));
        l.slow_since_log = 0;
    }
    if !lines.is_empty() {
        log_info!("Performance: {}", lines.join("; "));
    }
}

fn round2(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

/// Everything measured so far, plus this process's CPU use and memory.
pub fn snapshot() -> Value {
    let now = Instant::now();
    let (cpu_pct, memory_mb) = process_usage(now);
    with(|p| {
        let loops: Vec<Value> = p
            .loops
            .iter_mut()
            .map(|l| {
                l.roll(now);
                let parts: Vec<Value> = l
                    .parts
                    .iter()
                    .map(|part| {
                        json!({
                            "name": part.name,
                            "now": part.cur.merge(&part.prev).json(),
                            "all": part.all.json(),
                        })
                    })
                    .collect();
                let recent = l.total.cur.merge(&l.total.prev);
                let span = now.duration_since(l.window_start)
                    + if l.total.prev.count > 0 {
                        WINDOW
                    } else {
                        Duration::ZERO
                    };
                let rate = if span.as_secs_f64() > 0.5 {
                    recent.count as f64 / span.as_secs_f64()
                } else {
                    0.0
                };
                json!({
                    "name": l.name,
                    "budgetMs": l.budget.as_millis() as u64,
                    "perSecond": round2(rate),
                    "total": { "now": recent.json(), "all": l.total.all.json() },
                    "slow": { "now": l.slow_cur + l.slow_prev, "all": l.slow_all },
                    "parts": parts,
                })
            })
            .collect();
        json!({
            "uptimeSecs": now.duration_since(p.started).as_secs(),
            "cpuPercent": cpu_pct.map(round2),
            "memoryMb": memory_mb.map(round2),
            "loops": loops,
            "saves": {
                "written": p.saves.written,
                "unchanged": p.saves.unchanged,
                "failed": p.saves.failed,
                "time": p.saves.time.json(),
            },
        })
    })
}

/// CPU use of Sleekmeeter's own process since the previous call (share of the whole PC),
/// and its memory (working set). The windows themselves draw in WebView2's own processes.
#[cfg(windows)]
fn process_usage(now: Instant) -> (Option<f64>, Option<f64>) {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::ProcessStatus::{
        GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
    let ft = |f: FILETIME| ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64;
    unsafe {
        let proc = GetCurrentProcess();
        let zero = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };
        let (mut c, mut e, mut k, mut u) = (zero, zero, zero, zero);
        let cpu_100ns = if GetProcessTimes(proc, &mut c, &mut e, &mut k, &mut u) != 0 {
            Some(ft(k) + ft(u))
        } else {
            None
        };
        let mut mem: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        mem.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        let memory = if GetProcessMemoryInfo(proc, &mut mem, mem.cb) != 0 {
            Some(mem.WorkingSetSize as f64 / (1024.0 * 1024.0))
        } else {
            None
        };
        let cpu = cpu_100ns.and_then(|t| {
            let prev = with(|p| p.cpu.replace((now, t)));
            let (at, before) = prev?;
            let wall = now.duration_since(at).as_secs_f64();
            if wall < 0.2 {
                return None;
            }
            let cores = std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(1) as f64;
            Some((t.saturating_sub(before) as f64 / 1e7) / wall / cores * 100.0)
        });
        (cpu, memory)
    }
}

#[cfg(not(windows))]
fn process_usage(_: Instant) -> (Option<f64>, Option<f64>) {
    (None, None)
}

/// Run one background job; a crash in it is logged (by the panic hook) and the loop carries on.
pub fn guarded<R>(job: &'static str, f: impl FnOnce() -> R) -> Option<R> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(r) => Some(r),
        Err(_) => {
            log_error!("{job} crashed; it carries on with the next pass");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn laps_add_up_and_slow_passes_count() {
        let mut laps = Laps::start();
        std::thread::sleep(Duration::from_millis(3));
        laps.mark("a");
        laps.mark("b");
        laps.finish("test loop", Duration::from_millis(1));
        let s = snapshot();
        let l = s["loops"]
            .as_array()
            .unwrap()
            .iter()
            .find(|l| l["name"] == "test loop")
            .unwrap()
            .clone();
        assert_eq!(l["slow"]["all"], 1);
        assert_eq!(l["parts"].as_array().unwrap().len(), 2);
        assert!(l["parts"][0]["all"]["maxMs"].as_f64().unwrap() >= 2.0);
    }

    // A job that panics isn't tested here: the panic hook writes it to the shared log, which
    // logs::tests reads at the same time.
    #[test]
    fn a_job_that_works_hands_back_its_result() {
        assert_eq!(guarded("test job", || 2), Some(2));
    }
}
