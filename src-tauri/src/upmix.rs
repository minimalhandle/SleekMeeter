//! Auto upmix: one output bus follows what a virtual input is playing. Stereo (or 2.1) sound
//! is spread over the speakers with Voicemeeter's own up mix (4.1 by default: no center),
//! and real 5.1/7.1 sound passes through as it is (bus mode Normal).
//!
//! Voicemeeter can't say how many channels a program plays, but the input's meters can: as
//! soon as the center or a surround channel carries sound it is multichannel. Back to the up
//! mix only after AFTER_SURROUND of sound on L/R alone, so a quiet stretch of a film doesn't
//! flip the bus back and forth. A bus someone has put in another mode by hand (Composite,
//! TV mix...) is left alone until it's back on Normal or the up mix.
//!
//! Settings: "autoUpmix": { on, source: "Strip[3]", bus: "Bus[0]", mode: "UpMix41" }.
//! Banana and Potato only (Basic has no bus modes). Runs in the meter loop, which owns
//! GetLevel, also while Sleekmeeter is in the tray.

use crate::vm::{Api, BUS_MODES};
use crate::{LockExt, Layout, Settings};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

/// Below this a channel counts as silent (dBFS, before the input's fader).
const SILENT_DB: f32 = -60.0;
/// Stereo-only sound for this long before the bus goes back to the up mix.
const AFTER_SURROUND: Duration = Duration::from_secs(8);
/// How often the meters are read for this.
const EVERY: Duration = Duration::from_millis(100);
/// Up mixes that suit the job: what the setting may name.
const UPMIXES: &[&str] = &["UpMix21", "UpMix41", "UpMix61"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Want {
    Upmix,
    Normal,
    Keep,
}

/// What the bus should be, from the 8 channel levels (L R C LFE SL SR BL BR) and when
/// sound was last heard on a channel only multichannel sound uses.
pub fn decide(db: &[f32], last_surround: &mut Option<Instant>, now: Instant) -> Want {
    let on = |c: usize| db.get(c).is_some_and(|&v| v > SILENT_DB);
    // LFE alone is 2.1, which is up mixed like stereo.
    if [2, 4, 5, 6, 7].into_iter().any(on) {
        *last_surround = Some(now);
        return Want::Normal;
    }
    let stereo = on(0) || on(1);
    let quiet_for = last_surround.map_or(Duration::MAX, |t| now.saturating_duration_since(t));
    if stereo && quiet_for >= AFTER_SURROUND {
        Want::Upmix
    } else {
        Want::Keep
    }
}

struct State {
    at: Instant,
    last_surround: Option<Instant>,
    /// The (source, bus, mode) the state belongs to: a change of setting starts afresh.
    key: String,
    /// Logged once per hand-picked mode, so the log isn't filled 10 times a second.
    paused_logged: bool,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn index(key: &str, kind: &str) -> Option<usize> {
    key.strip_prefix(kind)?.strip_prefix('[')?.strip_suffix(']')?.parse().ok()
}

/// Called on every pass of the meter loop while Voicemeeter is connected.
pub fn tick(app: &AppHandle, api: &Api, layout: &Layout, edition: i32) {
    let cfg = app.state::<Settings>().0.locked()["autoUpmix"].clone();
    let mut state = STATE.locked();
    if edition < 2 || !cfg["on"].as_bool().unwrap_or(false) {
        *state = None;
        return;
    }
    let s = |k: &str| cfg[k].as_str().unwrap_or("").to_string();
    let (source, bus, mode) = (s("source"), s("bus"), s("mode"));
    let mode = if UPMIXES.contains(&mode.as_str()) { mode } else { "UpMix41".into() };
    let (Some(strip), Some(j)) = (index(&source, "Strip"), index(&bus, "Bus")) else {
        return;
    };
    let Some(base) = Api::virtual_strip_base(layout, strip) else {
        return;
    };
    if j >= layout.buses() {
        return;
    }
    let now = Instant::now();
    let key = format!("{source}|{bus}|{mode}");
    let st = state.get_or_insert_with(|| State {
        at: now - EVERY,
        last_surround: None,
        key: key.clone(),
        paused_logged: false,
    });
    if st.key != key {
        *st = State { at: now - EVERY, last_surround: None, key, paused_logged: false };
    }
    if now.duration_since(st.at) < EVERY {
        return;
    }
    st.at = now;

    // Before the input's fader and mute, so turning it down doesn't count as stereo.
    let db = api.channel_levels(0, base, 8);
    let want = match decide(&db, &mut st.last_surround, now) {
        Want::Keep => return,
        Want::Upmix => mode.as_str(),
        Want::Normal => "normal",
    };
    let is = |m: &str| api.get_bool(&format!("Bus[{j}].mode.{m}"));
    if is(want) {
        st.paused_logged = false;
        return;
    }
    // Another mode picked by hand: leave it.
    if !is("normal") && !is(&mode) {
        if !st.paused_logged {
            st.paused_logged = true;
            let other = BUS_MODES.iter().find(|m| is(m)).copied().unwrap_or("another mode");
            log_info!("Auto upmix: {bus} is on {other}, left as it is");
        }
        return;
    }
    let param = format!("Bus[{j}].mode.{want}");
    if api.set_float(&param, 1.0).is_ok() {
        log_info!(
            "Auto upmix: {bus} → {want} ({} on {source})",
            if want == "normal" { "multichannel sound" } else { "stereo sound" }
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: f32 = -200.0;

    #[test]
    fn stereo_upmixes_and_surround_passes_through() {
        let t0 = Instant::now();
        let mut last = None;
        assert_eq!(decide(&[-20., -20., S, S, S, S, S, S], &mut last, t0), Want::Upmix);
        // 2.1: the subwoofer alone doesn't make it multichannel.
        assert_eq!(decide(&[-20., -20., S, -10., S, S, S, S], &mut last, t0), Want::Upmix);
        // Center dialogue: pass through at once.
        assert_eq!(decide(&[S, S, -15., S, S, S, S, S], &mut last, t0), Want::Normal);
    }

    #[test]
    fn waits_after_surround_before_upmixing_again() {
        let t0 = Instant::now();
        let mut last = None;
        let stereo = [-20., -20., S, S, S, S, S, S];
        assert_eq!(decide(&[-20., -20., S, S, -30., -30., S, S], &mut last, t0), Want::Normal);
        assert_eq!(decide(&stereo, &mut last, t0 + Duration::from_secs(3)), Want::Keep);
        assert_eq!(decide(&stereo, &mut last, t0 + AFTER_SURROUND), Want::Upmix);
    }

    #[test]
    fn silence_changes_nothing() {
        let mut last = None;
        assert_eq!(decide(&[S; 8], &mut last, Instant::now()), Want::Keep);
        assert_eq!(decide(&[-70.; 8], &mut last, Instant::now()), Want::Keep);
    }
}
