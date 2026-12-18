//! Anonymous usage count, only when the user says yes. Once a day Sleekmeeter sends a random
//! install ID, its version and the Voicemeeter edition to sleekmeeter.app, so we can count how
//! many copies are in use. Nothing else: no names, devices, settings or audio.
//!
//! The ID lives in usage.json next to the settings (not in settings.json, which the window
//! rewrites) and is deleted when the user says no, so saying yes again starts a new one.

use crate::LockExt;

use crate::{settings, Settings};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use tauri::{AppHandle, Manager};

const URL: &str = "https://sleekmeeter.app/api/ping";
/// Wait this long after starting, so the ping never slows startup.
const FIRST: Duration = Duration::from_secs(60);
/// Look again this often (it sends at most once a day).
const EVERY: Duration = Duration::from_secs(600);

/// Wakes the thread when the answer changes, so a yes is counted (and a no forgets the ID) at once.
static WAKE: OnceLock<Mutex<Sender<()>>> = OnceLock::new();

/// Call when the user changes their answer.
pub fn nudge() {
    if let Some(tx) = WAKE.get() {
        let _ = tx.locked().send(());
    }
}

fn file() -> PathBuf {
    settings::app_dir().join("usage.json")
}

/// A new random ID: 32 hex characters, from the operating system's random source.
fn new_id() -> String {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    // RandomState is seeded from the OS's random source; two of them give 128 bits.
    let part = || {
        let mut h = RandomState::new().build_hasher();
        h.write_u128(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0),
        );
        h.finish()
    };
    format!("{:016x}{:016x}", part(), part())
}

fn valid_id(id: &str) -> bool {
    id.len() == 32 && id.chars().all(|c| c.is_ascii_hexdigit())
}

/// Today in UTC as YYYY-MM-DD, without a date library.
fn today() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    civil(secs / 86_400)
}

/// Days since 1970-01-01 to a date (Howard Hinnant's civil_from_days).
fn civil(days: u64) -> String {
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}")
}

fn edition(s: &Value) -> &'static str {
    match s["edition"].as_i64() {
        Some(1) => "standard",
        Some(2) => "banana",
        Some(3) => "potato",
        _ => "unknown",
    }
}

/// What gets sent. Kept here in one place so it's easy to check.
fn payload(id: &str, edition: &str) -> Value {
    json!({ "id": id, "version": env!("CARGO_PKG_VERSION"), "edition": edition })
}

/// Why a ping didn't go: worth another try later, or turned away by the server (a 4xx), which
/// trying again the same day won't change.
enum Failed {
    Later(String),
    Refused(String),
}

fn send(url: &str, body: &Value) -> Result<(), Failed> {
    match ureq::post(url)
        .set(
            "User-Agent",
            concat!("Sleekmeeter/", env!("CARGO_PKG_VERSION")),
        )
        .set("Content-Type", "application/json")
        .timeout(Duration::from_secs(8))
        .send_string(&body.to_string())
    {
        Ok(_) => Ok(()),
        Err(e @ ureq::Error::Status(400..=499, _)) => Err(Failed::Refused(e.to_string())),
        Err(e) => Err(Failed::Later(e.to_string())),
    }
}

/// The day the server last turned the ping away: no more tries until tomorrow.
static REFUSED_ON: Mutex<Option<String>> = Mutex::new(None);

/// Sends today's ping if the user agreed and it hasn't gone yet; forgets the ID if they didn't.
fn tick(app: &AppHandle) {
    let (on, edition) = {
        let state = app.state::<Settings>();
        let s = state.0.locked();
        (s["usagePing"].as_bool() == Some(true), edition(&s))
    };
    let path = file();
    if !on {
        let _ = std::fs::remove_file(&path);
        return;
    }
    let mut saved: Value = std::fs::read_to_string(&path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_else(|| json!({}));
    let id = match saved["id"].as_str().filter(|id| valid_id(id)) {
        Some(id) => id.to_string(),
        None => new_id(),
    };
    let day = today();
    if saved["id"] == json!(id) && saved["sent"] == json!(day) {
        return;
    }
    if REFUSED_ON.locked().as_deref() == Some(day.as_str()) {
        return;
    }
    match send(URL, &payload(&id, edition)) {
        Ok(()) => {
            saved = json!({ "id": id, "sent": day });
            let _ = std::fs::write(&path, saved.to_string());
        }
        // Offline or the site is down: try again later, quietly.
        Err(Failed::Later(e)) => log_info!("Usage count not sent this time: {e}"),
        // Turned away: once a day is enough (it was every 10 minutes, all day).
        Err(Failed::Refused(e)) => {
            log_info!("Usage count turned away by the server ({e}); trying again tomorrow");
            *REFUSED_ON.locked() = Some(day);
        }
    }
}

pub fn spawn(app: AppHandle) {
    // Development builds aren't real users.
    if cfg!(debug_assertions) {
        return;
    }
    let (tx, rx) = channel();
    let _ = WAKE.set(Mutex::new(tx));
    std::thread::spawn(move || {
        // Wait for startup to finish, or for an answer.
        let _ = rx.recv_timeout(FIRST);
        loop {
            tick(&app);
            let _ = rx.recv_timeout(EVERY);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_random_hex() {
        let (a, b) = (new_id(), new_id());
        assert!(valid_id(&a) && valid_id(&b));
        assert_ne!(a, b);
        assert!(!valid_id("not-an-id"));
    }

    #[test]
    fn dates_are_utc_calendar_days() {
        assert_eq!(civil(0), "1970-01-01");
        assert_eq!(civil(19_783), "2024-03-01"); // just after a leap day
        assert_eq!(civil(20_761), "2026-11-04");
    }

    #[test]
    fn sends_only_the_id_version_and_edition() {
        let p = payload(
            "0123456789abcdef0123456789abcdef",
            edition(&json!({ "edition": 2 })),
        );
        let keys: Vec<&String> = p.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["edition", "id", "version"]);
        assert_eq!(p["edition"], "banana");
        assert_eq!(edition(&json!({})), "unknown");
    }
}
