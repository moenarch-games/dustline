//! Small draws that come out the same every time for the same thing.

/// A small repeatable random stream, for the looks alone.
#[derive(Clone, Copy, Debug)]
pub struct Dice(u32);

impl Dice {
    pub fn new(seed: u32) -> Self {
        Self(seed.wrapping_mul(0x9e37_79b9) ^ 0x5bd1_e995)
    }

    /// The next number in 0..1.
    pub fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9);
        let mut x = self.0;
        x = (x ^ (x >> 16)).wrapping_mul(0x21f0_aaad);
        x = (x ^ (x >> 15)).wrapping_mul(0x735a_2d97);
        #[allow(clippy::cast_precision_loss)]
        let unit = ((x ^ (x >> 15)) >> 8) as f32 / 16_777_216.0;
        unit
    }

    pub fn between(&mut self, min: f32, max: f32) -> f32 {
        min + (max - min) * self.next()
    }
}
