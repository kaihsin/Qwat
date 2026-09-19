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
}
