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
use serde_json::Value;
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

/* ---------- from shortcuts, MIDI, Sleekmeeter Remote and the Stream Deck ---------- */

/// Bus modes with the names the mixer shows (engine.js BUS_MODES), for the volume overlay.
const MODE_NAMES: &[(&str, &str)] = &[
    ("normal", "Normal"),
    ("Amix", "Mix down A"),
    ("Bmix", "Mix down B"),
    ("Repeat", "Repeat"),
    ("Composite", "Composite"),
    ("TVMix", "TV mix"),
    ("UpMix21", "Up mix 2.1"),
    ("UpMix41", "Up mix 4.1"),
    ("UpMix61", "Up mix 6.1"),
    ("CenterOnly", "Center only"),
    ("LFEOnly", "LFE only"),
    ("RearOnly", "Rear only"),
    ("LeftOnly", "Left only"),
    ("RightOnly", "Right only"),
];

fn mode_name(mode: &str) -> &'static str {
    MODE_NAMES.iter().find(|(m, _)| *m == mode).map_or("Normal", |(_, n)| *n)
}

/// Voicemeeter's own spelling of a bus mode ("upmix41" → "UpMix41"), if it is one.
fn canonical_mode(mode: &str) -> Option<&'static str> {
    BUS_MODES.iter().find(|m| m.eq_ignore_ascii_case(mode)).copied()
}

/// The edition's layout, or why bus modes can't be used (Basic has none).
fn modes_layout() -> Result<Layout, String> {
    let edition = crate::VM_EDITION.load(std::sync::atomic::Ordering::Relaxed);
    if edition < 2 {
        return Err("Bus modes need Voicemeeter Banana or Potato".into());
    }
    Ok(Layout::for_edition(edition))
}

/// The auto upmix setting after a press for `bus` ("" = the output it's set for, else the
/// first). The same output switches it off; another output moves it there, switched on. An
/// input that isn't one of this edition's virtual inputs becomes the first virtual input.
pub fn toggled(cfg: &Value, bus: &str, layout: &Layout) -> Value {
    let s = |k: &str| cfg[k].as_str().unwrap_or("").to_string();
    let bus = if !bus.is_empty() {
        bus.to_string()
    } else if index(&s("bus"), "Bus").is_some_and(|j| j < layout.buses()) {
        s("bus")
    } else {
        "Bus[0]".into()
    };
    let was_on = cfg["on"].as_bool().unwrap_or(false) && s("bus") == bus;
    let source = s("source");
    let source = match index(&source, "Strip") {
        Some(i) if Api::virtual_strip_base(layout, i).is_some() => source,
        _ => format!("Strip[{}]", layout.hw_strips),
    };
    let mode = s("mode");
    let mode = if UPMIXES.contains(&mode.as_str()) { mode } else { "UpMix41".into() };
    serde_json::json!({ "on": !was_on, "bus": bus, "source": source, "mode": mode })
}

/// Auto upmix on or off for one output (`target` "Bus[0]", "" = the one it's set for). Returns
/// whether it's on now. Switching off leaves the bus in whatever mode it's playing.
pub fn toggle(app: &AppHandle, target: &str) -> Result<bool, String> {
    use tauri::Emitter;
    let layout = modes_layout()?;
    if !target.is_empty() && !index(target, "Bus").is_some_and(|j| j < layout.buses()) {
        return Err(format!("{target} isn't an output"));
    }
    let next = {
        let st = app.state::<Settings>();
        let mut s = st.0.locked();
        let next = toggled(&s["autoUpmix"], target, &layout);
        s["autoUpmix"] = next.clone();
        next
    };
    crate::save_soon(app);
    // Its own event: the window keeps settings.autoUpmix and would save its old copy over it.
    let _ = app.emit("auto-upmix", next.clone());
    let on = next["on"].as_bool().unwrap_or(false);
    crate::show_osd_text(app, "Auto upmix", if on { "On" } else { "Off" }, on, "speaker");
    log_info!(
        "Auto upmix {} for {} by request",
        if on { "on" } else { "off" },
        next["bus"].as_str().unwrap_or("")
    );
    Ok(on)
}

/// "Bus[0]:UpMix41" → (0, "UpMix41").
fn parse_mode_target(target: &str) -> Option<(usize, &'static str)> {
    let (bus, mode) = target.split_once(':')?;
    Some((index(bus, "Bus")?, canonical_mode(mode)?))
}

/// Put one output in a bus mode, or back to Normal if it's already in it (`target`
/// "Bus[0]:UpMix41"). With auto upmix on that output, a mode other than its own up mix or
/// Normal holds it until Normal is picked again, as when it's picked in the Sound tab.
pub fn set_mode(app: &AppHandle, api: &Api, target: &str) -> Result<&'static str, String> {
    let layout = modes_layout()?;
    let (j, mode) = parse_mode_target(target).ok_or("Choose an output and a bus mode")?;
    if j >= layout.buses() {
        return Err(format!("Bus[{j}] isn't an output"));
    }
    let now = api.get_bool(&format!("Bus[{j}].mode.{mode}"));
    let want = if now && mode != "normal" { "normal" } else { mode };
    api.set_float(&format!("Bus[{j}].mode.{want}"), 1.0)?;
    crate::show_osd_text(app, "Bus mode", mode_name(want), want != "normal", "speaker");
    log_info!("Bus mode: Bus[{j}] → {want} by request");
    Ok(want)
}

/// A scene's saved auto upmix put back (micfx.rs for whole scenes, fades.rs for partial ones).
/// Anything that isn't an object, as in scenes from before 0.24.0-beta.6, changes nothing.
pub fn apply_saved(app: &AppHandle, saved: &Value) {
    use tauri::Emitter;
    let Some(saved) = saved.as_object() else { return };
    let next = {
        let st = app.state::<Settings>();
        let mut s = st.0.locked();
        let mut next = if s["autoUpmix"].is_object() {
            s["autoUpmix"].clone()
        } else {
            serde_json::json!({ "on": false, "source": "", "bus": "", "mode": "UpMix41" })
        };
        for (k, v) in saved {
            next[k] = v.clone();
        }
        (s["autoUpmix"] != next).then(|| {
            s["autoUpmix"] = next.clone();
            next
        })
    };
    if let Some(next) = next {
        crate::save_soon(app);
        let _ = app.emit("auto-upmix", next);
    }
}

/// Auto upmix and whether bus modes exist, for Sleekmeeter Remote and the Stream Deck.
pub fn api_state(app: &AppHandle) -> Value {
    let cfg = app.state::<Settings>().0.locked()["autoUpmix"].clone();
    let s = |k: &str| cfg[k].as_str().unwrap_or("").to_string();
    serde_json::json!({
        "available": crate::VM_EDITION.load(std::sync::atomic::Ordering::Relaxed) >= 2,
        "on": cfg["on"].as_bool().unwrap_or(false),
        "bus": s("bus"),
        "mode": s("mode"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: f32 = -200.0;

    #[test]
    fn a_press_switches_one_output_and_moves_it_from_another() {
        let banana = Layout::for_edition(2);
        let on = toggled(&serde_json::json!({}), "Bus[1]", &banana);
        assert_eq!(on["on"], true);
        assert_eq!(on["bus"], "Bus[1]");
        // Banana's first virtual input, and the default up mix.
        assert_eq!(on["source"], "Strip[3]");
        assert_eq!(on["mode"], "UpMix41");
        // The same output again: off, everything else kept.
        let off = toggled(&on, "Bus[1]", &banana);
        assert_eq!(off["on"], false);
        assert_eq!(off["bus"], "Bus[1]");
        // No output named: the one it's set for.
        assert_eq!(toggled(&off, "", &banana)["bus"], "Bus[1]");
        assert_eq!(toggled(&on, "", &banana)["on"], false);
        // Another output: moved there, still on.
        let moved = toggled(&on, "Bus[0]", &banana);
        assert_eq!((moved["on"].clone(), moved["bus"].clone()), (serde_json::json!(true), serde_json::json!("Bus[0]")));
    }

    #[test]
    fn a_press_keeps_a_good_source_and_mode_and_fixes_bad_ones() {
        let potato = Layout::for_edition(3);
        let cfg = serde_json::json!({ "on": false, "bus": "Bus[2]", "source": "Strip[6]", "mode": "UpMix61" });
        let on = toggled(&cfg, "", &potato);
        assert_eq!((on["source"].as_str(), on["mode"].as_str()), (Some("Strip[6]"), Some("UpMix61")));
        // A hardware input can't be watched, and Composite isn't an up mix.
        let bad = serde_json::json!({ "source": "Strip[0]", "mode": "Composite", "bus": "Bus[9]" });
        let on = toggled(&bad, "", &potato);
        assert_eq!((on["source"].as_str(), on["mode"].as_str(), on["bus"].as_str()), (Some("Strip[5]"), Some("UpMix41"), Some("Bus[0]")));
    }

    #[test]
    fn bus_mode_targets_name_an_output_and_a_real_mode() {
        assert_eq!(parse_mode_target("Bus[0]:UpMix41"), Some((0, "UpMix41")));
        assert_eq!(parse_mode_target("Bus[4]:tvmix"), Some((4, "TVMix")));
        assert_eq!(parse_mode_target("Bus[1]:Normal"), Some((1, "normal")));
        assert_eq!(parse_mode_target("Bus[1]:Loud"), None);
        assert_eq!(parse_mode_target("Strip[1]:UpMix41"), None);
        assert_eq!(parse_mode_target("Bus[1]"), None);
        assert_eq!(mode_name("UpMix41"), "Up mix 4.1");
    }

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
