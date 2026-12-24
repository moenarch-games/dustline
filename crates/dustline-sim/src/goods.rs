//! What the tribes fight over, and how much of it somebody has.

use serde::{Deserialize, Serialize};
use std::ops::{Index, IndexMut};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Resource {
    Water,
    Food,
    Fuel,
    Scrap,
}

impl Resource {
    pub const ALL: [Self; 4] = [Self::Water, Self::Food, Self::Fuel, Self::Scrap];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Water => "Water",
            Self::Food => "Food",
            Self::Fuel => "Fuel",
            Self::Scrap => "Scrap",
        }
    }
}

/// An amount of every resource.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Stock([f32; 4]);

impl Stock {
    #[must_use]
    pub const fn new(water: f32, food: f32, fuel: f32, scrap: f32) -> Self {
        Self([water, food, fuel, scrap])
    }

    #[must_use]
    pub fn total(&self) -> f32 {
        self.0.iter().sum()
    }

    /// Whether there is at least `other` of everything.
    #[must_use]
    pub fn covers(&self, other: &Self) -> bool {
        self.0.iter().zip(other.0).all(|(have, need)| *have >= need)
    }

    pub fn add(&mut self, other: &Self) {
        self.0.iter_mut().zip(other.0).for_each(|(a, b)| *a += b);
    }

    pub fn subtract(&mut self, other: &Self) {
        self.0.iter_mut().zip(other.0).for_each(|(a, b)| *a -= b);
    }

    /// Takes up to `amount` of `resource` out and says how much there was.
    pub fn take(&mut self, resource: Resource, amount: f32) -> f32 {
        let taken = amount.min(self[resource]).max(0.0);
        self[resource] -= taken;
        taken
    }
}

impl Index<Resource> for Stock {
    type Output = f32;
    fn index(&self, resource: Resource) -> &f32 {
        &self.0[resource as usize]
    }
}

impl IndexMut<Resource> for Stock {
    fn index_mut(&mut self, resource: Resource) -> &mut f32 {
        &mut self.0[resource as usize]
    }
}
