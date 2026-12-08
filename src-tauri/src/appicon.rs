//! App icons on the volume overlay: an input with apps assigned to it (Apps → assign to an input)
//! shows the icon of the app on it, for example Spotify on Music or Discord on Discord.
//!
//! The app playing on the input wins; otherwise one of its assigned apps that is running. An
//! input whose apps aren't running keeps its own icon. Icons come from each app's program file
//! and are kept for as long as Sleekmeeter runs.
//!
//! Finding the app reads Windows' audio sessions, which can take a moment, so the overlay
//! shows what was found last time straight away and a background look updates it.

use crate::LockExt;

use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How long a strip's app stays trusted before the next overlay looks again.
const FRESH: Duration = Duration::from_secs(2);

/// Strip → (when it was looked up, icon as a data: URL).
type Looked = HashMap<usize, (Instant, Option<String>)>;
static BY_STRIP: Mutex<Option<Looked>> = Mutex::new(None);
/// Strips with a look in progress.
static LOOKING: Mutex<Option<HashSet<usize>>> = Mutex::new(None);
/// Program path → icon (None when it has none we can read).
static ICONS: Mutex<Option<HashMap<String, Option<String>>>> = Mutex::new(None);

/// Program name ("spotify.exe") → icon, remembered once seen so an app keeps its icon in the
/// mixer after it closes.
static BY_EXE: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

/// Icons for these programs (lower-case names like "spotify.exe"), for the mixer's app chips.
/// Found from, in order: this session, the icons saved in the `icons` folder (every app
/// Sleekmeeter has seen before), the running program, and the location the program registered
/// with Windows when it was installed (App Paths), so many apps have their icon even before
/// they run. A Store app that hasn't run since is left out.
pub fn for_programs(exes: &[String]) -> HashMap<String, String> {
    let mut out = found_or_running(exes);
    for exe in exes.iter().map(|e| e.to_lowercase()) {
        if out.contains_key(&exe) {
            continue;
        }
        if let Some(icon) = registered_path(&exe).and_then(|path| icon_for(&path)) {
            remember(&exe, &icon);
            out.insert(exe, icon);
        }
    }
    out
}

/// Keep an app's icon for this session and in the `icons` folder for next time.
fn remember(exe: &str, icon: &str) {
    BY_EXE
        .locked()
        .get_or_insert_with(HashMap::new)
        .insert(exe.to_string(), icon.to_string());
    save_icon(exe, icon);
}

fn icon_file(exe: &str) -> Option<std::path::PathBuf> {
    // Program names only: nothing that could reach outside the folder.
    let safe = !exe.is_empty()
        && exe.len() <= 120
        && exe
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ' '))
        && !exe.starts_with('.');
    safe.then(|| {
        crate::settings::app_dir()
            .join("icons")
            .join(format!("{exe}.png"))
    })
}

fn save_icon(exe: &str, icon: &str) {
    use base64::Engine;
    let (Some(file), Some(b64)) = (icon_file(exe), icon.strip_prefix("data:image/png;base64,"))
    else {
        return;
    };
    let Ok(png) = base64::engine::general_purpose::STANDARD.decode(b64) else {
        return;
    };
    if std::fs::read(&file).ok().as_deref() == Some(&png[..]) {
        return;
    }
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(file, png);
}

fn saved_icon(exe: &str) -> Option<String> {
    use base64::Engine;
    let png = std::fs::read(icon_file(exe)?).ok()?;
    (png.len() <= 64 * 1024 && png.starts_with(b"\x89PNG")).then(|| {
        format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(png)
        )
    })
}

/// Where the program registered itself with Windows (App Paths), if it did.
#[cfg(windows)]
fn registered_path(exe: &str) -> Option<String> {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    use winreg::RegKey;
    let key = format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\{exe}");
    [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE]
        .into_iter()
        .filter_map(|root| RegKey::predef(root).open_subkey(&key).ok())
        .filter_map(|k| k.get_value::<String, _>("").ok())
        .map(|p| expand_env(p.trim().trim_matches('"')))
        .find(|p| {
            let path = std::path::Path::new(p);
            path.is_file()
                && path
                    .file_name()
                    .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(exe))
        })
}

#[cfg(not(windows))]
fn registered_path(_exe: &str) -> Option<String> {
    None
}

/// "%ProgramFiles%\VLC\vlc.exe" → "C:\Program Files\VLC\vlc.exe".
fn expand_env(path: &str) -> String {
    let mut out = String::new();
    let mut rest = path;
    while let Some(start) = rest.find('%') {
        let after = &rest[start + 1..];
        let Some(end) = after.find('%') else { break };
        out.push_str(&rest[..start]);
        let name = &after[..end];
        match std::env::var(name) {
            Ok(v) if !name.is_empty() => out.push_str(&v),
            _ => out.push_str(&rest[start..start + end + 2]),
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

/// The icons known this session or saved before, then those of running programs.
fn found_or_running(exes: &[String]) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let mut missing = Vec::new();
    {
        let known = BY_EXE.locked();
        for exe in exes {
            let exe = exe.to_lowercase();
            match known.as_ref().and_then(|m| m.get(&exe)) {
                Some(icon) => {
                    out.insert(exe, icon.clone());
                }
                None => missing.push(exe),
            }
        }
    }
    if missing.is_empty() {
        return out;
    }
    let names = crate::apps::process_names();
    for exe in missing {
        // A running program first, so an app that changed its icon in an update shows the new one.
        let running = names
            .iter()
            .filter(|(_, n)| **n == exe)
            .find_map(|(pid, _)| program_path(*pid))
            .and_then(|path| icon_for(&path));
        if let Some(icon) = running {
            remember(&exe, &icon);
            out.insert(exe, icon);
        } else if let Some(icon) = saved_icon(&exe) {
            BY_EXE
                .locked()
                .get_or_insert_with(HashMap::new)
                .insert(exe.clone(), icon.clone());
            out.insert(exe, icon);
        }
    }
    out
}

/// Is the app icon on the overlay switched on (on unless turned off)?
pub fn enabled(settings: &Value) -> bool {
    crate::settings::flag_or(settings, "osdAppIcons", true)
}

/// The icon found last time for this strip, if any.
pub fn cached(strip: usize) -> Option<String> {
    BY_STRIP
        .locked()
        .as_ref()
        .and_then(|m| m.get(&strip))
        .and_then(|(_, icon)| icon.clone())
}

/// Look again in the background unless a recent look is still good. `done` gets the new icon
/// when it differs from the cached one.
pub fn refresh(
    settings: Value,
    edition: i32,
    strip: usize,
    done: impl FnOnce(Option<String>) + Send + 'static,
) {
    let fresh = BY_STRIP
        .locked()
        .as_ref()
        .and_then(|m| m.get(&strip))
        .is_some_and(|(at, _)| at.elapsed() < FRESH);
    if fresh
        || !LOOKING
            .locked()
            .get_or_insert_with(HashSet::new)
            .insert(strip)
    {
        return;
    }
    std::thread::spawn(move || {
        let icon = look(&settings, edition, strip);
        let changed = {
            let mut map = BY_STRIP.locked();
            let map = map.get_or_insert_with(HashMap::new);
            let changed = map.get(&strip).map(|(_, old)| old) != Some(&icon);
            map.insert(strip, (Instant::now(), icon.clone()));
            changed
        };
        if let Some(looking) = LOOKING.locked().as_mut() {
            looking.remove(&strip);
        }
        if changed {
            done(icon);
        }
    });
}

/// The app icon for each of these strips, for the tray volume panel. Uses the overlay's recent
/// looks and looks again (here, on the caller's thread) when they're stale.
pub fn for_strips(settings: &Value, edition: i32, strips: &[usize]) -> HashMap<usize, String> {
    let mut out = HashMap::new();
    for &strip in strips {
        let recent = BY_STRIP
            .locked()
            .as_ref()
            .and_then(|m| m.get(&strip))
            .filter(|(at, _)| at.elapsed() < FRESH)
            .map(|(_, icon)| icon.clone());
        let icon = match recent {
            Some(icon) => icon,
            None => {
                let icon = look(settings, edition, strip);
                BY_STRIP
                    .locked()
                    .get_or_insert_with(HashMap::new)
                    .insert(strip, (Instant::now(), icon.clone()));
                icon
            }
        };
        if let Some(icon) = icon {
            out.insert(strip, icon);
        }
    }
    out
}

fn look(settings: &Value, edition: i32, strip: usize) -> Option<String> {
    assigned_apps(settings, edition, strip)
        .filter(|apps| !apps.is_empty())
        .and_then(|apps| pick_running(settings, &apps))
        .and_then(program_path)
        .and_then(|path| icon_for(&path))
}

/// Programs assigned to this strip, from the saved assignments (`appRoutes`, and the input each
/// one was saved for in `appRouteInputs`). Same rule as the mixer's app chips on each strip.
fn assigned_apps(settings: &Value, edition: i32, strip: usize) -> Option<Vec<String>> {
    let routes = settings["appRoutes"].as_object()?;
    let inputs = settings["appRouteInputs"].as_object()?;
    let prefix = format!("Strip[{strip}]");
    Some(
        routes
            .iter()
            .filter_map(|(exe, id)| {
                let id = id.as_str().filter(|id| !id.is_empty())?;
                let saved = inputs.get(exe)?;
                let same = saved["strip"] == prefix.as_str()
                    && saved["edition"].as_i64() == Some(edition as i64)
                    && saved["id"]
                        .as_str()
                        .is_some_and(|s| s.eq_ignore_ascii_case(id));
                same.then(|| exe.to_lowercase())
            })
            .collect(),
    )
}

/// A process id of the app to show: one playing on its assigned device first, then one with
/// sound open, then any that is running.
fn pick_running(settings: &Value, apps: &[String]) -> Option<u32> {
    let names = crate::apps::process_names();
    let sessions = crate::appvol::snapshot().unwrap_or_default();
    let route = |exe: &str| {
        settings["appRoutes"]
            .as_object()
            .and_then(|r| r.iter().find(|(k, _)| k.eq_ignore_ascii_case(exe)))
            .and_then(|(_, id)| id.as_str())
            .unwrap_or("")
            .to_lowercase()
    };
    let session = |exe: &str| sessions.iter().find(|s| s["exe"] == exe);
    let playing = |exe: &&String| {
        session(exe).is_some_and(|s| {
            s["active"] == true
                && s["activeEndpoints"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .any(|ep| ep.to_lowercase() == route(exe))
        })
    };
    let open = |exe: &&String| session(exe).is_some();
    let exe = apps
        .iter()
        .find(playing)
        .or_else(|| apps.iter().find(open))
        .or_else(|| apps.iter().find(|exe| names.values().any(|n| n == *exe)))?;
    // Prefer a process that has the sound open (a browser has many; its main one has the icon).
    let with_sound = session(exe)
        .and_then(|s| s["pids"].as_array().cloned())
        .unwrap_or_default()
        .into_iter()
        .filter_map(|p| p.as_u64().map(|p| p as u32));
    with_sound
        .chain(names.iter().filter(|(_, n)| *n == exe).map(|(p, _)| *p))
        .find(|pid| program_path(*pid).is_some())
}

#[cfg(windows)]
fn program_path(pid: u32) -> Option<String> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut len) != 0;
        CloseHandle(h);
        ok.then(|| String::from_utf16_lossy(&buf[..len as usize]))
    }
}

#[cfg(not(windows))]
fn program_path(_pid: u32) -> Option<String> {
    None
}

fn icon_for(path: &str) -> Option<String> {
    let key = path.to_lowercase();
    if let Some(found) = ICONS.locked().as_ref().and_then(|m| m.get(&key)) {
        return found.clone();
    }
    let icon = read_icon(path, 64).and_then(|(w, h, rgba)| png_data_url(w, h, &rgba));
    ICONS
        .locked()
        .get_or_insert_with(HashMap::new)
        .insert(key, icon.clone());
    icon
}

fn png_data_url(w: u32, h: u32, rgba: &[u8]) -> Option<String> {
    use base64::Engine;
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().ok()?;
        writer.write_image_data(rgba).ok()?;
    }
    Some(format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(out)
    ))
}

/// The program's main icon at `size` pixels, as (width, height, RGBA).
#[cfg(windows)]
fn read_icon(path: &str, size: u32) -> Option<(u32, u32, Vec<u8>)> {
    use windows_sys::Win32::Graphics::Gdi::{
        DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO,
        BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
    };
    use windows_sys::Win32::UI::Shell::SHDefExtractIconW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, ICONINFO};

    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let mut icon = std::ptr::null_mut();
        // Low word: the large size wanted; high word: the small one (not asked for).
        if SHDefExtractIconW(wide.as_ptr(), 0, 0, &mut icon, std::ptr::null_mut(), size) != 0
            || icon.is_null()
        {
            return None;
        }
        let mut info: ICONINFO = std::mem::zeroed();
        let got = GetIconInfo(icon, &mut info) != 0;
        let result = (|| {
            if !got || info.hbmColor.is_null() {
                return None;
            }
            let mut bm: BITMAP = std::mem::zeroed();
            if GetObjectW(
                info.hbmColor,
                std::mem::size_of::<BITMAP>() as i32,
                (&mut bm as *mut BITMAP).cast(),
            ) == 0
            {
                return None;
            }
            let (w, h) = (bm.bmWidth, bm.bmHeight);
            if w <= 0 || h <= 0 {
                return None;
            }
            let mut bi: BITMAPINFO = std::mem::zeroed();
            bi.bmiHeader = BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // top-down rows
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..std::mem::zeroed()
            };
            let mut px = vec![0u8; (w * h * 4) as usize];
            let dc = GetDC(std::ptr::null_mut());
            let rows = GetDIBits(
                dc,
                info.hbmColor,
                0,
                h as u32,
                px.as_mut_ptr().cast(),
                &mut bi,
                DIB_RGB_COLORS,
            );
            ReleaseDC(std::ptr::null_mut(), dc);
            if rows == 0 {
                return None;
            }
            Some((w as u32, h as u32, bgra_to_rgba(px)))
        })();
        if !info.hbmColor.is_null() {
            DeleteObject(info.hbmColor);
        }
        if !info.hbmMask.is_null() {
            DeleteObject(info.hbmMask);
        }
        DestroyIcon(icon);
        result
    }
}

#[cfg(not(windows))]
fn read_icon(_path: &str, _size: u32) -> Option<(u32, u32, Vec<u8>)> {
    None
}

/// Windows' pixels are blue-green-red-alpha. Old icons without an alpha channel have it all
/// zero: those are shown solid.
fn bgra_to_rgba(mut px: Vec<u8>) -> Vec<u8> {
    let has_alpha = px.as_chunks::<4>().0.iter().any(|p| p[3] != 0);
    for p in px.as_chunks_mut::<4>().0 {
        p.swap(0, 2);
        if !has_alpha {
            p[3] = 255;
        }
    }
    px
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn apps_assigned_to_a_strip_for_this_edition_and_device() {
        let s = json!({
            "appRoutes": {
                "Spotify.exe": "{0.0.0.00000000}.{AAA}",
                "discord.exe": "{0.0.0.00000000}.{bbb}",
                "moved.exe": "{0.0.0.00000000}.{ccc}",
                "default.exe": ""
            },
            "appRouteInputs": {
                "Spotify.exe": { "edition": 3, "id": "{0.0.0.00000000}.{aaa}", "strip": "Strip[1]" },
                "discord.exe": { "edition": 3, "id": "{0.0.0.00000000}.{bbb}", "strip": "Strip[4]" },
                "moved.exe": { "edition": 3, "id": "{0.0.0.00000000}.{old}", "strip": "Strip[1]" },
                "default.exe": { "edition": 3, "id": "", "strip": "Strip[1]" }
            }
        });
        assert_eq!(assigned_apps(&s, 3, 1).unwrap(), ["spotify.exe"]);
        assert_eq!(assigned_apps(&s, 3, 4).unwrap(), ["discord.exe"]);
        assert!(
            assigned_apps(&s, 2, 1).unwrap().is_empty(),
            "saved for Potato only"
        );
        assert!(assigned_apps(&json!({}), 3, 1).is_none());
    }

    #[test]
    fn icons_without_alpha_are_solid_and_colours_are_swapped() {
        assert_eq!(bgra_to_rgba(vec![1, 2, 3, 0]), [3, 2, 1, 255]);
        assert_eq!(
            bgra_to_rgba(vec![1, 2, 3, 0, 4, 5, 6, 128]),
            [3, 2, 1, 0, 6, 5, 4, 128]
        );
    }

    #[test]
    fn icon_files_are_program_names_only() {
        assert!(icon_file("spotify.exe")
            .unwrap()
            .ends_with(std::path::Path::new("icons").join("spotify.exe.png")));
        assert!(icon_file("fortniteclient-win64-shipping.exe").is_some());
        for bad in ["..\\x.exe", "../x.exe", "a/b.exe", "c:x.exe", "", ".hidden"] {
            assert!(icon_file(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn environment_variables_in_registered_paths() {
        std::env::set_var("SLEEK_TEST_DIR", r"C:\Apps");
        assert_eq!(expand_env(r"%SLEEK_TEST_DIR%\vlc.exe"), r"C:\Apps\vlc.exe");
        assert_eq!(
            expand_env(r"%NOT_SET_HERE_X%\a.exe"),
            r"%NOT_SET_HERE_X%\a.exe"
        );
        assert_eq!(expand_env(r"C:\100% sure\a.exe"), r"C:\100% sure\a.exe");
    }

    #[test]
    fn png_is_a_data_url() {
        let url = png_data_url(1, 1, &[255, 0, 0, 255]).unwrap();
        assert!(url.starts_with("data:image/png;base64,iVBOR"), "{url}");
    }
}

#[cfg(all(test, windows))]
mod windows_tests {
    #[test]
    fn reads_a_programs_icon() {
        let url = super::icon_for(r"C:\Windows\explorer.exe").expect("explorer has an icon");
        assert!(url.starts_with("data:image/png;base64,"));
    }

    /// Against this PC's own settings and running apps: `cargo test live_strip_icons -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn live_strip_icons() {
        let path = std::env::var("APPDATA").unwrap() + r"\Sleekmeeter\settings.json";
        let s: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        for strip in 0..8 {
            let apps = super::assigned_apps(&s, 3, strip).unwrap_or_default();
            let pid = super::pick_running(&s, &apps);
            let exe = pid.and_then(super::program_path);
            let icon = exe.as_deref().and_then(super::icon_for).map(|u| u.len());
            println!("Strip[{strip}] {apps:?} -> {exe:?} icon bytes {icon:?}");
        }
    }
}

/// Writes a program's icon as a PNG to look at:
/// `ICON_EXE=C:\path\app.exe ICON_OUT=C:\out.png cargo test dump_icon -- --ignored`
#[cfg(all(test, windows))]
#[test]
#[ignore]
fn dump_icon() {
    use base64::Engine;
    let exe = std::env::var("ICON_EXE").unwrap();
    let out = std::env::var("ICON_OUT").unwrap();
    let url = icon_for(&exe).expect("an icon");
    let png = base64::engine::general_purpose::STANDARD
        .decode(url.trim_start_matches("data:image/png;base64,"))
        .unwrap();
    std::fs::write(out, png).unwrap();
}

/// Which assigned apps would have an icon now: `cargo test live_program_icons -- --ignored --nocapture`
#[cfg(all(test, windows))]
#[test]
#[ignore]
fn live_program_icons() {
    let path = std::env::var("APPDATA").unwrap() + r"\Sleekmeeter\settings.json";
    let s: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let exes: Vec<String> = s["appRoutes"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    let found = for_programs(&exes);
    for exe in &exes {
        let how = if found.contains_key(exe) {
            if registered_path(exe).is_some() {
                "icon (registered with Windows or running)"
            } else {
                "icon (running)"
            }
        } else {
            "letter"
        };
        println!("{exe}: {how}");
    }
}
