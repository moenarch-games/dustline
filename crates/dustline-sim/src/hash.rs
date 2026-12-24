//! The state hash and the seeded chance, on the owner's hash kernels.

use glam::Vec2;
use hash_kernels::splitmix64;
use serde::{Deserialize, Serialize};

/// Folds a state into 64 bits.
#[derive(Default)]
pub struct Hasher(u64);

impl Hasher {
    pub fn word(&mut self, value: u64) {
        self.0 = splitmix64(self.0 ^ value);
    }

    pub fn real(&mut self, value: f32) {
        self.word(u64::from(value.to_bits()));
    }

    pub fn point(&mut self, value: Vec2) {
        self.real(value.x);
        self.real(value.y);
    }

    #[must_use]
    pub fn finish(&self) -> u64 {
        self.0
    }
}

/// A stream of chance fixed by a seed and a label: the simulation's only randomness.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Chance {
    key: u64,
    drawn: u64,
}

impl Chance {
    #[must_use]
    pub fn new(seed: u64, label: u64) -> Self {
        Self {
            key: splitmix64(splitmix64(seed) ^ label),
            drawn: 0,
        }
    }

    pub fn word(&mut self) -> u64 {
        self.drawn += 1;
        splitmix64(self.key ^ self.drawn)
    }

    /// How many numbers were drawn, for the state hash.
    #[must_use]
    pub fn drawn(&self) -> u64 {
        self.drawn
    }

    /// A value in `[0, 1)`.
    pub fn unit(&mut self) -> f32 {
        (self.word() >> 40) as f32 / (1u64 << 24) as f32
    }

    /// A value in `[low, high)`.
    pub fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }

    /// An index below `count`.
    pub fn below(&mut self, count: usize) -> usize {
        ((self.unit() * count as f32) as usize).min(count.saturating_sub(1))
    }
}
