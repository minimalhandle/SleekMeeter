//! Speaker echo removal on the CPU: WebRTC's AEC3 echo canceller (the `sonora` crate, pure
//! Rust). It takes out of the mic what the speakers are playing, like NVIDIA's speaker echo
//! removal, without needing a graphics card. It works in 10 ms frames at 48 kHz, the same frames
//! the mic clean-up worker uses, and adds no delay of its own.

use sonora::config::EchoCanceller;
use sonora::{AudioProcessing, Config, StreamConfig};

pub const RATE: u32 = 48_000;
/// 10 ms at 48 kHz.
pub const FRAME: usize = 480;

pub struct CpuEcho {
    apm: AudioProcessing,
    scratch: Vec<f32>,
}

impl CpuEcho {
    pub fn new() -> CpuEcho {
        let config = Config {
            echo_canceller: Some(EchoCanceller::default()),
            ..Default::default()
        };
        let apm = AudioProcessing::builder()
            .config(config)
            .capture_config(StreamConfig::new(RATE, 1))
            .render_config(StreamConfig::new(RATE, 1))
            .build();
        CpuEcho {
            apm,
            scratch: vec![0.0; FRAME],
        }
    }

    /// One 10 ms frame: `far` is what the speakers play, `near` the mic; the mic without the
    /// speakers goes into `out`. Frames of another size pass through untouched.
    pub fn process(&mut self, near: &[f32], far: &[f32], out: &mut [f32]) {
        if near.len() != FRAME || far.len() != FRAME || out.len() != FRAME {
            out.copy_from_slice(near);
            return;
        }
        let ok = self
            .apm
            .process_render_f32(&[far], &mut [&mut self.scratch[..]])
            .is_ok()
            && self.apm.process_capture_f32(&[near], &mut [out]).is_ok();
        if !ok {
            out.copy_from_slice(near);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_the_speakers_out_of_the_mic() {
        let mut echo = CpuEcho::new();
        let mut seed = 1u32;
        let mut rnd = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / (1u32 << 24) as f32 - 0.5
        };
        // Ten seconds of speaker noise, heard by the mic 20 ms later at half the level.
        let delay = 960;
        let total = FRAME * 1000;
        let far: Vec<f32> = (0..total).map(|_| rnd() * 0.3).collect();
        let near: Vec<f32> = (0..total)
            .map(|k| if k >= delay { far[k - delay] * 0.5 } else { 0.0 })
            .collect();
        let mut out = vec![0.0; total];
        for ((n, f), o) in near.chunks(FRAME).zip(far.chunks(FRAME)).zip(out.chunks_mut(FRAME)) {
            echo.process(n, f, o);
        }
        let energy = |x: &[f32]| x.iter().map(|v| v * v).sum::<f32>();
        // After it has settled (the last five seconds), most of the echo is gone.
        let half = total / 2;
        let reduction = 10.0 * (energy(&near[half..]) / energy(&out[half..]).max(1e-12)).log10();
        assert!(reduction > 15.0, "echo down by {reduction:.1} dB");
    }
}
