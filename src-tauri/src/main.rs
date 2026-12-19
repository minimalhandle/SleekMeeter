// Hide the console window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// The default settings are one large json! literal.
#![recursion_limit = "256"]

// First, so its log_info!/log_warn!/log_error! macros work in every module below.
#[macro_use]
mod logs;

/// `lock()` that keeps going after a panic. A thread that panics while holding a std Mutex
/// "poisons" it, and `lock().unwrap()` then panics in every other thread that touches it, so one
/// bug in a background job could take the whole app down. The data behind these locks is
/// always left consistent between statements, so carrying on with it is safe.
pub trait LockExt<T> {
    fn locked(&self) -> std::sync::MutexGuard<'_, T>;
}

impl<T> LockExt<T> for std::sync::Mutex<T> {
    fn locked(&self) -> std::sync::MutexGuard<'_, T> {
        self.lock().unwrap_or_else(|e| e.into_inner())
    }
}
mod actions;
mod appicon;
mod apps;
mod appvol;
mod audio_events;
mod backups;
mod brb;
mod btwatch;
mod chat_balance;
mod coach;
mod crackle;
mod devnotify;
mod devwatch;
mod drivers;
mod discord;
mod echo;
mod endpoints;
mod fades;
mod files;
mod gain;
mod golive;
mod gpuload;
mod health;
mod history;
mod hold;
mod hooks;
mod layers;
mod listening;
mod loudness;
mod mic_tune;
mod micfx;
mod micpreset;
mod midi;
mod migration;
mod notes;
mod nvhost;
mod obs;
mod outputs;
mod partial_scene;
mod partmute;
mod perf;
mod pluginhost;
mod policy;
mod power;
mod recorder;
mod recover;
mod remote;
mod replay;
mod routing;
mod upmix;
mod selftest;
mod settings;
mod soundfx;
mod sounds;
mod spectrum;
mod streamdeck;
mod twitch;
mod update;
mod usage;
mod vban;
mod vm;
mod vmbutton;
mod voice;
#[cfg_attr(not(windows), path = "vst_off.rs")]
mod vst;
mod watch;
mod win;
mod winout;

use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, RunEvent, State, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
use vm::{Api, Layout};

/// `SLEEKMEETER_DEVTOOLS_PORT=9333`: every window opens WebView2's DevTools on that port, on this
/// PC only, so tests/live.mjs can drive the real app. Off unless the variable is set. (WebView2's
/// own WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS is ignored, because wry sets the arguments itself.)
fn devtools_port() -> Option<u16> {
    std::env::var("SLEEKMEETER_DEVTOOLS_PORT")
        .ok()?
        .trim()
        .parse()
        .ok()
        .filter(|p| *p > 1024)
}

/// A window with DevTools on when asked for (see devtools_port). Every window must get the same
/// browser arguments, because they share one WebView2 environment.
fn with_devtools<'a, R: tauri::Runtime, M: Manager<R>>(
    b: WebviewWindowBuilder<'a, R, M>,
) -> WebviewWindowBuilder<'a, R, M> {
    match devtools_port() {
        // wry's defaults, which these replace, plus the port. In a WebView2 data folder of its own
        // (next to the settings), so it never joins another copy's browser, whose arguments would win.
        Some(port) => b
            .additional_browser_args(&format!(
                "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --remote-debugging-port={port}"
            ))
            .data_directory(settings::app_dir().join("EBWebView")),
        None => b,
    }
}

/// Shared between the poll thread and the command handlers.
struct Vm {
    api: Option<Arc<Api>>,
    last: Mutex<Value>,
    /// Keep hiding Voicemeeter's window until this moment (it reappears while starting up).
    hide_vm_until: Mutex<Option<Instant>>,
    osd: Mutex<OsdState>,
    /// Fades, fading mute and ducking (see gain.rs and fades.rs).
    smooth: Mutex<gain::Smooth>,
    /// The channels ducking lowered last time.
    duck_targets: Mutex<Vec<String>>,
    /// Voicemeeter's recorder: what it's doing and its clock.
    rec: Mutex<recorder::RecState>,
    /// Push-to-talk and push-to-mute shortcuts that are being held (see hold.rs).
    holds: Mutex<hold::Holds>,
    /// Be right back: what to put back when it ends (see brb.rs).
    brb: Mutex<brb::Brb>,
}

struct Settings(Mutex<Value>);
/// The theme an app rule asked for right now ("" = the one you chose). Not saved.
static AUTO_THEME: Mutex<String> = Mutex::new(String::new());
/// Serializes setup import with ordinary saves, including native shortcut registration.
static SETTINGS_WRITE_LOCK: Mutex<()> = Mutex::new(());
struct Hotkeys(Mutex<Vec<(Shortcut, Value)>>);
struct NormalSize(Mutex<Option<LogicalSize<f64>>>);
/// Show the main window once the page has drawn (avoids a blank or see-through flash).
struct ShowOnReady(std::sync::atomic::AtomicBool);
/// Release notes waiting to be shown once, after an update.
struct WhatsNew(Mutex<Vec<Value>>);

/// "What's new": the notes waiting since an update (handed out once), or with `all`, the
/// latest versions' notes for the button in Settings.
#[tauri::command]
fn whats_new(state: State<'_, WhatsNew>, all: bool) -> Value {
    if all {
        return json!({ "version": update::CURRENT, "sections": notes::recent() });
    }
    let sections = std::mem::take(&mut *state.0.locked());
    json!({ "version": update::CURRENT, "sections": sections })
}
/// The settings changed and settings.json needs saving (written at most once a second).
struct SettingsDirty(std::sync::atomic::AtomicBool);

/// Save the settings within a second, from the saver thread. Changes made one after another
/// (a dial turned on the Stream Deck, a window dragged) become one write, and the thread that
/// made the change, often holding the settings lock, never waits for the disk.
/// Quitting writes anything still waiting.
pub fn save_soon(app: &AppHandle) {
    app.state::<SettingsDirty>().0.store(true, Ordering::SeqCst);
}
/// No window size was saved when Sleekmeeter started: fit the window to the mixer once.
struct FirstLaunch(std::sync::atomic::AtomicBool);
/// Tells a single tray click apart from a double-click.
struct TrayClicks {
    gen: AtomicU64,
    last_double: Mutex<Option<Instant>>,
}

const FLYOUT: &str = "flyout";
/// The Output mix popped out into its own window.
const MIXWIN: &str = "mixwin";
const MIXWIN_MIN: (f64, f64) = (480.0, 300.0);

fn offline_state(installed: bool) -> Value {
    json!({ "installed": installed, "connected": false })
}

fn api<'a>(vm: &'a State<'_, Vm>) -> Result<&'a Arc<Api>, String> {
    vm.api
        .as_ref()
        .ok_or_else(|| "Voicemeeter isn't installed".to_string())
}

/* ---------------- mixer commands ---------------- */

#[tauri::command]
fn vm_snapshot(vm: State<'_, Vm>) -> Value {
    vm.last.locked().clone()
}

#[tauri::command]
fn vm_set_float(app: AppHandle, vm: State<'_, Vm>, name: String, value: f32) -> Result<(), String> {
    if name.starts_with("Command.") {
        log_info!("{name} = {value}");
    }
    fades::set_float(&app, api(&vm)?, &name, value)
        .inspect_err(|e| log_warn!("Setting {name} = {value} failed: {e}"))?;
    if name == "Command.Restart" && value == 1.0 {
        audio_events::record(
            &app,
            "device",
            "Audio engine restarted manually",
            "Requested in Sleekmeeter",
            "",
        );
    }
    Ok(())
}

/// The channel drawer's multichannel meter: which strip or bus to send all 8 channels of
/// (both None when the drawer closes).
#[tauri::command]
fn vm_meter_detail(strip: Option<usize>, bus: Option<usize>) {
    vm::set_meter_detail(strip, bus);
}

/// Read mic-chain parameters (compressor, gate, denoiser) for the Mic chain panel. A parameter
/// this edition doesn't have comes back as null, which is how the panel knows what to show.
#[tauri::command]
fn mic_tune_meter(vm: State<'_, Vm>, strip: Option<usize>) -> Result<(), String> {
    if strip.is_none() {
        mic_tune::stop_meter();
        return Ok(());
    }
    mic_tune::meter(api(&vm)?, strip)
}

#[tauri::command]
fn mic_tune_change(
    app: AppHandle,
    strip: usize,
    expected: mic_tune::Tune,
    next: mic_tune::Tune,
    preview: bool,
) -> Result<(), String> {
    mic_tune::change(&app, strip, expected, next, preview)
}

#[tauri::command]
fn mic_tune_finish(app: AppHandle, keep: bool) -> Result<bool, String> {
    mic_tune::finish(&app, keep, false)
}

/// Crackle doctor: the usual reasons for crackles and dropouts, checked on this PC.
#[tauri::command]
async fn crackle_check(app: AppHandle) -> Result<Vec<Value>, String> {
    tauri::async_runtime::spawn_blocking(move || crackle::run(&app))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn audio_report_formats(app: AppHandle) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || crackle::report_formats(&app))
        .await
        .map_err(|e| e.to_string())
}

/// Open a Windows page a crackle doctor button names ("playback", "recording", "power", "bluetooth").
#[tauri::command]
fn open_windows_page(page: String) -> Result<(), String> {
    crackle::open_page(&page)
}

/// Driver check: VB-Audio's drivers on this PC, their versions and whether Windows runs them.
#[tauri::command]
async fn driver_check() -> Result<Vec<Value>, String> {
    tauri::async_runtime::spawn_blocking(drivers::run)
        .await
        .map_err(|e| e.to_string())
}

/// Who has a Bluetooth headset in call mode: { users: [{ device, app }] }.
#[tauri::command]
fn bt_status() -> Value {
    btwatch::status()
}

/// Mic coach: start listening to an input ("Strip[0]").
#[tauri::command]
fn coach_start(app: AppHandle, target: String) -> Result<(), String> {
    let edition = app.state::<Vm>().last.locked()["edition"]
        .as_i64()
        .unwrap_or(2) as i32;
    coach::start(&Layout::for_edition(edition), &target)
}

#[tauri::command]
fn coach_stop() {
    coach::stop();
}

#[tauri::command]
fn coach_status() -> Value {
    coach::status()
}

#[tauri::command]
async fn audio_events_list() -> Result<Vec<audio_events::Event>, String> {
    tauri::async_runtime::spawn_blocking(audio_events::list)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn audio_events_clear(app: AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || audio_events::clear(&app))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn vm_get_floats(vm: State<'_, Vm>, names: Vec<String>) -> Result<Vec<Option<f32>>, String> {
    let a = api(&vm)?;
    Ok(names
        .iter()
        .map(|n| {
            if readable_param(n) {
                a.get_float(n)
            } else {
                None
            }
        })
        .collect())
}

/// Parameters the panels may read: the mic chain ("Strip[2].Comp", "Strip[0].Gate.Threshold",
/// "Strip[1].Denoiser") and Voicemeeter's own options ("Option.sr", "Option.buffer.wdm").
fn readable_param(name: &str) -> bool {
    if let Some(rest) = name.strip_prefix("Option.") {
        return rest.len() < 24
            && rest
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '[' || c == ']');
    }
    chain_param(name)
        || name
            .strip_prefix("Strip[")
            .and_then(|s| s.split_once("]."))
            .is_some_and(|(strip, field)| {
                strip.parse::<u8>().is_ok_and(|i| i < 8)
                    && (field == "Gain"
                        || field
                            .strip_prefix("GainLayer[")
                            .and_then(|s| s.strip_suffix(']'))
                            .is_some_and(|bus| bus.parse::<u8>().is_ok_and(|i| i < 8)))
            })
}

fn chain_param(name: &str) -> bool {
    let Some(rest) = name.strip_prefix("Strip[") else {
        return false;
    };
    let Some((idx, tail)) = rest.split_once("].") else {
        return false;
    };
    idx.parse::<u8>().is_ok()
        && ["Comp", "Gate", "Denoiser"]
            .iter()
            .any(|p| tail == *p || tail.strip_prefix(p).is_some_and(|t| t.starts_with('.')))
        && tail.len() < 24
        && tail.chars().all(|c| c.is_ascii_alphanumeric() || c == '.')
}

/// Mute an input on one output only ("B1"), with a fade on Potato. See fades::route_mute.
#[tauri::command]
fn vm_route_mute(
    app: AppHandle,
    vm: State<'_, Vm>,
    strip: usize,
    out: String,
    mute: bool,
) -> Result<(), String> {
    partmute::set(&app, api(&vm)?, strip, &out, mute)
        .inspect_err(|e| log_warn!("Muting Strip[{strip}] on {out} failed: {e}"))
}

/// Glide a strip or bus ("Strip[0]") to a level instead of jumping there.
#[tauri::command]
fn vm_glide(app: AppHandle, vm: State<'_, Vm>, key: String, value: f32) -> Result<(), String> {
    if !(key.starts_with("Strip[") || key.starts_with("Bus[")) {
        return Err("Only strips and buses have a level".into());
    }
    fades::glide(&app, api(&vm)?, &key, value)
}

/* ---------------- about and logs ---------------- */

/// Sleekmeeter's version and where its log is, for Settings → About.
#[tauri::command]
fn app_info() -> Value {
    json!({
        "version": env!("CARGO_PKG_VERSION"),
        "buildId": env!("SLEEKMEETER_BUILD_ID"),
        "logDir": logs::dir().map(|d| d.to_string_lossy().into_owned()),
    })
}

/// Open the logs folder in Explorer, with the log file selected.
#[tauri::command]
fn open_logs() -> Result<(), String> {
    let dir = logs::dir().ok_or("Logging isn't available")?;
    let file = dir.join("sleekmeeter.log");
    #[cfg(windows)]
    {
        let mut cmd = std::process::Command::new("explorer");
        if file.exists() {
            cmd.arg(format!("/select,{}", file.display()));
        } else {
            cmd.arg(&dir);
        }
        cmd.spawn()
            .map(|_| ())
            .map_err(|e| format!("Couldn't open the logs folder: {e}"))
    }
    #[cfg(not(windows))]
    {
        let _ = file;
        Err("Only available on Windows".into())
    }
}

/// Problems the window runs into (failed actions, script errors) go in the same log.
#[tauri::command]
fn ui_log(window: WebviewWindow, level: String, message: String) {
    let message: String = message.chars().take(2000).collect();
    let from = window.label().to_string();
    match level.as_str() {
        "error" => log_error!("[{from}] {message}"),
        "warn" => log_warn!("[{from}] {message}"),
        _ => log_info!("[{from}] {message}"),
    }
}

/* ---------------- recorder ---------------- */

#[tauri::command]
fn recorder_cmd(app: AppHandle, vm: State<'_, Vm>, action: String) -> Result<Value, String> {
    recorder::command(&app, api(&vm)?, &action)
}

/// Pick an audio file and load it into the recorder. Returns the file name, or null if cancelled.
#[tauri::command]
async fn recorder_open(app: AppHandle) -> Result<Option<String>, String> {
    let picked = tauri::async_runtime::spawn_blocking(recorder::pick_file)
        .await
        .map_err(|e| e.to_string())?;
    let Some(path) = picked else { return Ok(None) };
    recorder_load(app, path).map(Some)
}

/// Load a file into the recorder (also used when a file is dropped on the window).
#[tauri::command]
fn recorder_load(app: AppHandle, path: String) -> Result<String, String> {
    let p = PathBuf::from(&path);
    if !p.is_file() {
        return Err("That file can't be found".into());
    }
    let vm = app.state::<Vm>();
    api(&vm)?
        .set_string("Recorder.load", &path)
        .inspect_err(|e| log_warn!("Loading a file into the recorder failed: {e}"))?;
    log_info!(
        "Recorder: loaded a file ({})",
        p.extension()
            .map(|x| x.to_string_lossy().into_owned())
            .unwrap_or_default()
    );
    Ok(p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or(path))
}

/* ---------------- output profiles ---------------- */

/// The outputs' devices as they are now, for saving as a profile.
#[tauri::command]
fn outputs_capture(vm: State<'_, Vm>, s: State<'_, Settings>) -> Result<Vec<Value>, String> {
    let edition = last_edition(&s.0.locked());
    Ok(outputs::capture(api(&vm)?, edition))
}

/// Switch the outputs to a saved profile.
#[tauri::command]
fn outputs_apply(app: AppHandle, name: String) -> Result<usize, String> {
    outputs::apply_named(&app, &name, "from the window")
}

/* ---------------- volume per app ---------------- */

/// The tray volume panel: the icon of the app on each of these inputs (strip index → data: URL).
#[tauri::command]
async fn strip_app_icons(
    s: State<'_, Settings>,
    strips: Vec<usize>,
) -> Result<std::collections::HashMap<usize, String>, String> {
    let settings = s.0.locked().clone();
    let edition = VM_EDITION.load(Ordering::Relaxed);
    tauri::async_runtime::spawn_blocking(move || {
        appicon::for_strips(&settings, edition, &strips)
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn app_icons(exes: Vec<String>) -> Result<std::collections::HashMap<String, String>, String> {
    tauri::async_runtime::spawn_blocking(move || appicon::for_programs(&exes))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn app_volumes() -> Result<Vec<Value>, String> {
    tauri::async_runtime::spawn_blocking(appvol::snapshot)
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn app_volume_set(
    exe: String,
    volume: Option<f32>,
    mute: Option<bool>,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let result = appvol::set(&exe, volume, mute);
        appvol::invalidate_snapshot();
        result
    })
    .await
    .map_err(|e| e.to_string())?
    .inspect_err(|e| log_warn!("Per-app volume: {e}"))
}

/// Playback devices an app can be sent to.
#[tauri::command]
async fn app_route_devices() -> Result<Vec<Value>, String> {
    tauri::async_runtime::spawn_blocking(routing::devices)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn app_route_defaults() -> Result<Option<(String, String)>, String> {
    tauri::async_runtime::spawn_blocking(winout::default_ids)
        .await
        .map_err(|e| e.to_string())
}

/// Send apps (by process id) to a playback device; an empty device puts them back on the default.
#[tauri::command]
async fn app_route_set(pids: Vec<u32>, device: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let result = routing::set(&pids, &device).map(|_| ());
        appvol::invalidate_snapshot();
        result
    })
    .await
    .map_err(|e| e.to_string())?
    .inspect_err(|e| log_warn!("App routing: {e}"))
}

/// The output Windows has stored for each of these processes, for those with sound open.
/// When it matches the route but the app still plays elsewhere, the app picked its device
/// itself and only moves when it reopens its sound (usually a restart).
#[tauri::command]
async fn app_route_stored(pids: Vec<u32>) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        pids.into_iter().filter_map(policy::app_device).collect()
    })
    .await
    .map_err(|e| e.to_string())
}

/// Switch Windows' output away and back so apps that follow the default reopen their sound
/// on their routes (routing::nudge_default). False when there was nothing to switch through.
#[tauri::command]
async fn app_route_nudge() -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let result = routing::nudge_default();
        appvol::invalidate_snapshot();
        result
    })
    .await
    .map_err(|e| e.to_string())?
    .inspect_err(|e| log_warn!("App routing: {e}"))
}

#[tauri::command]
fn vm_set_string(vm: State<'_, Vm>, name: String, value: String) -> Result<(), String> {
    if name.contains(".device.") {
        log_info!("{name} = {value:?}");
    }
    api(&vm)?
        .set_string(&name, &value)
        .inspect_err(|e| log_warn!("Setting {name} failed: {e}"))
}

#[tauri::command]
fn vm_launch(vm: State<'_, Vm>, s: State<'_, Settings>) -> Result<(), String> {
    let s = s.0.locked().clone();
    api(&vm)?.launch(last_edition(&s), settings::flag(&s, "hideVoicemeeter"))
}

/// The edition last seen running (Standard 1, Banana 2, Potato 3); Banana until we know.
fn last_edition(s: &Value) -> i32 {
    match s["edition"].as_i64() {
        Some(e @ 1..=3) => e as i32,
        _ => 2,
    }
}

#[tauri::command]
fn vm_devices(vm: State<'_, Vm>) -> Result<Value, String> {
    Ok(api(&vm)?.devices())
}

/// Lock or unlock Voicemeeter's own window (Command.Lock, its "Lock GUI" menu option), so
/// nothing there gets changed by accident while Sleekmeeter runs.
fn lock_voicemeeter(api: &Api, on: bool) {
    match api.set_float("Command.Lock", if on { 1.0 } else { 0.0 }) {
        Ok(()) => log_info!("{} Voicemeeter's window", if on { "Locked" } else { "Unlocked" }),
        Err(e) => log_warn!("Couldn't lock Voicemeeter's window: {e}"),
    }
}

/// Hide Voicemeeter's own window now (the setup guide also turns on hiding it at every start).
#[tauri::command]
fn vm_hide_window() -> bool {
    win::hide_voicemeeter()
}

#[tauri::command]
fn vm_show_window(vm: State<'_, Vm>) -> Result<(), String> {
    *vm.hide_vm_until.locked() = None;
    win::show_voicemeeter();
    api(&vm)?.set_float("Command.Show", 1.0)
}

/* ---------------- scenes: Voicemeeter XML configs in a folder next to the exe ---------------- */

fn scenes_dir() -> Result<PathBuf, String> {
    let dir = settings::app_dir().join("scenes");
    std::fs::create_dir_all(&dir).map_err(|e| format!("Couldn't create the scenes folder: {e}"))?;
    Ok(dir)
}

fn scene_path(name: &str) -> Result<PathBuf, String> {
    let clean: String = name
        .chars()
        .filter(|c| {
            !matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') && !c.is_control()
        })
        .collect();
    let clean = clean.trim();
    if clean.is_empty() || clean.starts_with('.') {
        return Err("Give the scene a name".into());
    }
    Ok(scenes_dir()?.join(format!("{clean}.xml")))
}

#[tauri::command]
fn scene_list() -> Result<Vec<String>, String> {
    let mut names: Vec<String> = std::fs::read_dir(scenes_dir()?)
        .map_err(|e| e.to_string())?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .map(|x| x.eq_ignore_ascii_case("xml"))
                .unwrap_or(false)
        })
        .filter_map(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
        .collect();
    names.sort_by_key(|n| n.to_lowercase());
    Ok(names)
}

#[tauri::command]
fn scene_save(
    app: AppHandle,
    vm: State<'_, Vm>,
    name: String,
    scope: Option<Value>,
) -> Result<(), String> {
    static SAVING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _saving = SAVING.lock().map_err(|e| e.to_string())?;
    let path = scene_path(&name)?;
    if let Some(scope) = scope {
        let snap = vm.last.locked().clone();
        let auto = app.state::<Settings>().0.locked()["autoUpmix"].clone();
        let scene =
            partial_scene::capture(&scope, &snap, micfx::partial_scene_snapshot(&app), &auto)?;
        // Validate all captured values before replacing an existing scene.
        partial_scene::script(&scene, &snap)?;
        partial_scene::replace_files(
            &path,
            b"<!-- Sleekmeeter partial scene: see .partial.json -->",
            Some(scene.to_string().as_bytes()),
            None,
            None,
        )?;
        return Ok(());
    }
    // Voicemeeter may create its XML after Command.Save returns. Capture into an isolated
    // staging folder and wait for complete, stable bytes before replacing any existing scene.
    let capture_dir = scenes_dir()?.join(format!(
        ".scene-capture-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos()
    ));
    std::fs::create_dir(&capture_dir).map_err(|e| e.to_string())?;
    let capture_path = capture_dir.join("setup.xml");
    let result = (|| -> Result<(), String> {
        api(&vm)?.set_string("Command.Save", &capture_path.to_string_lossy())?;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(4);
        let mut previous = Vec::new();
        let contents = loop {
            std::thread::sleep(std::time::Duration::from_millis(100));
            if let Ok(bytes) = std::fs::read(&capture_path) {
                if !bytes.is_empty() && bytes == previous {
                    break bytes;
                }
                previous = bytes;
            }
            if std::time::Instant::now() >= deadline {
                return Err(
                    "Voicemeeter did not finish saving the scene; existing scene files were kept"
                        .into(),
                );
            }
        };
        let levels = fades::levels_snapshot(&app).to_string();
        let mics = micfx::scene_snapshot(&app).to_string();
        partial_scene::replace_files(
            &path,
            &contents,
            None,
            Some(levels.as_bytes()),
            Some(mics.as_bytes()),
        )
    })();
    let _ = std::fs::remove_file(&capture_path);
    let _ = std::fs::remove_dir(&capture_dir);
    result.inspect_err(|e| log_error!("Saving scene {name:?} failed: {e}"))?;
    log_info!("Saved scene {name:?}");
    Ok(())
}

#[tauri::command]
fn scene_preview(app: AppHandle, name: String) -> Result<Value, String> {
    let path = scene_path(&name)?;
    if !path.is_file() {
        return Err(format!("The scene “{name}” no longer exists"));
    }
    let read = |p: std::path::PathBuf| -> Option<Value> {
        serde_json::from_slice(&std::fs::read(p).ok()?).ok()
    };
    if partial_scene::path(&path).exists() {
        let mut saved = read(partial_scene::path(&path)).ok_or("Couldn't read partial scene")?;
        partial_scene::script(&saved, &app.state::<Vm>().last.locked())?;
        let scope = saved["scope"].clone();
        let keys = scope["channels"].as_array().cloned().unwrap_or_default();
        if let Some(channels) = saved["channels"].as_object_mut() {
            channels.retain(|k, v| {
                if !keys.contains(&json!(k)) {
                    return false;
                }
                if let Some(fields) = v.as_object_mut() {
                    fields.retain(|field, _| {
                        let category = match field.as_str() {
                            "gain" | "layers" => "levels",
                            "mute" => "mutes",
                            "a" | "b" => "routes",
                            "mode" => "busModes",
                            _ => return false,
                        };
                        scope[category].as_bool().unwrap_or(false)
                    });
                }
                true
            });
        }
        if !scope["micProcessing"].as_bool().unwrap_or(false) {
            saved["mics"] = json!({});
        }
        if let Some(mics) = saved["mics"].as_object_mut() {
            mics.retain(|k, _| keys.contains(&json!(k)));
        }
        saved["partial"] = json!(true);
        saved["currentMics"] = micfx::partial_scene_snapshot(&app);
        // Auto upmix rides with the bus modes; the preview reads it beside the mics.
        if scope["busModes"].as_bool().unwrap_or(false) && saved["autoUpmix"].is_object() {
            saved["mics"][micfx::SCENE_AUTO_UPMIX] = saved["autoUpmix"].clone();
            saved["currentMics"][micfx::SCENE_AUTO_UPMIX] =
                app.state::<Settings>().0.locked()["autoUpmix"].clone();
        }
        return Ok(saved);
    }
    Ok(json!({
        "channels": read(fades::levels_path(&path)),
        "mics": read(path.with_extension("micfx.json")),
        "currentMics": micfx::scene_snapshot(&app),
    }))
}

#[tauri::command]
fn scene_load(app: AppHandle, name: String) -> Result<(), String> {
    let path = scene_path(&name)?;
    if !path.exists() {
        return Err(format!("The scene “{name}” no longer exists"));
    }
    log_info!("Loading scene {name:?}");
    fades::load_scene(&app, path, None)
        .inspect_err(|e| log_error!("Loading scene {name:?} failed: {e}"))?;
    hooks::fire(&app, "scene", json!({ "name": name }));
    Ok(())
}

#[tauri::command]
fn scene_delete(name: String) -> Result<(), String> {
    let path = scene_path(&name)?;
    std::fs::remove_file(&path).map_err(|e| format!("Couldn't delete the scene: {e}"))?;
    fades::delete_levels(&path);
    fades::forget_scene(&name);
    log_info!("Deleted scene {name:?}");
    Ok(())
}

/* ---------------- settings ---------------- */

#[tauri::command]
fn settings_get(s: State<'_, Settings>) -> Value {
    let mut v = s.0.locked().clone();
    v["startWithWindows"] = json!(win::autostart_enabled());
    v["autoTheme"] = json!(AUTO_THEME.locked().clone());
    // The Discord token is Rust's own; the window only needs to know there is one.
    if let Value::Object(m) = &mut v {
        let signed_in = m.remove("discordToken").is_some();
        m.insert("discordSignedIn".into(), json!(signed_in));
    }
    v
}

/// Save settings and apply the parts that live outside the window. Returns problems to show.
#[tauri::command]
fn settings_set(app: AppHandle, value: Value) -> Result<Value, String> {
    let _write = SETTINGS_WRITE_LOCK.locked();
    migration::check_epoch(&app.state::<Settings>().0.locked(), &value)?;
    let mut problems: Vec<String> = Vec::new();
    let want_autostart = settings::flag(&value, "startWithWindows");
    if want_autostart != win::autostart_enabled() {
        if let Err(e) = win::set_autostart(want_autostart) {
            problems.push(e);
        }
    }
    problems.extend(apply_hotkeys(&app, &value["hotkeys"]));
    let want_lock = settings::flag(&value, "lockVoicemeeter");
    if want_lock != settings::flag(&app.state::<Settings>().0.locked(), "lockVoicemeeter")
        && VM_CONNECTED.load(Ordering::Relaxed)
    {
        if let Some(api) = &app.state::<Vm>().api {
            lock_voicemeeter(api, want_lock);
        }
    }
    let want_button = settings::flag_or(&value, "vmButton", true);
    if want_button != settings::flag_or(&app.state::<Settings>().0.locked(), "vmButton", true)
        && VM_CONNECTED.load(Ordering::Relaxed)
    {
        if let Some(api) = &app.state::<Vm>().api {
            vmbutton::sync(api, VM_EDITION.load(Ordering::Relaxed), want_button);
        }
    }
    for p in &problems {
        log_warn!("Settings: {p}");
    }
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.set_always_on_top(settings::flag(&value, "alwaysOnTop"));
    }
    // The edition is recorded by the poller; keep it even if the window's copy is older.
    let mut value = value;
    if let Value::Object(m) = &mut value {
        m.remove("autoTheme"); // transient, set by app rules
        m.remove("discordSignedIn");
    }
    let state = app.state::<Settings>();
    let mut current = state.0.locked();
    if !current["edition"].is_null() {
        value["edition"] = current["edition"].clone();
    }
    // Window size and position are recorded here in Rust; the page never edits them.
    if !current["window"].is_null() {
        value["window"] = current["window"].clone();
    }
    // The tray panel's position and the output mix window are recorded in Rust too.
    // So are what Music off stream switched off (watch.rs) and the inputs muted on some
    // outputs only (partmute.rs), which a Stream Deck key can change while the window is open.
    for k in [
        "panelPos",
        "panelWasOpen",
        "mixWin",
        "mixWinOpen",
        "seenVersion",
        "musicGuardEngaged",
        "partMute",
        "vstState",
        "vstPresets",
        "vstQuarantine",
        "micFxLive",
        "chatBalanceLive",
        "discordToken",
    ] {
        value[k] = current[k].clone();
    }
    // A fit from the old layout is no longer useful on the next open.
    value["panelSize"] = if same_flyout_layout(&current, &value) {
        current["panelSize"].clone()
    } else {
        Value::Null
    };
    if value["discordToken"].is_null() {
        if let Value::Object(m) = &mut value {
            m.remove("discordToken");
        }
    }
    let usage_changed = current["usagePing"] != value["usagePing"];
    *current = value.clone();
    drop(current);
    settings::save(&value)?;
    let _ = app.emit_to(FLYOUT, "settings-changed", &value);
    let _ = app.emit_to(MIXWIN, "settings-changed", &value);
    sync_discord_osd(&app, true);
    if let Some(w) = app.get_webview_window(FLYOUT) {
        flyout_shadow(&app, &w);
    }
    flyout_match_opacity(&app);
    if usage_changed {
        usage::nudge();
    }
    Ok(json!({ "problems": problems }))
}

/// Mix can be open in a second window. Update only the selected view or bus.
#[tauri::command]
fn mix_preference_set(app: AppHandle, key: String, value: String) -> Result<(), String> {
    let valid = match key.as_str() {
        "mixViewMode" => matches!(value.as_str(), "all" | "pair"),
        "personalBus" | "audienceBus" => value
            .strip_prefix("Bus[")
            .and_then(|s| s.strip_suffix(']'))
            .and_then(|s| s.parse::<u8>().ok())
            .is_some_and(|i| {
                if key == "personalBus" {
                    i < 5
                } else {
                    (5..8).contains(&i)
                }
            }),
        _ => false,
    };
    if !valid {
        return Err("Invalid output mix preference.".into());
    }
    let state = app.state::<Settings>();
    let mut current = state.0.locked();
    let mut next = current.clone();
    next[&key] = json!(value);
    settings::save(&next)?;
    *current = next.clone();
    drop(current);
    let _ = app.emit_to("main", "settings-changed", &next);
    let _ = app.emit_to(MIXWIN, "settings-changed", &next);
    Ok(())
}

/* ---------------- window: mini mode ---------------- */

#[tauri::command]
fn window_mini(
    app: AppHandle,
    mini: bool,
    rows: u32,
    width: Option<f64>,
    height: Option<f64>,
) -> Result<(), String> {
    let w = app.get_webview_window("main").ok_or("No main window")?;
    // Mark mini mode first, so the resize below isn't remembered as the normal window size.
    app.state::<Settings>().0.locked()["mini"] = json!(mini);
    let saved = app.state::<NormalSize>();
    if mini {
        let scale = w.scale_factor().unwrap_or(1.0);
        if let Ok(size) = w.inner_size() {
            let logical = size.to_logical::<f64>(scale);
            // Only remember the full-size window, not an earlier mini size.
            if logical.height > 400.0 {
                *saved.0.locked() = Some(logical);
            }
        }
        // The page measures the height its channels need; the row count is only a fallback.
        let mut h = match height {
            Some(h) if h >= 100.0 => h,
            _ => 64.0 + 44.0 * rows.max(1) as f64,
        };
        // Never taller than the screen (the list scrolls if there are very many channels).
        if let Ok(Some(m)) = w.current_monitor() {
            h = h.min(m.size().to_logical::<f64>(m.scale_factor()).height * 0.94);
        }
        let width = width.unwrap_or(400.0).clamp(300.0, 900.0);
        let _ = w.set_min_size(Some(LogicalSize::new(300.0, 120.0)));
        w.set_size(LogicalSize::new(width, h))
            .map_err(|e| e.to_string())?;
    } else {
        // Back to the full size: the one from before mini mode, else the remembered one.
        let remembered = {
            let st = app.state::<Settings>();
            let guard = st.0.locked();
            let g = &guard["window"];
            match (g["width"].as_f64(), g["height"].as_f64()) {
                (Some(wd), Some(ht)) => LogicalSize::new(wd, ht),
                _ => LogicalSize::new(1400.0, 800.0),
            }
        };
        let size = saved.0.locked().unwrap_or(remembered);
        let _ = w.set_min_size(Some(LogicalSize::new(760.0, 520.0)));
        w.set_size(size).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/* ---------------- global hotkeys ---------------- */

/// (Re)register every shortcut. Returns one message per shortcut that couldn't be used.
fn apply_hotkeys(app: &AppHandle, list: &Value) -> Vec<String> {
    let gs = app.global_shortcut();
    // A key held down while the shortcuts are re-registered would never report its release.
    hold::release_all(app);
    let _ = gs.unregister_all();
    let mut map = Vec::new();
    let mut problems = Vec::new();
    for hk in list.as_array().cloned().unwrap_or_default() {
        let keys = hk["keys"].as_str().unwrap_or("").trim().to_string();
        if keys.is_empty() {
            continue;
        }
        match keys.parse::<Shortcut>() {
            Ok(sc) => match gs.register(sc) {
                Ok(()) => map.push((sc, hk.clone())),
                Err(_) => problems.push(format!("{keys} is already used by another app")),
            },
            Err(_) => problems.push(format!("{keys} isn't a shortcut Windows can register")),
        }
    }
    *app.state::<Hotkeys>().0.locked() = map;
    hold::arm(app, list);
    problems
}

fn run_hotkey(app: &AppHandle, shortcut: &Shortcut, pressed: bool) {
    let action = app
        .state::<Hotkeys>()
        .0
        .lock()
        .unwrap()
        .iter()
        .find(|(s, _)| s == shortcut)
        .map(|(_, a)| a.clone());
    let Some(action) = action else { return };
    let target = action["target"].as_str().unwrap_or("").to_string();
    let kind = action["action"].as_str().unwrap_or("");
    // Push to talk / push to mute act on both the press and the release.
    if kind == "ptt" || kind == "ptm" {
        let id = action["keys"].as_str().unwrap_or("").to_string();
        if pressed {
            hold::press(app, &id, kind == "ptt", &target);
        } else {
            hold::release(app, &id);
        }
        return;
    }
    if !pressed {
        return;
    }
    if matches!(kind, "chatgame" | "chatchat" | "chatcentre") {
        let app = app.clone();
        let kind = kind.to_owned();
        std::thread::spawn(move || {
            if let Err(e) = actions::perform(&app, &kind, &target) {
                show_osd_text(&app, "Game / Chat", &e, false, "chat");
            }
        });
        return;
    }
    if let Err(e) = actions::perform(app, kind, &target) {
        log_warn!("Shortcut {kind}: {e}");
    }
}

/* ---------------- volume overlay ---------------- */

/// Move the overlay to the bottom centre of the chosen screen: the mixer's (the default), the
/// main one, or a named one (Settings → Volume overlay).
fn place_osd(app: &AppHandle, osd: &WebviewWindow) {
    let wanted = app.state::<Settings>().0.locked()["overlayScreen"]
        .as_str()
        .unwrap_or("")
        .to_string();
    let named = || {
        osd.available_monitors()
            .unwrap_or_default()
            .into_iter()
            .find(|m| m.name().map(|n| n == &wanted).unwrap_or(false))
    };
    let mixer = || {
        app.get_webview_window("main")
            .and_then(|w| w.current_monitor().ok().flatten())
    };
    let primary = || osd.primary_monitor().ok().flatten();
    let monitor = match wanted.as_str() {
        "" => mixer().or_else(primary),
        "primary" => primary(),
        _ => named().or_else(mixer).or_else(primary),
    };
    if let Some(m) = monitor {
        let s = m.scale_factor();
        let (w, h) = (340.0 * s, 120.0 * s);
        let x = m.position().x as f64 + (m.size().width as f64 - w) / 2.0;
        let y = m.position().y as f64 + m.size().height as f64 - h - 110.0 * s;
        let _ = osd.set_position(PhysicalPosition::new(x as i32, y as i32));
    }
}

/// The overlay with words instead of a level (shortcuts for ducking and recording).
fn show_osd_text(app: &AppHandle, name: &str, text: &str, on: bool, icon: &str) {
    let color = if icon == "record" { "rose" } else { "amber" };
    osd_words(app, name, text, on, icon, color, 1600);
}

/// The same, where the title (a channel label) or the words (a scene, an output profile, a
/// saved VBAN command) are the user's own: the overlay shows those as typed, untranslated.
fn show_osd_own_text(
    app: &AppHandle,
    name: &str,
    text: &str,
    on: bool,
    icon: &str,
    own_name: bool,
    own_text: bool,
) {
    if !osd_on(app) {
        return;
    }
    show_osd_notice(
        app,
        json!({ "name": name, "text": text, "on": on, "icon": icon, "color": "amber",
                "own": own_name, "ownText": own_text }),
        Duration::from_millis(1600),
    );
}

/// A warning on the overlay (watch.rs: talking while muted, a silent stream), shown longer
/// and in red, even when levels on the overlay are switched off (but not with the overlay off).
pub fn show_osd_alert(app: &AppHandle, name: &str, text: &str, icon: &str) {
    osd_words(app, name, text, false, icon, "rose", 3000);
}

/// Is the volume overlay switched on at all (Settings → Appearance → Volume overlay)?
fn osd_on(app: &AppHandle) -> bool {
    settings::flag_or(&app.state::<Settings>().0.locked(), "osdOn", true)
}

#[derive(Default)]
struct OsdState {
    notice: Option<(Instant, Value)>,
    speakers: Vec<String>,
}

impl OsdState {
    fn expire_notice(&mut self, now: Instant) -> bool {
        if self.notice.as_ref().is_some_and(|(until, _)| now >= *until) {
            self.notice = None;
            true
        } else {
            false
        }
    }
}

fn on_osd_thread(app: &AppHandle, update: impl FnOnce(&AppHandle) + Send + 'static) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || update(&handle));
}

fn render_osd(app: &AppHandle, state: &OsdState, fresh_notice: bool) {
    let Some(window) = app.get_webview_window("osd") else {
        return;
    };
    let visible = window.is_visible().unwrap_or(false);
    if state.notice.is_none() && state.speakers.is_empty() {
        if visible {
            let _ = window.hide();
            osd_memory(&window, true);
            window_shown_or_hidden();
        }
        return;
    }
    place_osd(app, &window);
    let (theme, language) = {
        let s = app.state::<Settings>();
        let s = s.0.locked();
        (settings::theme(&s), s["language"].as_str().unwrap_or("").to_string())
    };
    let notice = state.notice.as_ref().map(|(_, payload)| payload);
    let _ = app.emit_to(
        "osd",
        "osd",
        json!({ "theme": theme, "language": language, "notice": notice, "freshNotice": fresh_notice, "speakers": state.speakers }),
    );
    if !visible {
        osd_memory(&window, false);
        let _ = window.show();
    }
}

fn discord_osd_enabled(s: &Value) -> bool {
    settings::flag_or(s, "osdOn", true)
        && settings::flag(s, "osdDiscord")
        && settings::flag(&s["discord"], "on")
}

fn discord_osd_speakers(settings: &Value, status: &Value) -> Vec<String> {
    if !discord_osd_enabled(settings)
        || status["ready"] != true
        || status["channel"].as_str().is_none_or(str::is_empty)
    {
        return Vec::new();
    }
    let own = (status["selfSpeaking"] == true).then_some("You");
    own.into_iter()
        .chain(
            status["speaking"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str),
        )
        .map(str::to_owned)
        .collect()
}

pub(crate) fn sync_discord_osd(app: &AppHandle, refresh: bool) {
    if !refresh && !discord_osd_enabled(&app.state::<Settings>().0.locked()) {
        return;
    }
    on_osd_thread(app, move |app| {
        let vm = app.state::<Vm>();
        let mut state = vm.osd.locked();
        let speakers =
            discord_osd_speakers(&app.state::<Settings>().0.locked(), &discord::status());
        let cleared = if osd_on(app) {
            state.expire_notice(Instant::now())
        } else {
            state.notice.take().is_some()
        };
        if refresh || cleared || speakers != state.speakers {
            state.speakers = speakers;
            render_osd(app, &state, false);
        }
    });
}

#[cfg(test)]
mod osd_tests {
    use super::*;

    #[test]
    fn discord_osd_displays_own_and_other_speakers_only_when_enabled_and_in_voice() {
        let mut settings = json!({ "osdOn": true, "osdDiscord": true, "discord": { "on": true } });
        let mut status = json!({
            "ready": true, "channel": "Squad", "selfSpeaking": true, "speaking": ["Alex", "Sam"]
        });
        assert_eq!(
            discord_osd_speakers(&settings, &status),
            ["You", "Alex", "Sam"]
        );
        status["selfSpeaking"] = json!(false);
        assert_eq!(discord_osd_speakers(&settings, &status), ["Alex", "Sam"]);
        settings["osdOn"] = json!(false);
        assert!(discord_osd_speakers(&settings, &status).is_empty());
        settings["osdOn"] = json!(true);
        status["channel"] = json!("");
        assert!(discord_osd_speakers(&settings, &status).is_empty());
    }

    #[test]
    fn a_volume_notice_expires_independently_of_discord_speech() {
        let now = Instant::now();
        let until = now + Duration::from_secs(1);
        let mut state = OsdState {
            notice: Some((until, json!({ "name": "Music", "gain": -8 }))),
            speakers: vec!["Alex".into()],
        };
        assert!(!state.expire_notice(now));
        assert!(state.expire_notice(until));
        assert!(state.notice.is_none());
        assert_eq!(state.speakers, ["Alex"]);
    }
}

#[tauri::command]
fn osd_ready(app: AppHandle, window: WebviewWindow) {
    if window.label() == "osd" {
        sync_discord_osd(&app, true);
    }
}

fn show_osd_notice(app: &AppHandle, payload: Value, duration: Duration) {
    on_osd_thread(app, move |app| {
        if !osd_on(app) {
            return;
        }
        let vm = app.state::<Vm>();
        let mut state = vm.osd.locked();
        let now = Instant::now();
        state.expire_notice(now);
        let fresh = state.notice.is_none();
        state.notice = Some((now + duration, payload));
        render_osd(app, &state, fresh);
    });
}

fn osd_words(app: &AppHandle, name: &str, text: &str, on: bool, icon: &str, color: &str, ms: u64) {
    if !osd_on(app) {
        return;
    }
    show_osd_notice(
        app,
        json!({ "name": name, "text": text, "on": on, "icon": icon, "color": color }),
        Duration::from_millis(ms),
    );
}

/// What changed between two snapshots: ("strip" | "bus", index) for gain or mute changes.
fn changed_channels(prev: &Value, next: &Value) -> Vec<(&'static str, usize)> {
    let mut out = Vec::new();
    for (key, kind) in [("strips", "strip"), ("buses", "bus")] {
        let (Some(a), Some(b)) = (prev[key].as_array(), next[key].as_array()) else {
            continue;
        };
        for (i, (x, y)) in a.iter().zip(b.iter()).enumerate() {
            let gain_moved =
                (x["gain"].as_f64().unwrap_or(0.0) - y["gain"].as_f64().unwrap_or(0.0)).abs()
                    > 0.05;
            if gain_moved || x["mute"] != y["mute"] {
                out.push((kind, i));
            }
        }
    }
    out
}

fn show_osd(app: &AppHandle, snap: &Value, kind: &str, i: usize) {
    let ch = if kind == "strip" {
        &snap["strips"][i]
    } else {
        &snap["buses"][i]
    };
    let look = app.state::<Settings>().0.locked()["appearance"][format!("{kind}-{i}")].clone();
    let edition = snap["edition"].as_i64().unwrap_or(2) as i32;
    let l = Layout::for_edition(edition);
    let fallback = if kind == "strip" {
        if i < l.hw_strips {
            format!("Hardware input {}", i + 1)
        } else {
            ["Voicemeeter Input", "Voicemeeter AUX", "Voicemeeter VAIO3"]
                .get(i - l.hw_strips)
                .unwrap_or(&"Virtual input")
                .to_string()
        }
    } else if i < l.hw_buses {
        format!("A{}", i + 1)
    } else {
        format!("B{}", i - l.hw_buses + 1)
    };
    let label = ch["label"].as_str().unwrap_or("");
    let device = ch["device"].as_str().unwrap_or("");
    let name = if !label.is_empty() {
        label.to_string()
    } else if !device.is_empty() {
        device.to_string()
    } else {
        fallback
    };

    let mut payload = json!({
        "name": name,
        // a label typed in Voicemeeter or a Windows device name: the overlay doesn't translate it
        "own": !label.is_empty() || !device.is_empty(),
        "gain": ch["gain"],
        "mute": ch["mute"],
        "color": look["color"],
        "icon": look["icon"],
    });
    if kind == "strip" {
        let settings = app.state::<Settings>().0.locked().clone();
        if appicon::enabled(&settings) {
            payload["strip"] = json!(i);
            payload["appIcon"] = json!(appicon::cached(i));
            let app = app.clone();
            appicon::refresh(settings, edition, i, move |icon| {
                osd_app_icon_found(&app, i, icon)
            });
        }
    }
    show_osd_notice(app, payload, Duration::from_millis(1600));
}

/// A background look found a different app icon for this strip: swap it on the overlay if it's
/// still showing that strip.
fn osd_app_icon_found(app: &AppHandle, strip: usize, icon: Option<String>) {
    on_osd_thread(app, move |app| {
        let vm = app.state::<Vm>();
        let mut state = vm.osd.locked();
        if let Some((_, payload)) = state.notice.as_mut() {
            if payload["strip"] == json!(strip) {
                payload["appIcon"] = json!(icon);
                render_osd(app, &state, false);
            }
        }
    });
}

/* ---------------- poll thread ---------------- */

/// Polls Voicemeeter ~30 times a second, as the SDK recommends:
/// IsParametersDirty() for changes (and connection state), GetLevel() for meters.
/// With every window hidden and nothing timing-critical going on, it slows to 10 times a
/// second: the volume overlay then appears up to 0.1 s later, and the PC gets the time back.
/// Whether the level history is being recorded (Settings).
fn keep_history(app: &AppHandle) -> bool {
    let state = app.state::<Settings>();
    let s = state.0.locked();
    listening::set_on(s["history"]["listening"].as_bool().unwrap_or(true));
    s["history"]["on"].as_bool().unwrap_or(true)
}

fn spawn_poller(app: AppHandle, api: Arc<Api>) {
    std::thread::spawn(move || {
        let fast_tick = Duration::from_millis(33);
        let idle_tick = Duration::from_millis(100);
        let mut connected = false;
        let mut edition = 2;
        let mut last_full = Instant::now();
        let mut reread_until = Instant::now();
        let mut prev: Option<Value> = None;
        // Push-to-talk channels start out muted, once the connection has settled.
        let mut arm_pending = false;
        let mut levels_log = history::Recorder::new();

        loop {
            let started = Instant::now();
            let mut laps = perf::Laps::start();
            // A crash in one pass is logged and the next pass carries on, so the meters and
            // ducking don't stop for good. Set below while connected; Voicemeeter not running
            // is checked 10 times a second.
            let fast = perf::guarded("The meter loop", || {
                let mut fast = false;
                let dirty = api.is_dirty();
                laps.mark("Voicemeeter check");

                if dirty < 0 {
                    VM_CONNECTED.store(false, Ordering::Relaxed);
                    if connected {
                        connected = false;
                        log_info!("Voicemeeter disconnected (code {dirty})");
                        prev = None;
                        arm_pending = false;
                        fades::release(&app, None);
                        publish(&app, offline_state(true));
                        laps.mark("Read and send mixer state");
                    }
                } else {
                    if !connected {
                        connected = true;
                        edition = api.edition().unwrap_or(2);
                        VM_EDITION.store(edition, Ordering::Relaxed);
                        log_info!(
                            "Connected to Voicemeeter {} (edition {edition})",
                            api.version().unwrap_or_default()
                        );
                        remember_edition(&app, edition);
                        // Right after Voicemeeter starts its parameters settle over a second or two.
                        reread_until = Instant::now() + Duration::from_secs(3);
                        arm_pending = true;
                        hold::forget_armed(&app);
                        let s = app.state::<Settings>().0.locked().clone();
                        if settings::flag(&s, "hideVoicemeeter") {
                            *app.state::<Vm>().hide_vm_until.locked() =
                                Some(Instant::now() + Duration::from_secs(10));
                        }
                        vmbutton::sync(&api, edition, settings::flag_or(&s, "vmButton", true));
                        if settings::flag(&s, "lockVoicemeeter") {
                            lock_voicemeeter(&api, true);
                        }
                        // Voicemeeter that has only just started can miss these: set them
                        // again once its parameters have settled (see reread_until).
                        let (later_app, later_api) = (app.clone(), api.clone());
                        std::thread::spawn(move || {
                            std::thread::sleep(Duration::from_secs(3));
                            if VM_CONNECTED.load(Ordering::Relaxed) {
                                let s = later_app.state::<Settings>().0.locked().clone();
                                let on = settings::flag_or(&s, "vmButton", true);
                                vmbutton::sync(&later_api, VM_EDITION.load(Ordering::Relaxed), on);
                                if settings::flag(&s, "lockVoicemeeter") {
                                    lock_voicemeeter(&later_api, true);
                                }
                            }
                        });
                    }
                    VM_CONNECTED.store(true, Ordering::Relaxed);
                    let layout = Layout::for_edition(edition);
                    laps.skip();
                    fades::tick(&app, &api, &layout);
                    laps.mark("Fades and ducking");
                    upmix::tick(&app, &api, &layout, edition);
                    laps.mark("Auto upmix");
                    // The setup watch and a mic level audition run in the background jobs loop
                    // (spawn_background_jobs), so a slow one can't hold up the meters.
                    let settling = Instant::now() < reread_until;
                    VM_SETTLING.store(settling, Ordering::Relaxed);
                    let periodic = last_full.elapsed() > Duration::from_secs(1);
                    if dirty == 1 || periodic || settling {
                        last_full = Instant::now();
                        let mut snap = api.snapshot(edition);
                        fades::dress(&app, &mut snap);
                        outputs::dress(&app, &mut snap);
                        brb::dress(&app, &mut snap);
                        watch::dress(&app, &mut snap);
                        partmute::dress(&app, &mut snap);
                        if edition >= 2 {
                            recorder::dress(&app, &mut snap, api.recorder(&layout));
                        }
                        if let Some(p) = &prev {
                            maybe_osd(&app, p, &snap, settling);
                        }
                        prev = Some(snap.clone());
                        publish(&app, snap);
                        laps.mark("Read and send mixer state");
                    }
                    if arm_pending && !settling {
                        arm_pending = false;
                        let hotkeys = app.state::<Settings>().0.locked()["hotkeys"].clone();
                        hold::arm(&app, &hotkeys);
                    }
                    laps.skip();
                    let shown = visible_windows(&app);
                    let (main_shown, flyout_shown, mix_shown) =
                        (shown.main, shown.flyout, shown.mixwin);
                    laps.mark("Window check");
                    fast = main_shown
                        || flyout_shown
                        || remote::meters_wanted()
                        || settling
                        || fades::wants_fast(&app)
                        || mic_tune::auditioning()
                        || mix_shown;
                    if main_shown || flyout_shown || remote::meters_wanted() {
                        let mut levels = api.levels(&layout);
                        remote::set_levels(&levels);
                        if keep_history(&app) {
                            levels_log.feed(&levels);
                        }
                        mic_tune::sample(&api, &layout, &mut levels);
                        // 30 times a second, so only to the windows that use them: not the overlay,
                        // and not the flyout or output mix window while they're hidden.
                        let _ = app.emit_to("main", "vm-levels", &levels);
                        if flyout_shown {
                            let _ = app.emit_to(FLYOUT, "vm-levels", &levels);
                        }
                        if mix_shown {
                            let _ = app.emit_to(MIXWIN, "vm-levels", &levels);
                        }
                        laps.mark("Meters");
                    } else if levels_log.due() && keep_history(&app) {
                        // Hidden in the tray: read the meters once a second, just for the history.
                        levels_log.feed(&api.levels(&layout));
                        laps.mark("Level history");
                    }
                }
                fast
            })
            .unwrap_or(false);

            let tick = if fast { fast_tick } else { idle_tick };
            laps.finish("Meter loop", tick);
            if let Some(rest) = tick.checked_sub(started.elapsed()) {
                std::thread::sleep(rest);
            }
        }
    });
}

/// Show the overlay when one or two channels change while the mixer isn't in front.
/// Bigger jumps (scene loads, startup) are skipped.
fn maybe_osd(app: &AppHandle, prev: &Value, next: &Value, settling: bool) {
    if settling || !osd_on(app) || !settings::flag(&app.state::<Settings>().0.locked(), "overlay") {
        return;
    }
    // Asked of Windows directly, like visible_windows, so the meter loop doesn't wait.
    let [main, flyout, _] = window_handles(app);
    let focused = [main, flyout]
        .into_iter()
        .any(|h| is_foreground(h) && on_screen(h));
    if focused {
        return;
    }
    let changes = changed_channels(prev, next);
    if !(1..=2).contains(&changes.len()) {
        return;
    }
    // Channels switched off for the overlay in their settings are skipped.
    let shown = {
        let st = app.state::<Settings>();
        let s = st.0.locked();
        changes
            .into_iter()
            .find(|(kind, i)| s["appearance"][format!("{kind}-{i}")]["osd"] != json!(false))
    };
    if let Some((kind, i)) = shown {
        show_osd(app, next, kind, i);
    }
}

/// Timed jobs: hide the overlay, keep Voicemeeter's window hidden while it starts.
fn housekeeping(app: &AppHandle) {
    let vm = app.state::<Vm>();
    let now = Instant::now();
    if vm
        .osd
        .locked()
        .notice
        .as_ref()
        .is_some_and(|(until, _)| now >= *until)
    {
        on_osd_thread(app, |app| {
            let vm = app.state::<Vm>();
            let mut state = vm.osd.locked();
            if state.expire_notice(Instant::now()) {
                render_osd(app, &state, false);
            }
        });
    }
    let mut hide = vm.hide_vm_until.locked();
    if let Some(t) = *hide {
        if now >= t {
            *hide = None;
        } else {
            win::hide_voicemeeter();
        }
    }
}

/// Emit state only when it changed, and keep it for vm_snapshot.
fn publish(app: &AppHandle, state: Value) {
    let vm = app.state::<Vm>();
    let mut last = vm.last.locked();
    if *last != state {
        *last = state.clone();
        drop(last);
        let _ = app.emit("vm-state", state);
    }
}

/// Which windows are on screen, as the meter loop last saw them.
#[derive(Clone, Copy, Default)]
struct Shown {
    main: bool,
    flyout: bool,
    mixwin: bool,
}

/// Asking Tauri whether a window is visible waits for the UI thread to answer, and the meter
/// loop stalled whenever that thread was busy ("Window check" at 45-65 ms in the log). Windows
/// itself answers IsWindowVisible and IsIconic at once from any thread, so the loop asks it
/// directly on every pass. Only the window handles come from Tauri: looked up again straight
/// after anything shows, hides, minimises or closes a window (window_shown_or_hidden), and
/// every few seconds in case a window was built again.
static HWNDS: Mutex<Option<(Instant, u64, [isize; 3])>> = Mutex::new(None);
static SHOWN_GEN: AtomicU64 = AtomicU64::new(0);
const HWNDS_FOR: Duration = Duration::from_secs(5);

/// A window was shown, hidden, minimised, restored or closed: look again on the next pass.
fn window_shown_or_hidden() {
    SHOWN_GEN.fetch_add(1, Ordering::Relaxed);
}

fn hwnd_of(app: &AppHandle, label: &str) -> isize {
    app.get_webview_window(label)
        .and_then(|w| w.hwnd().ok())
        .map(|h| h.0 as isize)
        .unwrap_or(0)
}

/// The main window's, the tray panel's and the output mix window's handles (0: not open).
fn window_handles(app: &AppHandle) -> [isize; 3] {
    let gen = SHOWN_GEN.load(Ordering::Relaxed);
    if let Some((at, seen, h)) = *HWNDS.locked() {
        if seen == gen && at.elapsed() < HWNDS_FOR {
            return h;
        }
    }
    let h = [
        hwnd_of(app, "main"),
        hwnd_of(app, FLYOUT),
        hwnd_of(app, MIXWIN),
    ];
    *HWNDS.locked() = Some((Instant::now(), gen, h));
    h
}

/// Showing and not minimised. A handle whose window has closed is simply not visible.
#[cfg(windows)]
fn on_screen(h: isize) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{IsIconic, IsWindowVisible};
    h != 0 && unsafe { IsWindowVisible(h as _) != 0 && IsIconic(h as _) == 0 }
}

/// Shown, even if minimised. A closed window's handle counts as not shown.
#[cfg(windows)]
fn shown_at_all(h: isize) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::IsWindowVisible;
    h != 0 && unsafe { IsWindowVisible(h as _) != 0 }
}

/// The window the person is using right now.
#[cfg(windows)]
fn is_foreground(h: isize) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    h != 0 && unsafe { GetForegroundWindow() as isize == h }
}

#[cfg(not(windows))]
fn on_screen(h: isize) -> bool {
    h != 0
}

#[cfg(not(windows))]
fn is_foreground(_h: isize) -> bool {
    false
}

#[cfg(not(windows))]
fn shown_at_all(h: isize) -> bool {
    h != 0
}

/// The volume overlay stays loaded so it can appear at once. While it's hidden, WebView2 is
/// asked to keep its memory low (it drops caches it can rebuild); just before it shows, back
/// to normal.
fn osd_memory(w: &WebviewWindow, low: bool) {
    #[cfg(windows)]
    let _ = w.with_webview(move |wv| unsafe {
        use webview2_com::Microsoft::Web::WebView2::Win32::*;
        use windows_core_wv2::Interface;
        let Ok(core) = wv.controller().CoreWebView2() else {
            return;
        };
        if let Ok(core) = core.cast::<ICoreWebView2_19>() {
            let level = if low {
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
            } else {
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
            };
            let _ = core.SetMemoryUsageTargetLevel(level);
        }
    });
    #[cfg(not(windows))]
    let _ = (w, low);
}

/// Overlay switched off (Settings → Appearance → Volume overlay): its window isn't needed at
/// all, so it's closed to free its memory. Switched on again: built again from the config.
/// Run every few seconds by the window janitor.
fn reconcile_osd(app: &AppHandle) {
    let want = osd_on(app);
    match app.get_webview_window("osd") {
        Some(w) if !want => {
            let _ = w.destroy();
            log_info!("Closed the volume overlay's window: the overlay is switched off");
        }
        None if want => {
            let built = app
                .config()
                .app
                .windows
                .iter()
                .find(|c| c.label == "osd")
                .cloned()
                .ok_or_else(|| "no overlay window in the config".to_string())
                .and_then(|c| {
                    tauri::WebviewWindowBuilder::from_config(app, &c)
                        .and_then(|b| b.build())
                        .map_err(|e| e.to_string())
                });
            match built {
                Ok(w) => {
                    recover::watch(&w);
                    let _ = w.set_ignore_cursor_events(true);
                    osd_memory(&w, true);
                    log_info!("Opened the volume overlay's window: the overlay is switched on");
                }
                Err(e) => log_error!("Couldn't open the volume overlay's window: {e}"),
            }
        }
        _ => {}
    }
}

fn visible_windows(app: &AppHandle) -> Shown {
    let [main, flyout, mixwin] = window_handles(app);
    Shown {
        main: on_screen(main),
        flyout: on_screen(flyout),
        mixwin: on_screen(mixwin),
    }
}

/// Shared by the meter loop (which sets them) and the background jobs loop.
static VM_CONNECTED: AtomicBool = AtomicBool::new(false);
static VM_SETTLING: AtomicBool = AtomicBool::new(false);
static VM_EDITION: AtomicI32 = AtomicI32::new(2);
/// Last mic clean-up status sent to the windows (micfx-status), so only changes are sent.
static MICFX_SENT: Mutex<Value> = Mutex::new(Value::Null);

/// Jobs that don't have to keep pace with the meters: the setup watch (talking while muted,
/// the stream output check, Music off stream), finishing a mic level audition, hiding the
/// volume overlay and Voicemeeter's window, and telling the mixer when apps or mic clean-up
/// changed. They used to run inside the meter loop, where a slow one held up the meters and
/// ducking. Each is guarded: a crash in one is logged and the others carry on.
fn spawn_background_jobs(app: AppHandle, api: Arc<Api>) {
    std::thread::spawn(move || {
        // Every 100 ms while Voicemeeter is connected: the setup watch works in 100 ms steps
        // and nothing here needs more. Without Voicemeeter only upkeep is left, so every
        // 500 ms, unless the overlay or Voicemeeter's window is waiting to be hidden.
        let busy_tick = Duration::from_millis(100);
        let idle_tick = Duration::from_millis(500);
        let mut apps_seen = (routing::session_changes(), devnotify::now());
        let mut apps_sent = Instant::now();
        let mut micfx_at = Instant::now();
        loop {
            let started = Instant::now();
            let mut laps = perf::Laps::start();
            let connected = VM_CONNECTED.load(Ordering::Relaxed);
            if connected && !VM_SETTLING.load(Ordering::Relaxed) {
                let layout = Layout::for_edition(VM_EDITION.load(Ordering::Relaxed));
                perf::guarded("The setup watch", || watch::tick(&app, &api, &layout));
                laps.mark("Setup watch");
            }
            if connected {
                perf::guarded("Mic level audition", || mic_tune::tick(&app, &api));
                laps.mark("Mic level audition");
            }
            perf::guarded("Overlay and Voicemeeter window upkeep", || {
                housekeeping(&app)
            });
            laps.mark("Overlay and window upkeep");

            // An app opened sound, or a device came or went: the apps tray looks again now
            // instead of asking every second and a half.
            let seen = (routing::session_changes(), devnotify::now());
            if seen != apps_seen && apps_sent.elapsed() >= Duration::from_millis(150) {
                apps_seen = seen;
                apps_sent = Instant::now();
                appvol::invalidate_snapshot();
                let _ = app.emit_to("main", "apps-changed", ());
                laps.mark("Apps changed notice");
            }

            // Mic clean-up warnings in the mixer follow this instead of asking every 2.5 s.
            if micfx_at.elapsed() >= Duration::from_secs(1) {
                micfx_at = Instant::now();
                laps.skip();
                if let Some(st) = perf::guarded("Mic clean-up status", micfx::status) {
                    let mut sent = MICFX_SENT.locked();
                    if *sent != st {
                        *sent = st.clone();
                        drop(sent);
                        // The tray panel too, for its mic clean-up row.
                        let _ = app.emit_to(FLYOUT, "micfx-status", st.clone());
                        let _ = app.emit_to("main", "micfx-status", st);
                    }
                }
                laps.mark("Mic clean-up status");
            }

            laps.finish("Background jobs", Duration::from_millis(100));
            let timed = {
                let vm = app.state::<Vm>();
                let osd = vm.osd.locked().notice.is_some();
                osd || vm.hide_vm_until.locked().is_some()
            };
            let tick = if connected || timed {
                busy_tick
            } else {
                idle_tick
            };
            if let Some(rest) = tick.checked_sub(started.elapsed()) {
                std::thread::sleep(rest);
            }
        }
    });
}

/// Settings → About → Performance…: how long Sleekmeeter's own work takes.
#[tauri::command]
fn perf_stats() -> Value {
    let mut s = perf::snapshot();
    s["version"] = json!(update::CURRENT);
    // NVIDIA's mic clean-up runs in a helper process of its own (nvhost.rs), only while used.
    s["nvidiaHelperMb"] = json!(nvhost::memory_mb().map(|m| (m * 10.0).round() / 10.0));
    // How busy the NVIDIA GPU is and how many of the mic's frames came back late (gpuload.rs).
    s["nvidiaGpu"] = gpuload::perf();
    s
}

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        window_shown_or_hidden();
        let _ = w.set_focus();
        recover::check_main_draws(app);
    } else {
        rebuild_main(app);
    }
}

fn toggle_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        if w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false) {
            let _ = w.hide();
            window_shown_or_hidden();
        } else {
            show_main(app);
        }
    } else {
        rebuild_main(app);
    }
}

/* ---------------- freeing hidden windows ---------------- */

/// A window hidden this long is closed to free its memory (each one is a whole web page,
/// tens of MB or more). Opening it again builds it afresh in about a second.
const FREE_HIDDEN_AFTER: Duration = Duration::from_secs(20);
const FREE_CHECK_EVERY: Duration = Duration::from_secs(5);

/// Set while a freed mixer window is being built again, so a double click builds one.
static MAIN_BUILDING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Builds the mixer window again after it was freed. It appears once its page has drawn
/// (ui_ready), like at startup, or after 3 s at the latest.
fn rebuild_main(app: &AppHandle) {
    if MAIN_BUILDING.swap(true, Ordering::SeqCst) {
        return;
    }
    let handle = app.clone();
    // On a thread of its own. Commands like open_mixer run on the main thread inside
    // WebView2's message callback, and a new webview can't finish building there: Windows
    // deadlocks. run_on_main_thread doesn't help, because called from the main thread it
    // runs the closure straight away. build() from another thread waits on the event loop
    // instead, like mix_window does.
    std::thread::spawn(move || {
        let app = &handle;
        // Before the page loads, so its ui_ready can't come first and leave it hidden.
        app.state::<ShowOnReady>().0.store(true, Ordering::SeqCst);
        let built = app
            .config()
            .app
            .windows
            .iter()
            .find(|c| c.label == "main")
            .cloned()
            .ok_or_else(|| "no main window in the config".to_string())
            .and_then(|c| {
                tauri::WebviewWindowBuilder::from_config(app, &c)
                    .and_then(|b| b.build())
                    .map_err(|e| e.to_string())
            });
        MAIN_BUILDING.store(false, Ordering::SeqCst);
        let w = match built {
            Ok(w) => w,
            Err(e) => {
                app.state::<ShowOnReady>().0.store(false, Ordering::SeqCst);
                log_error!("Couldn't open the mixer window again: {e}");
                return;
            }
        };
        log_info!("Opened the mixer window again");
        recover::watch(&w);
        let s = app.state::<Settings>().0.locked().clone();
        let _ = w.set_always_on_top(settings::flag(&s, "alwaysOnTop"));
        if !settings::flag(&s, "mini") {
            restore_window(&w, &s);
        }
        std::thread::sleep(Duration::from_secs(3));
        if app.state::<ShowOnReady>().0.swap(false, Ordering::SeqCst) {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.show();
                window_shown_or_hidden();
                let _ = w.set_focus();
            }
        }
    });
}

/// Whether the mixer window must stay alive while hidden: its page is measuring how the
/// voice sits against the game for the loudness dialog, or showing the window is pending.
fn main_needed_hidden(app: &AppHandle) -> bool {
    let loudness = app.state::<Settings>().0.locked()["loudness"]["on"]
        .as_bool()
        .unwrap_or(false);
    loudness || app.state::<ShowOnReady>().0.load(Ordering::SeqCst)
}

/// Frees the mixer window and the tray panel once they've been hidden for a while, and the
/// volume overlay's window while the overlay is switched off (reconcile_osd).
fn spawn_window_janitor(app: AppHandle) {
    std::thread::spawn(move || {
        let mut hidden_since: [Option<Instant>; 2] = [None, None];
        loop {
            std::thread::sleep(FREE_CHECK_EVERY);
            reconcile_osd(&app);
            // Asked of Windows directly (window_handles), so the janitor doesn't wait on the UI
            // thread either.
            let handles = window_handles(&app);
            for (k, label) in ["main", FLYOUT].into_iter().enumerate() {
                let Some(w) = app.get_webview_window(label) else {
                    hidden_since[k] = None;
                    continue;
                };
                // Minimized windows are left alone: they're expected back at once. A window
                // whose handle isn't known yet counts as shown until it is.
                let h = handles[k];
                let hidden = h != 0 && !shown_at_all(h);
                let keep = label == "main" && main_needed_hidden(&app);
                if !hidden || keep {
                    hidden_since[k] = None;
                    continue;
                }
                let since = *hidden_since[k].get_or_insert_with(Instant::now);
                if since.elapsed() >= FREE_HIDDEN_AFTER {
                    hidden_since[k] = None;
                    log_info!("Freed the hidden {label} window to save memory");
                    let _ = w.destroy();
                    window_shown_or_hidden();
                }
            }
        }
    });
}

/* ---------------- tray volume panel ("flyout") ---------------- */

/// Last measured width and height, or an estimate for the first open of a new layout.
fn flyout_size(app: &AppHandle) -> (f64, f64) {
    let state = app.state::<Settings>();
    let settings = state.0.locked();
    panel_size_for_settings(&settings)
}

fn same_flyout_layout(a: &Value, b: &Value) -> bool {
    [
        "theme",
        "language",
        "edition",
        "appearance",
        "panelLayout",
        "panelScale",
        "panelIcons",
        "panelMute",
        "panelMeters",
        "panelDiscord",
    ]
    .into_iter()
    .all(|key| a[key] == b[key])
        && a["discord"]["on"] == b["discord"]["on"]
}

fn restore_flyout_on_start(s: &Value) -> bool {
    settings::flag(s, "panelRestore") && settings::flag(s, "panelWasOpen")
}

fn panel_size_for_settings(s: &Value) -> (f64, f64) {
    if let (Some(width), Some(height)) = (
        s["panelSize"]["width"].as_f64(),
        s["panelSize"]["height"].as_f64(),
    ) {
        if (200.0..=1800.0).contains(&width) && (36.0..=2000.0).contains(&height) {
            return (width, height);
        }
    }
    let shown = |key: &str, n: usize| {
        (0..n)
            .filter(|i| {
                let look = &s["appearance"][format!("{key}-{i}")];
                !settings::flag(look, "hidden") && settings::flag_or(look, "panel", true)
            })
            .count() as f64
    };
    let edition = s["edition"].as_i64().unwrap_or(2) as i32;
    let l = Layout::for_edition(edition);
    let (ins, outs) = (shown("strip", l.strips()), shown("bus", l.buses()));
    let list = |n: f64| if n == 0.0 { 0.0 } else { 10.0 + 42.0 * n - 2.0 };
    let gap = if ins > 0.0 && outs > 0.0 { 8.0 } else { 0.0 };
    let footer = if settings::flag(s, "panelDiscord") && settings::flag(&s["discord"], "on") {
        36.0
    } else {
        0.0
    };
    let zoom = s["panelScale"].as_f64().unwrap_or(100.0).clamp(60.0, 100.0) / 100.0;
    let (width, content) = if s["panelLayout"] == "columns" {
        let columns = |n: f64| {
            if n == 0.0 {
                0.0
            } else {
                12.0 + n * 104.0 + (n - 1.0) * 4.0
            }
        };
        let content = if ins + outs > 0.0 { 284.0 } else { 0.0 };
        (24.0 + columns(ins) + gap + columns(outs), content)
    } else {
        (430.0, list(ins) + gap + list(outs))
    };
    (
        (width * zoom).ceil().clamp(200.0, 1800.0),
        ((50.0 + content + 14.0 + footer) * zoom)
            .ceil()
            .clamp(36.0, 2000.0),
    )
}

#[cfg(test)]
mod tray_panel_tests {
    use super::{panel_size_for_settings, restore_flyout_on_start, same_flyout_layout};
    use serde_json::json;

    #[test]
    fn startup_requires_the_opt_in_and_a_previously_open_panel() {
        assert!(!restore_flyout_on_start(&json!({})));
        assert!(!restore_flyout_on_start(&json!({"panelWasOpen": true})));
        assert!(!restore_flyout_on_start(
            &json!({"panelRestore": true, "panelWasOpen": false})
        ));
        assert!(restore_flyout_on_start(
            &json!({"panelRestore": true, "panelWasOpen": true})
        ));
    }

    #[test]
    fn startup_uses_measured_size_or_estimates_the_visible_columns() {
        let mut settings = json!({
            "edition": 1,
            "panelLayout": "columns",
            "panelScale": 60,
            "appearance": { "strip-0": { "panel": false } }
        });
        assert_eq!(panel_size_for_settings(&settings), (288.0, 209.0));
        settings["panelSize"] = json!({ "width": 219.0, "height": 207.0 });
        assert_eq!(panel_size_for_settings(&settings), (219.0, 207.0));
        settings["panelSize"]["width"] = json!(9000);
        assert_eq!(panel_size_for_settings(&settings), (288.0, 209.0));
    }

    #[test]
    fn saved_geometry_is_only_reused_for_the_same_layout() {
        let old = json!({"panelScale": 60, "panelLayout": "columns", "panelWasOpen": false});
        let mut next = old.clone();
        next["panelWasOpen"] = json!(true);
        assert!(same_flyout_layout(&old, &next));
        next["panelScale"] = json!(100);
        assert!(!same_flyout_layout(&old, &next));
    }
}

/// (left, top, right, bottom) in physical pixels.
type ScreenRect = (i32, i32, i32, i32);

/// The usable screen (without the taskbar) and the whole screen of the monitor holding this
/// point, each as (left, top, right, bottom) in physical pixels.
#[cfg(windows)]
fn monitor_areas(x: i32, y: i32) -> Option<(ScreenRect, ScreenRect)> {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    unsafe {
        let m = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(m, &mut info) == 0 {
            return None;
        }
        let (w, f) = (info.rcWork, info.rcMonitor);
        Some((
            (w.left, w.top, w.right, w.bottom),
            (f.left, f.top, f.right, f.bottom),
        ))
    }
}

#[cfg(not(windows))]
fn monitor_areas(_x: i32, _y: i32) -> Option<(ScreenRect, ScreenRect)> {
    None
}

/// Where a panel of this size sits when docked: in the corner by the clock, touching the
/// taskbar, whichever edge the taskbar is on. `(x, y)` is any point on the right monitor.
fn dock_spot(x: i32, y: i32, pw: i32, ph: i32) -> Option<(i32, i32)> {
    let (work, full) = monitor_areas(x, y)?;
    let px = if work.0 > full.0 { work.0 } else { work.2 - pw }; // taskbar on the left?
    let py = if work.1 > full.1 { work.1 } else { work.3 - ph }; // taskbar on top?
    Some((px, py))
}

/// Whether Settings → Tray volume panel → Opacity is below 100%.
fn flyout_see_through(app: &AppHandle) -> bool {
    app.state::<Settings>().0.locked()["panelOpacity"]
        .as_f64()
        .unwrap_or(100.0)
        < 100.0
}

/// Whether the panel that exists now was made see-through.
static FLYOUT_BUILT_SEE_THROUGH: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Windows' window shadow keeps the panel opaque, so it only has one while it's solid.
fn flyout_shadow(app: &AppHandle, w: &WebviewWindow) {
    let _ = w.set_shadow(!flyout_see_through(app));
}

/// A see-through window costs more to draw on every frame, so the panel is only made
/// see-through when its opacity is below 100%. Transparency can't change on a window that
/// already exists, so a hidden panel made the other way is closed and rebuilt on next open.
fn flyout_match_opacity(app: &AppHandle) {
    use std::sync::atomic::Ordering;
    if let Some(w) = app.get_webview_window(FLYOUT) {
        if FLYOUT_BUILT_SEE_THROUGH.load(Ordering::Relaxed) != flyout_see_through(app)
            && !w.is_visible().unwrap_or(true)
        {
            let _ = w.destroy();
            window_shown_or_hidden();
        }
    }
}

/// Size the panel and put it next to the tray icon (or bottom-right when opened another way).
fn place_flyout(app: &AppHandle, w: &WebviewWindow, anchor: Option<PhysicalPosition<f64>>) {
    flyout_shadow(app, w);
    let (lw, lh) = flyout_size(app);
    let _ = w.set_size(LogicalSize::new(lw, lh));
    let monitors = w.available_monitors().unwrap_or_default();
    let monitor = anchor
        .and_then(|a| {
            monitors.iter().find(|m| {
                let (p, z) = (m.position(), m.size());
                a.x >= p.x as f64
                    && a.x < (p.x + z.width as i32) as f64
                    && a.y >= p.y as f64
                    && a.y < (p.y + z.height as i32) as f64
            })
        })
        .cloned()
        .or_else(|| w.primary_monitor().ok().flatten());
    let Some(m) = monitor else { return };
    let s = m.scale_factor();
    let (mx, my) = (m.position().x as f64, m.position().y as f64);
    let (mw, mh) = (m.size().width as f64, m.size().height as f64);
    let (pw, ph) = (lw * s, lh * s);
    let a = anchor.unwrap_or(PhysicalPosition::new(
        mx + mw - 40.0 * s,
        my + mh - 24.0 * s,
    ));
    let (docked, saved) = {
        let st = app.state::<Settings>();
        let g = st.0.locked();
        (
            settings::flag_or(&g, "panelDocked", true),
            (
                g["panelPos"]["x"].as_i64().map(|v| v as i32),
                g["panelPos"]["y"].as_i64().map(|v| v as i32),
            ),
        )
    };
    // Docked: snug in the corner next to the clock, flush with the taskbar.
    if docked {
        if let Some((x, y)) = dock_spot(a.x as i32, a.y as i32, pw as i32, ph as i32) {
            let _ = w.set_position(PhysicalPosition::new(x, y));
            return;
        }
    } else if let (Some(x), Some(y)) = saved {
        // Undocked: where you left it, if that spot is still on a screen.
        let on_screen = monitors.iter().any(|m| {
            let (p, z) = (m.position(), m.size());
            x + 40 >= p.x
                && x + 40 < p.x + z.width as i32
                && y + 20 >= p.y
                && y + 20 < p.y + z.height as i32
        });
        if on_screen {
            let _ = w.set_position(PhysicalPosition::new(x, y));
            return;
        }
    }
    // max/min rather than clamp: never panics when the panel is taller than the screen.
    let x = (a.x - pw / 2.0)
        .min(mx + mw - pw - 8.0 * s)
        .max(mx + 8.0 * s);
    // Taskbar at the bottom (usual): open above the icon; otherwise below it.
    let y = if a.y > my + mh / 2.0 {
        a.y - ph - 28.0 * s
    } else {
        a.y + 28.0 * s
    };
    let y = y.min(my + mh - ph - 8.0 * s).max(my + 8.0 * s);
    let _ = w.set_position(PhysicalPosition::new(x as i32, y as i32));
}

/// Open the panel, or close it when it is already open. Must run on the main thread.
fn toggle_flyout(app: &AppHandle, anchor: Option<PhysicalPosition<f64>>) {
    if app
        .get_webview_window(FLYOUT)
        .is_some_and(|w| w.is_visible().unwrap_or(false))
    {
        hide_flyout(app);
    } else {
        show_flyout(app, anchor, true);
    }
}

fn remember_flyout_visibility(app: &AppHandle, visible: bool) {
    let state = app.state::<Settings>();
    let mut s = state.0.locked();
    if s["panelWasOpen"].as_bool() != Some(visible) {
        s["panelWasOpen"] = json!(visible);
        save_soon(app);
    }
}

fn hide_flyout(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(FLYOUT) {
        if w.hide().is_ok() {
            remember_flyout_visibility(app, false);
        }
        window_shown_or_hidden();
    }
}

fn show_flyout(app: &AppHandle, anchor: Option<PhysicalPosition<f64>>, focus: bool) {
    if let Some(w) = app.get_webview_window(FLYOUT) {
        place_flyout(app, &w, anchor);
        let _ = app.emit_to(FLYOUT, "flyout-shown", ());
        present_flyout(app, &w, focus);
        return;
    }
    let (lw, lh) = flyout_size(app);
    let see_through = flyout_see_through(app);
    FLYOUT_BUILT_SEE_THROUGH.store(see_through, std::sync::atomic::Ordering::Relaxed);
    let built = with_devtools(WebviewWindowBuilder::new(
        app,
        FLYOUT,
        WebviewUrl::App("index.html".into()),
    ))
    .title("Sleekmeeter volume")
    .initialization_script("window.SLEEK_FLYOUT = true;")
    .inner_size(lw, lh)
    .resizable(false)
    .maximizable(false)
    .minimizable(false)
    .decorations(false)
    // See-through only when Settings → Tray volume panel → Opacity is below 100%.
    .transparent(see_through)
    .background_color(tauri::window::Color(
        17,
        17,
        20,
        if see_through { 0 } else { 255 },
    ))
    .always_on_top(true)
    .skip_taskbar(true)
    .focused(focus)
    .visible(false)
    .build();
    if let Ok(w) = built {
        recover::watch(&w);
        place_flyout(app, &w, anchor);
        present_flyout(app, &w, focus);
    }
}

fn present_flyout(app: &AppHandle, w: &WebviewWindow, focus: bool) {
    if w.show().is_ok() {
        remember_flyout_visibility(app, true);
        window_shown_or_hidden();
        if focus {
            let _ = w.set_focus();
        }
    }
}

/// Dock the tray panel to the corner, or let it be moved (the panel's own button).
#[tauri::command]
fn panel_dock(app: AppHandle, docked: bool) {
    let snapshot = {
        let st = app.state::<Settings>();
        let mut s = st.0.locked();
        s["panelDocked"] = json!(docked);
        save_soon(&app);
        s.clone()
    };
    log_info!("Tray panel {}", if docked { "docked" } else { "undocked" });
    let _ = app.emit("settings-changed", snapshot);
    if docked {
        if let Some(w) = app.get_webview_window(FLYOUT) {
            if let (Ok(p), Ok(z)) = (w.outer_position(), w.outer_size()) {
                let anchor = PhysicalPosition::new(
                    p.x as f64 + z.width as f64 / 2.0,
                    p.y as f64 + z.height as f64 / 2.0,
                );
                place_flyout(&app, &w, Some(anchor));
            }
        }
    }
}

/// The Output mix (Potato gain layers) in a window of its own, for example on a second screen.
fn open_mix_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(MIXWIN) {
        let _ = w.unminimize();
        let _ = w.show();
        window_shown_or_hidden();
        let _ = w.set_focus();
        return;
    }
    let saved = app.state::<Settings>().0.locked()["mixWin"].clone();
    let built = with_devtools(WebviewWindowBuilder::new(
        app,
        MIXWIN,
        WebviewUrl::App("index.html".into()),
    ))
    .title("Sleekmeeter output mix")
    .initialization_script("window.SLEEK_MIXWIN = true;")
    .inner_size(1180.0, 520.0)
    .min_inner_size(MIXWIN_MIN.0, MIXWIN_MIN.1)
    .decorations(false)
    .background_color(tauri::window::Color(17, 17, 20, 255))
    .visible(false)
    .build();
    match built {
        Ok(w) => {
            recover::watch(&w);
            restore_geometry(&w, &saved, MIXWIN_MIN);
            let _ = w.show();
            window_shown_or_hidden();
            let _ = w.set_focus();
            set_mix_window_open(app, true);
            log_info!("Opened the output mix window");
        }
        Err(e) => log_warn!("Couldn't open the output mix window: {e}"),
    }
}

/// Remembered so the window comes back at the next start, wherever it was left.
fn set_mix_window_open(app: &AppHandle, open: bool) {
    let st = app.state::<Settings>();
    let mut s = st.0.locked();
    if s["mixWinOpen"].as_bool() != Some(open) {
        s["mixWinOpen"] = json!(open);
        save_soon(app);
        // The mixer's Mix button brings the window forward while it's open.
        let _ = app.emit_to("main", "settings-changed", &*s);
    }
}

/// Open the Output mix window, or close it. Async: Windows deadlocks when a window is made
/// from a command that runs on the main thread.
#[tauri::command]
async fn mix_window(app: AppHandle, open: bool) {
    if open {
        open_mix_window(&app);
    } else if let Some(w) = app.get_webview_window(MIXWIN) {
        set_mix_window_open(&app, false);
        let _ = w.destroy();
        window_shown_or_hidden();
    }
}

#[tauri::command]
fn open_mixer(app: AppHandle) {
    hide_flyout(&app);
    show_main(&app);
}

#[tauri::command]
fn flyout_close(app: AppHandle) {
    hide_flyout(&app);
}

/// The panel measures its own content and asks to be exactly that tall.
/// Keeps the edge nearest the taskbar where it is, so the panel stays snug against the tray.
#[tauri::command]
fn panel_fit(
    app: AppHandle,
    window: WebviewWindow,
    height: f64,
    width: Option<f64>,
) -> Result<(), String> {
    if window.label() != FLYOUT || !height.is_finite() || width.is_some_and(|w| !w.is_finite()) {
        return Ok(());
    }
    let height = height.clamp(36.0, 2000.0);
    let scale = window.scale_factor().map_err(|e| e.to_string())?;
    let inner = window.inner_size().map_err(|e| e.to_string())?;
    let pos = window.outer_position().map_err(|e| e.to_string())?;
    let width = width
        .unwrap_or(inner.width as f64 / scale)
        .clamp(200.0, 1800.0);
    let dh = (height * scale).round() as i32 - inner.height as i32;
    let dw = (width * scale).round() as i32 - inner.width as i32;
    let resized = dh.abs() > 1 || dw.abs() > 1;
    let opens_upward = resized
        && window
            .current_monitor()
            .ok()
            .flatten()
            .map(|m| (pos.y as f64) > m.position().y as f64 + m.size().height as f64 / 3.0)
            .unwrap_or(true);
    if resized {
        window
            .set_size(LogicalSize::new(width, height))
            .map_err(|e| e.to_string())?;
    }
    {
        let state = app.state::<Settings>();
        let mut s = state.0.locked();
        let size = json!({ "width": width, "height": height });
        if s["panelSize"] != size {
            s["panelSize"] = size;
            save_soon(&app);
        }
    }
    if !resized {
        return Ok(());
    }
    // Docked: stay snug in the corner at the new size.
    let docked = settings::flag_or(&app.state::<Settings>().0.locked(), "panelDocked", true);
    if docked {
        let (nw, nh) = (
            (width * scale).round() as i32,
            (height * scale).round() as i32,
        );
        if let Some((x, y)) = dock_spot(
            pos.x + inner.width as i32 / 2,
            pos.y + inner.height as i32 / 2,
            nw,
            nh,
        ) {
            let _ = window.set_position(PhysicalPosition::new(x, y));
            return Ok(());
        }
    }
    // Grow around the same centre, and upward when the panel sits above the taskbar.
    let y = if opens_upward { pos.y - dh } else { pos.y };
    let _ = window.set_position(PhysicalPosition::new(pos.x - dw / 2, y));
    Ok(())
}

/// The page has drawn: show the main window now unless Sleekmeeter started in the tray.
#[tauri::command]
fn ui_ready(window: WebviewWindow, show: State<'_, ShowOnReady>) {
    if window.label() == "main" {
        recover::MAIN_DREW.store(true, Ordering::SeqCst);
    }
    if window.label() == "main" && show.0.swap(false, Ordering::SeqCst) {
        let _ = window.show();
        window_shown_or_hidden();
        let _ = window.set_focus();
    }
    if window.label() == "main" {
        if let Some(p) = golive::take_pending() {
            let _ = window.emit("golive", p);
        }
    }
}

/// Save the running edition so "Start Voicemeeter" launches the right one next time.
fn remember_edition(app: &AppHandle, edition: i32) {
    let state = app.state::<Settings>();
    let mut s = state.0.locked();
    if s["edition"].as_i64() != Some(edition as i64) {
        s["edition"] = json!(edition);
        s["panelSize"] = Value::Null;
        save_soon(app);
    }
}

/* ---------------- updates ---------------- */

#[tauri::command]
async fn check_update(app: AppHandle) -> Result<Value, String> {
    let beta = settings::flag(&app.state::<Settings>().0.locked(), "betaUpdates");
    let result = tauri::async_runtime::spawn_blocking(move || update::latest(beta))
        .await
        .map_err(|e| e.to_string())?;
    match &result {
        Ok(v) => log_info!(
            "Update check: running {}, latest {}",
            v["current"].as_str().unwrap_or("?"),
            v["latest"].as_str().unwrap_or("?")
        ),
        Err(e) => log_warn!("Update check: {e}"),
    }
    result
}

/// Download the newest version, install it and start Sleekmeeter again.
#[tauri::command]
async fn update_install(app: tauri::AppHandle) -> Result<(), String> {
    let a = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || update::install(&a))
        .await
        .map_err(|e| e.to_string())?;
    if let Err(e) = &result {
        log_warn!("Update: {e}");
    }
    result?;
    log_info!("Update downloaded; restarting to install it");
    app.exit(0);
    Ok(())
}

/// Soundboard: output devices Windows has, and the one used when none is chosen.
#[tauri::command]
async fn sound_devices() -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(sounds::devices)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn sound_play(app: AppHandle, name: String) -> Result<(), String> {
    sounds::play(&app, &name)
}

/// Hear-yourself test: Voicemeeter's virtual outputs that can be recorded.
#[tauri::command]
async fn output_fallback_status(app: AppHandle, bus: usize) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || devwatch::fallback_status(&app, bus))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn selftest_inputs() -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(selftest::inputs)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn guided_audio_test(
    source: String,
    stream: String,
    monitor: String,
    kind: String,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        selftest::guided(&source, &stream, &monitor, &kind)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn mix_monitor_start(
    app: AppHandle,
    window: tauri::WebviewWindow,
    input: String,
    output: String,
    cue: Option<bool>,
) -> Result<(), String> {
    let owner = window.label().to_owned();
    tauri::async_runtime::spawn_blocking(move || {
        if cue.is_some() {
            obs::check_cue_output(&app, &output)?;
        }
        selftest::live_start(app, owner, input, output, cue)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn mix_monitor_stop(window: tauri::WebviewWindow) -> Result<(), String> {
    let owner = window.label().to_owned();
    tauri::async_runtime::spawn_blocking(move || selftest::live_stop(Some(&owner)))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn mic_take_record(app: AppHandle, id: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || micfx::record_take(&app, &id))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn mic_take_play(output: String, processed: bool) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || micfx::play_take(&output, processed))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn mic_take_clear() {
    micfx::clear_take();
}

#[tauri::command]
async fn mic_preset_export(app: AppHandle, id: String) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || micpreset::export(&app, &id))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn mic_preset_preview(app: AppHandle, id: String) -> Result<Option<Value>, String> {
    tauri::async_runtime::spawn_blocking(move || micpreset::preview(&app, &id))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn mic_preset_apply(app: AppHandle, id: String) -> Result<Value, String> {
    micpreset::apply(&app, &id)
}

#[tauri::command]
fn mic_preset_clear() {
    micpreset::clear();
}

/// Record a few seconds of `input`, then play it on `output`.
#[tauri::command]
async fn selftest_run(
    app: AppHandle,
    input: String,
    output: String,
    secs: u64,
) -> Result<(), String> {
    let a = app.clone();
    let r = tauri::async_runtime::spawn_blocking(move || {
        let _ = a.emit("selftest", json!({ "phase": "recording", "secs": secs }));
        selftest::run(&input, &output, secs)
    })
    .await
    .map_err(|e| e.to_string())?;
    let _ = app.emit("selftest", json!({ "phase": "done" }));
    r
}

#[tauri::command]
fn sound_stop() {
    sounds::stop_all();
}

/// Ask for one or more sound files. Returns their paths (empty if cancelled).
#[tauri::command]
async fn sound_pick() -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(files::pick_audio_many)
        .await
        .map_err(|e| e.to_string())
}

/// Ask for a folder and return every sound file inside it.
#[tauri::command]
async fn sound_pick_folder() -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(files::pick_audio_folder)
        .await
        .map_err(|e| e.to_string())
}

/// Copy sound files into Sleekmeeter's data folder; returns the copies' paths.
#[tauri::command]
async fn sound_import(paths: Vec<String>) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || files::import_sounds(&paths))
        .await
        .map_err(|e| e.to_string())
}

/// Ask for a folder to use as a random pack: { folder, count }, or null if cancelled.
#[tauri::command]
async fn sound_pick_pack() -> Result<Value, String> {
    let r = tauri::async_runtime::spawn_blocking(files::pick_audio_pack)
        .await
        .map_err(|e| e.to_string())?;
    Ok(match r {
        Some((folder, count)) => json!({ "folder": folder, "count": count }),
        None => Value::Null,
    })
}

/// Levels of the last `minutes` minutes, for the history graph.
#[tauri::command]
fn history_get(minutes: u64) -> Value {
    history::get(minutes)
}

#[tauri::command]
fn history_clear() {
    history::clear();
}

/// The listening summary: time with sound and time loud on each output, for the last week.
#[tauri::command]
fn listening_get() -> Value {
    listening::get()
}

#[tauri::command]
fn listening_clear() {
    listening::clear();
}

#[tauri::command]
fn remote_status() -> Value {
    remote::status()
}

#[tauri::command]
fn twitch_status() -> Value {
    twitch::status()
}

#[tauri::command]
fn open_release(url: String) -> Result<(), String> {
    update::open(&url)
}

/// Open setup destinations in the system browser without navigating the mixer window.
#[tauri::command]
fn open_setup_page(page: String) -> Result<(), String> {
    let url = match page.as_str() {
        "discord" => "https://discord.com/developers/applications",
        "voicemeeter" => "https://voicemeeter.com/",
        "vb-audio" => "https://vb-audio.com/",
        "sleekmeeter" => "https://sleekmeeter.app/",
        "remote" | "overlay" => {
            let status = remote::status();
            let address = status["urls"][0]
                .as_str()
                .ok_or("Sleekmeeter Remote isn't running")?;
            let mut url =
                tauri::Url::parse(address).map_err(|_| "Invalid Sleekmeeter Remote address")?;
            if page == "overlay" {
                url.set_host(Some("localhost"))
                    .map_err(|_| "Invalid OBS overlay address")?;
                url.set_path("/overlay");
            }
            return open_browser(url.as_str());
        }
        _ => return Err("Unknown Sleekmeeter setup page".into()),
    };
    open_browser(url)
}

fn open_browser(url: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        std::process::Command::new("explorer")
            .arg(url)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Couldn't open the browser: {e}"))
    }
    #[cfg(not(windows))]
    {
        let _ = url;
        Err("Only available on Windows".into())
    }
}

/* ---------------- Stream Deck plugin ---------------- */

/// Whether this PC has the Stream Deck app or hardware, and what to offer for the plugin.
#[tauri::command]
fn streamdeck_status() -> Value {
    streamdeck::status()
}

#[tauri::command]
fn streamdeck_install() -> Result<(), String> {
    streamdeck::install()
}

#[tauri::command]
async fn streamdeck_profile_save() -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(streamdeck::save_plus_profile)
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn streamdeck_get_app() -> Result<(), String> {
    streamdeck::open_app_page()
}

/* ---------------- stream mode, OBS, backups, setup check ---------------- */

/// Be right back on or off (the BRB button). Returns whether it is on now.
#[tauri::command]
fn brb_toggle(app: AppHandle) -> Result<bool, String> {
    brb::toggle(&app)
}

/// What the OBS link is doing, for the mixer's status.
#[tauri::command]
fn obs_status() -> Value {
    obs::status()
}

#[tauri::command]
async fn obs_audio_check(app: AppHandle) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || obs::audio_check(&app))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn chat_balance_set(
    app: AppHandle,
    selection: chat_balance::Selection,
    position: i32,
    use_main: Option<bool>,
) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        chat_balance::change(
            &app,
            Some(selection),
            position,
            false,
            use_main.unwrap_or(false),
        )
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn chat_balance_status(app: AppHandle) -> Value {
    chat_balance::status(&app)
}

/// Whether Windows' default sound output is one of Voicemeeter's inputs.
/// The go-live check (golive.rs).
#[tauri::command]
async fn golive_check(app: AppHandle) -> Result<Vec<Value>, String> {
    tauri::async_runtime::spawn_blocking(move || golive::run(&app))
        .await
        .map_err(|e| e.to_string())
}

/// Instant replay: save the last seconds now. Returns the file's path.
#[tauri::command]
async fn replay_save(app: AppHandle) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || replay::save(&app))
        .await
        .map_err(|e| e.to_string())?
}

/// Switch the noise removal engine (the go-live check's button): "cpu", "nvidia" or "" to swap.
#[tauri::command]
fn mic_engine(app: AppHandle, target: String, engine: String) -> Result<String, String> {
    micfx::switch_engine(&app, &target, &engine).map(String::from)
}

#[tauri::command]
fn micfx_status() -> Value {
    micfx::status()
}

#[tauri::command]
fn vst_recover(id: String, bypass: bool) -> Result<(), String> {
    pluginhost::recover_plugin(&id, bypass)
}

/// Hold to compare: a mic's chain bypassed (same delay) while `on`.
#[tauri::command]
fn micfx_compare(app: AppHandle, id: String, on: bool) {
    micfx::compare(&app, &id, on);
}

/// Hear a mic on A1 while setting it up; returns whether it's on now.
#[tauri::command]
fn micfx_listen(app: AppHandle, id: String, on: bool) -> Result<bool, String> {
    micfx::listen(&app, &id, on)
}

/// Switch a mic's chain off or back on, as a shortcut would ("" = every mic).
#[tauri::command]
fn micfx_toggle(app: AppHandle, target: String) -> Result<bool, String> {
    micfx::toggle(&app, &target)
}

/// Every VST3 effect in the usual folders, for Settings → Mic clean-up → Add a plugin.
#[tauri::command]
async fn vst_scan() -> Result<Vec<Value>, String> {
    tauri::async_runtime::spawn_blocking(pluginhost::scan)
        .await
        .map_err(|e| e.to_string())?
}

/// Pick a .vst3 file anywhere; its effects, or nothing if the dialog was cancelled.
#[tauri::command]
async fn vst_browse() -> Result<Vec<Value>, String> {
    tauri::async_runtime::spawn_blocking(|| match files::pick_vst3() {
        Some(p) => {
            let v = pluginhost::describe(p)?;
            if v.is_empty() {
                Err("That plugin has no audio effects (instruments can't go on a mic)".into())
            } else {
                Ok(v)
            }
        }
        None => Ok(Vec::new()),
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn vst_editor(id: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || pluginhost::open_editor(id))
        .await
        .map_err(|e| e.to_string())?
}

/// The plugin with this id, from any mic's chain.
fn plugin_entry(s: &Value, id: &str) -> Option<Value> {
    micfx::chains_json(&s["micFx"])
        .iter()
        .flat_map(|c| c["plugins"].as_array().cloned().unwrap_or_default())
        .find(|p| p["id"] == id)
}

/// Save a plugin's current settings as a named preset (for any plugin of the same kind).
/// Returns every preset.
#[tauri::command]
async fn vst_preset_save(app: AppHandle, id: String, name: String) -> Result<Value, String> {
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err("Give the preset a name".into());
    }
    let cid = {
        let s = app.state::<Settings>();
        let s = s.0.locked();
        plugin_entry(&s, &id)
            .and_then(|p| p["cid"].as_str().map(str::to_string))
            .ok_or("That plugin isn't on a mic any more")?
    };
    let st = tauri::async_runtime::spawn_blocking(move || pluginhost::get_state(id))
        .await
        .map_err(|e| e.to_string())??;
    let s = app.state::<Settings>();
    let mut s = s.0.locked();
    if !s["vstPresets"].is_array() {
        s["vstPresets"] = json!([]);
    }
    let list = s["vstPresets"].as_array_mut().unwrap();
    list.retain(|p| !(p["cid"] == cid.as_str() && p["name"] == name.as_str()));
    list.push(json!({ "name": name, "cid": cid, "c": st["c"], "e": st["e"] }));
    let out = s["vstPresets"].clone();
    app.state::<SettingsDirty>().0.store(true, Ordering::SeqCst);
    log_info!("Plugins: saved a preset");
    Ok(out)
}

/// Give a plugin a saved preset.
#[tauri::command]
async fn vst_preset_apply(app: AppHandle, id: String, name: String) -> Result<(), String> {
    let (c, e) = {
        let s = app.state::<Settings>();
        let s = s.0.locked();
        let cid = plugin_entry(&s, &id)
            .and_then(|p| p["cid"].as_str().map(str::to_string))
            .ok_or("That plugin isn't on a mic any more")?;
        let p = s["vstPresets"]
            .as_array()
            .and_then(|a| {
                a.iter()
                    .find(|p| p["cid"] == cid.as_str() && p["name"] == name.as_str())
                    .cloned()
            })
            .ok_or("That preset no longer exists")?;
        (
            p["c"].as_str().unwrap_or("").to_string(),
            p["e"].as_str().unwrap_or("").to_string(),
        )
    };
    tauri::async_runtime::spawn_blocking(move || pluginhost::set_state(id, c, e))
        .await
        .map_err(|e| e.to_string())?
}

/// Delete a preset. Returns every preset left.
#[tauri::command]
fn vst_preset_delete(app: AppHandle, cid: String, name: String) -> Value {
    let s = app.state::<Settings>();
    let mut s = s.0.locked();
    if let Some(list) = s["vstPresets"].as_array_mut() {
        list.retain(|p| !(p["cid"] == cid.as_str() && p["name"] == name.as_str()));
    }
    app.state::<SettingsDirty>().0.store(true, Ordering::SeqCst);
    s["vstPresets"].clone()
}

#[tauri::command]
fn replay_status() -> Value {
    replay::status()
}

#[tauri::command]
fn loudness_status() -> Value {
    loudness::status()
}

#[tauri::command]
fn loudness_reset() {
    loudness::reset();
}

#[tauri::command]
fn midi_status() -> Value {
    midi::status()
}

#[tauri::command]
fn midi_learn(on: bool) {
    midi::learn(on);
}

#[tauri::command]
async fn replay_devices() -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(replay::devices)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn replay_open_folder() -> Result<(), String> {
    replay::open_folder()
}

/// Music off stream on or off by hand, until OBS next starts or stops.
#[tauri::command]
fn music_guard_toggle(app: AppHandle) -> Result<bool, String> {
    watch::toggle_guard(&app)
}

#[tauri::command]
async fn windows_output(app: AppHandle) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || winout::status(&app))
        .await
        .map_err(|e| e.to_string())
}

/// "Fix my audio": Windows' sound output back on Voicemeeter, then restart the audio engine.
#[tauri::command]
async fn fix_audio(app: AppHandle) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || winout::fix_all(&app))
        .await
        .map_err(|e| e.to_string())?
}

/// Screens for the overlay picker: { name, label }. The name is what settings store.
#[tauri::command]
fn screens(app: AppHandle) -> Vec<Value> {
    let Some(w) = app.get_webview_window("main") else {
        return Vec::new();
    };
    let primary = w
        .primary_monitor()
        .ok()
        .flatten()
        .and_then(|m| m.name().cloned());
    w.available_monitors()
        .unwrap_or_default()
        .iter()
        .enumerate()
        .filter_map(|(i, m)| {
            let name = m.name()?.clone();
            let main = primary.as_deref() == Some(name.as_str());
            let label = format!(
                "Screen {} ({}×{}{})",
                i + 1,
                m.size().width,
                m.size().height,
                if main { ", main" } else { "" }
            );
            Some(json!({ "name": name, "label": label }))
        })
        .collect()
}

/// Voicemeeter backups (Settings → Backup and layout), newest first.
#[tauri::command]
fn backups_list() -> Vec<Value> {
    backups::list()
}

#[tauri::command]
async fn backup_restore(app: AppHandle, file: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || backups::restore(&app, &file))
        .await
        .map_err(|e| e.to_string())?
}

/// Save a copy of Voicemeeter's setup before a big change (the setup assistant).
#[tauri::command]
async fn backup_before(app: AppHandle, why: String) {
    let _ = tauri::async_runtime::spawn_blocking(move || backups::before(&app, &why)).await;
}

/// The "Check my setup" list.
#[tauri::command]
async fn health_check(app: AppHandle) -> Result<Vec<Value>, String> {
    tauri::async_runtime::spawn_blocking(move || health::run(&app))
        .await
        .map_err(|e| e.to_string())
}

/// Save a copy of the settings (without this PC's window position or the OBS password).
/// Returns the file, or null if cancelled.
#[tauri::command]
async fn settings_export(app: AppHandle) -> Result<Option<String>, String> {
    let picked =
        tauri::async_runtime::spawn_blocking(|| files::pick_save("Sleekmeeter settings.json"))
            .await
            .map_err(|e| e.to_string())?;
    let Some(path) = picked else { return Ok(None) };
    let mut value = app.state::<Settings>().0.locked().clone();
    if let Value::Object(m) = &mut value {
        for k in [
            "window",
            "panelPos",
            "panelSize",
            "panelWasOpen",
            "mixWin",
            "mixWinOpen",
            "seenVersion",
            "edition",
        ] {
            m.remove(k);
        }
    }
    if value["obs"].is_object() {
        value["obs"]["password"] = json!("");
    }
    if value["remote"].is_object() {
        value["remote"]["key"] = json!("");
    }
    // Secrets for other services stay on this PC.
    if let Value::Object(m) = &mut value {
        m.remove("discordToken");
    }
    if value["discord"].is_object() {
        value["discord"]["clientSecret"] = json!("");
    }
    if value["hooks"]["mqtt"].is_object() {
        value["hooks"]["mqtt"]["password"] = json!("");
    }
    if value["hooks"].is_object() {
        value["hooks"]["webhooks"] = json!([]);
    }
    let text = serde_json::to_string_pretty(&value).map_err(|e| e.to_string())?;
    std::fs::write(&path, text).map_err(|e| format!("Couldn't save the backup: {e}"))?;
    log_info!("Exported settings to {path}");
    Ok(Some(path))
}

#[tauri::command]
async fn setup_export(app: AppHandle) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let Some(path) = files::pick_save("Sleekmeeter setup.json") else {
            return Ok(None);
        };
        migration::export(&app, &path)?;
        Ok(Some(path))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn setup_preview(app: AppHandle) -> Result<Option<Value>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let Some(path) = files::pick_open() else {
            return Ok(None);
        };
        migration::preview(&app, &path).map(Some)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn setup_apply(
    app: AppHandle,
    mappings: std::collections::BTreeMap<String, String>,
    enable_controls: bool,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || migration::apply(&app, mappings, enable_controls))
        .await
        .map_err(|e| e.to_string())?
}

/// Restore settings from a backup. Returns the file, or null if cancelled. The page reloads after.
#[tauri::command]
async fn settings_import(app: AppHandle) -> Result<Option<String>, String> {
    let picked = tauri::async_runtime::spawn_blocking(files::pick_open)
        .await
        .map_err(|e| e.to_string())?;
    let Some(path) = picked else { return Ok(None) };
    let text =
        std::fs::read_to_string(&path).map_err(|e| format!("Couldn't read that file: {e}"))?;
    let parsed: Value = serde_json::from_str(&text)
        .map_err(|e| format!("That file isn't a Sleekmeeter backup ({e})"))?;
    let Value::Object(saved) = parsed else {
        return Err("That file isn't a Sleekmeeter backup".into());
    };
    if !["hotkeys", "theme", "appearance", "fades"]
        .iter()
        .any(|k| saved.contains_key(*k))
    {
        return Err("That file doesn't look like a Sleekmeeter backup".into());
    }
    let mut value = settings::defaults();
    if let Value::Object(base) = &mut value {
        for (k, v) in saved {
            base.insert(k, v);
        }
    }
    {
        let state = app.state::<Settings>();
        let cur = state.0.locked();
        for k in [
            "window",
            "panelPos",
            "mixWin",
            "mixWinOpen",
            "seenVersion",
            "edition",
        ] {
            value[k] = cur[k].clone();
        }
        if let Some(epoch) = cur.get("migrationEpoch") {
            value["migrationEpoch"] = epoch.clone();
        }
        // Backups don't carry the OBS password: keep the one this PC has.
        let mine = cur["obs"]["password"].as_str().unwrap_or("").to_string();
        if !mine.is_empty() && value["obs"]["password"].as_str().unwrap_or("").is_empty() {
            value["obs"]["password"] = json!(mine);
        }
        let key = cur["remote"]["key"].as_str().unwrap_or("").to_string();
        if !key.is_empty() && value["remote"].is_object() {
            value["remote"]["key"] = json!(key);
        }
    }
    settings_set(app.clone(), value)?;
    log_info!("Restored settings from {path}");
    let now = app.state::<Settings>().0.locked().clone();
    let _ = app.emit("settings-changed", now);
    Ok(Some(path))
}

/// Put the window and the tray panel back where they start: default size, centred, panel docked.
#[tauri::command]
fn reset_layout(app: AppHandle) -> Result<(), String> {
    let snapshot = {
        let st = app.state::<Settings>();
        let mut s = st.0.locked();
        s["window"] = Value::Null;
        s["panelPos"] = Value::Null;
        s["panelSize"] = Value::Null;
        s["mixWin"] = Value::Null;
        s["panelDocked"] = json!(true);
        s["mini"] = json!(false);
        settings::save(&s)?;
        s.clone()
    };
    if let Some(w) = app.get_webview_window("main") {
        if w.is_maximized().unwrap_or(false) {
            let _ = w.unmaximize();
        }
        let _ = w.set_size(LogicalSize::new(1400.0, 800.0));
        let _ = w.center();
    }
    if let Some(w) = app.get_webview_window(MIXWIN) {
        let _ = w.unmaximize();
        let _ = w.set_size(LogicalSize::new(1180.0, 520.0));
        let _ = w.center();
    }
    *app.state::<NormalSize>().0.locked() = None;
    log_info!("Layout reset");
    let _ = app.emit("settings-changed", snapshot);
    Ok(())
}

/* ---------------- automatic scene switching ---------------- */

#[tauri::command]
fn running_apps() -> Vec<String> {
    apps::suggestions()
}

/// Load a scene file into Voicemeeter and tell the mixer which one it was.
fn load_scene_auto(app: &AppHandle, name: &str, because: &str) {
    let Ok(path) = scene_path(name) else { return };
    if !path.exists() {
        return;
    }
    log_info!("Automatic switch: {because} → scene {name:?}");
    match fades::load_scene(app, path, Some(json!({ "scene": name, "app": because }))) {
        Ok(()) => hooks::fire(app, "scene", json!({ "name": name, "because": because })),
        Err(e) => log_error!("Automatic switch to {name:?} failed: {e}"),
    }
}

/// One automatic rule: when `app` starts, load `scene`, switch to the `outputs` profile and
/// use `theme` (each optional). When it closes, `restore` is loaded and the rest goes back.
#[derive(Clone)]
struct Rule {
    app: String,
    scene: String,
    restore: String,
    outputs: String,
    theme: String,
    /// Keep mic clean-up off the GPU (CPU noise removal) while the app runs.
    mic_cpu: bool,
}

/// An app with a rule started (or is the latest still running after another closed).
/// `saved_outputs` remembers which output profile was in use before any rule changed it.
fn enter_rule(app: &AppHandle, r: &Rule, saved_outputs: &mut Option<Option<String>>) {
    if !r.scene.is_empty() {
        load_scene_auto(app, &r.scene, &r.app);
    }
    if !r.outputs.is_empty() {
        if saved_outputs.is_none() {
            let settings = app.state::<Settings>().0.locked().clone();
            let snap = app.state::<Vm>().last.locked().clone();
            *saved_outputs = Some(outputs::current(&settings, &snap));
        }
        outputs::switch_with_osd(app, &r.outputs, &format!("{} started", r.app));
    }
    *AUTO_THEME.locked() = r.theme.clone();
    let _ = app.emit("theme-auto", json!({ "theme": r.theme }));
    micfx::set_rule_gpu_off(if r.mic_cpu { &r.app } else { "" });
}

/// The last app with a rule closed: put things back.
fn leave_rules(
    app: &AppHandle,
    restore: &str,
    because: &str,
    saved_outputs: &mut Option<Option<String>>,
) {
    if !restore.is_empty() {
        load_scene_auto(app, restore, because);
    }
    if let Some(Some(name)) = saved_outputs.take() {
        outputs::switch_with_osd(app, &name, &format!("{because} closed"));
    }
    AUTO_THEME.locked().clear();
    let _ = app.emit("theme-auto", json!({ "theme": "" }));
    micfx::set_rule_gpu_off("");
}

/// Every 2 s: when a rule's app starts, apply its rule; when it closes, go back to the rule of
/// the app that started before it, or to what was there before. Apps already running when
/// Sleekmeeter starts don't trigger anything.
fn spawn_scene_rules(app: AppHandle) {
    std::thread::spawn(move || {
        let mut prev: Option<std::collections::BTreeSet<String>> = None;
        let mut active: Vec<String> = Vec::new();
        let mut saved_outputs: Option<Option<String>> = None;
        loop {
            std::thread::sleep(Duration::from_secs(2));
            let rules: Vec<Rule> = app.state::<Settings>().0.locked()["sceneRules"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .iter()
                .filter_map(|r| {
                    let text = |k: &str| r[k].as_str().unwrap_or("").to_string();
                    let rule = Rule {
                        app: text("app").trim().to_lowercase(),
                        scene: text("scene"),
                        restore: text("restore"),
                        outputs: text("outputs"),
                        theme: text("theme"),
                        mic_cpu: r["micCpu"] == true,
                    };
                    let does_something = !(rule.scene.is_empty()
                        && rule.outputs.is_empty()
                        && rule.theme.is_empty()
                        && !rule.mic_cpu);
                    (!rule.app.is_empty() && does_something).then_some(rule)
                })
                .collect();
            if rules.is_empty() {
                prev = None;
                active.clear();
                saved_outputs = None;
                micfx::set_rule_gpu_off("");
                continue;
            }
            let running = apps::running();
            let rule_for = |a: &str| rules.iter().find(|r| r.app == a).cloned();
            match &prev {
                None => {
                    active = rules
                        .iter()
                        .filter(|r| running.contains(&r.app))
                        .map(|r| r.app.clone())
                        .collect();
                    active.dedup();
                }
                Some(before) => {
                    let mut seen = std::collections::BTreeSet::new();
                    for rule in rules.iter() {
                        let a = &rule.app;
                        if !seen.insert(a.clone()) {
                            continue; // first rule for an app wins
                        }
                        let now_on = running.contains(a);
                        let was_on = before.contains(a);
                        if now_on && !was_on {
                            active.retain(|x| x != a);
                            active.push(a.clone());
                            enter_rule(&app, rule, &mut saved_outputs);
                        } else if !now_on && was_on {
                            active.retain(|x| x != a);
                            if let Some(top) = active.last().and_then(|t| rule_for(t.as_str())) {
                                enter_rule(&app, &top, &mut saved_outputs);
                            } else {
                                leave_rules(&app, &rule.restore, a, &mut saved_outputs);
                            }
                        }
                    }
                }
            }
            // Kept in step every pass, so ticking or unticking the option applies at once, and a
            // game already running when Sleekmeeter starts keeps the GPU free too.
            let top = active.last().and_then(|t| rule_for(t.as_str()));
            micfx::set_rule_gpu_off(
                top.filter(|r| r.mic_cpu)
                    .map(|r| r.app)
                    .as_deref()
                    .unwrap_or(""),
            );
            prev = Some(running);
        }
    });
}

/* ---------------- remember the window's size and position ---------------- */

/// Record the main window's size and position (not in mini mode, not while minimized).
fn remember_window(window: &tauri::Window) {
    remember_geometry(window, "window");
}

/// Record a window's size, place and maximized state under `key` in the settings.
fn remember_geometry(window: &tauri::Window, key: &str) {
    let app = window.app_handle();
    let state = app.state::<Settings>();
    let mut s = state.0.locked();
    if (key == "window" && settings::flag(&s, "mini")) || window.is_minimized().unwrap_or(false) {
        return;
    }
    let maximized = window.is_maximized().unwrap_or(false);
    let mut geo = s[key].clone();
    if !geo.is_object() {
        geo = json!({});
    }
    geo["maximized"] = json!(maximized);
    // Keep the normal size while maximized, so un-maximizing goes back to it.
    if !maximized {
        let scale = window.scale_factor().unwrap_or(1.0);
        if let (Ok(size), Ok(pos)) = (window.inner_size(), window.outer_position()) {
            let size = size.to_logical::<f64>(scale);
            if size.width >= 300.0 && size.height >= 200.0 {
                geo["width"] = json!(size.width.round());
                geo["height"] = json!(size.height.round());
                geo["x"] = json!(pos.x);
                geo["y"] = json!(pos.y);
            }
        }
    }
    if s[key] != geo {
        s[key] = geo;
        app.state::<SettingsDirty>().0.store(true, Ordering::SeqCst);
    }
}

/// Put the main window back where it was last time. Returns false when nothing was saved.
fn restore_window(w: &WebviewWindow, s: &Value) -> bool {
    restore_geometry(w, &s["window"], (760.0, 520.0))
}

/// Put a window back to a size and place saved by `remember_geometry`.
fn restore_geometry(w: &WebviewWindow, geo: &Value, min: (f64, f64)) -> bool {
    let (Some(width), Some(height)) = (geo["width"].as_f64(), geo["height"].as_f64()) else {
        return false;
    };
    let _ = w.set_size(LogicalSize::new(width.max(min.0), height.max(min.1)));
    if let (Some(x), Some(y)) = (geo["x"].as_i64(), geo["y"].as_i64()) {
        // Only if that spot is still on a connected monitor.
        let (cx, cy) = (x + 80, y + 20);
        let visible = w.available_monitors().unwrap_or_default().iter().any(|m| {
            let (p, z) = (m.position(), m.size());
            cx >= p.x as i64
                && cx < p.x as i64 + z.width as i64
                && cy >= p.y as i64
                && cy < p.y as i64 + z.height as i64
        });
        if visible {
            let _ = w.set_position(PhysicalPosition::new(x as i32, y as i32));
        } else {
            let _ = w.center();
        }
    }
    if geo["maximized"].as_bool().unwrap_or(false) {
        let _ = w.maximize();
    }
    true
}

/// First launch only: make the window just wide enough for the mixer, centred on its screen.
#[tauri::command]
fn window_fit(
    window: WebviewWindow,
    first: State<'_, FirstLaunch>,
    width: f64,
) -> Result<(), String> {
    if window.label() != "main" || !first.0.swap(false, Ordering::SeqCst) {
        return Ok(());
    }
    let scale = window.scale_factor().map_err(|e| e.to_string())?;
    let size = window
        .inner_size()
        .map_err(|e| e.to_string())?
        .to_logical::<f64>(scale);
    let max_w = window
        .current_monitor()
        .ok()
        .flatten()
        .map(|m| m.size().width as f64 / m.scale_factor() - 40.0)
        .unwrap_or(1900.0);
    let width = width.clamp(760.0, max_w.max(760.0));
    window
        .set_size(LogicalSize::new(width, size.height))
        .map_err(|e| e.to_string())?;
    let _ = window.center();
    Ok(())
}

/* ---------------- 0.22 beta 4: spectrum, VBAN, Discord, webhooks, templates ---------------- */

#[tauri::command]
async fn spectrum_sources() -> Result<Vec<Value>, String> {
    tauri::async_runtime::spawn_blocking(spectrum::sources)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn spectrum_start(app: AppHandle, source: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || spectrum::start(app, source))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn spectrum_keepalive() -> bool {
    spectrum::keepalive();
    spectrum::running()
}

#[tauri::command]
fn spectrum_stop() {
    spectrum::stop();
}

#[tauri::command]
fn vban_get(app: AppHandle) -> Result<Value, String> {
    vban::get(&app)
}

#[tauri::command]
fn vban_set(app: AppHandle, key: String, value: Value) -> Result<(), String> {
    vban::set(&app, &key, &value)
}

#[tauri::command]
async fn vban_send_text(ip: String, port: u16, stream: String, text: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || vban::send_text(&ip, port, &stream, &text))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn discord_status() -> Value {
    discord::status()
}

#[tauri::command]
fn discord_voice(what: String, value: Option<bool>) -> Result<bool, String> {
    if !matches!(what.as_str(), "mute" | "deaf") {
        return Err("mute or deaf".into());
    }
    discord::set_voice(&what, value)
}

#[tauri::command]
fn discord_sign_out(app: AppHandle) {
    let st = app.state::<Settings>();
    let mut s = st.0.locked();
    if let Value::Object(m) = &mut *s {
        m.remove("discordToken");
    }
    save_soon(&app);
    log_info!("Discord: signed out");
}

#[tauri::command]
fn hooks_status() -> Value {
    hooks::status()
}

#[tauri::command]
fn hooks_test(app: AppHandle) {
    hooks::fire(
        &app,
        "test",
        json!({ "message": "Sleekmeeter can reach you" }),
    );
}

#[tauri::command]
async fn template_save(template: Value) -> Result<Option<String>, String> {
    let name = template["name"].as_str().unwrap_or("My setup").to_string();
    let safe: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    tauri::async_runtime::spawn_blocking(move || {
        let Some(path) = files::template_dialog(true, &format!("{safe}.sleektemplate")) else {
            return Ok(None);
        };
        let text = serde_json::to_string_pretty(&template).map_err(|e| e.to_string())?;
        std::fs::write(&path, text).map_err(|e| format!("Couldn't save the template: {e}"))?;
        log_info!("Saved a setup template to {path}");
        Ok(Some(path))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn template_open() -> Result<Option<Value>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let Some(path) = files::template_dialog(false, "") else {
            return Ok(None);
        };
        let meta = std::fs::metadata(&path).map_err(|e| e.to_string())?;
        if meta.len() > 512 * 1024 {
            return Err("That file is too big to be a Sleekmeeter template".into());
        }
        let text = std::fs::read_to_string(&path).map_err(|e| format!("Couldn't read it: {e}"))?;
        let v: Value = serde_json::from_str(&text)
            .map_err(|_| "That isn't a Sleekmeeter template".to_string())?;
        if v["kind"] != "sleekmeeter-template" {
            return Err("That isn't a Sleekmeeter template".into());
        }
        Ok(Some(v))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Translations people added: lang\<code>.json next to the settings, {"English": "translated"}.
#[tauri::command]
fn lang_files() -> Value {
    let mut out = serde_json::Map::new();
    let Ok(dir) = std::fs::read_dir(settings::app_dir().join("lang")) else {
        return Value::Object(out);
    };
    for entry in dir.flatten().take(40) {
        let path = entry.path();
        let code = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string();
        let ok_code = !code.is_empty()
            && code.len() <= 12
            && code.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
        if !ok_code || path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        if entry
            .metadata()
            .map(|m| m.len() > 1024 * 1024)
            .unwrap_or(true)
        {
            continue;
        }
        match std::fs::read_to_string(&path).map(|t| serde_json::from_str::<Value>(&t)) {
            Ok(Ok(Value::Object(words))) => {
                let words: serde_json::Map<String, Value> =
                    words.into_iter().filter(|(_, v)| v.is_string()).collect();
                out.insert(code, Value::Object(words));
            }
            _ => log_warn!("Couldn't read the translation {}", path.display()),
        }
    }
    Value::Object(out)
}

fn main() {
    logs::init(&settings::app_dir());
    // The plugin host: a second copy that runs VST3 plugins for the first (pluginhost.rs).
    // It starts no window, tray or single-instance check.
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--plugin-host") {
        let parent = args.get(i + 1).and_then(|p| p.parse().ok()).unwrap_or(0);
        pluginhost::child_main(parent);
    }
    // NVIDIA's mic clean-up, in its own process so its memory goes when it's not used (nvhost.rs).
    if let Some(i) = args.iter().position(|a| a == "--nvidia-host") {
        let parent = args.get(i + 1).and_then(|p| p.parse().ok()).unwrap_or(0);
        nvhost::child_main(parent);
    }
    recover::wait_for_previous();
    log_info!(
        "Sleekmeeter {} starting ({}){}",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::ARCH,
        if std::env::args().any(|a| a == "--autostart") {
            ", started with Windows"
        } else {
            ""
        }
    );
    let had_settings = settings::exists();
    let mut settings = settings::load();
    // The setup guide opens by itself once, on a fresh install. People updating from an older
    // version already have their sound set up, so it waits in the ⋯ menu for them.
    if settings.get("setupGuide").is_none_or(Value::is_null) {
        settings["setupGuide"] = json!(if had_settings { "existing" } else { "pending" });
    }
    // Saves the settings (with the setupGuide answer) whenever the version changed.
    let pending_notes = notes::on_start(&mut settings, had_settings);
    // Installing a new version by hand runs the old uninstaller, which removes the startup
    // entry. Put it back when the saved setting still says to start with Windows.
    if settings::flag(&settings, "startWithWindows") && !win::autostart_enabled() {
        match win::set_autostart(true) {
            Ok(()) => log_info!("Added Sleekmeeter back to startup apps"),
            Err(e) => log_warn!("{e}"),
        }
    }
    let api = Api::load().map(Arc::new);
    match &api {
        None => log_warn!(
            "Voicemeeter's remote DLL wasn't found (install folder: {:?})",
            vm::install_dir()
        ),
        Some(a) => {
            // Login returns 1 when Voicemeeter isn't running yet.
            let login = a.login();
            log_info!("Logged in to the Voicemeeter remote API (code {login})");
            if login == 1 && settings::flag(&settings, "launchVoicemeeter") {
                let edition = last_edition(&settings);
                let hidden = settings::flag(&settings, "hideVoicemeeter");
                match a.launch(edition, hidden) {
                    Ok(()) if hidden => log_info!("Started Voicemeeter hidden (edition {edition})"),
                    Ok(()) => log_info!("Started Voicemeeter (edition {edition})"),
                    Err(e) => log_warn!("Couldn't start Voicemeeter: {e}"),
                }
            }
        }
    }
    let initial = offline_state(api.is_some());
    let api_for_setup = api.clone();
    let autostarted = std::env::args().any(|a| a == "--autostart");

    let app = tauri::Builder::default()
        // Only one Sleekmeeter at a time: starting it again (pinned taskbar icon, Start menu,
        // desktop shortcut) brings the running one's window back instead of opening another.
        // Registered first, so a second copy quits before it creates any windows.
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            // `sleekmeeter.exe --quit`: close the running copy cleanly (scripts, tests).
            if args.iter().any(|a| a == "--quit") {
                log_info!("Asked to quit by `--quit`");
                app.exit(0);
                return;
            }
            log_info!("Sleekmeeter was started again; showing this copy instead");
            if !args.iter().any(|a| a == "--autostart") {
                show_main(app);
            }
        }))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    run_hotkey(app, shortcut, event.state() == ShortcutState::Pressed);
                })
                .build(),
        )
        .manage(Vm {
            api: api.clone(),
            last: Mutex::new(initial),
            hide_vm_until: Mutex::new(None),
            osd: Mutex::new(OsdState::default()),
            smooth: Mutex::new(gain::Smooth::new()),
            duck_targets: Mutex::new(Vec::new()),
            rec: Mutex::new(recorder::RecState::default()),
            holds: Mutex::new(hold::Holds::default()),
            brb: Mutex::new(brb::Brb::default()),
        })
        .manage(Settings(Mutex::new(settings.clone())))
        .manage(WhatsNew(Mutex::new(pending_notes)))
        .manage(Hotkeys(Mutex::new(Vec::new())))
        .manage(NormalSize(Mutex::new(None)))
        .manage(ShowOnReady(std::sync::atomic::AtomicBool::new(false)))
        .manage(SettingsDirty(std::sync::atomic::AtomicBool::new(false)))
        .manage(FirstLaunch(std::sync::atomic::AtomicBool::new(
            settings["window"].is_null() && !settings::flag(&settings, "mini"),
        )))
        .manage(TrayClicks {
            gen: AtomicU64::new(0),
            last_double: Mutex::new(None),
        })
        .invoke_handler(tauri::generate_handler![
            vm_snapshot,
            vm_set_float,
            vm_get_floats,
            vm_meter_detail,
            audio_events_list,
            audio_events_clear,
            mic_tune_meter,
            mic_tune_change,
            mic_tune_finish,
            vm_glide,
            vm_route_mute,
            app_info,
            open_logs,
            streamdeck_status,
            streamdeck_install,
            streamdeck_profile_save,
            streamdeck_get_app,
            ui_log,
            recorder_cmd,
            recorder_open,
            recorder_load,
            vm_set_string,
            outputs_capture,
            outputs_apply,
            app_volumes,
            app_icons,
            strip_app_icons,
            app_volume_set,
            app_route_devices,
            app_route_defaults,
            app_route_set,
            app_route_stored,
            app_route_nudge,
            vm_launch,
            vm_devices,
            vm_show_window,
            vm_hide_window,
            scene_list,
            scene_save,
            scene_load,
            scene_preview,
            scene_delete,
            settings_get,
            settings_set,
            mix_preference_set,
            window_mini,
            open_mixer,
            mix_window,
            whats_new,
            panel_dock,
            flyout_close,
            panel_fit,
            check_update,
            update_install,
            sound_devices,
            sound_play,
            sound_stop,
            selftest_inputs,
            output_fallback_status,
            selftest_run,
            guided_audio_test,
            mix_monitor_start,
            mix_monitor_stop,
            mic_take_record,
            mic_take_play,
            mic_take_clear,
            mic_preset_export,
            mic_preset_preview,
            mic_preset_apply,
            mic_preset_clear,
            sound_pick,
            sound_pick_folder,
            sound_pick_pack,
            sound_import,
            twitch_status,
            remote_status,
            history_get,
            history_clear,
            listening_get,
            listening_clear,
            ui_ready,
            osd_ready,
            window_fit,
            open_release,
            open_setup_page,
            running_apps,
            brb_toggle,
            obs_status,
            obs_audio_check,
            chat_balance_set,
            chat_balance_status,
            health_check,
            crackle_check,
            audio_report_formats,
            open_windows_page,
            driver_check,
            bt_status,
            coach_start,
            coach_stop,
            coach_status,
            golive_check,
            replay_save,
            replay_status,
            loudness_status,
            loudness_reset,
            midi_status,
            midi_learn,
            micfx_status,
            mic_engine,
            perf_stats,
            vst_recover,
            vst_scan,
            vst_browse,
            vst_editor,
            micfx_compare,
            micfx_listen,
            micfx_toggle,
            vst_preset_save,
            vst_preset_apply,
            vst_preset_delete,
            replay_devices,
            replay_open_folder,
            music_guard_toggle,
            backups_list,
            backup_restore,
            backup_before,
            screens,
            windows_output,
            fix_audio,
            settings_export,
            setup_export,
            setup_preview,
            setup_apply,
            settings_import,
            reset_layout,
            spectrum_sources,
            spectrum_start,
            spectrum_keepalive,
            spectrum_stop,
            vban_get,
            vban_set,
            vban_send_text,
            discord_status,
            discord_voice,
            discord_sign_out,
            hooks_status,
            hooks_test,
            template_save,
            template_open,
            lang_files
        ])
        .setup(move |app| {
            // `--quit` with no copy running: nothing to close, so don't start one.
            if std::env::args().any(|a| a == "--quit") {
                log_info!("`--quit`: Sleekmeeter wasn't running");
                std::process::exit(0);
            }
            // The main window and the overlay, from tauri.conf.json ("create": false there, so
            // they can get DevTools when asked for).
            if let Some(port) = devtools_port() {
                log_warn!("DevTools are on, on port {port} (SLEEKMEETER_DEVTOOLS_PORT)");
            }
            for w in app.config().app.windows.clone() {
                with_devtools(WebviewWindowBuilder::from_config(app.handle(), &w)?).build()?;
            }
            // Tray icon: click shows/hides the mixer, double-click opens the volume panel,
            // right-click for the menu.
            let show = MenuItem::with_id(app, "show", "Show Sleekmeeter", true, None::<&str>)?;
            let panel = MenuItem::with_id(app, "panel", "Open volume panel", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit Sleekmeeter", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show, &panel, &quit])?;
            let mut tray = TrayIconBuilder::with_id("sleekmeeter")
                .tooltip(concat!("Sleekmeeter ", env!("CARGO_PKG_VERSION")))
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => show_main(app),
                    "panel" => toggle_flyout(app, None),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    let app = tray.app_handle().clone();
                    match event {
                        TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        } => {
                            let clicks = app.state::<TrayClicks>();
                            // The second click of a double-click: already handled.
                            let recent_double = clicks
                                .last_double
                                .lock()
                                .unwrap()
                                .map(|t| t.elapsed() < Duration::from_millis(500))
                                .unwrap_or(false);
                            if recent_double {
                                return;
                            }
                            // Wait briefly so a double-click can cancel the single click.
                            let gen = clicks.gen.fetch_add(1, Ordering::SeqCst) + 1;
                            std::thread::spawn(move || {
                                std::thread::sleep(Duration::from_millis(280));
                                if app.state::<TrayClicks>().gen.load(Ordering::SeqCst) == gen {
                                    toggle_main(&app);
                                }
                            });
                        }
                        TrayIconEvent::DoubleClick {
                            button: MouseButton::Left,
                            position,
                            ..
                        } => {
                            let clicks = app.state::<TrayClicks>();
                            clicks.gen.fetch_add(1, Ordering::SeqCst);
                            *clicks.last_double.locked() = Some(Instant::now());
                            toggle_flyout(&app, Some(position));
                        }
                        _ => {}
                    }
                });
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            tray.build(app)?;

            let handle = app.handle().clone();
            for p in apply_hotkeys(&handle, &settings["hotkeys"]) {
                log_warn!("Shortcut: {p}");
            }
            if let Some(w) = app.get_webview_window("osd") {
                recover::watch(&w);
                let _ = w.set_ignore_cursor_events(true);
                osd_memory(&w, true);
            }
            if let Some(w) = app.get_webview_window("main") {
                recover::watch(&w);
                let _ = w.set_always_on_top(settings::flag(&settings, "alwaysOnTop"));
                if !settings::flag(&settings, "mini") {
                    restore_window(&w, &settings);
                }
                // Started with Windows and asked to stay in the tray: don't show the window.
                // Otherwise show it once the page has drawn (ui_ready), or after 3 s at the latest.
                // A restart after a display crash keeps the window where it was (recover.rs).
                if !(autostarted && settings::flag(&settings, "startInTray"))
                    && !recover::start_hidden()
                {
                    app.state::<ShowOnReady>().0.store(true, Ordering::SeqCst);
                    let late = handle.clone();
                    std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_secs(3));
                        if late.state::<ShowOnReady>().0.swap(false, Ordering::SeqCst) {
                            if let Some(w) = late.get_webview_window("main") {
                                let _ = w.show();
                                window_shown_or_hidden();
                                recover::check_main_draws(&late);
                            }
                        }
                    });
                }
            }

            // Write remembered window size/position to settings.json at most once a second.
            let saver = handle.clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_secs(1));
                if saver
                    .state::<SettingsDirty>()
                    .0
                    .swap(false, Ordering::SeqCst)
                {
                    let s = saver.state::<Settings>().0.locked().clone();
                    let _ = settings::save(&s);
                }
            });

            // Left open last time (for example on a second screen): open it again.
            if settings::flag(&settings, "mixWinOpen") {
                open_mix_window(&handle);
            }
            if restore_flyout_on_start(&settings) {
                show_flyout(&handle, None, false);
            }

            if let Some(api) = api_for_setup.clone() {
                // Before the poller, so the button's window is ready when Voicemeeter connects.
                vmbutton::start(&handle);
                spawn_poller(handle.clone(), api.clone());
                spawn_background_jobs(handle.clone(), api);
                spawn_scene_rules(handle.clone());
                obs::spawn(handle.clone());
                twitch::spawn(handle.clone());
                remote::spawn(handle.clone());
                replay::spawn(handle.clone());
                loudness::spawn(handle.clone());
                midi::spawn(handle.clone());
                gpuload::spawn(handle.clone());
                micfx::spawn(handle.clone());
                devnotify::start();
                spawn_window_janitor(handle.clone());
                winout::spawn(handle.clone());
                usage::spawn(handle.clone());
                routing::spawn(handle.clone());
                routing::watch_sessions();
                backups::spawn(handle.clone());
                btwatch::spawn(handle.clone());
                power::spawn(handle.clone());
                discord::spawn(handle.clone());
                hooks::spawn(handle.clone());
                devwatch::spawn(handle);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // Minimised, restored, focused or closed from Windows itself: look again (see HWNDS).
            if !matches!(event, WindowEvent::Moved(_)) {
                window_shown_or_hidden();
            }
            match event {
                // Closing the window keeps Sleekmeeter in the tray; quit from the tray menu.
                // The output mix window really closes (Alt+F4 too), and stays closed next time.
                WindowEvent::CloseRequested { .. } if window.label() == MIXWIN => {
                    selftest::live_stop(Some(MIXWIN));
                    set_mix_window_open(window.app_handle(), false);
                }
                WindowEvent::CloseRequested { api, .. } if window.label() == FLYOUT => {
                    api.prevent_close();
                    hide_flyout(window.app_handle());
                }
                WindowEvent::Resized(_) | WindowEvent::Moved(_) if window.label() == MIXWIN => {
                    remember_geometry(window, "mixWin");
                }
                WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    if window.label() == "main" {
                        mic_tune::stop_meter();
                        let _ = mic_tune::finish(window.app_handle(), false, true);
                        selftest::live_stop(Some("main"));
                        let _ = window.emit(
                            "mix-monitor-ended",
                            "Monitoring stopped when the window closed.",
                        );
                        remember_window(window);
                    }
                    let _ = window.hide();
                    window_shown_or_hidden();
                }
                WindowEvent::Resized(_) | WindowEvent::Moved(_) if window.label() == "main" => {
                    remember_window(window);
                }
                // An undocked tray panel remembers where you put it.
                WindowEvent::Moved(pos) if window.label() == FLYOUT => {
                    let app = window.app_handle();
                    let st = app.state::<Settings>();
                    let mut s = st.0.locked();
                    if !settings::flag_or(&s, "panelDocked", true)
                        && window.is_visible().unwrap_or(false)
                    {
                        s["panelPos"] = json!({ "x": pos.x, "y": pos.y });
                        app.state::<SettingsDirty>().0.store(true, Ordering::SeqCst);
                    }
                }
                _ => {}
            }
        })
        .build(tauri::generate_context!())
        .expect("failed to start Sleekmeeter");

    app.run(move |_handle, event| {
        // Freeing hidden windows must never quit the app. Quit from the tray (app.exit) has a code.
        if let RunEvent::ExitRequested { code, api, .. } = &event {
            if code.is_none() {
                api.prevent_exit();
                return;
            }
            let panel_open = _handle
                .get_webview_window(FLYOUT)
                .is_some_and(|panel| panel.is_visible().unwrap_or(false));
            remember_flyout_visibility(_handle, panel_open);
        }
        if let RunEvent::Exit = event {
            listening::flush();
            log_info!("Sleekmeeter quitting");
            let _ = mic_tune::finish(_handle, false, true);
            selftest::live_stop(None);
            // Ducked or fading channels go straight back to their own level.
            fades::release(_handle, api.as_deref());
            // Give Voicemeeter's audio insert back before logging out.
            micfx::shutdown(_handle, api.as_deref());
            if let Some(a) = &api {
                // Voicemeeter keeps the button until it closes; take it away with us.
                if VM_CONNECTED.load(Ordering::Relaxed) {
                    vmbutton::sync(a, VM_EDITION.load(Ordering::Relaxed), false);
                    // Without Sleekmeeter, Voicemeeter's own window is the way to change things.
                    let s = _handle.state::<Settings>().0.locked().clone();
                    if settings::flag(&s, "lockVoicemeeter") {
                        lock_voicemeeter(a, false);
                    }
                    // Logging out and exiting straight after the request may drop it: the
                    // button stayed after quitting, while the same call with a pause worked.
                    std::thread::sleep(Duration::from_millis(400));
                } else {
                    log_info!("Voicemeeter wasn't connected at exit, so its button stays");
                }
                a.logout();
            }
            if _handle
                .state::<SettingsDirty>()
                .0
                .swap(false, Ordering::SeqCst)
            {
                let s = _handle.state::<Settings>().0.locked().clone();
                let _ = settings::save(&s);
            }
        }
    });
}
