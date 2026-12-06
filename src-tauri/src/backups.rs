//! Automatic copies of Voicemeeter's whole setup (its own .xml, the same as Save Settings), so
//! a setup that got messed up can be put back. One a day, plus one before risky changes
//! (loading a scene, the setup assistant, restoring a backup). Kept in the "backups" folder
//! next to the settings.

use crate::LockExt;

use crate::{settings, Vm};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};
use tauri::{AppHandle, Manager};

/// Daily copies kept, and "before" copies kept.
const KEEP_DAILY: usize = 14;
const KEEP_BEFORE: usize = 10;
/// At most one "before" copy in this time, so automatic scene switching doesn't fill the folder.
const BEFORE_GAP: Duration = Duration::from_secs(600);
static LAST_BEFORE: Mutex<Option<Instant>> = Mutex::new(None);

fn dir() -> PathBuf {
    settings::app_dir().join("backups")
}

/// Local date and time from the Windows clock, without a date library: YYYY-MM-DD, HH.MM.
pub(crate) fn now_local() -> (String, String) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::SystemInformation::GetLocalTime;
        let t = unsafe {
            let mut t = std::mem::zeroed();
            GetLocalTime(&mut t);
            t
        };
        (
            format!("{:04}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay),
            format!("{:02}.{:02}", t.wHour, t.wMinute),
        )
    }
    #[cfg(not(windows))]
    {
        let s = SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        (
            format!("day-{}", s / 86_400),
            format!("{}", s % 86_400 / 60),
        )
    }
}

fn connected(app: &AppHandle) -> bool {
    app.state::<Vm>().last.locked()["connected"]
        .as_bool()
        .unwrap_or(false)
}

/// Voicemeeter may finish writing after Command.Save returns. Use a fresh staging file
/// and wait for two matching nonempty reads before using it as a backup or export.
pub fn capture_xml(
    root: &Path,
    save: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<Vec<u8>, String> {
    const MAX_XML: u64 = 16 * 1024 * 1024;
    let stamp = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_nanos();
    let temp_dir = root.join(format!(".setup-capture-{}-{stamp}", std::process::id()));
    fs::create_dir(&temp_dir).map_err(|e| e.to_string())?;
    let temp = temp_dir.join("setup.xml");
    let result = (|| {
        save(&temp)?;
        let deadline = Instant::now() + Duration::from_secs(4);
        let mut previous = Vec::new();
        loop {
            std::thread::sleep(Duration::from_millis(100));
            if fs::metadata(&temp).is_ok_and(|meta| meta.len() > MAX_XML) {
                return Err("Current Voicemeeter XML exceeds 16 MB".into());
            }
            let bytes = fs::read(&temp).unwrap_or_default();
            if !bytes.is_empty() && bytes == previous {
                return Ok(bytes);
            }
            previous = bytes;
            if Instant::now() >= deadline {
                return Err("Voicemeeter did not finish saving the setup".into());
            }
        }
    })();
    let _ = fs::remove_file(&temp);
    let _ = fs::remove_dir(&temp_dir);
    result
}

fn save_copy(path: &Path, save: impl FnOnce(&Path) -> Result<(), String>) -> Result<(), String> {
    let root = path.parent().ok_or("Couldn't find the backups folder")?;
    fs::create_dir_all(root).map_err(|e| format!("Couldn't make the backups folder: {e}"))?;
    let bytes = capture_xml(root, save)?;
    settings::write_atomic(path, &bytes).map_err(|e| format!("Couldn't write the backup: {e}"))
}

fn save_as(app: &AppHandle, name: &str) -> Result<(), String> {
    let api = app
        .state::<Vm>()
        .api
        .clone()
        .ok_or("Voicemeeter isn't installed")?;
    if !connected(app) {
        return Err("Voicemeeter isn't running".into());
    }
    save_copy(&dir().join(name), |path| {
        api.set_string("Command.Save", &path.to_string_lossy())
    })
}

/// Keep only the newest `keep` files whose names start with `prefix`.
fn prune(prefix: &str, keep: usize, protected: Option<&Path>) {
    let mut files: Vec<(SystemTime, PathBuf)> = std::fs::read_dir(dir())
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with(prefix))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    files.sort_by_key(|f| std::cmp::Reverse(f.0));
    // Voicemeeter may still be opening the backup it was just asked to load.
    for (_, p) in files.into_iter().skip(keep) {
        if protected != Some(p.as_path()) {
            let _ = fs::remove_file(p);
        }
    }
}

/// Today's copy, if there isn't one yet.
fn daily(app: &AppHandle) {
    let _guard = LAST_BEFORE.locked();
    let (day, _) = now_local();
    let name = format!("daily {day}.xml");
    if dir().join(&name).exists() || !connected(app) {
        return;
    }
    match save_as(app, &name) {
        Ok(_) => {
            log_info!("Saved today's Voicemeeter backup");
            prune("daily ", KEEP_DAILY, None);
        }
        Err(e) => log_warn!("Voicemeeter backup not saved: {e}"),
    }
}

/// A copy before something that changes a lot at once. Skipped if one was made recently.
pub fn before(app: &AppHandle, why: &str) {
    let mut last = LAST_BEFORE.locked();
    if last.is_some_and(|t| t.elapsed() < BEFORE_GAP) {
        return;
    }
    let (day, time) = now_local();
    let clean: String = why
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == ' ')
        .take(40)
        .collect();
    let name = format!("before {day} {time} {}.xml", clean.trim());
    match save_as(app, &name) {
        Ok(()) => {
            *last = Some(Instant::now());
            prune("before ", KEEP_BEFORE, None);
        }
        Err(e) => log_warn!("Voicemeeter backup before {why} not saved: {e}"),
    }
}

/// The backups, newest first: { file, label }.
pub fn list() -> Vec<Value> {
    let mut files: Vec<(SystemTime, String)> = std::fs::read_dir(dir())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            (name.ends_with(".xml") && (name.starts_with("daily ") || name.starts_with("before ")))
                .then(|| Some((e.metadata().ok()?.modified().ok()?, name)))
                .flatten()
        })
        .collect();
    files.sort_by_key(|f| std::cmp::Reverse(f.0));
    files
        .into_iter()
        .map(|(_, f)| json!({ "file": f, "label": label(&f) }))
        .collect()
}

/// "daily 2026-11-06.xml" → "6 Nov 2026 (daily)"; "before 2026-11-06 14.05 scene Gaming.xml"
/// → "6 Nov 2026, 14:05, before scene Gaming".
fn label(file: &str) -> String {
    let stem = file.trim_end_matches(".xml");
    let date = |d: &str| -> String {
        let mut p = d.split('-');
        let (y, m, dd) = (p.next(), p.next(), p.next());
        const M: [&str; 12] = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ];
        match (
            y,
            m.and_then(|m| m.parse::<usize>().ok()),
            dd.and_then(|d| d.parse::<u32>().ok()),
        ) {
            (Some(y), Some(m), Some(d)) if (1..=12).contains(&m) => format!("{d} {} {y}", M[m - 1]),
            _ => d.to_string(),
        }
    };
    if let Some(d) = stem.strip_prefix("daily ") {
        return format!("{} (daily)", date(d));
    }
    if let Some(rest) = stem.strip_prefix("before ") {
        let mut p = rest.splitn(3, ' ');
        let (d, t, why) = (
            p.next().unwrap_or(""),
            p.next().unwrap_or(""),
            p.next().unwrap_or(""),
        );
        return format!("{}, {}, before {why}", date(d), t.replace('.', ":"));
    }
    stem.to_string()
}

/// Put a backup back. Saves the current setup first, so the restore can be undone.
pub fn restore(app: &AppHandle, file: &str) -> Result<(), String> {
    if file.contains(['/', '\\']) || file.contains("..") || !file.ends_with(".xml") {
        return Err("That isn't one of the backups".into());
    }
    let mut last = LAST_BEFORE.locked();
    let root = dir();
    let path = root.join(file);
    if !path.is_file() {
        return Err("That backup is gone".into());
    }
    let api = app
        .state::<Vm>()
        .api
        .clone()
        .ok_or("Voicemeeter isn't installed")?;
    if !connected(app) {
        return Err("Voicemeeter isn't running".into());
    }
    let (day, time) = now_local();
    let stem = format!("before {day} {time} restoring a backup");
    let mut recovery = root.join(format!("{stem}.xml"));
    let mut number = 2;
    while recovery.exists() {
        recovery = root.join(format!("{stem} {number}.xml"));
        number += 1;
    }
    restore_with_backup(
        &recovery,
        |temp| api.set_string("Command.Save", &temp.to_string_lossy()),
        || api.set_string("Command.Load", &path.to_string_lossy()),
    )?;
    *last = Some(Instant::now());
    prune("before ", KEEP_BEFORE, Some(&path));
    log_info!("Restored Voicemeeter backup {file}");
    Ok(())
}

fn restore_with_backup(
    recovery: &Path,
    save: impl FnOnce(&Path) -> Result<(), String>,
    load: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    save_copy(recovery, save)
        .map_err(|e| format!("Couldn't back up your current setup. Restore cancelled. {e}"))?;
    load()
}

pub fn spawn(app: AppHandle) {
    std::thread::spawn(move || loop {
        // Give Voicemeeter time to settle after it starts.
        std::thread::sleep(Duration::from_secs(90));
        daily(&app);
        std::thread::sleep(Duration::from_secs(20 * 60));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backups_have_readable_names() {
        assert_eq!(label("daily 2026-11-06.xml"), "6 Nov 2026 (daily)");
        assert_eq!(
            label("before 2026-11-06 14.05 scene Gaming.xml"),
            "6 Nov 2026, 14:05, before scene Gaming"
        );
    }

    #[test]
    fn restore_waits_for_a_written_recovery_copy_and_stops_if_saving_fails() {
        let root = std::env::temp_dir().join(format!(
            "sleek-restore-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let recovery = root.join("recovery.xml");
        let failed = restore_with_backup(
            &recovery,
            |_| Err("save refused".into()),
            || panic!("restore started without a recovery copy"),
        );
        assert!(failed.unwrap_err().contains("Restore cancelled"));
        assert!(!recovery.exists());

        let current = b"<Voicemeeter />";
        restore_with_backup(
            &recovery,
            |temp| fs::write(temp, current).map_err(|e| e.to_string()),
            || {
                assert_eq!(fs::read(&recovery).unwrap(), current);
                Ok(())
            },
        )
        .unwrap();
        fs::remove_file(recovery).unwrap();
        fs::remove_dir(root).unwrap();
    }
}
