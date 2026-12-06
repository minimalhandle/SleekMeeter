//! Listening summary: for each output, how long sound played each day and how much of that was
//! loud, for the last week. It helps you notice long, loud sessions on headphones.
//!
//! It counts the once-a-second readings Level history takes (history.rs), so it only counts
//! while Sleekmeeter is open and Level history is on. The meters show the level leaving
//! Voicemeeter, not how loud your headphones are in your ears (that also depends on Windows'
//! and the headphones' own volume), so "loud" means a level near the top of the meter.
//!
//! Saved in listening.json next to the settings, on this PC only. Settings: `history.listening`.

use crate::LockExt;

use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

/// At or above this a second counts as sound.
const SOUND_DB: f32 = -50.0;
/// What can count as loud (Settings picks one; −10 dB unless changed). Seconds at or above each
/// are kept separately, so changing it applies to the days already counted too.
pub const LOUD_DB: [f32; 4] = [-20.0, -15.0, -10.0, -6.0];
/// Seconds kept per output and day: with sound, then at or above each of LOUD_DB.
const SLOTS: usize = 1 + LOUD_DB.len();
/// Days kept.
const KEEP_DAYS: usize = 7;
/// Save after this many counted seconds.
const SAVE_EVERY: u32 = 60;

/// day → output ("Bus[0]") → [seconds with sound, seconds at or above each of LOUD_DB]
type Days = BTreeMap<String, BTreeMap<String, [u64; SLOTS]>>;

struct Store {
    days: Days,
    loaded: bool,
    unsaved: u32,
}

static STORE: Mutex<Store> = Mutex::new(Store {
    days: BTreeMap::new(),
    loaded: false,
    unsaved: 0,
});
static ON: AtomicBool = AtomicBool::new(true);

fn file() -> PathBuf {
    crate::settings::app_dir().join("listening.json")
}

/// Called with the setting before each reading.
pub fn set_on(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

fn parse(v: &Value) -> Days {
    let mut days = Days::new();
    for (day, outs) in v["days"].as_object().into_iter().flatten() {
        let mut m = BTreeMap::new();
        for (key, t) in outs.as_object().into_iter().flatten() {
            let n = |i: usize| t[i].as_u64().unwrap_or(0);
            let counts = if t.as_array().is_some_and(|a| a.len() == 2) {
                // Saved by 0.23.0-beta.6 before the loud level could be chosen: loud was −10 dB.
                [n(0), 0, 0, n(1), 0]
            } else {
                std::array::from_fn(n)
            };
            m.insert(key.clone(), counts);
        }
        days.insert(day.clone(), m);
    }
    days
}

fn load(store: &mut Store) {
    if store.loaded {
        return;
    }
    store.loaded = true;
    if let Ok(text) = std::fs::read_to_string(file()) {
        if let Ok(v) = serde_json::from_str::<Value>(&text) {
            let mut days = parse(&v);
            // Readings already counted this run come first.
            for (day, outs) in std::mem::take(&mut store.days) {
                let into = days.entry(day).or_default();
                for (k, counts) in outs {
                    let t = into.entry(k).or_insert([0; SLOTS]);
                    for (a, b) in t.iter_mut().zip(counts) {
                        *a += b;
                    }
                }
            }
            store.days = days;
        }
    }
}

fn to_json(days: &Days) -> Value {
    let mut out = Map::new();
    for (day, outs) in days {
        let m: Map<String, Value> = outs.iter().map(|(k, t)| (k.clone(), json!(t))).collect();
        out.insert(day.clone(), Value::Object(m));
    }
    json!({ "days": out })
}

fn save(store: &mut Store) {
    store.unsaved = 0;
    let text = to_json(&store.days).to_string();
    if let Err(e) = std::fs::write(file(), text) {
        log_warn!("Couldn't save the listening summary: {e}");
    }
}

/// Count one second of each output's loudest level (dB) on `day`.
fn count(days: &mut Days, day: &str, outputs: &[(String, f32)]) -> bool {
    let mut any = false;
    for (key, db) in outputs {
        if *db < SOUND_DB {
            continue;
        }
        let t = days
            .entry(day.to_string())
            .or_default()
            .entry(key.clone())
            .or_insert([0; SLOTS]);
        t[0] += 1;
        for (i, loud) in LOUD_DB.iter().enumerate() {
            if *db >= *loud {
                t[1 + i] += 1;
            }
        }
        any = true;
    }
    while days.len() > KEEP_DAYS {
        let oldest = days.keys().next().cloned().unwrap_or_default();
        days.remove(&oldest);
    }
    any
}

/// One second of readings from Level history: `outputs` is (bus key, loudest dB).
pub fn second(outputs: &[(String, f32)]) {
    if !ON.load(Ordering::Relaxed) {
        return;
    }
    let day = crate::backups::now_local().0;
    let mut store = STORE.locked();
    load(&mut store);
    if count(&mut store.days, &day, outputs) {
        store.unsaved += 1;
        if store.unsaved >= SAVE_EVERY {
            save(&mut store);
        }
    }
}

/// Save what hasn't been yet (when Sleekmeeter closes).
pub fn flush() {
    let mut store = STORE.locked();
    if store.unsaved > 0 {
        save(&mut store);
    }
}

/// The last week, newest day first: `{ today, loudDb, days: [{ day, outputs: { key: [sound, …at or above each of loudDb] } }] }`.
pub fn get() -> Value {
    let mut store = STORE.locked();
    load(&mut store);
    let days: Vec<Value> = store
        .days
        .iter()
        .rev()
        .map(|(day, outs)| json!({ "day": day, "outputs": outs }))
        .collect();
    json!({ "today": crate::backups::now_local().0, "loudDb": LOUD_DB, "on": ON.load(Ordering::Relaxed), "days": days })
}

pub fn clear() {
    let mut store = STORE.locked();
    store.loaded = true;
    store.days.clear();
    let _ = std::fs::remove_file(file());
    store.unsaved = 0;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_sound_and_loud_seconds_per_output_and_keeps_a_week() {
        let mut days = Days::new();
        let outs = |a: f32, b: f32| vec![("Bus[0]".to_string(), a), ("Bus[1]".to_string(), b)];
        assert!(count(&mut days, "2026-12-06", &outs(-20.0, -80.0)));
        assert!(count(&mut days, "2026-12-06", &outs(-5.0, -45.0)));
        assert!(
            !count(&mut days, "2026-12-06", &outs(-70.0, -90.0)),
            "silence isn't counted"
        );
        assert_eq!(days["2026-12-06"]["Bus[0]"], [2, 2, 1, 1, 1]);
        assert_eq!(days["2026-12-06"]["Bus[1]"], [1, 0, 0, 0, 0]);
        // A day saved before the loud level could be chosen counts as loud at −10 dB.
        let old = parse(&json!({ "days": { "2026-12-01": { "Bus[0]": [60, 30] } } }));
        assert_eq!(old["2026-12-01"]["Bus[0]"], [60, 0, 0, 30, 0]);
        for d in 1..=9 {
            count(
                &mut days,
                &format!("2026-12-{:02}", 6 + d),
                &outs(-20.0, -20.0),
            );
        }
        assert_eq!(days.len(), KEEP_DAYS);
        assert!(!days.contains_key("2026-12-06"));
        // Survives a save and load.
        assert_eq!(parse(&to_json(&days)), days);
    }
}
