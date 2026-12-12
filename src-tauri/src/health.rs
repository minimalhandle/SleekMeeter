//! "Check my setup": a list of things that commonly go wrong, each with a plain explanation.

use crate::LockExt;

use crate::{devwatch, obs, winout, Hotkeys, Settings, Vm};
use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

fn item(state: &str, label: &str, detail: &str) -> Value {
    json!({ "state": state, "label": label, "detail": detail })
}

/// "Audio devices" when nothing is missing. ASIO devices are named apart: Voicemeeter uses them
/// directly, so Windows can't say whether they're connected.
fn devices_ok_text(windows: usize, asio: &[&String]) -> String {
    let all = match windows {
        0 => String::new(),
        1 => "The Windows device Voicemeeter uses is connected.".to_string(),
        n => format!("All {n} Windows devices Voicemeeter uses are connected."),
    };
    let names: Vec<&str> = asio.iter().map(|d| d.as_str()).collect();
    let asio = match names.len() {
        0 => String::new(),
        1 => format!(
            "{} is an ASIO device: Voicemeeter uses it directly, so Windows doesn't list it.",
            names[0]
        ),
        _ => format!(
            "{} are ASIO devices: Voicemeeter uses them directly, so Windows doesn't list them.",
            names.join(", ")
        ),
    };
    [all, asio]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn voicemeeter_download(label: &str, detail: &str) -> Value {
    let mut check = item("bad", label, detail);
    check["action"] = json!("downloadVoicemeeter");
    check
}

const DAY_MS: u64 = 24 * 60 * 60 * 1000;
use crate::gpuload::EVENTS_BEHIND;

/// "Speaker echo removal" in Check my setup: for mics with it set up, whether it is running (and
/// on what), or why not, from mic clean-up's status. Nothing when no mic has it set up, while
/// mic clean-up hasn't reported yet, or for a mic switched off on purpose.
fn echo_check(chains: &[Value], status: &Value) -> Option<(&'static str, String)> {
    let mut running = Vec::new();
    for c in chains
        .iter()
        .filter(|c| c["aec"] == true && c["stereo"] != true)
    {
        let id = c["id"].as_str().unwrap_or("");
        let st = &status["chains"][id];
        if st.is_null() || st["off"] == true {
            continue;
        }
        match st["echo"].as_str() {
            Some(on) => running.push(if on == "cpu" { "the CPU" } else { "NVIDIA" }),
            None => {
                let why = st["message"].as_str().unwrap_or("").trim();
                let why = if why.is_empty() {
                    "Mic clean-up isn't running on that mic."
                } else {
                    why
                };
                return Some((
                    "warn",
                    format!("It's set up but not running, so people may hear your speakers through your mic. {why}"),
                ));
            }
        }
    }
    let first = *running.first()?;
    Some((
        "ok",
        if running.iter().all(|r| *r == first) {
            format!("Running on {first}.")
        } else {
            "Running.".into()
        },
    ))
}

/// "NVIDIA mic clean-up" in Check my setup, from the last day's "mic" events (newest first:
/// when, title). Nothing when NVIDIA's clean-up isn't set up and hasn't fallen behind.
fn mic_gpu_check(
    events: &[(u64, String)],
    nvidia: bool,
    now_ms: u64,
) -> Option<(&'static str, String)> {
    let behind: Vec<u64> = events
        .iter()
        .filter(|(_, t)| EVENTS_BEHIND.contains(&t.as_str()))
        .map(|(at, _)| *at)
        .collect();
    let Some(&last) = behind.first() else {
        return nvidia.then(|| {
            (
                "ok",
                "Hasn't fallen behind in the last 24 hours.".to_string(),
            )
        });
    };
    let mins = now_ms.saturating_sub(last) / 60_000;
    let ago = match mins {
        0 => "just now".to_string(),
        1 => "1 minute ago".to_string(),
        m if m < 60 => format!("{m} minutes ago"),
        m if m < 120 => "1 hour ago".to_string(),
        m => format!("{} hours ago", m / 60),
    };
    let times = match behind.len() {
        1 => "once".to_string(),
        2 => "twice".to_string(),
        n => format!("{n} times"),
    };
    let moved = events
        .iter()
        .any(|(_, t)| t == "Noise removal moved to the CPU" || t == "NVIDIA echo removal paused");
    Some((
        "warn",
        // Whole sentences, so each one can be translated.
        if moved {
            format!(
                "Fell behind {times} in the last 24 hours, most recently {ago}, because something (usually a game) was \
                 using nearly all of your NVIDIA GPU. That can make your voice sound robotic or choppy; Sleekmeeter eased \
                 off the GPU meanwhile. Cap the game's frame rate, lower its graphics settings, or set Noise removal \
                 engine to CPU · RNNoise."
            )
        } else {
            format!(
                "Fell behind {times} in the last 24 hours, most recently {ago}, because something (usually a game) was \
                 using nearly all of your NVIDIA GPU. That can make your voice sound robotic or choppy. Cap the game's \
                 frame rate, lower its graphics settings, or set Noise removal engine to CPU · RNNoise."
            )
        },
    ))
}

/// The newest Voicemeeter of each edition Sleekmeeter has been tested with. Raise these after
/// checking a new Voicemeeter release (or beta).
const VOICEMEETER_TESTED: [(i32, &str, &str); 3] = [
    (1, "Voicemeeter", "1.1.3.2"),
    (2, "Voicemeeter Banana", "2.1.3.2"),
    (3, "Voicemeeter Potato", "3.1.3.3"),
];

/// "Running and connected: Voicemeeter Potato 3.1.3.3.", plus a note when that Voicemeeter is
/// newer than the one Sleekmeeter was tested with, so a report says which version it was.
fn voicemeeter_version_text(edition: i32, version: &str) -> String {
    let Some((_, name, tested)) = VOICEMEETER_TESTED.iter().find(|(e, ..)| *e == edition) else {
        return "Running and connected.".into();
    };
    if version.is_empty() {
        return format!("Running and connected: {name}.");
    }
    let mut text = format!("Running and connected: {name} {version}.");
    if crate::update::parts(version) > crate::update::parts(tested) {
        text.push_str(&format!(
            " This Voicemeeter is newer than the one Sleekmeeter was tested with ({tested}). If something doesn't work, include the Voicemeeter version when you report it."
        ));
    }
    text
}

/// Run every check. `ok`, `warn` or `bad` for each.
pub fn run(app: &AppHandle) -> Vec<Value> {
    let mut out = Vec::new();
    let vm = app.state::<Vm>();
    let snap = vm.last.locked().clone();
    let settings = app.state::<Settings>().0.locked().clone();

    // Voicemeeter's remote library and the program itself
    if vm.api.is_none() {
        out.push(voicemeeter_download(
            "Voicemeeter's remote library",
            "Sleekmeeter couldn't load Voicemeeter's remote library (VoicemeeterRemote64.dll). Voicemeeter Banana or Potato needs to be installed, then restart Sleekmeeter.",
        ));
    } else if snap["connected"].as_bool().unwrap_or(false) {
        let edition = snap["edition"].as_i64().unwrap_or(2) as i32;
        let version = snap["version"].as_str().unwrap_or("");
        out.push(item("ok", "Voicemeeter", &voicemeeter_version_text(edition, version)));
    } else if snap["installed"].as_bool() == Some(false) {
        out.push(voicemeeter_download(
            "Voicemeeter",
            "Voicemeeter doesn't seem to be installed. Install Voicemeeter Banana or Potato.",
        ));
    } else {
        out.push(item(
            "warn",
            "Voicemeeter",
            "Voicemeeter isn't running. Start it, or turn on \"Start Voicemeeter if it isn't running\" in Settings → Startup.",
        ));
    }

    // VB-Audio's drivers: installed, running, and as new as the ones Voicemeeter carries.
    out.push(crate::drivers::summary(&crate::drivers::run()));

    // Devices Voicemeeter uses that Windows doesn't see
    let assigned = devwatch::assigned_devices(app);
    if assigned.is_empty() {
        out.push(item(
            "ok",
            "Audio devices",
            "Nothing to check until Voicemeeter is running with devices chosen.",
        ));
    } else {
        let system = devwatch::system_devices();
        if system.is_empty() {
            out.push(item(
                "warn",
                "Audio devices",
                "Couldn't read Windows' device list.",
            ));
        } else {
            // ASIO drivers aren't Windows sound devices, so Windows never lists them.
            let asio = devwatch::asio_devices(app);
            let (asio_used, windows_used): (Vec<&String>, Vec<&String>) = assigned
                .iter()
                .partition(|d| asio.iter().any(|a| a.eq_ignore_ascii_case(d.trim())));
            let missing: Vec<&String> = windows_used
                .iter()
                .copied()
                .filter(|d| !system.iter().any(|s| devwatch::same_device(d, s)))
                .collect();
            if missing.is_empty() {
                out.push(item(
                    "ok",
                    "Audio devices",
                    &devices_ok_text(windows_used.len(), &asio_used),
                ));
            } else {
                let names: Vec<String> = missing.iter().map(|d| d.to_string()).collect();
                out.push(item(
                    "warn",
                    "Audio devices",
                    &format!(
                        "Windows doesn't list: {}. Plug it in or switch it on; Sleekmeeter restarts the audio engine when it returns.",
                        names.join(", ")
                    ),
                ));
            }
        }
    }

    // Windows' sound output: apps play to it, so it has to be one of Voicemeeter's inputs.
    let output = winout::status(app);
    match output["state"].as_str() {
        Some("ok") => out.push(item(
            "ok",
            "Windows sound output",
            &format!(
                "Windows sends sound to {}.",
                output["output"].as_str().unwrap_or("Voicemeeter")
            ),
        )),
        Some("wrong") => {
            let main = output["output"].as_str().unwrap_or("another device");
            let calls = output["calls"].as_str().unwrap_or("another device");
            let is_voicemeeter = |n: &str| n.to_lowercase().contains("voicemeeter");
            let mut it = item(
                "bad",
                "Windows sound output",
                &if is_voicemeeter(main) {
                    format!("Windows sends calls to {calls}, not Voicemeeter, so apps like Discord skip the mixer.")
                } else {
                    format!("Windows sends sound to {main}, not Voicemeeter, so apps skip the mixer and its channels stay quiet. This often happens after plugging devices in.")
                },
            );
            it["action"] = json!("fixAudio");
            out.push(it);
        }
        _ => {}
    }

    // Crackles and dropouts: the crackle doctor's verdict, with a button to open it.
    let crackle = crate::crackle::run(app);
    let worst = crate::crackle::worst(&crackle);
    let problems = crackle.iter().filter(|i| i["state"] != "ok").count();
    let mut it = item(
        worst,
        "Crackles and dropouts",
        &if problems == 0 {
            "Nothing on this PC that usually causes crackles.".to_string()
        } else if problems == 1 {
            "1 thing that can cause crackles or dropouts. The crackle doctor explains and fixes it.".to_string()
        } else {
            format!(
                "{problems} things that can cause crackles or dropouts. The crackle doctor explains and fixes them."
            )
        },
    );
    it["action"] = json!("crackle");
    out.push(it);

    // NVIDIA's mic clean-up falling behind because a game used nearly all of the GPU
    // (gpuload.rs records each time in Audio Event History).
    let nvidia = crate::micfx::chains_json(&settings["micFx"])
        .iter()
        .any(|c| {
            c["stereo"] != true
                && ((c["on"] == true && c["engine"] != "cpu")
                    || (c["aec"] == true && c["aecEngine"] != "cpu"))
        });
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    let events = crate::audio_events::recent("mic", now.saturating_sub(DAY_MS));
    if let Some((state, detail)) = mic_gpu_check(&events, nvidia, now) {
        let mut it = item(state, "NVIDIA mic clean-up", &detail);
        if state != "ok" {
            it["action"] = json!("micfx");
        }
        out.push(it);
    }

    // Speaker echo removal set up but not running: no speakers output picked, another app on
    // Voicemeeter's output insert, not 48 kHz, NVIDIA missing…
    if let Some((state, detail)) = echo_check(
        &crate::micfx::chains_json(&settings["micFx"]),
        &crate::micfx::status(),
    ) {
        let mut it = item(state, "Speaker echo removal", &detail);
        if state != "ok" {
            it["action"] = json!("micfx");
        }
        out.push(it);
    }

    // Shortcuts that couldn't be registered
    let wanted = settings["hotkeys"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|h| {
                    h["keys"]
                        .as_str()
                        .map(|k| !k.trim().is_empty())
                        .unwrap_or(false)
                })
                .count()
        })
        .unwrap_or(0);
    let working = app.state::<Hotkeys>().0.locked().len();
    if wanted == working {
        out.push(item(
            "ok",
            "Shortcuts",
            &if working == 1 {
                "1 shortcut working.".to_string()
            } else {
                format!("{working} shortcuts working.")
            },
        ));
    } else {
        out.push(item(
            "warn",
            "Shortcuts",
            &format!(
                "{} of {wanted} shortcuts couldn't be registered, usually because another app uses the same keys. Settings → Shortcuts lists them.",
                wanted - working.min(wanted)
            ),
        ));
    }

    // OBS
    if settings["obs"]["on"].as_bool().unwrap_or(false) {
        let st = obs::status();
        if st["connected"].as_bool().unwrap_or(false) {
            out.push(item("ok", "OBS link", "Connected to OBS."));
        } else {
            out.push(item(
                "warn",
                "OBS link",
                st["message"].as_str().unwrap_or("Not connected"),
            ));
        }
    }

    // Can settings, scenes and logs be saved next to the program?
    let dir = crate::settings::app_dir();
    let probe = dir.join(".sleekmeeter-write-test");
    match std::fs::write(&probe, b"ok") {
        Ok(()) => {
            let _ = std::fs::remove_file(&probe);
            out.push(item("ok", "Saving settings", "Settings, scenes and logs can be saved."));
        }
        Err(e) => out.push(item(
            "bad",
            "Saving settings",
            &format!(
                "Sleekmeeter can't write to its own folder ({}): {e}. Move it somewhere you can write, like Documents or the desktop, instead of Program Files.",
                dir.display()
            ),
        )),
    }
    out
}

#[cfg(test)]
mod echo_tests {
    use super::*;

    #[test]
    fn echo_check_says_where_it_runs_or_why_not() {
        let chains = vec![
            json!({ "id": "c1", "aec": true }),
            json!({ "id": "c2", "aec": false }),
        ];
        // Not set up anywhere, or mic clean-up hasn't reported yet: no line.
        assert!(echo_check(&chains[1..], &json!({})).is_none());
        assert!(echo_check(&chains, &json!({ "chains": {} })).is_none());
        let st = |v: Value| json!({ "chains": { "c1": v } });
        assert_eq!(
            echo_check(&chains, &st(json!({ "running": true, "echo": "cpu" }))).unwrap(),
            ("ok", "Running on the CPU.".into())
        );
        assert_eq!(
            echo_check(&chains, &st(json!({ "running": true, "echo": "nvidia" })))
                .unwrap()
                .1,
            "Running on NVIDIA."
        );
        let (state, why) = echo_check(
            &chains,
            &st(json!({ "running": true, "echo": null,
            "message": "Pick the output your speakers are on." })),
        )
        .unwrap();
        assert_eq!(state, "warn");
        assert!(
            why.ends_with("Pick the output your speakers are on."),
            "{why}"
        );
        // Switched off on purpose (a shortcut or scene): not a problem.
        assert!(echo_check(&chains, &st(json!({ "off": true, "running": false }))).is_none());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asio_devices_are_not_reported_as_missing() {
        let focusrite = "Focusrite USB ASIO".to_string();
        assert_eq!(
            devices_ok_text(2, &[&focusrite]),
            "All 2 Windows devices Voicemeeter uses are connected. Focusrite USB ASIO is an ASIO device: Voicemeeter uses it directly, so Windows doesn't list it."
        );
        assert_eq!(
            devices_ok_text(0, &[&focusrite]),
            "Focusrite USB ASIO is an ASIO device: Voicemeeter uses it directly, so Windows doesn't list it."
        );
        assert_eq!(devices_ok_text(1, &[]), "The Windows device Voicemeeter uses is connected.");
    }

    #[test]
    fn voicemeeter_version_is_shown_and_newer_ones_are_flagged() {
        assert_eq!(
            voicemeeter_version_text(3, "3.1.3.3"),
            "Running and connected: Voicemeeter Potato 3.1.3.3."
        );
        assert!(!voicemeeter_version_text(2, "2.1.2.0").contains("newer"));
        let newer = voicemeeter_version_text(3, "3.1.4.0");
        assert!(newer.contains("newer than the one Sleekmeeter was tested with (3.1.3.3)"));
        assert_eq!(voicemeeter_version_text(3, ""), "Running and connected: Voicemeeter Potato.");
        assert_eq!(voicemeeter_version_text(9, "9.0"), "Running and connected.");
    }

    const NOW: u64 = 1_800_000_000_000;
    fn ev(mins_ago: u64, title: &str) -> (u64, String) {
        (NOW - mins_ago * 60_000, title.to_string())
    }

    #[test]
    fn nothing_when_nvidia_is_not_used_and_never_fell_behind() {
        assert!(mic_gpu_check(&[], false, NOW).is_none());
    }

    #[test]
    fn ok_when_nvidia_kept_up() {
        let back = [ev(5, "Noise removal back on NVIDIA")];
        let (state, detail) = mic_gpu_check(&back, true, NOW).unwrap();
        assert_eq!(state, "ok");
        assert!(detail.contains("last 24 hours"));
    }

    #[test]
    fn warns_with_how_often_and_when() {
        let events = [
            ev(90, "NVIDIA mic clean-up falling behind"),
            ev(200, "Noise removal back on NVIDIA"),
            ev(300, "NVIDIA mic clean-up falling behind"),
        ];
        let (state, detail) = mic_gpu_check(&events, true, NOW).unwrap();
        assert_eq!(state, "warn");
        assert!(detail.contains("twice"), "{detail}");
        assert!(detail.contains("1 hour ago"), "{detail}");
        assert!(!detail.contains("eased off"), "{detail}");
    }

    #[test]
    fn says_when_noise_removal_moved() {
        let events = [ev(3, "Noise removal moved to the CPU")];
        let (state, detail) = mic_gpu_check(&events, false, NOW).unwrap();
        assert_eq!(state, "warn", "shown even after switching NVIDIA off");
        assert!(
            detail.contains("once") && detail.contains("3 minutes ago"),
            "{detail}"
        );
        assert!(detail.contains("eased off"), "{detail}");
    }
}
