//! Driver check: VB-Audio's drivers on this PC (Voicemeeter's own, VB-Cable, Hi-Fi Cable…), read
//! from Windows the way VB-Audio's Devices Checker reads them: which are installed, their
//! version, whether Windows runs them, and how many sound devices each gives Windows.
//!
//! Voicemeeter's drivers are compared with the ones its installer put in its folder (the .inf
//! files there). The cables come with their own installers, so nothing on this PC says which
//! version of them is the newest: their version is shown, never flagged.

use serde_json::{json, Value};
use std::cmp::Ordering;
use std::collections::HashMap;

/// How Windows is running a driver's device.
#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    Working,
    /// Turned off in Device Manager.
    Disabled,
    /// Windows reports a problem, with its code (Device Manager shows the same).
    Problem(u32),
    /// Installed, but Windows isn't running it (after an update, before a restart).
    NotRunning,
}

/// One VB-Audio driver with a device in Windows.
#[derive(Clone, Debug)]
pub struct Driver {
    /// "VB-Audio Voicemeeter VAIO", as Device Manager names it.
    pub name: String,
    /// The hardware id its .inf matches ("VBVoicemeeterVAIO").
    pub id: String,
    pub version: String,
    /// "2026-11-06", or empty.
    pub date: String,
    pub status: Status,
    /// Working playback and recording devices it gives Windows.
    pub playback: usize,
    pub capture: usize,
}

/// "3.5.2.0" → [3, 5, 2, 0], for comparing versions.
fn version_parts(v: &str) -> Vec<u32> {
    v.split('.')
        .map(|p| p.trim().parse().unwrap_or(0))
        .collect()
}

fn compare_versions(a: &str, b: &str) -> Ordering {
    let (a, b) = (version_parts(a), version_parts(b));
    for i in 0..a.len().max(b.len()) {
        let o = a.get(i).unwrap_or(&0).cmp(b.get(i).unwrap_or(&0));
        if o != Ordering::Equal {
            return o;
        }
    }
    Ordering::Equal
}

/// Windows keeps a driver's date as "11-6-2026" (month-day-year).
fn iso_date(registry: &str) -> String {
    let p: Vec<u32> = registry
        .split(['-', '/'])
        .filter_map(|s| s.trim().parse().ok())
        .collect();
    match p[..] {
        [m, d, y] if (1..=12).contains(&m) && (1..=31).contains(&d) && y > 1990 => {
            format!("{y}-{m:02}-{d:02}")
        }
        _ => String::new(),
    }
}

/// The version an .inf installs ("DriverVer=11/06/2026,3.5.2.0" → "3.5.2.0").
fn inf_version(text: &str) -> Option<String> {
    text.lines().find_map(|l| {
        let (key, value) = l.split_once('=')?;
        if !key.trim().eq_ignore_ascii_case("DriverVer") {
            return None;
        }
        let v = value.split(';').next()?.split(',').nth(1)?.trim();
        (!v.is_empty()).then(|| v.to_string())
    })
}

/// Whether an .inf names a hardware id, as a whole word: "VBAudioVMVAIO" isn't "VBAudioVMVAIO3".
fn inf_names(text_lower: &str, id: &str) -> bool {
    let id = id.to_lowercase();
    let mut from = 0;
    while let Some(at) = text_lower[from..].find(&id) {
        let start = from + at;
        let end = start + id.len();
        let word = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
        if !word(text_lower[..start].chars().next_back()) && !word(text_lower[end..].chars().next())
        {
            return true;
        }
        from = end;
    }
    false
}

fn item(state: &str, label: &str, detail: String) -> Value {
    json!({ "state": state, "label": label, "detail": detail })
}

fn version_text(d: &Driver) -> String {
    match (d.version.is_empty(), d.date.is_empty()) {
        (true, _) => String::new(),
        (false, true) => format!("Version {}.", d.version),
        (false, false) => format!("Version {}, from {}.", d.version, d.date),
    }
}

fn join(parts: &[String]) -> String {
    parts
        .iter()
        .filter(|s| !s.is_empty())
        .cloned()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The Driver check's list: one line per driver, Voicemeeter's first. `bundled` is the version
/// Voicemeeter's installer carries for each hardware id (lower case); empty without Voicemeeter.
pub fn items(drivers: &[Driver], bundled: &HashMap<String, String>) -> Vec<Value> {
    let mut out = Vec::new();
    let ours = |d: &Driver| bundled.get(&d.id.to_lowercase());
    if drivers.is_empty() {
        let mut it = item(
            "bad",
            "VB-Audio drivers",
            "No VB-Audio drivers are installed, so apps can't send sound to Voicemeeter. Install or reinstall Voicemeeter, then restart Windows.".into(),
        );
        it["action"] = json!("downloadVoicemeeter");
        out.push(it);
        return out;
    }
    if !bundled.is_empty() && !drivers.iter().any(|d| ours(d).is_some()) {
        let mut it = item(
            "bad",
            "Voicemeeter's driver",
            "Voicemeeter's own driver isn't installed, so apps can't send sound to Voicemeeter. Run Voicemeeter's installer again, then restart Windows.".into(),
        );
        it["action"] = json!("downloadVoicemeeter");
        out.push(it);
    }
    let mut sorted: Vec<&Driver> = drivers.iter().collect();
    sorted.sort_by(|a, b| {
        ours(b)
            .is_some()
            .cmp(&ours(a).is_some())
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    for d in sorted {
        let version = version_text(d);
        let mut it = match &d.status {
            Status::Disabled => {
                let mut it = item(
                    "bad",
                    &d.name,
                    join(&[
                        version,
                        "It's turned off in Device Manager, so its sound devices are gone. Turn it back on under Sound, video and game controllers.".into(),
                    ]),
                );
                it["action"] = json!("page");
                it["page"] = json!("devices");
                it["button"] = json!("Open Device Manager");
                it
            }
            Status::Problem(code) => {
                let mut it = item(
                    "bad",
                    &d.name,
                    join(&[
                        version,
                        format!("Windows reports a problem with it (code {code}). Reinstalling it and restarting Windows usually fixes this."),
                    ]),
                );
                if ours(d).is_some() {
                    it["action"] = json!("downloadVoicemeeter");
                }
                it
            }
            Status::NotRunning => item(
                "warn",
                &d.name,
                join(&[
                    version,
                    "It's installed, but Windows isn't running it. Restart Windows; if it stays like this, reinstall it.".into(),
                ]),
            ),
            Status::Working => match ours(d) {
                Some(newest) if compare_versions(&d.version, newest) == Ordering::Less => {
                    let mut it = item(
                        "warn",
                        &d.name,
                        join(&[
                            version,
                            format!("Voicemeeter comes with version {newest}. Run Voicemeeter's installer again and restart Windows to update it."),
                        ]),
                    );
                    it["action"] = json!("downloadVoicemeeter");
                    it
                }
                _ if d.playback + d.capture == 0 => {
                    let mut it = item(
                        "warn",
                        &d.name,
                        join(&[
                            version,
                            "It's working, but Windows shows none of its sound devices. They may be turned off in Windows' Sound settings.".into(),
                        ]),
                    );
                    it["action"] = json!("page");
                    it["page"] = json!("playback");
                    it["button"] = json!("Open Sound settings");
                    it
                }
                _ => item(
                    "ok",
                    &d.name,
                    join(&[
                        version,
                        format!(
                            "Working. Its sound devices in Windows: {} playback, {} recording.",
                            d.playback, d.capture
                        ),
                    ]),
                ),
            },
        };
        it["ours"] = json!(ours(d).is_some());
        out.push(it);
    }
    out
}

/// "VB-Audio drivers" in Check my setup: the Driver check's verdict in one line.
pub fn summary(list: &[Value]) -> Value {
    let worst = if list.iter().any(|i| i["state"] == "bad") {
        "bad"
    } else if list.iter().any(|i| i["state"] == "warn") {
        "warn"
    } else {
        "ok"
    };
    let drivers = list.iter().filter(|i| i.get("ours").is_some()).count();
    let problems = list.iter().filter(|i| i["state"] != "ok").count();
    let detail = if drivers == 0 {
        list.first()
            .and_then(|i| i["detail"].as_str())
            .unwrap_or("")
            .to_string()
    } else if problems == 0 && drivers == 1 {
        "1 VB-Audio driver installed, working.".to_string()
    } else if problems == 0 {
        format!("{drivers} VB-Audio drivers installed, all working.")
    } else if problems == 1 {
        "1 VB-Audio driver needs attention. The Driver check explains.".to_string()
    } else {
        format!("{problems} VB-Audio drivers need attention. The Driver check explains.")
    };
    json!({ "state": worst, "label": "VB-Audio drivers", "detail": detail, "action": "drivers" })
}

/// Everything, read from this PC.
pub fn run() -> Vec<Value> {
    let drivers = installed();
    let bundled = bundled_versions(&drivers);
    items(&drivers, &bundled)
}

/// Versions of the drivers Voicemeeter's installer carries, for the drivers installed here.
fn bundled_versions(drivers: &[Driver]) -> HashMap<String, String> {
    let mut out: HashMap<String, String> = HashMap::new();
    let Some(dir) = crate::vm::install_dir() else {
        return out;
    };
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return out;
    };
    // Every id Voicemeeter's drivers use, so a missing one is noticed too.
    let mut ids: Vec<String> = drivers.iter().map(|d| d.id.clone()).collect();
    ids.extend(
        [
            "VBVoicemeeterVAIO",
            "VBAudioVMVAIO",
            "VBAudioVMAUXVAIO",
            "VBAudio100VMVAIO3",
        ]
        .map(String::from),
    );
    for e in entries.flatten() {
        let path = e.path();
        if !path
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("inf"))
        {
            continue;
        }
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let text = if bytes.starts_with(&[0xFF, 0xFE]) {
            let wide: Vec<u16> = bytes[2..]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|c| u16::from_le_bytes(*c))
                .collect();
            String::from_utf16_lossy(&wide)
        } else {
            String::from_utf8_lossy(&bytes).into_owned()
        };
        let Some(version) = inf_version(&text) else {
            continue;
        };
        let lower = text.to_lowercase();
        for id in &ids {
            if inf_names(&lower, id) {
                let key = id.to_lowercase();
                // Older Windows versions get older files: the newest one is what an update installs.
                let newer = out
                    .get(&key)
                    .is_none_or(|v| compare_versions(&version, v) == Ordering::Greater);
                if newer {
                    out.insert(key, version.clone());
                }
            }
        }
    }
    out
}

/// VB-Audio's drivers with a device in Windows. Their devices are created by their installers
/// under ROOT\MEDIA; each one points at its driver's key, which says who made it.
#[cfg(windows)]
pub fn installed() -> Vec<Driver> {
    use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ};
    use winreg::RegKey;
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let Ok(media) =
        hklm.open_subkey_with_flags(r"SYSTEM\CurrentControlSet\Enum\ROOT\MEDIA", KEY_READ)
    else {
        return Vec::new();
    };
    let endpoints = crate::endpoints::list();
    let mut out = Vec::new();
    for key in media.enum_keys().flatten() {
        let Ok(dev) = media.open_subkey_with_flags(&key, KEY_READ) else {
            continue;
        };
        let Ok(class) = dev.get_value::<String, _>("Driver") else {
            continue;
        };
        let Ok(drv) = hklm.open_subkey_with_flags(
            format!(r"SYSTEM\CurrentControlSet\Control\Class\{class}"),
            KEY_READ,
        ) else {
            continue;
        };
        let provider: String = drv.get_value("ProviderName").unwrap_or_default();
        if !provider.to_lowercase().contains("vb-audio") {
            continue;
        }
        let instance = format!(r"ROOT\MEDIA\{key}");
        let ends = instance.to_uppercase();
        let count = |capture: bool| {
            endpoints
                .iter()
                .filter(|e| {
                    e.active && e.capture == capture && e.path.to_uppercase().ends_with(&ends)
                })
                .count()
        };
        let id: String = drv.get_value("MatchingDeviceId").unwrap_or_default();
        let name: String = drv
            .get_value("DriverDesc")
            .ok()
            .filter(|s: &String| !s.trim().is_empty())
            .unwrap_or_else(|| id.clone());
        out.push(Driver {
            name,
            id,
            version: drv.get_value("DriverVersion").unwrap_or_default(),
            date: iso_date(&drv.get_value::<String, _>("DriverDate").unwrap_or_default()),
            status: device_status(&instance),
            playback: count(false),
            capture: count(true),
        });
    }
    out
}

#[cfg(not(windows))]
pub fn installed() -> Vec<Driver> {
    Vec::new()
}

/// Whether Windows runs a device, as Device Manager would show it.
#[cfg(windows)]
fn device_status(instance: &str) -> Status {
    use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
        CM_Get_DevNode_Status, CM_Locate_DevNodeW,
    };
    const CR_SUCCESS: u32 = 0;
    const DN_STARTED: u32 = 0x8;
    const DN_HAS_PROBLEM: u32 = 0x400;
    const CM_PROB_DISABLED: u32 = 22;
    let wide: Vec<u16> = instance.encode_utf16().chain(std::iter::once(0)).collect();
    let mut node = 0u32;
    // Only devices Windows has running or has tried to start are found.
    if unsafe { CM_Locate_DevNodeW(&mut node, wide.as_ptr(), 0) } != CR_SUCCESS {
        return Status::NotRunning;
    }
    let (mut status, mut problem) = (0u32, 0u32);
    if unsafe { CM_Get_DevNode_Status(&mut status, &mut problem, node, 0) } != CR_SUCCESS {
        return Status::NotRunning;
    }
    if status & DN_HAS_PROBLEM != 0 {
        return if problem == CM_PROB_DISABLED {
            Status::Disabled
        } else {
            Status::Problem(problem)
        };
    }
    if status & DN_STARTED == 0 {
        return Status::NotRunning;
    }
    Status::Working
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drv(name: &str, id: &str, version: &str, status: Status) -> Driver {
        Driver {
            name: name.into(),
            id: id.into(),
            version: version.into(),
            date: "2026-11-06".into(),
            status,
            playback: 9,
            capture: 9,
        }
    }
    fn bundled() -> HashMap<String, String> {
        HashMap::from([("vbvoicemeetervaio".to_string(), "3.5.2.0".to_string())])
    }

    /// This PC's drivers, as the Driver check shows them: cargo test this_pc -- --ignored --nocapture
    #[test]
    #[ignore]
    fn this_pc() {
        for i in run() {
            println!("{} | {} | {}", i["state"], i["label"], i["detail"]);
        }
        println!("{}", summary(&run()));
    }

    #[test]
    fn versions_and_dates_are_read() {
        assert_eq!(compare_versions("3.5.2.0", "3.5.10.0"), Ordering::Less);
        assert_eq!(compare_versions("3.5", "3.5.0.0"), Ordering::Equal);
        assert_eq!(iso_date("11-6-2026"), "2026-11-06");
        assert_eq!(iso_date("nonsense"), "");
        assert_eq!(
            inf_version("[Version]\r\nDriverVer = 11/06/2026,3.5.2.0 ; build\r\n").as_deref(),
            Some("3.5.2.0")
        );
        assert!(inf_names("%dev%=install,vbaudiovmvaio\n", "VBAudioVMVAIO"));
        assert!(!inf_names(
            "%dev%=install,vbaudiovmvaio3\n",
            "VBAudioVMVAIO"
        ));
    }

    #[test]
    fn voicemeeter_driver_first_and_cables_never_flagged_as_old() {
        let list = items(
            &[
                drv(
                    "VB-Audio Cable C",
                    "VBAudio101WDMCableC",
                    "2.1.5.0",
                    Status::Working,
                ),
                drv(
                    "VB-Audio Voicemeeter VAIO",
                    "VBVoicemeeterVAIO",
                    "3.5.2.0",
                    Status::Working,
                ),
            ],
            &bundled(),
        );
        assert_eq!(list.len(), 2);
        assert_eq!(list[0]["label"], "VB-Audio Voicemeeter VAIO");
        assert!(list.iter().all(|i| i["state"] == "ok"));
        assert_eq!(
            list[1]["detail"],
            "Version 2.1.5.0, from 2026-11-06. Working. Its sound devices in Windows: 9 playback, 9 recording."
        );
        let s = summary(&list);
        assert_eq!(s["state"], "ok");
        assert_eq!(s["detail"], "2 VB-Audio drivers installed, all working.");
    }

    #[test]
    fn old_disabled_broken_and_missing_drivers_are_flagged() {
        let old = items(
            &[drv(
                "VB-Audio Voicemeeter VAIO",
                "VBVoicemeeterVAIO",
                "3.1.0.0",
                Status::Working,
            )],
            &bundled(),
        );
        assert_eq!(old[0]["state"], "warn");
        assert!(old[0]["detail"]
            .as_str()
            .unwrap()
            .contains("Voicemeeter comes with version 3.5.2.0."));

        let off = items(
            &[drv(
                "VB-Audio Voicemeeter VAIO",
                "VBVoicemeeterVAIO",
                "3.5.2.0",
                Status::Disabled,
            )],
            &bundled(),
        );
        assert_eq!(
            (off[0]["state"].as_str(), off[0]["page"].as_str()),
            (Some("bad"), Some("devices"))
        );

        let broken = items(
            &[drv(
                "VB-Audio Virtual Cable A",
                "VBAudioVACAWDM",
                "3.3.1.9",
                Status::Problem(10),
            )],
            &bundled(),
        );
        // A cable alone, while Voicemeeter's folder has its own driver: that one is missing.
        assert_eq!(broken[0]["label"], "Voicemeeter's driver");
        assert!(broken[1]["detail"].as_str().unwrap().contains("(code 10)"));
        assert_eq!(
            summary(&broken)["detail"],
            "2 VB-Audio drivers need attention. The Driver check explains."
        );

        let none = items(&[], &bundled());
        assert_eq!(none[0]["state"], "bad");
        assert_eq!(summary(&none)["state"], "bad");
    }

    #[test]
    fn working_driver_without_devices_points_to_sound_settings() {
        let mut d = drv(
            "VB-Audio Cable D",
            "VBAudio102WDMCableD",
            "2.1.5.0",
            Status::Working,
        );
        d.playback = 0;
        d.capture = 0;
        let list = items(&[d], &HashMap::new());
        assert_eq!(
            (list[0]["state"].as_str(), list[0]["page"].as_str()),
            (Some("warn"), Some("playback"))
        );
    }
}
