//! Thin, safe wrapper around VoicemeeterRemote64.dll (the official Voicemeeter Remote API).
//!
//! The DLL ships with Voicemeeter itself. We find it through the same registry key the
//! SDK example uses (VB:Voicemeeter {17359A74-1236-5467} → UninstallString), load it at
//! runtime and resolve the handful of VBVMR_* functions the mixer needs.
//! Per the SDK docs every call is thread-safe and non-blocking, except GetLevel, which
//! must only be called from one thread (our poll thread).

use crate::LockExt;

use libloading::Library;
use serde_json::{json, Value};
use std::ffi::{c_char, CString};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI32, Ordering};

/// The channel whose every channel the drawer's multichannel meter shows: a strip's index, a
/// bus's index + 100, or -1 for none. Only that one channel's 8 levels go out with the meters.
static METER_DETAIL: AtomicI32 = AtomicI32::new(-1);

/// Ask for (or, with both None, stop) the 8 per-channel levels of one strip or bus.
pub fn set_meter_detail(strip: Option<usize>, bus: Option<usize>) {
    let v = match (strip, bus) {
        (Some(i), _) if i < 100 => i as i32,
        (_, Some(j)) if j < 100 => 100 + j as i32,
        _ => -1,
    };
    METER_DETAIL.store(v, Ordering::Relaxed);
}

type FnVoid = unsafe extern "system" fn() -> i32;
type FnLongIn = unsafe extern "system" fn(i32) -> i32;
type FnLongOut = unsafe extern "system" fn(*mut i32) -> i32;
type FnGetFloat = unsafe extern "system" fn(*const c_char, *mut f32) -> i32;
type FnGetStringW = unsafe extern "system" fn(*const c_char, *mut u16) -> i32;
type FnGetLevel = unsafe extern "system" fn(i32, i32, *mut f32) -> i32;
type FnSetFloat = unsafe extern "system" fn(*const c_char, f32) -> i32;
type FnSetStringW = unsafe extern "system" fn(*const c_char, *const u16) -> i32;
type FnDevDescW = unsafe extern "system" fn(i32, *mut i32, *mut u16, *mut u16) -> i32;
type FnScript = unsafe extern "system" fn(*const c_char) -> i32;
/// VBVMR_SetCustomButton(index, type, state, label, hwnd, command id), Voicemeeter 3.1.2.9.
type FnCustomButton =
    unsafe extern "system" fn(i32, i32, i32, *const u16, *mut std::ffi::c_void, i32) -> i32;
/// Called by Voicemeeter on its audio thread: (user, command, data, unused).
pub type AudioCallback =
    unsafe extern "system" fn(*mut std::ffi::c_void, i32, *mut std::ffi::c_void, i32) -> i32;
type FnCbRegister =
    unsafe extern "system" fn(i32, AudioCallback, *mut std::ffi::c_void, *mut c_char) -> i32;

/// The audio callback functions (mic clean-up). Missing from very old Voicemeeter versions.
#[derive(Clone, Copy)]
struct CbFns {
    register: FnCbRegister,
    start: FnVoid,
    stop: FnVoid,
    unregister: FnVoid,
}

/// Process input inserts (VBVMR_AUDIOCALLBACK_IN).
pub const AUDIOCALLBACK_IN: i32 = 1;
/// Process output inserts (VBVMR_AUDIOCALLBACK_OUT).
pub const AUDIOCALLBACK_OUT: i32 = 2;

/// Bus modes Voicemeeter Banana offers (Bus[i].mode.<name>).
pub const BUS_MODES: &[&str] = &[
    "normal",
    "Amix",
    "Bmix",
    "Repeat",
    "Composite",
    "TVMix",
    "UpMix21",
    "UpMix41",
    "UpMix61",
    "CenterOnly",
    "LFEOnly",
    "RearOnly",
    "LeftOnly",
    "RightOnly",
];

pub struct Api {
    _lib: Library,
    login: FnVoid,
    logout: FnVoid,
    run: FnLongIn,
    get_type: FnLongOut,
    get_version: FnLongOut,
    is_dirty: FnVoid,
    get_float: FnGetFloat,
    get_string_w: FnGetStringW,
    get_level: FnGetLevel,
    set_float: FnSetFloat,
    set_string_w: FnSetStringW,
    set_script: FnScript,
    in_dev_count: FnVoid,
    in_dev_desc: FnDevDescW,
    out_dev_count: FnVoid,
    out_dev_desc: FnDevDescW,
    cb: Option<CbFns>,
    /// Buttons on Potato's own window. Missing before Voicemeeter 3.1.2.9.
    custom_button: Option<FnCustomButton>,
    /// Potato inputs whose gain layers differ (see layers.rs).
    layer_state: std::sync::Mutex<
        std::collections::HashMap<usize, (crate::layers::Strip, std::time::Instant)>,
    >,
    /// Every channel's name and device name, as the snapshot last read them. Reading them is
    /// text from Voicemeeter, about twenty calls, and they rarely change, so the snapshot
    /// reuses them for up to NAMES_FOR. A name or device Sleekmeeter writes clears this at
    /// once (set_string, script); one changed in Voicemeeter's own window shows within a second.
    names: std::sync::Mutex<Option<NamesCache>>,
}

/// When the names were read, for which edition, and (label, device name) per strip then bus.
type NamesCache = (std::time::Instant, i32, Vec<(String, String)>);

const NAMES_FOR: std::time::Duration = std::time::Duration::from_secs(1);

/// Strip/bus counts for each Voicemeeter edition (from VoicemeeterRemote.h).
#[derive(Clone, Copy, Debug)]
pub struct Layout {
    pub hw_strips: usize,
    pub virt_strips: usize,
    pub hw_buses: usize,
    pub virt_buses: usize,
}

impl Layout {
    pub fn for_edition(edition: i32) -> Layout {
        match edition {
            1 => Layout {
                hw_strips: 2,
                virt_strips: 1,
                hw_buses: 1,
                virt_buses: 1,
            },
            3 => Layout {
                hw_strips: 5,
                virt_strips: 3,
                hw_buses: 5,
                virt_buses: 3,
            },
            _ => Layout {
                hw_strips: 3,
                virt_strips: 2,
                hw_buses: 3,
                virt_buses: 2,
            }, // Banana
        }
    }
    pub fn strips(&self) -> usize {
        self.hw_strips + self.virt_strips
    }
    pub fn buses(&self) -> usize {
        self.hw_buses + self.virt_buses
    }
}

fn err_text(code: i32) -> String {
    match code {
        -1 => "Voicemeeter reported an error".into(),
        -2 => "Voicemeeter isn't running".into(),
        -3 => "Voicemeeter doesn't know that setting".into(),
        n => format!("Voicemeeter returned error {n}"),
    }
}

fn cstr(s: &str) -> Result<CString, String> {
    CString::new(s).map_err(|_| "Setting names can't contain null characters".to_string())
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Folder where Voicemeeter is installed, read from its uninstall registry key.
#[cfg(windows)]
pub fn install_dir() -> Option<PathBuf> {
    use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY};
    use winreg::RegKey;
    const KEY: &str =
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\VB:Voicemeeter {17359A74-1236-5467}";
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let key = hklm
        .open_subkey_with_flags(KEY, KEY_READ)
        .or_else(|_| hklm.open_subkey_with_flags(KEY, KEY_READ | KEY_WOW64_32KEY))
        .ok()?;
    let uninstall: String = key.get_value("UninstallString").ok()?;
    let uninstall = uninstall.trim().trim_matches('"');
    Path::new(uninstall).parent().map(Path::to_path_buf)
}

#[cfg(not(windows))]
pub fn install_dir() -> Option<PathBuf> {
    None
}

/// Voicemeeter's program files for an edition (Standard 1, Banana 2, Potato 3), 64-bit first.
fn exe_names(edition: i32) -> [&'static str; 2] {
    match edition {
        1 => ["voicemeeter_x64.exe", "voicemeeter.exe"],
        3 => ["voicemeeter8x64.exe", "voicemeeter8.exe"],
        _ => ["voicemeeterpro_x64.exe", "voicemeeterpro.exe"],
    }
}

/// Start Voicemeeter with its window hidden. VBVMR_RunVoicemeeter can't pass arguments, so this
/// runs the program itself with `-h` (suggested by VB-Audio). Since 3.1.3.2 Voicemeeter shows its
/// window while it starts up; `-h` keeps it in the tray from the start.
pub fn run_hidden(edition: i32) -> Result<(), String> {
    let dir = install_dir().ok_or("Voicemeeter isn't installed")?;
    let path = exe_names(edition)
        .iter()
        .map(|n| dir.join(n))
        .find(|p| p.is_file())
        .ok_or_else(|| format!("No Voicemeeter program for edition {edition} in {dir:?}"))?;
    std::process::Command::new(&path)
        .arg("-h")
        .current_dir(&dir)
        .spawn()
        .map(drop)
        .map_err(|e| format!("Couldn't start {path:?}: {e}"))
}

impl Api {
    /// Load the DLL from the Voicemeeter install folder. `None` means Voicemeeter isn't installed.
    pub fn load() -> Option<Api> {
        let dir = install_dir()?;
        let dll = if cfg!(target_pointer_width = "64") {
            "VoicemeeterRemote64.dll"
        } else {
            "VoicemeeterRemote.dll"
        };
        Self::load_from(&dir.join(dll)).ok()
    }

    fn load_from(path: &Path) -> Result<Api, libloading::Error> {
        unsafe {
            let lib = Library::new(path)?;
            macro_rules! sym {
                ($name:literal, $t:ty) => {
                    *lib.get::<$t>(concat!($name, "\0").as_bytes())?
                };
            }
            // Copy every function pointer out first; the Library must outlive them,
            // which it does because it is stored in the same struct.
            let login = sym!("VBVMR_Login", FnVoid);
            let logout = sym!("VBVMR_Logout", FnVoid);
            let run = sym!("VBVMR_RunVoicemeeter", FnLongIn);
            let get_type = sym!("VBVMR_GetVoicemeeterType", FnLongOut);
            let get_version = sym!("VBVMR_GetVoicemeeterVersion", FnLongOut);
            let is_dirty = sym!("VBVMR_IsParametersDirty", FnVoid);
            let get_float = sym!("VBVMR_GetParameterFloat", FnGetFloat);
            let get_string_w = sym!("VBVMR_GetParameterStringW", FnGetStringW);
            let get_level = sym!("VBVMR_GetLevel", FnGetLevel);
            let set_float = sym!("VBVMR_SetParameterFloat", FnSetFloat);
            let set_string_w = sym!("VBVMR_SetParameterStringW", FnSetStringW);
            let set_script = sym!("VBVMR_SetParameters", FnScript);
            let in_dev_count = sym!("VBVMR_Input_GetDeviceNumber", FnVoid);
            let in_dev_desc = sym!("VBVMR_Input_GetDeviceDescW", FnDevDescW);
            let out_dev_count = sym!("VBVMR_Output_GetDeviceNumber", FnVoid);
            let out_dev_desc = sym!("VBVMR_Output_GetDeviceDescW", FnDevDescW);
            let void = |name: &[u8]| lib.get::<FnVoid>(name).ok().map(|f| *f);
            let cb = match (
                lib.get::<FnCbRegister>(b"VBVMR_AudioCallbackRegister\0")
                    .ok()
                    .map(|f| *f),
                void(b"VBVMR_AudioCallbackStart\0"),
                void(b"VBVMR_AudioCallbackStop\0"),
                void(b"VBVMR_AudioCallbackUnregister\0"),
            ) {
                (Some(register), Some(start), Some(stop), Some(unregister)) => Some(CbFns {
                    register,
                    start,
                    stop,
                    unregister,
                }),
                _ => None,
            };
            let custom_button = lib
                .get::<FnCustomButton>(b"VBVMR_SetCustomButton\0")
                .ok()
                .map(|f| *f);
            Ok(Api {
                cb,
                custom_button,
                in_dev_count,
                in_dev_desc,
                out_dev_count,
                out_dev_desc,
                _lib: lib,
                login,
                logout,
                run,
                get_type,
                get_version,
                is_dirty,
                get_float,
                get_string_w,
                get_level,
                set_float,
                set_string_w,
                set_script,
                layer_state: Default::default(),
                names: Default::default(),
            })
        }
    }

    /// Register `f` for Voicemeeter's audio callback (`mode`: AUDIOCALLBACK_IN, …).
    /// Err(Some(name)) means another app already has it; Err(None) is any other failure.
    pub fn audio_register(&self, mode: i32, f: AudioCallback) -> Result<(), Option<String>> {
        let Some(cb) = self.cb else {
            return Err(None);
        };
        let mut name = [0u8; 64];
        name[..11].copy_from_slice(b"Sleekmeeter");
        let r = unsafe {
            (cb.register)(
                mode,
                f,
                std::ptr::null_mut(),
                name.as_mut_ptr() as *mut c_char,
            )
        };
        match r {
            0 => Ok(()),
            1 => {
                let end = name.iter().position(|&b| b == 0).unwrap_or(64);
                Err(Some(String::from_utf8_lossy(&name[..end]).into_owned()))
            }
            _ => Err(None),
        }
    }
    /// Show one of the two custom buttons on Voicemeeter Potato's window (`index` 0 or 1).
    /// `kind` -1 removes it, 1 is a push button. A click posts WM_COMMAND with `id` to `hwnd`.
    /// None: this Voicemeeter is older than 3.1.2.9 and has no custom buttons.
    pub fn set_custom_button(
        &self,
        index: i32,
        kind: i32,
        label: &str,
        hwnd: *mut std::ffi::c_void,
        id: i32,
    ) -> Option<Result<(), String>> {
        let f = self.custom_button?;
        let label = wide(label);
        let r = unsafe { f(index, kind, 0, label.as_ptr(), hwnd, id) };
        Some(if r == 0 { Ok(()) } else { Err(err_text(r)) })
    }
    pub fn has_audio_callback(&self) -> bool {
        self.cb.is_some()
    }
    pub fn audio_start(&self) -> i32 {
        self.cb.map_or(-1, |c| unsafe { (c.start)() })
    }
    pub fn audio_stop(&self) -> i32 {
        self.cb.map_or(-1, |c| unsafe { (c.stop)() })
    }
    pub fn audio_unregister(&self) -> i32 {
        self.cb.map_or(-1, |c| unsafe { (c.unregister)() })
    }

    /// Call once at startup. Works whether or not Voicemeeter is running.
    pub fn login(&self) -> i32 {
        unsafe { (self.login)() }
    }
    /// Call once at exit.
    pub fn logout(&self) -> i32 {
        unsafe { (self.logout)() }
    }

    /// 1 = something changed, 0 = nothing changed, < 0 = Voicemeeter not reachable.
    pub fn is_dirty(&self) -> i32 {
        unsafe { (self.is_dirty)() }
    }

    pub fn edition(&self) -> Option<i32> {
        let mut t = 0;
        (unsafe { (self.get_type)(&mut t) } == 0).then_some(t)
    }

    pub fn version(&self) -> Option<String> {
        let mut v = 0i32;
        if unsafe { (self.get_version)(&mut v) } != 0 {
            return None;
        }
        let v = v as u32;
        Some(format!(
            "{}.{}.{}.{}",
            v >> 24,
            (v >> 16) & 0xff,
            (v >> 8) & 0xff,
            v & 0xff
        ))
    }

    /// Start Voicemeeter. Tries the 64-bit build of the given edition first.
    pub fn run(&self, edition: i32) -> Result<(), String> {
        let first = unsafe { (self.run)(edition + 3) };
        if first == 0 {
            return Ok(());
        }
        match unsafe { (self.run)(edition) } {
            0 => Ok(()),
            -1 => Err("Voicemeeter isn't installed".into()),
            n => Err(format!("Couldn't start Voicemeeter (error {n})")),
        }
    }

    /// Start Voicemeeter, hidden when asked. A hidden start that fails falls back to the API.
    pub fn launch(&self, edition: i32, hidden: bool) -> Result<(), String> {
        if hidden {
            match run_hidden(edition) {
                Ok(()) => return Ok(()),
                Err(e) => log_warn!("Hidden start failed, using the remote API: {e}"),
            }
        }
        self.run(edition)
    }

    pub fn get_float(&self, name: &str) -> Option<f32> {
        let v = self.get_float_raw(name)?;
        // A Potato input whose layers Sleekmeeter moves: its main level is the one Sleekmeeter
        // keeps, because Voicemeeter's own Gain isn't written then.
        if let Some(i) = strip_gain(name) {
            if let Some((s, _)) = self.layer_state.locked().get(&i) {
                return Some(s.shown(v).unwrap_or(v));
            }
        }
        Some(v)
    }

    fn get_float_raw(&self, name: &str) -> Option<f32> {
        let n = cstr(name).ok()?;
        let mut v = 0f32;
        (unsafe { (self.get_float)(n.as_ptr(), &mut v) } == 0).then_some(v)
    }

    /// A scene just set this input's layers: remember its main level and their differences.
    pub fn adopt_layers(&self, i: usize, main: f32, layers: &[f32; crate::layers::LAYERS]) {
        let gain = self
            .get_float_raw(&format!("Strip[{i}].Gain"))
            .unwrap_or(main);
        self.layer_state.locked().insert(
            i,
            (
                crate::layers::Strip::adopt(main, layers, gain),
                std::time::Instant::now(),
            ),
        );
    }

    /// On Potato, with no output selected, a main-level write sets all 8 gain layers. While an
    /// input's layers differ, move each layer instead so the per-output mix survives.
    fn with_layers(&self, lines: &[String]) -> Vec<String> {
        use crate::layers::{lines as layer_lines, parse, plan, LAYERS};
        if !lines.iter().any(|l| parse(l).is_some())
            || self.edition() != Some(3)
            || (0..LAYERS)
                .any(|j| self.get_float_raw(&format!("Bus[{j}].Sel")).unwrap_or(0.0) != 0.0)
        {
            return lines.to_vec();
        }
        let mut state = self.layer_state.locked();
        let mut touched = std::collections::HashSet::new();
        let mut out = Vec::with_capacity(lines.len());
        for line in lines {
            let Some((i, target, fade)) = parse(line) else {
                out.push(line.clone());
                continue;
            };
            let gain = self
                .get_float_raw(&format!("Strip[{i}].Gain"))
                .unwrap_or(0.0);
            let mut live = [0f32; LAYERS];
            for (j, v) in live.iter_mut().enumerate() {
                *v = self
                    .get_float_raw(&format!("Strip[{i}].GainLayer[{j}]"))
                    .unwrap_or(gain);
            }
            // Voicemeeter answers reads from a cache, so just after Sleekmeeter changed this input
            // the layers still read as before: trust what Sleekmeeter last set for a moment.
            let recent = state
                .get(&i)
                .is_some_and(|(_, at)| at.elapsed() < std::time::Duration::from_millis(500));
            let trusted = touched.contains(&i) || recent;
            match plan(state.get(&i).map(|(s, _)| s), gain, &live, target, trusted) {
                Some((s, to)) => {
                    out.extend(layer_lines(i, &to, fade));
                    state.insert(i, (s, std::time::Instant::now()));
                    touched.insert(i);
                }
                None => {
                    state.remove(&i);
                    out.push(line.clone());
                }
            }
        }
        out
    }

    pub fn get_bool(&self, name: &str) -> bool {
        self.get_float(name).map(|v| v != 0.0).unwrap_or(false)
    }

    pub fn get_string(&self, name: &str) -> Option<String> {
        let n = cstr(name).ok()?;
        let mut buf = [0u16; 512];
        if unsafe { (self.get_string_w)(n.as_ptr(), buf.as_mut_ptr()) } != 0 {
            return None;
        }
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Some(String::from_utf16_lossy(&buf[..end]))
    }

    pub fn set_float(&self, name: &str, value: f32) -> Result<(), String> {
        if strip_gain(name).is_some() {
            return self.script(&[format!("{name} = {value:.2};")]);
        }
        let n = cstr(name)?;
        match unsafe { (self.set_float)(n.as_ptr(), value) } {
            0 => Ok(()),
            e => Err(err_text(e)),
        }
    }

    pub fn set_string(&self, name: &str, value: &str) -> Result<(), String> {
        self.forget_names();
        let n = cstr(name)?;
        let w = wide(value);
        match unsafe { (self.set_string_w)(n.as_ptr(), w.as_ptr()) } {
            0 => Ok(()),
            e => Err(err_text(e)),
        }
    }

    /// Run several instructions at once (`Strip[0].FadeTo = (-10.0, 500); Strip[0].Mute = 0`).
    /// Voicemeeter applies them together. Errors carry the failing line number.
    pub fn script(&self, lines: &[String]) -> Result<(), String> {
        if lines.is_empty() {
            return Ok(());
        }
        let lines = self.with_layers(lines);
        if lines.iter().any(|l| l.contains("Label") || l.contains("device") || l.contains("Command")) {
            self.forget_names();
        }
        let text = cstr(&lines.join("\n"))?;
        match unsafe { (self.set_script)(text.as_ptr()) } {
            0 => Ok(()),
            n if n > 0 => Err(format!("Voicemeeter didn't accept line {n}")),
            e => Err(err_text(e)),
        }
    }

    /// Audio devices Voicemeeter can use, as [{ type: "wdm" | "ks" | "mme" | "asio", name }].
    pub fn devices(&self) -> Value {
        let list = |count: FnVoid, desc: FnDevDescW| -> Vec<Value> {
            let n = unsafe { count() }.max(0);
            let mut out = Vec::new();
            for i in 0..n {
                let mut kind = 0i32;
                let mut name = [0u16; 512];
                let mut hw = [0u16; 512];
                if unsafe { desc(i, &mut kind, name.as_mut_ptr(), hw.as_mut_ptr()) } != 0 {
                    continue;
                }
                let end = name.iter().position(|&c| c == 0).unwrap_or(name.len());
                let name = String::from_utf16_lossy(&name[..end]);
                let kind = match kind {
                    1 => "mme",
                    3 => "wdm",
                    4 => "ks",
                    5 => "asio",
                    _ => continue,
                };
                if !name.is_empty() {
                    out.push(json!({ "type": kind, "name": name }));
                }
            }
            out
        };
        json!({
            "inputs": list(self.in_dev_count, self.in_dev_desc),
            "outputs": list(self.out_dev_count, self.out_dev_desc),
        })
    }

    /// Linear level → dBFS. kind: 0 = pre-fader input, 1 = post-fader input, 2 = post-mute
    /// input, 3 = output.
    fn level_db(&self, kind: i32, channel: usize) -> f32 {
        let mut v = 0f32;
        if unsafe { (self.get_level)(kind, channel as i32, &mut v) } != 0 || v <= 1e-6 {
            return -200.0;
        }
        20.0 * v.log10()
    }

    /// [left, right] dBFS of a channel block: max of even channels / max of odd channels,
    /// so 8-channel virtual strips and buses still read as a stereo pair.
    fn pair(&self, kind: i32, base: usize, count: usize) -> [f32; 2] {
        let mut lr = [-200f32; 2];
        for c in 0..count {
            let db = self.level_db(kind, base + c);
            let side = c % 2;
            if db > lr[side] {
                lr[side] = db;
            }
        }
        lr
    }

    /// Loudest channel of one input strip, after its fader and mute (dBFS). Poll thread only.
    pub fn strip_level(&self, layout: &Layout, strip: usize) -> f32 {
        let (base, count) = if strip < layout.hw_strips {
            (strip * 2, 2)
        } else {
            (layout.hw_strips * 2 + (strip - layout.hw_strips) * 8, 8)
        };
        let [l, r] = self.pair(2, base, count);
        l.max(r)
    }

    /// Loudest channel of one input strip before its fader and mute (dBFS), so a muted mic
    /// still shows that someone is talking into it. Poll thread only.
    pub fn strip_level_pre(&self, layout: &Layout, strip: usize) -> f32 {
        let (base, count) = if strip < layout.hw_strips {
            (strip * 2, 2)
        } else {
            (layout.hw_strips * 2 + (strip - layout.hw_strips) * 8, 8)
        };
        let [l, r] = self.pair(0, base, count);
        l.max(r)
    }

    /// Loudest channel of one output bus (dBFS), what that output sends out. Poll thread only.
    pub fn bus_level(&self, bus: usize) -> f32 {
        let [l, r] = self.pair(3, bus * 8, 8);
        l.max(r)
    }

    /// Voicemeeter's built-in recorder (Banana and Potato). Settings Voicemeeter can't
    /// report come back as null.
    pub fn recorder(&self, layout: &Layout) -> Value {
        let opt = |name: &str| self.get_float(name).map(|v| v != 0.0);
        let arm_strips: Vec<bool> = (0..layout.strips())
            .map(|i| self.get_bool(&format!("Recorder.ArmStrip[{i}]")))
            .collect();
        let arm_buses: Vec<bool> = (0..layout.buses())
            .map(|j| self.get_bool(&format!("Recorder.ArmBus[{j}]")))
            .collect();
        let a: Vec<bool> = (1..=layout.hw_buses)
            .map(|k| self.get_bool(&format!("Recorder.A{k}")))
            .collect();
        let b: Vec<bool> = (1..=layout.virt_buses)
            .map(|k| self.get_bool(&format!("Recorder.B{k}")))
            .collect();
        json!({
            "armStrips": arm_strips,
            "armBuses": arm_buses,
            "recBus": self.get_bool("Recorder.mode.recbus"),
            "a": a,
            "b": b,
            "fileType": self.get_float("Recorder.FileType").map(|v| v.round() as i32),
            "bits": self.get_float("Recorder.bitResolution").map(|v| v.round() as i32),
            "gain": self.get_float("Recorder.gain").map(|v| (v * 10.0).round() / 10.0),
            "channel": self.get_float("Recorder.Channel").map(|v| v.round() as i32),
            "kbps": self.get_float("Recorder.kbps").map(|v| v.round() as i32),
            "sampleRate": self.get_float("Recorder.samplerate").map(|v| v.round() as i32),
            "loop": opt("Recorder.mode.Loop"),
            "multiTrack": opt("Recorder.mode.MultiTrack"),
            "playOnLoad": opt("Recorder.mode.PlayOnLoad"),
            "playing": opt("Recorder.play"),
            "recording": opt("Recorder.record"),
        })
    }

    /// dBFS of every channel in a block (kind as in level_db), to 0.1 dB. Poll thread only.
    pub fn channel_levels(&self, kind: i32, base: usize, count: usize) -> Vec<f32> {
        (0..count)
            .map(|c| (self.level_db(kind, base + c) * 10.0).round() / 10.0)
            .collect()
    }

    /// Where an 8-channel virtual input's channels start (None for a hardware input).
    pub fn virtual_strip_base(layout: &Layout, strip: usize) -> Option<usize> {
        (strip >= layout.hw_strips && strip < layout.strips())
            .then(|| layout.hw_strips * 2 + (strip - layout.hw_strips) * 8)
    }

    /// Meter data for every strip and bus. Must be called from the poll thread only.
    pub fn levels(&self, layout: &Layout) -> Value {
        let mut out = self.level_pairs(layout);
        // The drawer's multichannel meter: all 8 channels of the one strip or bus it shows.
        let d = METER_DETAIL.load(Ordering::Relaxed);
        let detail = if d >= 100 && ((d - 100) as usize) < layout.buses() {
            let j = (d - 100) as usize;
            Some(json!({ "bus": j, "db": self.channel_levels(3, j * 8, 8) }))
        } else if d >= 0 {
            Self::virtual_strip_base(layout, d as usize)
                .map(|base| json!({ "strip": d, "db": self.channel_levels(1, base, 8) }))
        } else {
            None
        };
        if let Some(detail) = detail {
            out["detail"] = detail;
        }
        out
    }

    /// [left, right] of every strip and bus.
    fn level_pairs(&self, layout: &Layout) -> Value {
        let mut inputs = Vec::new();
        let mut ch = 0;
        for _ in 0..layout.hw_strips {
            inputs.push(self.pair(1, ch, 2));
            ch += 2;
        }
        for _ in 0..layout.virt_strips {
            inputs.push(self.pair(1, ch, 8));
            ch += 8;
        }
        let outputs: Vec<[f32; 2]> = (0..layout.buses())
            .map(|j| self.pair(3, j * 8, 8))
            .collect();
        json!({ "inputs": inputs, "outputs": outputs })
    }

    /// Full mixer snapshot in the shape the UI expects.
    /// Names and device names may be read again on the next snapshot.
    pub fn forget_names(&self) {
        *self.names.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    /// (label, device name) for every strip, then every bus: reused for up to NAMES_FOR.
    fn names(&self, edition: i32, l: &Layout) -> Vec<(String, String)> {
        let mut cache = self.names.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((at, ed, names)) = cache.as_ref() {
            if *ed == edition && at.elapsed() < NAMES_FOR {
                return names.clone();
            }
        }
        let read = |prefix: &str, i: usize, hw: bool| {
            (
                self.get_string(&format!("{prefix}[{i}].Label")).unwrap_or_default(),
                if hw {
                    self.get_string(&format!("{prefix}[{i}].device.name")).unwrap_or_default()
                } else {
                    String::new()
                },
            )
        };
        let names: Vec<(String, String)> = (0..l.strips())
            .map(|i| read("Strip", i, i < l.hw_strips))
            .chain((0..l.buses()).map(|j| read("Bus", j, j < l.hw_buses)))
            .collect();
        *cache = Some((std::time::Instant::now(), edition, names.clone()));
        names
    }

    pub fn snapshot(&self, edition: i32) -> Value {
        let l = Layout::for_edition(edition);
        let round = |v: Option<f32>| (v.unwrap_or(0.0) * 100.0).round() / 100.0;
        let names = self.names(edition, &l);

        let strips: Vec<Value> = (0..l.strips())
            .map(|i| {
                let p = |k: &str| format!("Strip[{i}].{k}");
                let hw = i < l.hw_strips;
                let a: Vec<u8> = (1..=l.hw_buses).map(|k| self.get_bool(&p(&format!("A{k}"))) as u8).collect();
                let b: Vec<u8> = (1..=l.virt_buses).map(|k| self.get_bool(&p(&format!("B{k}"))) as u8).collect();
                let eq: Vec<f32> = if hw {
                    Vec::new()
                } else {
                    (1..=3).map(|k| round(self.get_float(&p(&format!("EQGain{k}"))))).collect()
                };
                json!({
                    "label": names[i].0,
                    "device": names[i].1,
                    "gain": round(self.get_float(&p("Gain"))),
                    "mute": self.get_bool(&p("Mute")),
                    "solo": self.get_bool(&p("Solo")),
                    "mono": self.get_bool(&p("Mono")),
                    "mc": self.get_bool(&p("MC")),
                    "a": a,
                    "b": b,
                    "pan": round(self.get_float(&p("Pan_x"))),
                    "comp": round(self.get_float(&p("Comp"))),
                    "gate": round(self.get_float(&p("Gate"))),
                    "eq": eq,
                    "limit": self.get_float(&p("Limit")).map(|v| (v * 10.0).round() / 10.0),
                    "layers": if edition == 3 {
                        (0..l.buses()).map(|j| round(self.get_float_raw(&p(&format!("GainLayer[{j}]"))))).collect::<Vec<_>>()
                    } else {
                        Vec::new()
                    },
                })
            })
            .collect();

        let buses: Vec<Value> = (0..l.buses())
            .map(|j| {
                let p = |k: &str| format!("Bus[{j}].{k}");
                json!({
                    "label": names[l.strips() + j].0,
                    "device": names[l.strips() + j].1,
                    "gain": round(self.get_float(&p("Gain"))),
                    "mute": self.get_bool(&p("Mute")),
                    "mono": self.get_bool(&p("Mono")),
                    "eq": self.get_bool(&p("EQ.on")),
                    "mode": BUS_MODES.iter().find(|m| self.get_bool(&p(&format!("mode.{m}")))).copied().unwrap_or("normal"),
                    "sel": edition == 3 && self.get_bool(&p("Sel")),
                })
            })
            .collect();

        json!({
            "installed": true,
            "connected": true,
            "edition": edition,
            "version": self.version().unwrap_or_default(),
            "strips": strips,
            "buses": buses,
        })
    }
}

/// "Strip[3].Gain" → 3.
fn strip_gain(name: &str) -> Option<usize> {
    name.strip_prefix("Strip[")?
        .strip_suffix("].Gain")?
        .parse()
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_start_uses_each_editions_program_64_bit_first() {
        assert_eq!(exe_names(1), ["voicemeeter_x64.exe", "voicemeeter.exe"]);
        assert_eq!(exe_names(2), ["voicemeeterpro_x64.exe", "voicemeeterpro.exe"]);
        assert_eq!(exe_names(3), ["voicemeeter8x64.exe", "voicemeeter8.exe"]);
    }
}
