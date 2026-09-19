//! Procedural sound synthesis. Deliberately free of Bevy: this module turns
//! parameters into `Vec<f32>` sample buffers and nothing else, so it can be
//! tested with no `App`, no asset server and no audio device.

/// Sample rate for every generated buffer.
pub const SAMPLE_RATE: u32 = 44_100;

/// Small PCG-XSH-RR generator.
///
/// Hand-rolled rather than pulling in `rand` (which is only a transitive
/// dependency here). Being explicitly seeded is the point: it makes synthesis
/// reproducible, which is what lets the tests assert on generator output.
pub struct Pcg32 {
    state: u64,
    inc: u64,
}

const PCG_MULT: u64 = 6_364_136_223_846_793_005;

impl Pcg32 {
    pub fn new(seed: u64) -> Self {
        let mut rng = Self { state: 0, inc: (seed << 1) | 1 };
        rng.next_u32();
        rng.state = rng.state.wrapping_add(seed);
        rng.next_u32();
        rng
    }

    pub fn next_u32(&mut self) -> u32 {
        let old = self.state;
        self.state = old.wrapping_mul(PCG_MULT).wrapping_add(self.inc);
        let xorshifted = (((old >> 18) ^ old) >> 27) as u32;
        let rot = (old >> 59) as u32;
        xorshifted.rotate_right(rot)
    }

    /// Uniform in [-1.0, 1.0).
    pub fn next_f32(&mut self) -> f32 {
        (self.next_u32() as f32 / 4_294_967_296.0) * 2.0 - 1.0
    }
}

impl Default for Pcg32 {
    /// Required by `Local<Pcg32>`: `Local<T>` needs `T: FromWorld`, which is
    /// blanket-implemented only for `T: Default`. The seed is arbitrary but
    /// must be non-zero — a zero-state PCG never leaves zero.
    fn default() -> Self {
        Self::new(0x853c_49e6_748f_ea9b)
    }
}

use core::f32::consts::TAU;

/// Length in samples of a buffer of `duration` seconds.
pub fn samples_for(duration: f32) -> usize {
    (duration * SAMPLE_RATE as f32) as usize
}

/// Exponential decay envelope: 1.0 at t = 0, approaching 0.
pub fn env_exp(t: f32, decay: f32) -> f32 {
    (-t * decay).exp()
}

/// Linear attack ramp over `attack` seconds, then 1.0.
///
/// Without this, a buffer that starts at full amplitude clicks audibly on
/// every playback — very obvious on a weapon firing 8 times a second.
pub fn env_attack(t: f32, attack: f32) -> f32 {
    if attack <= 0.0 { 1.0 } else { (t / attack).clamp(0.0, 1.0) }
}

pub fn sine(t: f32, freq: f32) -> f32 {
    (TAU * freq * t).sin()
}

/// Sine whose instantaneous frequency moves linearly from `f0` to `f1` across
/// `duration`. Phase is the integral of frequency, hence the t² term.
pub fn sweep(t: f32, duration: f32, f0: f32, f1: f32) -> f32 {
    let phase = TAU * (f0 * t + (f1 - f0) * t * t / (2.0 * duration));
    phase.sin()
}

/// One-pole IIR lowpass, in place. Smaller `alpha` = more filtering.
pub fn lowpass(samples: &mut [f32], alpha: f32) {
    let mut prev = 0.0;
    for s in samples.iter_mut() {
        prev += alpha * (*s - prev);
        *s = prev;
    }
}

/// Final pass every generator runs: apply the anti-click attack ramp and clamp.
///
/// Centralizing this is what makes the "no clipping" and "no start click"
/// tests hold by construction — a new generator cannot forget them.
pub fn finish(samples: &mut [f32]) {
    const ATTACK: f32 = 0.002;
    for (i, s) in samples.iter_mut().enumerate() {
        let t = i as f32 / SAMPLE_RATE as f32;
        *s = (*s * env_attack(t, ATTACK)).clamp(-1.0, 1.0);
    }
}

/// Fill a buffer with white noise in [-1, 1).
fn noise(n: usize, rng: &mut Pcg32) -> Vec<f32> {
    (0..n).map(|_| rng.next_f32()).collect()
}

/// A filtered noise burst with a low sine "body" under it — the shape shared
/// by footsteps, impacts and gunfire.
fn thump(
    seed: u64,
    duration: f32,
    cutoff: f32,
    decay: f32,
    body_freq: f32,
    noise_gain: f32,
    body_gain: f32,
) -> Vec<f32> {
    let mut rng = Pcg32::new(seed);
    let n = samples_for(duration);
    let mut out = noise(n, &mut rng);
    lowpass(&mut out, cutoff);

    for (i, s) in out.iter_mut().enumerate() {
        let t = i as f32 / SAMPLE_RATE as f32;
        *s = (*s * noise_gain + sine(t, body_freq) * body_gain) * env_exp(t, decay);
    }
    finish(&mut out);
    out
}

pub fn footstep(seed: u64) -> Vec<f32> {
    thump(seed, 0.11, 0.25, 38.0, 80.0, 0.75, 0.45)
}

pub fn land(seed: u64) -> Vec<f32> {
    thump(seed, 0.18, 0.18, 24.0, 65.0, 0.85, 0.65)
}

pub fn jump(seed: u64) -> Vec<f32> {
    thump(seed, 0.09, 0.30, 45.0, 110.0, 0.35, 0.55)
}

pub fn gunshot(seed: u64) -> Vec<f32> {
    // Full-band transient (no lowpass on the attack) over a short body.
    let mut rng = Pcg32::new(seed);
    let n = samples_for(0.15);
    let mut out = noise(n, &mut rng);

    // Tail only: filter a copy and blend it in after the transient.
    let mut tail = out.clone();
    lowpass(&mut tail, 0.08);

    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        let transient = out[i] * env_exp(t, 60.0);
        let body = sine(t, 120.0) * env_exp(t, 30.0) * 0.6;
        let tail_v = tail[i] * env_exp(t, 12.0) * 0.35;
        out[i] = transient * 0.8 + body + tail_v;
    }
    finish(&mut out);
    out
}

pub fn dry_fire(seed: u64) -> Vec<f32> {
    thump(seed, 0.03, 0.12, 180.0, 220.0, 0.9, 0.2)
}

pub fn reload(seed: u64) -> Vec<f32> {
    // Two clicks: magazine out, magazine in.
    let n = samples_for(0.40);
    let mut out = vec![0.0; n];
    let click_a = dry_fire(seed);
    let click_b = dry_fire(seed.wrapping_add(1));
    let offset_b = samples_for(0.22);

    for (i, s) in click_a.iter().enumerate() {
        out[i] += *s;
    }
    for (i, s) in click_b.iter().enumerate() {
        if let Some(slot) = out.get_mut(offset_b + i) {
            *slot += *s * 0.85;
        }
    }
    finish(&mut out);
    out
}

pub fn impact(seed: u64) -> Vec<f32> {
    thump(seed, 0.09, 0.12, 50.0, 140.0, 0.6, 0.5)
}

/// Deliberately tonal, so it reads as a distinct event next to `impact`
/// rather than merely a louder one. Loudness is unreliable feedback mid-fight.
pub fn headshot(_seed: u64) -> Vec<f32> {
    let n = samples_for(0.08);
    let mut out: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f32 / SAMPLE_RATE as f32;
            sine(t, 1200.0) * env_exp(t, 45.0) * 0.8
        })
        .collect();
    finish(&mut out);
    out
}

pub fn hitmarker(_seed: u64) -> Vec<f32> {
    let n = samples_for(0.04);
    let mut out: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f32 / SAMPLE_RATE as f32;
            sine(t, 2000.0) * env_exp(t, 90.0) * 0.6
        })
        .collect();
    finish(&mut out);
    out
}

pub fn death(_seed: u64) -> Vec<f32> {
    let dur = 0.50;
    let n = samples_for(dur);
    let mut out: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f32 / SAMPLE_RATE as f32;
            sweep(t, dur, 400.0, 120.0) * env_exp(t, 6.0) * 0.7
        })
        .collect();
    finish(&mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_f32_stays_in_range() {
        let mut rng = Pcg32::new(1);
        for _ in 0..10_000 {
            let v = rng.next_f32();
            assert!((-1.0..1.0).contains(&v), "out of range: {v}");
        }
    }

    #[test]
    fn next_f32_is_not_constant() {
        let mut rng = Pcg32::new(1);
        let first = rng.next_f32();
        assert!((0..100).any(|_| rng.next_f32() != first));
    }

    #[test]
    fn same_seed_same_stream() {
        let (mut a, mut b) = (Pcg32::new(42), Pcg32::new(42));
        for _ in 0..100 {
            assert_eq!(a.next_u32(), b.next_u32());
        }
    }

    #[test]
    fn different_seeds_diverge() {
        let (mut a, mut b) = (Pcg32::new(1), Pcg32::new(2));
        assert!((0..100).any(|_| a.next_u32() != b.next_u32()));
    }

    /// `Local<Pcg32>` resolves through `FromWorld`, which requires `Default`.
    /// A degenerate default (all-zero state) would make every sound identical.
    #[test]
    fn default_is_not_degenerate() {
        let mut rng = Pcg32::default();
        let first = rng.next_u32();
        assert!((0..100).any(|_| rng.next_u32() != first));
    }

    #[test]
    fn env_exp_starts_at_one_and_decays() {
        assert!((env_exp(0.0, 30.0) - 1.0).abs() < 1e-6);
        assert!(env_exp(0.1, 30.0) < env_exp(0.01, 30.0));
        assert!(env_exp(1.0, 30.0) < 0.01);
    }

    #[test]
    fn env_attack_ramps_then_holds() {
        assert!(env_attack(0.0, 0.01) < 1e-6);
        assert!((env_attack(0.005, 0.01) - 0.5).abs() < 1e-3);
        assert!((env_attack(0.5, 0.01) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn lowpass_attenuates_alternating_signal() {
        // +1/-1 every sample is the highest representable frequency; a lowpass
        // must shrink it. Compare energy before and after.
        let mut buf: Vec<f32> = (0..1000).map(|i| if i % 2 == 0 { 1.0 } else { -1.0 }).collect();
        let before: f32 = buf.iter().map(|s| s * s).sum();
        lowpass(&mut buf, 0.1);
        let after: f32 = buf.iter().map(|s| s * s).sum();
        assert!(after < before * 0.5, "before {before}, after {after}");
    }

    #[test]
    fn samples_for_matches_duration() {
        assert_eq!(samples_for(1.0), SAMPLE_RATE as usize);
        assert_eq!(samples_for(0.5), SAMPLE_RATE as usize / 2);
    }

    #[test]
    fn finish_clamps_and_ramps() {
        let mut buf = vec![5.0_f32; samples_for(0.05)];
        finish(&mut buf);
        assert!(buf.iter().all(|s| (-1.0..=1.0).contains(s)), "not clamped");
        assert!(buf[0].abs() < 0.1, "no attack ramp: {}", buf[0]);
    }

    /// Every generator, paired with its expected duration in seconds.
    fn all_generators() -> Vec<(&'static str, fn(u64) -> Vec<f32>, f32)> {
        vec![
            ("footstep", footstep as fn(u64) -> Vec<f32>, 0.11),
            ("land", land, 0.18),
            ("jump", jump, 0.09),
            ("gunshot", gunshot, 0.15),
            ("dry_fire", dry_fire, 0.03),
            ("reload", reload, 0.40),
            ("impact", impact, 0.09),
            ("headshot", headshot, 0.08),
            ("hitmarker", hitmarker, 0.04),
            ("death", death, 0.50),
        ]
    }

    #[test]
    fn generators_have_expected_length() {
        for (name, make, dur) in all_generators() {
            let buf = make(7);
            let expected = samples_for(dur);
            assert!(
                (buf.len() as i64 - expected as i64).abs() <= 1,
                "{name}: got {} samples, expected ~{expected}",
                buf.len()
            );
        }
    }

    #[test]
    fn generators_never_clip() {
        for (name, make, _) in all_generators() {
            for (i, s) in make(7).iter().enumerate() {
                assert!((-1.0..=1.0).contains(s), "{name} sample {i} = {s}");
            }
        }
    }

    #[test]
    fn generators_are_not_silent() {
        for (name, make, _) in all_generators() {
            let peak = make(7).iter().fold(0.0_f32, |m, s| m.max(s.abs()));
            assert!(peak > 0.05, "{name} is effectively silent (peak {peak})");
        }
    }

    #[test]
    fn generators_do_not_start_with_a_click() {
        for (name, make, _) in all_generators() {
            assert!(make(7)[0].abs() < 0.05, "{name} starts at {}", make(7)[0]);
        }
    }

    #[test]
    fn generators_are_deterministic() {
        for (name, make, _) in all_generators() {
            assert_eq!(make(7), make(7), "{name} is not deterministic");
        }
    }

    /// Only the noise-based generators depend on the seed; the purely tonal
    /// ones (headshot, hitmarker, death) are identical by design.
    #[test]
    fn noisy_generators_respond_to_seed() {
        let noisy: Vec<(&str, fn(u64) -> Vec<f32>)> = vec![
            ("footstep", footstep),
            ("land", land),
            ("jump", jump),
            ("gunshot", gunshot),
            ("dry_fire", dry_fire),
            ("reload", reload),
            ("impact", impact),
        ];
        for (name, make) in noisy {
            assert_ne!(make(1), make(2), "{name} ignores its seed");
        }
    }
}
