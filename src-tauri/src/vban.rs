//! VBAN: Voicemeeter's audio over the network.
//!
//! Reads and changes Voicemeeter's incoming and outgoing VBAN streams through the Remote API
//! (`vban.Enable`, `vban.instream[i].on`, `vban.outstream[i].ip`…), so they can be set up from
//! Sleekmeeter instead of Voicemeeter's VBAN window. It can also send VBAN-Text: Voicemeeter
//! script lines such as `Strip[0].Mute = 1;` to the Voicemeeter on another PC, which is how a
//! dual-PC streaming setup controls the stream PC from the gaming PC.

use crate::Vm;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicU32, Ordering};
use tauri::{AppHandle, Manager};

/// Voicemeeter has up to 8 streams each way (fewer on older versions).
const MAX_STREAMS: usize = 8;
const NUM_FIELDS: &[&str] = &["on", "port", "sr", "channel", "bit", "quality", "route"];
const TEXT_FIELDS: &[&str] = &["name", "ip"];

static FRAME: AtomicU32 = AtomicU32::new(0);

fn streams(api: &crate::vm::Api, dir: &str) -> Vec<Value> {
    (0..MAX_STREAMS)
        .map_while(|i| {
            let p = |k: &str| format!("vban.{dir}stream[{i}].{k}");
            let on = api.get_float(&p("on"))?;
            let mut s = json!({ "i": i, "on": on != 0.0 });
            for f in NUM_FIELDS.iter().skip(1) {
                s[*f] = json!(api.get_float(&p(f)).map(|v| v.round() as i64));
            }
            for f in TEXT_FIELDS {
                s[*f] = json!(api.get_string(&p(f)).unwrap_or_default());
            }
            Some(s)
        })
        .collect()
}

/// Everything about VBAN, or `available: false` when this Voicemeeter can't report it.
pub fn get(app: &AppHandle) -> Result<Value, String> {
    let api = app.state::<Vm>().api.clone().ok_or("Voicemeeter isn't running")?;
    let enabled = api.get_float("vban.Enable");
    let ins = streams(&api, "in");
    let outs = streams(&api, "out");
    Ok(json!({
        "available": enabled.is_some() && !(ins.is_empty() && outs.is_empty()),
        "enabled": enabled.map(|v| v != 0.0).unwrap_or(false),
        "instreams": ins,
        "outstreams": outs,
    }))
}

/// "vban.outstream[2].ip" → Some(("out", 2, "ip")). Anything else is refused.
fn parse_key(key: &str) -> Option<(&str, usize, &str)> {
    let rest = key.strip_prefix("vban.")?;
    let (dir, rest) = if let Some(r) = rest.strip_prefix("instream[") {
        ("in", r)
    } else {
        ("out", rest.strip_prefix("outstream[")?)
    };
    let (n, field) = rest.split_once("].")?;
    let n: usize = n.parse().ok()?;
    (n < MAX_STREAMS && (NUM_FIELDS.contains(&field) || TEXT_FIELDS.contains(&field)))
        .then_some((dir, n, field))
}

fn valid_value(field: &str, v: &Value) -> Result<(), String> {
    let num = |lo: f64, hi: f64| match v.as_f64() {
        Some(x) if (lo..=hi).contains(&x) => Ok(()),
        _ => Err(format!("{field} must be between {lo} and {hi}")),
    };
    match field {
        "on" => num(0.0, 1.0),
        "port" => num(1024.0, 65535.0),
        "sr" => match v.as_f64().map(|x| x as u32) {
            Some(11025 | 16000 | 22050 | 24000 | 32000 | 44100 | 48000 | 64000 | 88200 | 96000) => Ok(()),
            _ => Err("Choose a sample rate like 48000".into()),
        },
        "channel" => num(1.0, 8.0),
        "bit" => num(1.0, 2.0),
        "quality" => num(0.0, 4.0),
        "route" => num(0.0, 8.0),
        "name" => match v.as_str() {
            Some(s) if !s.is_empty() && s.len() <= 16 && s.is_ascii() => Ok(()),
            _ => Err("A stream name is 1 to 16 plain letters, digits or symbols".into()),
        },
        "ip" => match v.as_str() {
            Some(s) if s.parse::<std::net::Ipv4Addr>().is_ok() => Ok(()),
            _ => Err("Type an address like 192.168.1.20".into()),
        },
        _ => Err("Unknown VBAN setting".into()),
    }
}

pub fn set(app: &AppHandle, key: &str, value: &Value) -> Result<(), String> {
    let api = app.state::<Vm>().api.clone().ok_or("Voicemeeter isn't running")?;
    if key == "vban.Enable" {
        let on = value.as_bool().or(value.as_f64().map(|x| x != 0.0)).ok_or("on or off")?;
        return api.set_float(key, on as u8 as f32);
    }
    let (_, _, field) = parse_key(key).ok_or("That isn't a VBAN setting")?;
    valid_value(field, value)?;
    if TEXT_FIELDS.contains(&field) {
        api.set_string(key, value.as_str().unwrap_or_default())
    } else {
        api.set_float(key, value.as_f64().unwrap_or(0.0) as f32)
    }
}

/// A VBAN-Text packet: the 28-byte VBAN header, then the text (UTF-8).
fn text_packet(stream: &str, text: &str, frame: u32) -> Vec<u8> {
    let mut p = Vec::with_capacity(28 + text.len());
    p.extend_from_slice(b"VBAN");
    p.push(0x40); // sub-protocol: text, at the first (lowest) bit rate index
    p.push(0); // samples per frame: unused for text
    p.push(0); // channel ident 0
    p.push(0x10); // UTF-8
    let mut name = [0u8; 16];
    for (i, b) in stream.bytes().take(16).enumerate() {
        name[i] = b;
    }
    p.extend_from_slice(&name);
    p.extend_from_slice(&frame.to_le_bytes());
    p.extend_from_slice(text.as_bytes());
    p
}

/// Send Voicemeeter script text to another PC's Voicemeeter (its incoming text stream).
pub fn send_text(ip: &str, port: u16, stream: &str, text: &str) -> Result<(), String> {
    let addr: std::net::Ipv4Addr = ip.trim().parse().map_err(|_| "Type an address like 192.168.1.20")?;
    if text.trim().is_empty() {
        return Err("Type a command to send, like Strip[0].Mute = 1;".into());
    }
    if text.len() > 1400 {
        return Err("That command is too long for one VBAN packet".into());
    }
    let stream = if stream.trim().is_empty() { "Command1" } else { stream.trim() };
    let sock = std::net::UdpSocket::bind("0.0.0.0:0").map_err(|e| e.to_string())?;
    let packet = text_packet(stream, text, FRAME.fetch_add(1, Ordering::Relaxed));
    sock.send_to(&packet, (addr, if port == 0 { 6980 } else { port }))
        .map_err(|e| format!("Couldn't send to {ip}: {e}"))?;
    log_info!("VBAN: sent a command to {ip}");
    Ok(())
}

/// Run a saved command by name (settings.vban.commands [{name, remote, text}], remotes
/// [{name, ip, port, stream}]): the shortcut, Stream Deck and MQTT action "vban".
pub fn run_saved(s: &Value, name: &str) -> Result<(), String> {
    let v = &s["vban"];
    let cmd = v["commands"]
        .as_array()
        .and_then(|l| l.iter().find(|c| c["name"] == name))
        .ok_or_else(|| format!("No VBAN command called {name}"))?;
    let remote_name = cmd["remote"].as_str().unwrap_or("");
    let remotes = v["remotes"].as_array().cloned().unwrap_or_default();
    let remote = remotes
        .iter()
        .find(|r| r["name"] == remote_name)
        .or(remotes.first())
        .ok_or("Add the other PC under VBAN → Control another PC first")?;
    send_text(
        remote["ip"].as_str().unwrap_or(""),
        remote["port"].as_u64().unwrap_or(6980) as u16,
        remote["stream"].as_str().unwrap_or("Command1"),
        cmd["text"].as_str().unwrap_or(""),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_vban_stream_settings_are_accepted() {
        assert_eq!(parse_key("vban.outstream[2].ip"), Some(("out", 2, "ip")));
        assert_eq!(parse_key("vban.instream[0].on"), Some(("in", 0, "on")));
        assert_eq!(parse_key("vban.instream[9].on"), None);
        assert_eq!(parse_key("vban.outstream[1].evil"), None);
        assert_eq!(parse_key("Strip[0].Mute"), None);
        assert!(valid_value("ip", &json!("192.168.1.20")).is_ok());
        assert!(valid_value("ip", &json!("pc.local")).is_err());
        assert!(valid_value("sr", &json!(48000)).is_ok());
        assert!(valid_value("sr", &json!(47000)).is_err());
        assert!(valid_value("name", &json!("Stream1")).is_ok());
        assert!(valid_value("name", &json!("a name that is far too long")).is_err());
    }

    #[test]
    fn text_packets_have_the_vban_header() {
        let p = text_packet("Command1", "Strip[0].Mute = 1;", 7);
        assert_eq!(&p[..4], b"VBAN");
        assert_eq!(p[4], 0x40);
        assert_eq!(&p[8..16], b"Command1");
        assert_eq!(p[16], 0);
        assert_eq!(u32::from_le_bytes([p[24], p[25], p[26], p[27]]), 7);
        assert_eq!(&p[28..], b"Strip[0].Mute = 1;");
    }

    #[test]
    fn saved_commands_find_their_pc() {
        let s = json!({ "vban": { "remotes": [], "commands": [{ "name": "Mute", "text": "x" }] } });
        assert!(run_saved(&s, "Mute").unwrap_err().contains("Add the other PC"));
        assert!(run_saved(&s, "Nope").is_err());
    }
}
