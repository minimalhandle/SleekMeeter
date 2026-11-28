//! Spectrum analyzer: what frequencies a channel is made of, live.
//!
//! Listens to one Windows device the same way instant replay does: one of Voicemeeter's
//! outputs ("Voicemeeter Out B2"), a mic, or any playback device (through Windows loopback,
//! so A1 on your headphones works too). A 4096-point FFT runs about 30 times a second and the
//! window gets 1/12-octave bands from 20 Hz to 20 kHz. It only runs while the analyzer is open,
//! and stops by itself if the window stops asking for it.

use crate::LockExt;

use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

const N: usize = 4096;
const BANDS: usize = 120;
const LOW_HZ: f32 = 20.0;
const HIGH_HZ: f32 = 20_000.0;
/// Stop when the window hasn't asked for more in this long (closed, crashed, hidden).
const KEEPALIVE: Duration = Duration::from_secs(6);

static RUN: AtomicU64 = AtomicU64::new(0);
static ALIVE: Mutex<Option<Instant>> = Mutex::new(None);
static RUNNING: AtomicBool = AtomicBool::new(false);

/* ---------------- FFT ---------------- */

/// In-place iterative radix-2 FFT. `re` and `im` have a power-of-two length.
pub fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = -2.0 * std::f32::consts::PI / len as f32;
        let (wr, wi) = (ang.cos(), ang.sin());
        for start in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1.0f32, 0.0f32);
            for k in 0..len / 2 {
                let (a, b) = (start + k, start + k + len / 2);
                let tr = re[b] * cr - im[b] * ci;
                let ti = re[b] * ci + im[b] * cr;
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
                let next = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = next;
            }
        }
        len <<= 1;
    }
}

/// Band edges in Hz, log-spaced.
fn edges() -> Vec<f32> {
    let ratio = (HIGH_HZ / LOW_HZ).powf(1.0 / BANDS as f32);
    (0..=BANDS).map(|i| LOW_HZ * ratio.powi(i as i32)).collect()
}

/// dBFS per band from the newest N samples (a full-scale sine reads about 0 dB).
pub fn analyse(samples: &[f32], rate: u32, edges: &[f32]) -> Vec<f32> {
    let mut re = vec![0f32; N];
    let mut im = vec![0f32; N];
    let mut wsum = 0f32;
    let start = samples.len().saturating_sub(N);
    for (i, s) in samples[start..].iter().enumerate() {
        let w = 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / (N - 1) as f32).cos();
        re[i] = s * w;
        wsum += w;
    }
    fft(&mut re, &mut im);
    let bin_hz = rate as f32 / N as f32;
    let mag = |k: usize| -> f32 {
        let k = k.min(N / 2);
        (re[k] * re[k] + im[k] * im[k]).sqrt() * 2.0 / wsum.max(1.0)
    };
    edges
        .windows(2)
        .map(|e| {
            let (lo, hi) = (e[0] / bin_hz, e[1] / bin_hz);
            let m = if hi - lo < 1.0 {
                // Narrower than a bin (the bass): interpolate between the two nearest bins.
                let c = (lo + hi) / 2.0;
                let k = c.floor() as usize;
                let t = c - k as f32;
                mag(k) * (1.0 - t) + mag(k + 1) * t
            } else {
                (lo.ceil() as usize..=hi.floor() as usize).map(mag).fold(0.0, f32::max)
            };
            (20.0 * m.max(1e-7).log10()).max(-120.0)
        })
        .collect()
}

/* ---------------- devices ---------------- */

/// Devices to listen to: [{id, name, kind: "output" | "input" | "loopback"}].
pub fn sources() -> Vec<Value> {
    #[cfg(windows)]
    {
        use rodio::cpal::traits::{DeviceTrait, HostTrait};
        let host = rodio::cpal::default_host();
        let mut out = Vec::new();
        let mut inputs: Vec<String> = host
            .input_devices()
            .map(|l| l.filter_map(|d| d.name().ok()).collect())
            .unwrap_or_default();
        // Voicemeeter's own outputs first: they're the buses.
        inputs.sort_by_key(|n| !n.to_lowercase().contains("voicemeeter"));
        for n in inputs {
            let vm = n.to_lowercase().contains("voicemeeter");
            out.push(json!({ "id": format!("in:{n}"), "name": n, "kind": if vm { "output" } else { "input" } }));
        }
        if let Ok(list) = host.output_devices() {
            for d in list {
                if let Ok(n) = d.name() {
                    if !n.to_lowercase().contains("voicemeeter") {
                        out.push(json!({ "id": format!("loop:{n}"), "name": n, "kind": "loopback" }));
                    }
                }
            }
        }
        out
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

pub fn keepalive() {
    *ALIVE.locked() = Some(Instant::now());
}

pub fn stop() {
    RUN.fetch_add(1, Ordering::SeqCst);
}

pub fn running() -> bool {
    RUNNING.load(Ordering::Relaxed)
}

/// Start listening to `source` (an id from `sources`). Replaces anything already running.
pub fn start(app: AppHandle, source: String) -> Result<(), String> {
    let gen = RUN.fetch_add(1, Ordering::SeqCst) + 1;
    keepalive();
    let (tx, rx) = std::sync::mpsc::channel::<Result<(), String>>();
    std::thread::spawn(move || {
        #[cfg(windows)]
        {
            match imp::open(&source) {
                Ok((stream, buf, rate)) => {
                    let _ = tx.send(Ok(()));
                    RUNNING.store(true, Ordering::Relaxed);
                    run(&app, gen, &buf, rate);
                    drop(stream);
                    if RUN.load(Ordering::SeqCst) == gen {
                        RUNNING.store(false, Ordering::Relaxed);
                    }
                }
                Err(e) => {
                    let _ = tx.send(Err(e));
                }
            }
        }
        #[cfg(not(windows))]
        {
            let _ = (&app, gen, &source);
            let _ = tx.send(Err("Only on Windows".into()));
        }
    });
    rx.recv_timeout(Duration::from_secs(5))
        .unwrap_or_else(|_| Err("The device didn't answer".into()))
}

fn run(app: &AppHandle, gen: u64, buf: &Mutex<Vec<f32>>, rate: u32) {
    let edges = edges();
    let centres: Vec<f32> = edges.windows(2).map(|e| (e[0] * e[1]).sqrt()).collect();
    let mut tick = Instant::now();
    while RUN.load(Ordering::SeqCst) == gen {
        if ALIVE.locked().map(|t| t.elapsed() > KEEPALIVE).unwrap_or(true) {
            log_info!("Spectrum analyzer: stopped (the window closed)");
            break;
        }
        let samples: Vec<f32> = buf.locked().clone();
        if samples.len() >= N {
            let bands = analyse(&samples, rate, &edges);
            let (peak_i, peak_db) = bands
                .iter()
                .enumerate()
                .fold((0, f32::MIN), |a, (i, v)| if *v > a.1 { (i, *v) } else { a });
            let bands: Vec<f32> = bands.iter().map(|v| (v * 10.0).round() / 10.0).collect();
            let _ = app.emit_to(
                "main",
                "spectrum",
                json!({ "bands": bands, "rate": rate, "peakHz": centres[peak_i].round(), "peakDb": (peak_db * 10.0).round() / 10.0 }),
            );
        }
        let rest = Duration::from_millis(33).saturating_sub(tick.elapsed());
        std::thread::sleep(rest);
        tick = Instant::now();
    }
}

#[cfg(windows)]
mod imp {
    use super::N;
    use crate::LockExt;
    use rodio::cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use rodio::cpal::{SampleFormat, Stream};
    use std::sync::{Arc, Mutex};

    type Buf = Arc<Mutex<Vec<f32>>>;

    fn push(buf: &Buf, data: impl Iterator<Item = f32>, ch: usize) {
        let mut b = buf.locked();
        let mut acc = 0f32;
        for (n, s) in data.enumerate() {
            // Mono: the average of the first two channels of each frame.
            let c = n % ch;
            if c < 2 {
                acc += s;
            }
            if c == ch - 1 {
                b.push(if ch >= 2 { acc / 2.0 } else { acc });
                acc = 0.0;
            }
        }
        let extra = b.len().saturating_sub(N * 2);
        if extra > 0 {
            b.drain(..extra);
        }
    }

    pub fn open(source: &str) -> Result<(Stream, Buf, u32), String> {
        let host = rodio::cpal::default_host();
        let (loopback, name) = match source.split_once(':') {
            Some(("loop", n)) => (true, n),
            Some(("in", n)) => (false, n),
            _ => return Err("Choose something to listen to".into()),
        };
        let dev = if loopback {
            host.output_devices().map_err(|e| e.to_string())?.find(|d| d.name().ok().as_deref() == Some(name))
        } else {
            host.input_devices().map_err(|e| e.to_string())?.find(|d| d.name().ok().as_deref() == Some(name))
        }
        .ok_or_else(|| format!("Couldn't find {name}"))?;
        // Loopback listens with the playback device's own format.
        let cfg = if loopback { dev.default_output_config() } else { dev.default_input_config() }
            .map_err(|e| e.to_string())?;
        let rate = cfg.sample_rate().0;
        let ch = (cfg.channels() as usize).max(1);
        let buf: Buf = Arc::new(Mutex::new(Vec::with_capacity(N * 2)));
        let err = |e: rodio::cpal::StreamError| log_warn!("Spectrum analyzer: {e}");
        let b = buf.clone();
        let stream = match cfg.sample_format() {
            SampleFormat::F32 => dev.build_input_stream(&cfg.clone().into(), move |d: &[f32], _| push(&b, d.iter().copied(), ch), err, None),
            SampleFormat::I16 => dev.build_input_stream(&cfg.clone().into(), move |d: &[i16], _| push(&b, d.iter().map(|s| *s as f32 / 32768.0), ch), err, None),
            SampleFormat::U16 => dev.build_input_stream(&cfg.clone().into(), move |d: &[u16], _| push(&b, d.iter().map(|s| (*s as f32 - 32768.0) / 32768.0), ch), err, None),
            other => return Err(format!("Unsupported audio format {other:?}")),
        }
        .map_err(|e| format!("Couldn't listen to {name}: {e}"))?;
        stream.play().map_err(|e| e.to_string())?;
        log_info!("Spectrum analyzer: listening to {name}{}", if loopback { " (loopback)" } else { "" });
        Ok((stream, buf, rate))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sine_peaks_in_its_band_at_about_zero_db() {
        let rate = 48_000;
        let hz = 1000.0;
        let s: Vec<f32> = (0..N)
            .map(|i| (2.0 * std::f32::consts::PI * hz * i as f32 / rate as f32).sin())
            .collect();
        let e = edges();
        let bands = analyse(&s, rate, &e);
        let (i, db) = bands
            .iter()
            .enumerate()
            .fold((0, f32::MIN), |a, (i, v)| if *v > a.1 { (i, *v) } else { a });
        assert!(e[i] <= hz * 1.06 && e[i + 1] >= hz * 0.94, "peak band {}–{}", e[i], e[i + 1]);
        assert!((-3.0..1.0).contains(&db), "peak {db} dB");
        // Far away from the tone it's quiet.
        assert!(bands[0] < -60.0);
        assert_eq!(bands.len(), BANDS);
    }

    #[test]
    fn silence_reads_as_the_floor() {
        let bands = analyse(&vec![0.0; N], 48_000, &edges());
        assert!(bands.iter().all(|b| *b <= -120.0 + 0.01));
    }
}
