//! Discord voice, through the Discord app's local RPC pipe (\\.\pipe\discord-ipc-0).
//!
//! Sleekmeeter can see whether you're in a voice channel, whether Discord has you muted or
//! deafened, and who is talking. That lets talk-over ducking turn the game down when a friend
//! speaks (with no level threshold to tune), the mic's Mute button mute you in Discord too,
//! and shortcuts, the Stream Deck or MQTT switch Discord's mute and deafen.
//!
//! Discord only lets an app use its voice RPC when the person using it owns that app, so you
//! make a free Discord application of your own (Discord Developer Portal), add
//! http://localhost as its redirect, and paste its client ID and secret into Settings. The
//! first connection asks you to allow it in Discord; the token is then kept in settings.json.
//! Everything stays on this PC apart from the token exchange with discord.com.

use crate::LockExt;

use crate::{Settings, Vm};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

const SCOPES: &[&str] = &["rpc", "rpc.voice.read", "rpc.voice.write", "identify"];
const REDIRECT: &str = "http://localhost";
/// Release ducking if a stop event goes missing. The speaker display follows Discord's events.
const DUCKING_SPEECH_LIMIT: Duration = Duration::from_secs(8);

static STATUS: Mutex<Option<Value>> = Mutex::new(None);
static OUTBOX: Mutex<Vec<Value>> = Mutex::new(Vec::new());
static SPEAKING: AtomicBool = AtomicBool::new(false);
static NONCE: AtomicU64 = AtomicU64::new(1);

pub fn status() -> Value {
    STATUS
        .locked()
        .clone()
        .unwrap_or_else(|| json!({ "on": false, "connected": false, "message": "Off" }))
}

/// Someone else in your Discord voice channel is talking right now.
pub fn someone_speaking() -> bool {
    SPEAKING.load(Ordering::Relaxed)
}

fn nonce() -> String {
    format!("sm-{}", NONCE.fetch_add(1, Ordering::Relaxed))
}

fn queue(cmd: &str, args: Value) {
    OUTBOX
        .locked()
        .push(json!({ "cmd": cmd, "args": args, "nonce": nonce() }));
}

/// Switch Discord's own mute (`mute`) or deafen (`deaf`): Some(v) sets it, None toggles.
pub fn set_voice(what: &str, value: Option<bool>) -> Result<bool, String> {
    let st = status();
    if st["ready"] != true {
        return Err("Discord isn't connected (Settings → Connected apps → Discord)".into());
    }
    let next = value.unwrap_or(st[what] != true);
    queue("SET_VOICE_SETTINGS", json!({ what: next }));
    Ok(next)
}

#[derive(Clone, PartialEq)]
struct Cfg {
    on: bool,
    client_id: String,
    secret: String,
}

fn cfg(s: &Value) -> Cfg {
    let d = &s["discord"];
    Cfg {
        on: d["on"] == true,
        client_id: d["clientId"].as_str().unwrap_or("").trim().into(),
        secret: d["clientSecret"].as_str().unwrap_or("").trim().into(),
    }
}

/* ---------------- the pipe ---------------- */

#[cfg(windows)]
mod pipe {
    use std::fs::File;
    use std::io::{Read, Write};
    use std::os::windows::io::AsRawHandle;

    #[link(name = "kernel32")]
    extern "system" {
        fn PeekNamedPipe(
            pipe: *mut core::ffi::c_void,
            buf: *mut core::ffi::c_void,
            size: u32,
            read: *mut u32,
            avail: *mut u32,
            left: *mut u32,
        ) -> i32;
    }

    pub struct Pipe(File);

    impl Pipe {
        pub fn open() -> Option<Pipe> {
            (0..10).find_map(|n| {
                std::fs::OpenOptions::new()
                    .read(true)
                    .write(true)
                    .open(format!(r"\\.\pipe\discord-ipc-{n}"))
                    .ok()
                    .map(Pipe)
            })
        }

        pub fn send(&mut self, op: u32, v: &serde_json::Value) -> std::io::Result<()> {
            let body = v.to_string().into_bytes();
            let mut frame = op.to_le_bytes().to_vec();
            frame.extend_from_slice(&(body.len() as u32).to_le_bytes());
            frame.extend_from_slice(&body);
            self.0.write_all(&frame)
        }

        /// Bytes waiting to be read, without blocking. Err when the pipe broke.
        pub fn available(&self) -> std::io::Result<u32> {
            let mut avail = 0u32;
            // SAFETY: a valid pipe handle owned by self, and a pointer to a local.
            let ok = unsafe {
                PeekNamedPipe(
                    self.0.as_raw_handle(),
                    std::ptr::null_mut(),
                    0,
                    std::ptr::null_mut(),
                    &mut avail,
                    std::ptr::null_mut(),
                )
            };
            if ok == 0 {
                Err(std::io::Error::last_os_error())
            } else {
                Ok(avail)
            }
        }

        /// One frame (op, JSON). Call only when at least 8 bytes are available.
        pub fn recv(&mut self) -> std::io::Result<(u32, serde_json::Value)> {
            let mut head = [0u8; 8];
            self.0.read_exact(&mut head)?;
            let op = u32::from_le_bytes([head[0], head[1], head[2], head[3]]);
            let len = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
            if len > 4 * 1024 * 1024 {
                return Err(std::io::Error::other("frame too large"));
            }
            let mut body = vec![0u8; len];
            self.0.read_exact(&mut body)?;
            Ok((
                op,
                serde_json::from_slice(&body).unwrap_or(serde_json::Value::Null),
            ))
        }
    }
}

#[cfg(not(windows))]
mod pipe {
    pub struct Pipe;
    impl Pipe {
        pub fn open() -> Option<Pipe> {
            None
        }
        pub fn send(&mut self, _: u32, _: &serde_json::Value) -> std::io::Result<()> {
            Ok(())
        }
        pub fn available(&self) -> std::io::Result<u32> {
            Ok(0)
        }
        pub fn recv(&mut self) -> std::io::Result<(u32, serde_json::Value)> {
            Err(std::io::Error::other("no pipe"))
        }
    }
}

/* ---------------- tokens ---------------- */

fn token_request(form: &[(&str, &str)]) -> Result<Value, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(10))
        .build();
    match agent
        .post("https://discord.com/api/oauth2/token")
        .send_form(form)
    {
        Ok(r) => r
            .into_string()
            .map_err(|e| e.to_string())
            .and_then(|t| serde_json::from_str::<Value>(&t).map_err(|e| e.to_string())),
        Err(ureq::Error::Status(code, r)) => {
            let v: Value = r
                .into_string()
                .ok()
                .and_then(|t| serde_json::from_str(&t).ok())
                .unwrap_or(Value::Null);
            Err(format!(
                "Discord refused the sign-in ({code}: {}). Check the client secret and that http://localhost is a redirect of your Discord application.",
                v["error_description"].as_str().or(v["error"].as_str()).unwrap_or("unknown")
            ))
        }
        Err(e) => Err(format!("Couldn't reach discord.com: {e}")),
    }
}

fn store_token(app: &AppHandle, t: &Value) {
    let expires = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        + t["expires_in"].as_u64().unwrap_or(604_800);
    let st = app.state::<Settings>();
    let mut s = st.0.locked();
    s["discordToken"] =
        json!({ "access": t["access_token"], "refresh": t["refresh_token"], "expires": expires });
    crate::save_soon(app);
}

fn clear_token(app: &AppHandle) {
    let st = app.state::<Settings>();
    let mut s = st.0.locked();
    if let Value::Object(m) = &mut *s {
        m.remove("discordToken");
    }
    crate::save_soon(app);
}

/// A usable access token, refreshed when it's about to run out.
fn access_token(app: &AppHandle, c: &Cfg) -> Option<String> {
    let t = app.state::<Settings>().0.locked()["discordToken"].clone();
    let access = t["access"].as_str()?.to_string();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    if t["expires"].as_u64().unwrap_or(0) > now + 3600 {
        return Some(access);
    }
    let refresh = t["refresh"].as_str()?.to_string();
    match token_request(&[
        ("client_id", &c.client_id),
        ("client_secret", &c.secret),
        ("grant_type", "refresh_token"),
        ("refresh_token", &refresh),
    ]) {
        Ok(fresh) if fresh["access_token"].is_string() => {
            store_token(app, &fresh);
            fresh["access_token"].as_str().map(String::from)
        }
        _ => None,
    }
}

/* ---------------- the connection ---------------- */

#[derive(Default)]
struct Voice {
    user_id: String,
    user: String,
    ready: bool,
    channel_id: String,
    channel: String,
    mute: bool,
    deaf: bool,
    self_speaking: bool,
    names: HashMap<String, String>,
    speaking: HashMap<String, Instant>,
}

impl Voice {
    fn view(&self, message: &str) -> Value {
        let mut talking: Vec<&str> = self
            .speaking
            .keys()
            .map(|id| self.names.get(id).map(String::as_str).unwrap_or("Someone"))
            .collect();
        talking.sort();
        json!({ "on": true, "connected": true, "ready": self.ready, "message": message, "user": self.user,
                "channel": self.channel, "mute": self.mute, "deaf": self.deaf,
                "selfSpeaking": self.self_speaking, "speaking": talking })
    }

    fn update_speaking(&mut self, data: &Value, speaking: bool) -> bool {
        let Some(id) = data["user_id"].as_str().filter(|id| !id.is_empty()) else {
            return false;
        };
        if self.channel_id.is_empty()
            || data["channel_id"]
                .as_str()
                .is_some_and(|channel| channel != self.channel_id)
        {
            return false;
        }
        if id == self.user_id {
            // Own speech is shown in the UI. Only other speakers go into Discord ducking.
            let speaking = speaking && !self.mute && !self.deaf;
            return std::mem::replace(&mut self.self_speaking, speaking) != speaking;
        }
        if speaking {
            self.speaking
                .insert(id.to_owned(), Instant::now())
                .is_none()
        } else {
            self.speaking.remove(id).is_some()
        }
    }

    fn friend_ducking(&self) -> bool {
        self.speaking
            .values()
            .any(|start| start.elapsed() < DUCKING_SPEECH_LIMIT)
    }

    fn member_left(&mut self, data: &Value) -> bool {
        if self.channel_id.is_empty()
            || data["channel_id"]
                .as_str()
                .is_some_and(|channel| channel != self.channel_id)
        {
            return false;
        }
        let Some(id) = data["user"]["id"]
            .as_str()
            .or_else(|| data["user_id"].as_str())
        else {
            return false;
        };
        self.names.remove(id);
        if id == self.user_id {
            std::mem::take(&mut self.self_speaking)
        } else {
            self.speaking.remove(id).is_some()
        }
    }

    fn remember_states(&mut self, states: &Value) {
        for vs in states.as_array().into_iter().flatten() {
            let id = vs["user"]["id"].as_str().unwrap_or("").to_string();
            let name = vs["nick"]
                .as_str()
                .or(vs["user"]["global_name"].as_str())
                .or(vs["user"]["username"].as_str())
                .unwrap_or("")
                .to_string();
            if !id.is_empty() && !name.is_empty() {
                self.names.insert(id, name);
            }
        }
    }
}

fn set_status(app: &AppHandle, v: Value) {
    let changed = STATUS.locked().as_ref() != Some(&v);
    if changed {
        *STATUS.locked() = Some(v.clone());
        let _ = app.emit("discord-status", v);
        crate::sync_discord_osd(app, false);
    }
}

fn idle(app: &AppHandle, message: &str) {
    SPEAKING.store(false, Ordering::Relaxed);
    set_status(
        app,
        json!({ "on": true, "connected": false, "ready": false, "message": message }),
    );
}

/// Run one connection until it breaks or the settings change. Returns a message to show.
fn session(app: &AppHandle, c: &Cfg) -> Result<(), String> {
    let mut p = pipe::Pipe::open().ok_or("Discord isn't running")?;
    p.send(0, &json!({ "v": 1, "client_id": c.client_id }))
        .map_err(|e| e.to_string())?;
    let mut v = Voice::default();
    let mut authorizing = false;
    let mut mic_seen: Option<bool> = None;
    idle(app, "Connecting to Discord…");
    loop {
        if cfg(&app.state::<Settings>().0.locked()) != *c {
            return Ok(());
        }
        // Commands from shortcuts, the mute button and MQTT.
        let out: Vec<Value> = std::mem::take(&mut *OUTBOX.locked());
        for cmd in out {
            if v.ready {
                p.send(1, &cmd).map_err(|e| e.to_string())?;
            }
        }
        // Follow the mic's Mute button into Discord.
        let (sync, mic) = {
            let st = app.state::<Settings>();
            let s = st.0.locked();
            (
                s["discord"]["muteSync"] == true,
                crate::settings::my_mic(&s),
            )
        };
        let muted = app.state::<Vm>().last.locked()["strips"][mic]["mute"].as_bool();
        if sync
            && v.ready
            && muted.is_some()
            && mic_seen.is_some()
            && muted != mic_seen
            && muted != Some(v.mute)
        {
            p.send(1, &json!({ "cmd": "SET_VOICE_SETTINGS", "args": { "mute": muted }, "nonce": nonce() }))
                .map_err(|e| e.to_string())?;
        }
        mic_seen = muted;
        SPEAKING.store(v.friend_ducking(), Ordering::Relaxed);
        let avail = p
            .available()
            .map_err(|_| "Discord closed the connection".to_string())?;
        if avail < 8 {
            std::thread::sleep(Duration::from_millis(25));
            continue;
        }
        let (op, msg) = p.recv().map_err(|e| e.to_string())?;
        match op {
            2 => {
                return Err(format!(
                    "Discord ended the connection: {}",
                    msg["message"].as_str().unwrap_or("closed")
                ))
            }
            3 => {
                p.send(4, &msg).map_err(|e| e.to_string())?; // ping → pong
                continue;
            }
            1 => {}
            _ => continue,
        }
        let cmd = msg["cmd"].as_str().unwrap_or("");
        let evt = msg["evt"].as_str().unwrap_or("");
        let data = &msg["data"];
        match (cmd, evt) {
            ("DISPATCH", "READY") => {
                match access_token(app, c) {
                    Some(token) => p.send(1, &json!({ "cmd": "AUTHENTICATE", "args": { "access_token": token }, "nonce": nonce() })),
                    None => {
                        authorizing = true;
                        set_status(app, json!({ "on": true, "connected": true, "ready": false,
                            "message": "Allow Sleekmeeter in the Discord window that just opened" }));
                        p.send(1, &json!({ "cmd": "AUTHORIZE", "args": { "client_id": c.client_id, "scopes": SCOPES }, "nonce": nonce() }))
                    }
                }
                .map_err(|e| e.to_string())?;
            }
            ("AUTHORIZE", "ERROR") => {
                return Err(format!(
                    "Not allowed: {}",
                    data["message"].as_str().unwrap_or("Discord said no")
                ));
            }
            ("AUTHORIZE", _) => {
                let code = data["code"]
                    .as_str()
                    .ok_or("Discord didn't send a sign-in code")?;
                let t = token_request(&[
                    ("client_id", &c.client_id),
                    ("client_secret", &c.secret),
                    ("grant_type", "authorization_code"),
                    ("code", code),
                    ("redirect_uri", REDIRECT),
                ])?;
                store_token(app, &t);
                let token = t["access_token"]
                    .as_str()
                    .ok_or("No access token from Discord")?;
                p.send(1, &json!({ "cmd": "AUTHENTICATE", "args": { "access_token": token }, "nonce": nonce() }))
                    .map_err(|e| e.to_string())?;
            }
            ("AUTHENTICATE", "ERROR") => {
                clear_token(app);
                if authorizing {
                    return Err(data["message"].as_str().unwrap_or("Sign-in failed").into());
                }
                // An old token: ask again.
                authorizing = true;
                p.send(1, &json!({ "cmd": "AUTHORIZE", "args": { "client_id": c.client_id, "scopes": SCOPES }, "nonce": nonce() }))
                    .map_err(|e| e.to_string())?;
            }
            ("AUTHENTICATE", _) => {
                v.ready = true;
                v.user_id = data["user"]["id"].as_str().unwrap_or("").into();
                v.user = data["user"]["global_name"]
                    .as_str()
                    .or(data["user"]["username"].as_str())
                    .unwrap_or("")
                    .into();
                log_info!("Discord: connected");
                for (c2, args) in [
                    ("GET_VOICE_SETTINGS", json!({})),
                    ("GET_SELECTED_VOICE_CHANNEL", json!({})),
                ] {
                    p.send(1, &json!({ "cmd": c2, "args": args, "nonce": nonce() }))
                        .map_err(|e| e.to_string())?;
                }
                for e in ["VOICE_SETTINGS_UPDATE", "VOICE_CHANNEL_SELECT"] {
                    p.send(
                        1,
                        &json!({ "cmd": "SUBSCRIBE", "evt": e, "args": {}, "nonce": nonce() }),
                    )
                    .map_err(|e| e.to_string())?;
                }
                set_status(app, v.view("Connected"));
            }
            ("GET_VOICE_SETTINGS", _)
            | ("DISPATCH", "VOICE_SETTINGS_UPDATE")
            | ("SET_VOICE_SETTINGS", "") => {
                if let Some(m) = data["mute"].as_bool() {
                    v.mute = m;
                }
                if let Some(d) = data["deaf"].as_bool() {
                    v.deaf = d;
                }
                if v.mute || v.deaf {
                    v.self_speaking = false;
                }
                set_status(app, v.view("Connected"));
            }
            ("GET_SELECTED_VOICE_CHANNEL", _) | ("GET_CHANNEL", _) => {
                let id = data["id"].as_str().unwrap_or("").to_string();
                if cmd == "GET_SELECTED_VOICE_CHANNEL" || (!id.is_empty() && id == v.channel_id) {
                    switch_channel(&mut p, &mut v, &id)?;
                    v.channel = data["name"].as_str().unwrap_or("").into();
                    v.remember_states(&data["voice_states"]);
                    set_status(app, v.view("Connected"));
                }
            }
            ("DISPATCH", "VOICE_CHANNEL_SELECT") => {
                let id = data["channel_id"].as_str().unwrap_or("").to_string();
                switch_channel(&mut p, &mut v, &id)?;
                v.channel.clear();
                if !id.is_empty() {
                    p.send(1, &json!({ "cmd": "GET_CHANNEL", "args": { "channel_id": id }, "nonce": nonce() }))
                        .map_err(|e| e.to_string())?;
                }
                set_status(app, v.view("Connected"));
            }
            ("DISPATCH", "SPEAKING_START" | "SPEAKING_STOP")
                if v.update_speaking(data, evt == "SPEAKING_START") =>
            {
                SPEAKING.store(v.friend_ducking(), Ordering::Relaxed);
                set_status(app, v.view("Connected"));
            }
            ("DISPATCH", "VOICE_STATE_DELETE") if v.member_left(data) => {
                SPEAKING.store(v.friend_ducking(), Ordering::Relaxed);
                set_status(app, v.view("Connected"));
            }
            ("DISPATCH", "VOICE_STATE_CREATE") | ("DISPATCH", "VOICE_STATE_UPDATE") => {
                v.remember_states(&json!([data]));
                set_status(app, v.view("Connected"));
            }
            (_, "ERROR") => log_warn!(
                "Discord: {cmd}: {}",
                data["message"].as_str().unwrap_or("error")
            ),
            _ => {}
        }
    }
}

/// Follow speaking in a new voice channel (or none).
fn switch_channel(p: &mut pipe::Pipe, v: &mut Voice, id: &str) -> Result<(), String> {
    if v.channel_id == id {
        return Ok(());
    }
    let events = [
        "SPEAKING_START",
        "SPEAKING_STOP",
        "VOICE_STATE_CREATE",
        "VOICE_STATE_UPDATE",
        "VOICE_STATE_DELETE",
    ];
    if !v.channel_id.is_empty() {
        for e in events {
            p.send(1, &json!({ "cmd": "UNSUBSCRIBE", "evt": e, "args": { "channel_id": v.channel_id }, "nonce": nonce() }))
                .map_err(|e| e.to_string())?;
        }
    }
    v.channel_id = id.into();
    v.names.clear();
    v.speaking.clear();
    v.self_speaking = false;
    SPEAKING.store(false, Ordering::Relaxed);
    if !id.is_empty() {
        for e in events {
            p.send(1, &json!({ "cmd": "SUBSCRIBE", "evt": e, "args": { "channel_id": id }, "nonce": nonce() }))
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

pub fn spawn(app: AppHandle) {
    std::thread::spawn(move || {
        let mut wait;
        // The last error logged: the same one again (Discord still not running, every 10 s)
        // isn't logged, so it doesn't push everything else out of the log.
        let mut last_error = String::new();
        loop {
            let mut gen = crate::settings::generation();
            let c = cfg(&app.state::<Settings>().0.locked());
            if !c.on {
                SPEAKING.store(false, Ordering::Relaxed);
                OUTBOX.locked().clear();
                set_status(
                    &app,
                    json!({ "on": false, "connected": false, "message": "Off" }),
                );
                // Off: wait for a settings change (settings::wait_changed) instead of looking every second.
                crate::settings::wait_changed(&mut gen, Duration::from_secs(30));
                continue;
            }
            if c.client_id.is_empty() || c.secret.is_empty() {
                idle(
                    &app,
                    "Paste your Discord application's client ID and secret",
                );
                crate::settings::wait_changed(&mut gen, Duration::from_secs(30));
                continue;
            }
            match session(&app, &c) {
                Ok(()) => {
                    wait = Duration::from_secs(1);
                    last_error.clear();
                }
                Err(e) => {
                    if e != last_error {
                        log_info!("Discord: {e}");
                        last_error = e.clone();
                    }
                    idle(&app, &e);
                    wait = if e == "Discord isn't running" {
                        Duration::from_secs(10)
                    } else {
                        Duration::from_secs(15)
                    };
                }
            }
            // Wait, but notice a settings change straight away (woken by settings::changed).
            let until = Instant::now() + wait;
            loop {
                let left = until.saturating_duration_since(Instant::now());
                if left.is_zero() || cfg(&app.state::<Settings>().0.locked()) != c {
                    break;
                }
                crate::settings::wait_changed(&mut gen, left);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_speech_stays_visible_until_the_member_leaves_or_stops() {
        let mut voice = Voice {
            channel_id: "chat".into(),
            ..Voice::default()
        };
        let friend = json!({ "user_id": "friend", "channel_id": "chat" });
        voice.names.insert("friend".into(), "Alex".into());
        assert!(voice.update_speaking(&friend, true));
        voice
            .speaking
            .insert("friend".into(), Instant::now() - DUCKING_SPEECH_LIMIT);
        assert!(!voice.friend_ducking());
        assert_eq!(voice.view("Connected")["speaking"], json!(["Alex"]));
        assert!(!voice.member_left(&json!({ "user_id": "friend", "channel_id": "old" })));
        assert!(voice.member_left(&json!({ "user": { "id": "friend" } })));
        assert_eq!(voice.view("Connected")["speaking"], json!([]));
        assert!(voice.update_speaking(&friend, true));
        assert!(voice.update_speaking(&friend, false));
        assert_eq!(voice.view("Connected")["speaking"], json!([]));
    }

    #[test]
    fn own_speaking_updates_the_ui_without_entering_the_ducking_speakers() {
        let mut voice = Voice {
            user_id: "me".into(),
            channel_id: "chat".into(),
            ..Voice::default()
        };
        let own = json!({ "user_id": "me" });
        assert!(voice.update_speaking(&own, true));
        assert_eq!(voice.view("Connected")["selfSpeaking"], true);
        assert!(voice.speaking.is_empty());

        let friend = json!({ "user_id": "friend", "channel_id": "chat" });
        assert!(voice.update_speaking(&friend, true));
        assert!(voice.update_speaking(&own, false));
        assert_eq!(voice.view("Connected")["selfSpeaking"], false);
        assert!(voice.speaking.contains_key("friend"));

        voice.mute = true;
        assert!(!voice.update_speaking(&own, true));
        voice.mute = false;
        assert!(!voice.update_speaking(&json!({ "user_id": "me", "channel_id": "old" }), true));
    }
}
