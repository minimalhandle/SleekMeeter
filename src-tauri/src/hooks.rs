//! Tell other things what Sleekmeeter is doing: webhooks and MQTT.
//!
//! Events such as "you went live", "your mic is muted" or "Be right back is on" can be sent
//! as webhooks (an HTTP POST of JSON, or a message for a Discord channel webhook), and kept as
//! retained MQTT topics for Home Assistant, Node-RED or an on-air light. With Home Assistant
//! discovery, Home Assistant finds the sensors and switches by itself. MQTT can also accept
//! commands (mute the mic, Be right back, any shortcut action) once that's allowed.
//!
//! One worker thread does all of it: it watches the mixer state twice a second, sends what
//! changed, and keeps the MQTT connection alive. Webhooks are posted on their own threads so a
//! slow server never holds anything up.

use crate::LockExt;

use crate::{Settings, Vm};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager};

/// Events a webhook can be limited to (the UI offers these).
pub const EVENTS: &[&str] = &[
    "live-start",
    "live-end",
    "recording-start",
    "recording-end",
    "mic-muted",
    "mic-unmuted",
    "brb-on",
    "brb-off",
    "scene",
    "resume",
    "discord-voice",
    "test",
];

struct Msg {
    event: String,
    data: Value,
}

static TX: OnceLock<Mutex<Sender<Msg>>> = OnceLock::new();
static STATUS: Mutex<Option<Value>> = Mutex::new(None);
static LAST_HOOK: Mutex<Option<Value>> = Mutex::new(None);

/// Send an event to the webhooks and MQTT (if they're on). Never blocks.
pub fn fire(_app: &AppHandle, event: &str, data: Value) {
    if let Some(tx) = TX.get() {
        let _ = tx.locked().send(Msg {
            event: event.into(),
            data,
        });
    }
}

pub fn status() -> Value {
    json!({
        "mqtt": STATUS.locked().clone().unwrap_or_else(|| json!({ "connected": false, "message": "Off" })),
        "webhook": LAST_HOOK.locked().clone(),
        "events": EVENTS,
    })
}

fn set_status(connected: bool, message: &str) {
    *STATUS.locked() = Some(json!({ "connected": connected, "message": message }));
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

/// What the outside world can see, read from the mixer and the OBS link.
#[derive(Clone, PartialEq, Default, Debug)]
struct Seen {
    live: bool,
    recording: bool,
    mic_muted: Option<bool>,
    brb: bool,
    scene: String,
    discord_channel: String,
    discord_muted: bool,
    discord_deaf: bool,
}

fn mic_index(s: &Value) -> usize {
    crate::settings::my_mic(s)
}

fn observe(app: &AppHandle, scene: &str) -> Seen {
    let mic = mic_index(&app.state::<Settings>().0.locked());
    let snap = app.state::<Vm>().last.locked().clone();
    let obs = crate::obs::status();
    let d = crate::discord::status();
    Seen {
        live: obs["live"] == true,
        recording: obs["recording"] == true,
        mic_muted: (snap["connected"] == true)
            .then(|| snap["strips"][mic]["mute"].as_bool())
            .flatten(),
        brb: snap["brb"] == true,
        scene: scene.into(),
        discord_channel: d["channel"].as_str().unwrap_or_default().into(),
        discord_muted: d["mute"] == true,
        discord_deaf: d["deaf"] == true,
    }
}

/// Events for the differences between two observations.
fn changes(a: &Seen, b: &Seen) -> Vec<(&'static str, Value)> {
    let mut out = Vec::new();
    if a.live != b.live {
        out.push((if b.live { "live-start" } else { "live-end" }, json!({})));
    }
    if a.recording != b.recording {
        out.push((
            if b.recording { "recording-start" } else { "recording-end" },
            json!({}),
        ));
    }
    if let (Some(x), Some(y)) = (a.mic_muted, b.mic_muted) {
        if x != y {
            out.push((if y { "mic-muted" } else { "mic-unmuted" }, json!({})));
        }
    }
    if a.brb != b.brb {
        out.push((if b.brb { "brb-on" } else { "brb-off" }, json!({})));
    }
    if a.discord_channel != b.discord_channel {
        out.push((
            "discord-voice",
            json!({ "channel": b.discord_channel, "joined": !b.discord_channel.is_empty() }),
        ));
    }
    out
}

fn state_json(s: &Seen) -> Value {
    json!({
        "live": s.live, "recording": s.recording, "micMuted": s.mic_muted, "brb": s.brb,
        "scene": s.scene, "discord": { "channel": s.discord_channel, "mute": s.discord_muted, "deaf": s.discord_deaf },
    })
}

/* ---------------- webhooks ---------------- */

fn words(event: &str, data: &Value) -> String {
    match event {
        "live-start" => "🔴 Live now".into(),
        "live-end" => "⏹ Stream ended".into(),
        "recording-start" => "⏺ Recording started".into(),
        "recording-end" => "⏹ Recording stopped".into(),
        "mic-muted" => "🔇 Mic muted".into(),
        "mic-unmuted" => "🎙 Mic live".into(),
        "brb-on" => "☕ Be right back".into(),
        "brb-off" => "▶ Back live".into(),
        "scene" => format!("🎚 Scene: {}", data["name"].as_str().unwrap_or("")),
        "resume" => "💤 PC woke up; audio engine restarted".into(),
        "discord-voice" => match data["channel"].as_str() {
            Some(c) if !c.is_empty() => format!("🎧 Joined Discord voice: {c}"),
            _ => "🎧 Left Discord voice".into(),
        },
        "test" => "✅ Test from Sleekmeeter".into(),
        other => other.into(),
    }
}

/// The body a webhook gets: Sleekmeeter's JSON, or `{content}` for Discord channel webhooks.
fn body(format: &str, event: &str, data: &Value, state: &Value) -> Value {
    if format == "discord" {
        json!({ "content": words(event, data), "username": "Sleekmeeter" })
    } else {
        json!({ "event": event, "text": words(event, data), "at": now_ms(), "data": data, "state": state,
                "app": "Sleekmeeter", "version": env!("CARGO_PKG_VERSION") })
    }
}

pub fn wants(hook: &Value, event: &str) -> bool {
    if hook["on"] == false {
        return false;
    }
    match hook["events"].as_array() {
        Some(list) if !list.is_empty() => {
            event == "test" || list.iter().any(|e| e == "*" || e == event)
        }
        _ => true,
    }
}

fn valid_url(url: &str) -> bool {
    (url.starts_with("http://") || url.starts_with("https://")) && url.len() > 10 && !url.contains(' ')
}

fn post_hooks(hooks: &[Value], event: &str, data: &Value, state: &Value) {
    for hook in hooks.iter().filter(|h| wants(h, event)) {
        let url = hook["url"].as_str().unwrap_or("").trim().to_string();
        if !valid_url(&url) {
            continue;
        }
        let payload = body(hook["format"].as_str().unwrap_or("json"), event, data, state);
        let event = event.to_string();
        std::thread::spawn(move || {
            let agent = ureq::AgentBuilder::new()
                .timeout(Duration::from_secs(5))
                .user_agent(concat!("Sleekmeeter/", env!("CARGO_PKG_VERSION")))
                .build();
            let result = agent.post(&url).set("Content-Type", "application/json").send_string(&payload.to_string());
            let (ok, message) = match result {
                Ok(r) => (true, format!("{} {}", r.status(), r.status_text())),
                Err(ureq::Error::Status(code, r)) => (false, format!("{code} {}", r.status_text())),
                Err(e) => (false, e.to_string()),
            };
            if !ok {
                log_warn!("Webhook for {event} failed: {message}");
            }
            *LAST_HOOK.locked() = Some(json!({ "event": event, "ok": ok, "message": message, "at": now_ms() }));
        });
    }
}

/* ---------------- MQTT 3.1.1, just what's needed ---------------- */

#[derive(Clone, PartialEq)]
struct MqttCfg {
    on: bool,
    host: String,
    port: u16,
    user: String,
    password: String,
    prefix: String,
    discovery: bool,
    commands: bool,
}

fn mqtt_cfg(s: &Value) -> MqttCfg {
    let h = &s["hooks"];
    let m = &h["mqtt"];
    let cleaned: String = m["prefix"]
        .as_str()
        .unwrap_or("sleekmeeter")
        .chars()
        .filter(|c| !matches!(c, '#' | '+'))
        .collect();
    let prefix = cleaned.trim().trim_matches('/').to_string();
    MqttCfg {
        on: h["on"] == true && m["on"] == true && !m["host"].as_str().unwrap_or("").trim().is_empty(),
        host: m["host"].as_str().unwrap_or("").trim().into(),
        port: m["port"].as_u64().unwrap_or(1883).clamp(1, 65535) as u16,
        user: m["user"].as_str().unwrap_or("").into(),
        password: m["password"].as_str().unwrap_or("").into(),
        prefix: if prefix.is_empty() { "sleekmeeter".into() } else { prefix },
        discovery: m["discovery"] != false,
        commands: m["commands"] == true,
    }
}

fn varint(mut n: usize, out: &mut Vec<u8>) {
    loop {
        let mut b = (n % 128) as u8;
        n /= 128;
        if n > 0 {
            b |= 0x80;
        }
        out.push(b);
        if n == 0 {
            break;
        }
    }
}

fn mstr(s: &str, out: &mut Vec<u8>) {
    let b = s.as_bytes();
    out.extend_from_slice(&(b.len().min(65535) as u16).to_be_bytes());
    out.extend_from_slice(&b[..b.len().min(65535)]);
}

fn packet(kind: u8, body: &[u8]) -> Vec<u8> {
    let mut p = vec![kind];
    varint(body.len(), &mut p);
    p.extend_from_slice(body);
    p
}

fn connect_packet(c: &MqttCfg, client: &str) -> Vec<u8> {
    let mut b = Vec::new();
    mstr("MQTT", &mut b);
    b.push(4);
    let mut flags = 0x02 | 0x04 | 0x20; // clean session, will, will retained
    if !c.user.is_empty() {
        flags |= 0x80;
        if !c.password.is_empty() {
            flags |= 0x40;
        }
    }
    b.push(flags);
    b.extend_from_slice(&30u16.to_be_bytes());
    mstr(client, &mut b);
    mstr(&format!("{}/status", c.prefix), &mut b);
    mstr("offline", &mut b);
    if !c.user.is_empty() {
        mstr(&c.user, &mut b);
        if !c.password.is_empty() {
            mstr(&c.password, &mut b);
        }
    }
    packet(0x10, &b)
}

fn publish_packet(topic: &str, payload: &str, retain: bool) -> Vec<u8> {
    let mut b = Vec::new();
    mstr(topic, &mut b);
    b.extend_from_slice(payload.as_bytes());
    packet(0x30 | retain as u8, &b)
}

fn subscribe_packet(id: u16, topic: &str) -> Vec<u8> {
    let mut b = id.to_be_bytes().to_vec();
    mstr(topic, &mut b);
    b.push(0);
    packet(0x82, &b)
}

/// Take one whole packet off the front of `buf`: (first byte, body).
fn take_packet(buf: &mut Vec<u8>) -> Option<(u8, Vec<u8>)> {
    let (mut len, mut mult, mut i) = (0usize, 1usize, 1usize);
    loop {
        let b = *buf.get(i)?;
        len += (b & 0x7f) as usize * mult;
        mult *= 128;
        i += 1;
        if b & 0x80 == 0 {
            break;
        }
        if i > 4 {
            buf.clear();
            return None;
        }
    }
    if buf.len() < i + len {
        return None;
    }
    let kind = buf[0];
    let body = buf[i..i + len].to_vec();
    buf.drain(..i + len);
    Some((kind, body))
}

/// Topic and payload of an incoming PUBLISH.
fn parse_publish(kind: u8, body: &[u8]) -> Option<(String, String)> {
    let tl = u16::from_be_bytes([*body.first()?, *body.get(1)?]) as usize;
    let topic = String::from_utf8_lossy(body.get(2..2 + tl)?).into_owned();
    let mut at = 2 + tl;
    if (kind >> 1) & 0x03 > 0 {
        at += 2; // packet id for QoS 1 and 2
    }
    Some((topic, String::from_utf8_lossy(body.get(at..)?).into_owned()))
}

struct Mqtt {
    cfg: MqttCfg,
    sock: TcpStream,
    buf: Vec<u8>,
    last_send: Instant,
}

impl Mqtt {
    fn open(c: &MqttCfg) -> Result<Mqtt, String> {
        use std::net::ToSocketAddrs;
        let addr = (c.host.as_str(), c.port)
            .to_socket_addrs()
            .map_err(|e| format!("Couldn't find {}: {e}", c.host))?
            .next()
            .ok_or_else(|| format!("Couldn't find {}", c.host))?;
        let mut sock = TcpStream::connect_timeout(&addr, Duration::from_secs(4))
            .map_err(|e| format!("Couldn't reach {}:{}: {e}", c.host, c.port))?;
        sock.set_read_timeout(Some(Duration::from_secs(4))).ok();
        let client = format!("sleekmeeter-{}", std::process::id());
        sock.write_all(&connect_packet(c, &client)).map_err(|e| e.to_string())?;
        let mut ack = [0u8; 4];
        sock.read_exact(&mut ack).map_err(|e| format!("No answer from the broker: {e}"))?;
        if ack[0] != 0x20 {
            return Err("That doesn't look like an MQTT broker".into());
        }
        match ack[3] {
            0 => {}
            4 | 5 => return Err("The broker refused the user name or password".into()),
            n => return Err(format!("The broker refused the connection (code {n})")),
        }
        sock.set_read_timeout(Some(Duration::from_millis(30))).ok();
        let mut m = Mqtt { cfg: c.clone(), sock, buf: Vec::new(), last_send: Instant::now() };
        m.send(&publish_packet(&format!("{}/status", c.prefix), "online", true))?;
        if c.commands {
            m.send(&subscribe_packet(1, &format!("{}/set/#", c.prefix)))?;
        }
        Ok(m)
    }

    fn send(&mut self, p: &[u8]) -> Result<(), String> {
        self.last_send = Instant::now();
        self.sock.write_all(p).map_err(|e| e.to_string())
    }

    fn put(&mut self, topic: &str, payload: &str, retain: bool) -> Result<(), String> {
        let t = format!("{}/{topic}", self.cfg.prefix);
        self.send(&publish_packet(&t, payload, retain))
    }

    /// Read what arrived: commands as (topic below "set/", payload).
    fn service(&mut self) -> Result<Vec<(String, String)>, String> {
        let mut chunk = [0u8; 2048];
        match self.sock.read(&mut chunk) {
            Ok(0) => return Err("The broker closed the connection".into()),
            Ok(n) => self.buf.extend_from_slice(&chunk[..n]),
            Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
            Err(e) => return Err(e.to_string()),
        }
        if self.buf.len() > 256 * 1024 {
            self.buf.clear();
        }
        let mut cmds = Vec::new();
        let set = format!("{}/set/", self.cfg.prefix);
        while let Some((kind, body)) = take_packet(&mut self.buf) {
            if kind >> 4 == 3 {
                if let Some((topic, payload)) = parse_publish(kind, &body) {
                    if let Some(rest) = topic.strip_prefix(&set) {
                        cmds.push((rest.to_string(), payload));
                    }
                }
            }
        }
        if self.last_send.elapsed() > Duration::from_secs(20) {
            self.send(&[0xC0, 0x00])?;
        }
        Ok(cmds)
    }

    fn state(&mut self, s: &Seen) -> Result<(), String> {
        let on = |b: bool| if b { "ON" } else { "OFF" };
        self.put("live", on(s.live), true)?;
        self.put("recording", on(s.recording), true)?;
        if let Some(m) = s.mic_muted {
            self.put("mic/muted", on(m), true)?;
        }
        self.put("brb", on(s.brb), true)?;
        self.put("scene", &s.scene, true)?;
        self.put("discord/channel", &s.discord_channel, true)?;
        self.put("discord/muted", on(s.discord_muted), true)?;
        self.put("discord/deafened", on(s.discord_deaf), true)?;
        self.put("state", &state_json(s).to_string(), true)
    }

    /// Home Assistant MQTT discovery: sensors, and switches when commands are allowed.
    fn discovery(&mut self) -> Result<(), String> {
        let p = self.cfg.prefix.clone();
        let device = json!({ "identifiers": [format!("sleekmeeter_{p}")], "name": "Sleekmeeter",
                             "manufacturer": "Sleekmeeter", "sw_version": env!("CARGO_PKG_VERSION") });
        let avail = format!("{p}/status");
        let mut items: Vec<(&str, &str, &str, &str, Option<&str>)> = vec![
            ("binary_sensor", "live", "Live", "live", None),
            ("binary_sensor", "recording", "Recording", "recording", None),
            ("binary_sensor", "discord_muted", "Discord muted", "discord/muted", None),
            ("binary_sensor", "discord_deafened", "Discord deafened", "discord/deafened", None),
            ("sensor", "scene", "Scene", "scene", None),
            ("sensor", "discord_channel", "Discord voice channel", "discord/channel", None),
        ];
        if self.cfg.commands {
            items.push(("switch", "mic_muted", "Mic muted", "mic/muted", Some("mic/muted")));
            items.push(("switch", "brb", "Be right back", "brb", Some("brb")));
        } else {
            items.push(("binary_sensor", "mic_muted", "Mic muted", "mic/muted", None));
            items.push(("binary_sensor", "brb", "Be right back", "brb", None));
        }
        for (kind, id, name, topic, cmd) in items {
            let mut c = json!({ "name": name, "unique_id": format!("sleekmeeter_{p}_{id}"),
                                "state_topic": format!("{p}/{topic}"), "availability_topic": avail, "device": device });
            if kind != "sensor" {
                c["payload_on"] = json!("ON");
                c["payload_off"] = json!("OFF");
            }
            if let Some(cmd) = cmd {
                c["command_topic"] = json!(format!("{p}/set/{cmd}"));
            }
            let topic = format!("homeassistant/{kind}/sleekmeeter_{}/{id}/config", p.replace('/', "_"));
            self.send(&publish_packet(&topic, &c.to_string(), true))?;
        }
        Ok(())
    }
}

/// Carry out an MQTT command: "mic/muted" ON|OFF, "brb" ON|OFF, "action" {action, target}.
fn command(app: &AppHandle, topic: &str, payload: &str) -> Result<(), String> {
    let want = matches!(payload.trim().to_ascii_uppercase().as_str(), "ON" | "1" | "TRUE");
    match topic {
        "mic/muted" => {
            let s = app.state::<Settings>().0.locked().clone();
            let i = mic_index(&s);
            let api = app.state::<Vm>().api.clone().ok_or("Voicemeeter isn't running")?;
            let key = format!("Strip[{i}]");
            if api.get_bool(&format!("{key}.Mute")) != want {
                crate::fades::toggle_mute(app, &api, &key)?;
            }
            Ok(())
        }
        "brb" => {
            if crate::brb::is_on(app) != want {
                crate::brb::toggle(app)?;
            }
            Ok(())
        }
        "action" => {
            let v: Value = serde_json::from_str(payload).map_err(|_| "Send JSON like {\"action\":\"scene\",\"target\":\"Gaming\"}")?;
            crate::actions::perform(
                app,
                v["action"].as_str().unwrap_or(""),
                v["target"].as_str().unwrap_or(""),
            )
        }
        other => Err(format!("Unknown MQTT command {other}")),
    }
}

pub fn spawn(app: AppHandle) {
    let (tx, rx): (Sender<Msg>, Receiver<Msg>) = channel();
    let _ = TX.set(Mutex::new(tx));
    std::thread::spawn(move || {
        let mut seen: Option<Seen> = None;
        let mut scene = String::new();
        let mut mqtt: Option<Mqtt> = None;
        let mut want: Option<MqttCfg> = None;
        let mut retry_at = Instant::now();
        let mut last_look = Instant::now();
        loop {
            // Taken before the settings are read, so a change made meanwhile still wakes us.
            let mut gen = crate::settings::generation();
            let s = app.state::<Settings>().0.locked().clone();
            let on = s["hooks"]["on"] == true;
            let cfg = mqtt_cfg(&s);
            if want.as_ref() != Some(&cfg) {
                if let Some(mut m) = mqtt.take() {
                    let _ = m.put("status", "offline", true);
                    let _ = m.send(&[0xE0, 0x00]);
                }
                want = Some(cfg.clone());
                retry_at = Instant::now();
                if !cfg.on {
                    set_status(false, "Off");
                }
            }
            if cfg.on && mqtt.is_none() && Instant::now() >= retry_at {
                match Mqtt::open(&cfg) {
                    Ok(mut m) => {
                        log_info!("MQTT: connected to {}:{}", cfg.host, cfg.port);
                        set_status(true, &format!("Connected to {}", cfg.host));
                        let ok = (!cfg.discovery || m.discovery().is_ok())
                            && seen.as_ref().map(|x| m.state(x).is_ok()).unwrap_or(true);
                        if ok {
                            mqtt = Some(m);
                        }
                    }
                    Err(e) => {
                        set_status(false, &e);
                        retry_at = Instant::now() + Duration::from_secs(15);
                    }
                }
            }
            // Webhooks and MQTT both off: nobody to tell. Drop what was sent (keeping the scene
            // name), forget what was seen so switching on doesn't report old changes, and wait
            // for a settings change instead of looking 4 times a second.
            if !on && !cfg.on && mqtt.is_none() {
                while let Ok(m) = rx.try_recv() {
                    if m.event == "scene" {
                        scene = m.data["name"].as_str().unwrap_or("").into();
                    }
                }
                seen = None;
                crate::settings::wait_changed(&mut gen, Duration::from_secs(30));
                continue;
            }
            // Events sent by other parts (a scene loaded, the PC woke up, a test).
            let mut events: Vec<(String, Value)> = Vec::new();
            match rx.recv_timeout(Duration::from_millis(if mqtt.is_some() { 60 } else { 250 })) {
                Ok(m) => {
                    if m.event == "scene" {
                        scene = m.data["name"].as_str().unwrap_or("").into();
                    }
                    events.push((m.event, m.data));
                    while let Ok(m) = rx.try_recv() {
                        events.push((m.event, m.data));
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
                Err(_) => {}
            }
            if last_look.elapsed() >= Duration::from_millis(500) || !events.is_empty() {
                last_look = Instant::now();
                let now = observe(&app, &scene);
                if let Some(prev) = &seen {
                    for (e, d) in changes(prev, &now) {
                        events.push((e.into(), d));
                    }
                }
                let differs = seen.as_ref() != Some(&now);
                seen = Some(now);
                if differs {
                    if let (Some(m), Some(st)) = (mqtt.as_mut(), seen.as_ref()) {
                        if let Err(e) = m.state(st) {
                            log_warn!("MQTT: {e}");
                            set_status(false, &e);
                            mqtt = None;
                            retry_at = Instant::now() + Duration::from_secs(5);
                        }
                    }
                }
            }
            if !events.is_empty() {
                let state = seen.as_ref().map(state_json).unwrap_or(Value::Null);
                if on {
                    let hooks = s["hooks"]["webhooks"].as_array().cloned().unwrap_or_default();
                    for (e, d) in &events {
                        post_hooks(&hooks, e, d, &state);
                    }
                }
                if let Some(m) = mqtt.as_mut() {
                    for (e, d) in &events {
                        let msg = json!({ "event": e, "text": words(e, d), "data": d, "at": now_ms() });
                        if let Err(err) = m.put("event", &msg.to_string(), false) {
                            set_status(false, &err);
                            mqtt = None;
                            retry_at = Instant::now() + Duration::from_secs(5);
                            break;
                        }
                    }
                }
            }
            if let Some(m) = mqtt.as_mut() {
                match m.service() {
                    Ok(cmds) => {
                        for (topic, payload) in cmds {
                            if !m.cfg.commands {
                                continue;
                            }
                            log_info!("MQTT command: {topic} = {payload}");
                            if let Err(e) = command(&app, &topic, &payload) {
                                log_warn!("MQTT command {topic}: {e}");
                            }
                        }
                    }
                    Err(e) => {
                        log_warn!("MQTT: {e}");
                        set_status(false, &e);
                        mqtt = None;
                        retry_at = Instant::now() + Duration::from_secs(5);
                    }
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packets_round_trip() {
        let mut v = Vec::new();
        varint(321, &mut v);
        assert_eq!(v, vec![0xC1, 0x02]);
        let mut buf = publish_packet("a/b", "ON", true);
        buf.extend_from_slice(&[0xD0, 0x00]);
        let (kind, body) = take_packet(&mut buf).unwrap();
        assert_eq!(kind, 0x31);
        assert_eq!(parse_publish(kind, &body).unwrap(), ("a/b".into(), "ON".into()));
        assert_eq!(take_packet(&mut buf).unwrap().0, 0xD0);
        assert!(take_packet(&mut buf).is_none());
        let mut half = publish_packet("x", "yz", false);
        half.pop();
        assert!(take_packet(&mut half).is_none());
    }

    #[test]
    fn changes_become_events() {
        let a = Seen { mic_muted: Some(false), ..Default::default() };
        let b = Seen { live: true, mic_muted: Some(true), brb: true, ..Default::default() };
        let names: Vec<&str> = changes(&a, &b).into_iter().map(|(e, _)| e).collect();
        assert_eq!(names, vec!["live-start", "mic-muted", "brb-on"]);
        // Unknown mic state (Voicemeeter off) is no change.
        let c = Seen { mic_muted: None, ..a.clone() };
        assert!(changes(&a, &c).is_empty());
    }

    #[test]
    fn hooks_filter_events_and_formats() {
        assert!(wants(&json!({ "url": "x" }), "mic-muted"));
        assert!(!wants(&json!({ "on": false }), "mic-muted"));
        assert!(wants(&json!({ "events": ["live-start"] }), "live-start"));
        assert!(!wants(&json!({ "events": ["live-start"] }), "brb-on"));
        assert!(wants(&json!({ "events": ["live-start"] }), "test"));
        assert_eq!(body("discord", "brb-on", &json!({}), &json!({}))["content"], "☕ Be right back");
        assert!(valid_url("https://example.com/hook"));
        assert!(!valid_url("file:///c:/x"));
        let c = mqtt_cfg(&json!({ "hooks": { "on": true, "mqtt": { "on": true, "host": "h", "prefix": "/a/#/" } } }));
        assert_eq!(c.prefix, "a");
    }
}
