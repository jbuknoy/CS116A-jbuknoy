//! A tiny deterministic random number generator for distributed ray tracing.
//!
//! The renderer needs random numbers for glossy reflection and pixel jitter.
//! Every pixel sample gets its own `Rng` seeded from `(x, y, sample index)`,
//! so an image is identical on every run and does not depend on how rows are
//! split across threads.

/// xorshift64* generator: small, fast and good enough for sampling.
pub struct Rng {
    state: u64,
}

impl Rng {
    /// Creates a generator. Any seed works; it is scrambled first so that
    /// neighboring seeds (adjacent pixels) give unrelated sequences.
    pub fn new(seed: u64) -> Self {
        // splitmix64 finalizer
        let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;

        Self {
            state: if z == 0 { 0x1234_5678_9ABC_DEF1 } else { z },
        }
    }

    /// Seed for the `sample`-th sample of pixel `(x, y)`.
    pub fn for_sample(x: u32, y: u32, sample: u32) -> Self {
        Self::new(((y as u64) << 40) ^ ((x as u64) << 16) ^ (sample as u64))
    }

    fn next_u32(&mut self) -> u32 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;

        (x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 32) as u32
    }

    /// A uniform number in `[0, 1)`.
    pub fn next_f32(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 / 16_777_216.0
    }

    /// A uniformly distributed point inside the unit ball (rejection
    /// sampling in the surrounding cube).
    pub fn in_unit_ball(&mut self) -> glam::Vec3 {
        loop {
            let p = glam::Vec3::new(
                2.0 * self.next_f32() - 1.0,
                2.0 * self.next_f32() - 1.0,
                2.0 * self.next_f32() - 1.0,
            );

            if p.length_squared() <= 1.0 {
                return p;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_gives_same_sequence() {
        let mut a = Rng::for_sample(3, 4, 5);
        let mut b = Rng::for_sample(3, 4, 5);

        for _ in 0..10 {
            assert_eq!(a.next_f32(), b.next_f32());
        }
    }

    #[test]
    fn neighbouring_pixels_differ() {
        let a = Rng::for_sample(3, 4, 0).next_f32();
        let b = Rng::for_sample(4, 4, 0).next_f32();

        assert_ne!(a, b);
    }

    #[test]
    fn floats_are_in_range_with_mean_near_half() {
        let mut rng = Rng::new(7);
        let mut sum = 0.0;

        for _ in 0..20_000 {
            let x = rng.next_f32();
            assert!((0.0..1.0).contains(&x));
            sum += x;
        }

        assert!((sum / 20_000.0 - 0.5).abs() < 0.01);
    }

    #[test]
    fn unit_ball_points_are_inside_and_unbiased() {
        let mut rng = Rng::new(11);
        let mut mean = glam::Vec3::ZERO;

        for _ in 0..20_000 {
            let p = rng.in_unit_ball();
            assert!(p.length_squared() <= 1.0);
            mean += p;
        }

        assert!((mean / 20_000.0).length() < 0.02);
    }
}
