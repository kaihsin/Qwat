//! A raw-sample audio asset.
//!
//! Bevy's built-in `AudioSource` holds *encoded* bytes and decodes them through
//! rodio with an unconditional `.unwrap()` (`bevy_audio/src/audio_source.rs:101`).
//! Bevy 0.18's default `audio` feature enables vorbis only, so rodio is built
//! without `hound` and would reject WAV bytes — panicking the audio thread on
//! the first sound. Since synthesis produces samples anyway, encoding them just
//! to decode them again is wasted work: this type hands rodio the samples
//! directly via `Decodable`.
//!
//! No new dependency needed — `bevy_audio` re-exports the required rodio items
//! (`bevy_audio/src/lib.rs:55`).

use std::sync::Arc;
use std::time::Duration;

use bevy::asset::Asset;
use bevy::audio::{Decodable, Source};
use bevy::reflect::TypePath;

/// Mono f32 samples, ready to play.
#[derive(Asset, TypePath)]
pub struct PcmAudio {
    pub samples: Arc<[f32]>,
    pub sample_rate: u32,
}

impl PcmAudio {
    pub fn new(samples: Vec<f32>) -> Self {
        Self {
            samples: Arc::from(samples.as_slice()),
            sample_rate: crate::audio::synth::SAMPLE_RATE,
        }
    }
}

/// Cursor over a `PcmAudio`'s samples. Cheap to construct: the sample data is
/// shared via `Arc`, so each playback clones a pointer, not a buffer.
pub struct PcmDecoder {
    samples: Arc<[f32]>,
    pos: usize,
    sample_rate: u32,
}

impl Iterator for PcmDecoder {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        let s = self.samples.get(self.pos).copied();
        if s.is_some() {
            self.pos += 1;
        }
        s
    }
}

impl Source for PcmDecoder {
    /// rodio 0.20 names this `current_frame_len` (renamed `current_span_len` in
    /// 0.21). `Some(remaining)` rather than `None`: the length is known exactly.
    fn current_frame_len(&self) -> Option<usize> {
        Some(self.samples.len().saturating_sub(self.pos))
    }

    fn channels(&self) -> u16 {
        1
    }

    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    fn total_duration(&self) -> Option<Duration> {
        Some(Duration::from_secs_f64(
            self.samples.len() as f64 / self.sample_rate as f64,
        ))
    }
}

impl Decodable for PcmAudio {
    type DecoderItem = f32;
    type Decoder = PcmDecoder;

    fn decoder(&self) -> PcmDecoder {
        PcmDecoder {
            samples: self.samples.clone(),
            pos: 0,
            sample_rate: self.sample_rate,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::audio::{Decodable, Source};
    use std::sync::Arc;

    fn asset() -> PcmAudio {
        PcmAudio {
            samples: Arc::from(vec![0.0, 0.5, -0.5, 1.0].as_slice()),
            sample_rate: 44_100,
        }
    }

    #[test]
    fn decoder_yields_every_sample_in_order_then_stops() {
        let got: Vec<f32> = asset().decoder().collect();
        assert_eq!(got, vec![0.0, 0.5, -0.5, 1.0]);
    }

    #[test]
    fn decoder_reports_mono_and_correct_rate() {
        let d = asset().decoder();
        assert_eq!(d.channels(), 1);
        assert_eq!(d.sample_rate(), 44_100);
    }

    #[test]
    fn decoder_reports_total_duration() {
        let a = PcmAudio {
            samples: Arc::from(vec![0.0; 44_100].as_slice()),
            sample_rate: 44_100,
        };
        let secs = a.decoder().total_duration().expect("duration").as_secs_f32();
        assert!((secs - 1.0).abs() < 1e-3, "got {secs}s");
    }

    #[test]
    fn decoder_frame_len_counts_down() {
        let mut d = asset().decoder();
        assert_eq!(d.current_frame_len(), Some(4));
        d.next();
        assert_eq!(d.current_frame_len(), Some(3));
    }
}
