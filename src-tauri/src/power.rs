//! Bring audio back after the PC sleeps.
//!
//! Voicemeeter often comes back from sleep or hibernation silent, crackling, or with a USB or
//! Bluetooth device it no longer plays to, until its audio engine restarts. Sleekmeeter notices
//! a resume by comparing two Windows clocks: the tick count keeps counting while the PC sleeps,
//! the "unbiased" interrupt time doesn't. When the gap between them grows, the PC slept.
//! After a short wait for Windows to bring its devices back, the engine restarts, Windows'
//! sound output is put back on Voicemeeter if that's switched on, and the event is logged.

use crate::LockExt;

use crate::{settings, Settings, Vm};
use serde_json::json;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

/// How often the clocks are compared. Cheap: two counter reads.
const EVERY: Duration = Duration::from_secs(2);
/// A gap this long between the clocks means the PC was asleep, not just busy.
const SLEPT_MS: u64 = 8_000;

#[cfg(windows)]
mod clock {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetTickCount64() -> u64;
        fn QueryUnbiasedInterruptTime(time: *mut u64) -> i32;
    }

    /// Milliseconds spent asleep since Windows started (tick count minus awake time).
    pub fn asleep_ms() -> Option<u64> {
        let mut awake = 0u64;
        // SAFETY: both are plain counter reads; the pointer is to a local.
        let ok = unsafe { QueryUnbiasedInterruptTime(&mut awake) } != 0;
        let ticks = unsafe { GetTickCount64() };
        ok.then(|| ticks.saturating_sub(awake / 10_000))
    }
}

#[cfg(not(windows))]
mod clock {
    pub fn asleep_ms() -> Option<u64> {
        None
    }
}

/// Settings: `resume` { on, delaySecs, fixWindows }.
fn cfg(app: &AppHandle) -> (bool, u64, bool) {
    let st = app.state::<Settings>();
    let s = st.0.locked();
    let r = &s["resume"];
    (
        r["on"].as_bool().unwrap_or(true),
        r["delaySecs"].as_u64().unwrap_or(4).clamp(1, 30),
        r["fixWindows"].as_bool().unwrap_or(true),
    )
}

/// Whether a jump in time asleep means the PC really slept.
fn slept(before: u64, now: u64) -> bool {
    now.saturating_sub(before) >= SLEPT_MS
}

pub fn spawn(app: AppHandle) {
    std::thread::spawn(move || {
        let Some(mut last) = clock::asleep_ms() else {
            log_info!("Sleep detection isn't available on this system");
            return;
        };
        loop {
            std::thread::sleep(EVERY);
            let Some(now) = clock::asleep_ms() else {
                continue;
            };
            let woke = slept(last, now);
            let away = now.saturating_sub(last) / 1000;
            last = now;
            if !woke {
                continue;
            }
            log_info!("The PC woke up after about {away} s asleep");
            crate::hooks::fire(&app, "resume", json!({ "asleepSecs": away }));
            let (on, delay, fix_windows) = cfg(&app);
            if !on {
                continue;
            }
            // Windows brings USB and Bluetooth devices back over the first seconds.
            std::thread::sleep(Duration::from_secs(delay));
            recover(&app, fix_windows, away);
            // The restart itself can take a while; don't count it as sleep next time.
            if let Some(n) = clock::asleep_ms() {
                last = n;
            }
        }
    });
}

fn recover(app: &AppHandle, fix_windows: bool, away: u64) {
    let Some(api) = app.state::<Vm>().api.clone() else {
        return;
    };
    if api.is_dirty() < 0 {
        log_info!("After sleep: Voicemeeter isn't running, nothing to restart");
        return;
    }
    if fix_windows && settings::flag(&app.state::<Settings>().0.locked(), "keepWindowsOutput") {
        if let Err(e) = crate::winout::fix() {
            log_warn!("After sleep: couldn't put Windows' sound back on Voicemeeter: {e}");
        }
    }
    match api.set_float("Command.Restart", 1.0) {
        Ok(()) => {
            log_info!("Restarted the audio engine after sleep");
            let _ = app.emit("engine-restarted", json!({ "device": "", "resume": true }));
            crate::show_osd_alert(app, "Back from sleep", "Audio engine restarted", "speaker");
            crate::audio_events::record(
                app,
                "device",
                "Audio engine restarted after sleep",
                &format!("The PC was asleep for about {}.", human(away)),
                "",
            );
        }
        Err(e) => log_warn!("Couldn't restart the audio engine after sleep: {e}"),
    }
}

fn human(secs: u64) -> String {
    match secs {
        s if s < 90 => format!("{s} seconds"),
        s if s < 90 * 60 => format!("{} minutes", s / 60),
        s => format!("{:.1} hours", s as f64 / 3600.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_real_sleep_counts() {
        assert!(!slept(1000, 1000));
        assert!(!slept(1000, 5000));
        assert!(slept(1000, 9000));
        assert!(!slept(9000, 1000));
        assert_eq!(human(30), "30 seconds");
        assert_eq!(human(600), "10 minutes");
        assert_eq!(human(7200), "2.0 hours");
    }
}
