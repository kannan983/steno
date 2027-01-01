//! What the Windows and macOS app does its own way: the microphone and the trash.
use crate::engine::RATE;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::path::Path;
use std::sync::mpsc::Sender;

/// Records until dropped.
pub struct Mic(#[allow(dead_code)] cpal::Stream);

impl Mic {
    pub fn open(tx: Sender<Vec<f32>>) -> Result<Mic, String> {
        let dev = cpal::default_host().default_input_device().ok_or("No microphone found")?;
        let conf = dev.default_input_config().map_err(|e| format!("Microphone: {e}"))?;
        let mut down = Downsample::new(conf.sample_rate() as usize, conf.channels() as usize);
        let s = dev.build_input_stream_raw(
            conf.config(), conf.sample_format(),
            move |data, _| {
                let out = down.push(&floats(data));
                if !out.is_empty() { let _ = tx.send(out); }
            },
            |e| eprintln!("microphone: {e}"), None,
        ).map_err(|e| format!("Microphone: {e}"))?;
        s.play().map_err(|e| format!("Microphone: {e}"))?;
        Ok(Mic(s))
    }
}

fn floats(d: &cpal::Data) -> Vec<f32> {
    use cpal::SampleFormat::*;
    macro_rules! get { ($t:ty) => { d.as_slice::<$t>().unwrap_or(&[]).iter().map(|&v| cpal::Sample::to_sample::<f32>(v)).collect() } }
    match d.sample_format() { F32 => get!(f32), I16 => get!(i16), I32 => get!(i32), U16 => get!(u16), U8 => get!(u8), I8 => get!(i8), F64 => get!(f64), _ => Vec::new() }
}

/// Mixes to mono and averages down to 16 kHz.
struct Downsample { rate: usize, channels: usize, pos: usize, sum: f32, n: usize }

impl Downsample {
    fn new(rate: usize, channels: usize) -> Self {
        Downsample { rate, channels, pos: 0, sum: 0.0, n: 0 }
    }
    fn push(&mut self, x: &[f32]) -> Vec<f32> {
        let mut out = Vec::with_capacity(x.len() / self.channels * RATE / self.rate + 1);
        for frame in x.chunks_exact(self.channels) {
            self.sum += frame.iter().sum::<f32>() / self.channels as f32;
            self.n += 1;
            self.pos += RATE;
            while self.pos >= self.rate {
                self.pos -= self.rate;
                out.push(self.sum / self.n as f32);
                if self.pos < self.rate { self.sum = 0.0; self.n = 0 }
            }
        }
        out
    }
}

pub fn trash(p: &Path) -> Result<(), String> {
    trash::delete(p).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn microphone_sound_becomes_16_khz_mono() {
        for (rate, channels) in [(48_000, 2), (44_100, 1), (16_000, 1), (96_000, 4), (8_000, 1)] {
            let mut d = Downsample::new(rate, channels);
            // one second in uneven pieces
            let x = vec![0.25; rate * channels];
            let y: Vec<f32> = x.chunks(channels * 441).flat_map(|c| d.push(c)).collect();
            assert!(y.len().abs_diff(RATE) <= 1, "{rate} Hz x{channels}: {} samples", y.len());
            assert!(y.iter().all(|v| (v - 0.25).abs() < 1e-4));
        }
    }
}
