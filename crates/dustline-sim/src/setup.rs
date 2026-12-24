//! What a match is made from: the land, who plays on it and how well.

use serde::{Deserialize, Serialize};

use crate::ids::TribeId;
use crate::land::LandSize;
use crate::sight::FogOfWar;

/// The tribes of the wasteland, by [`TribeId`]. The player leads the first.
pub const NAMES: [&str; 5] = [
    "Lanternfolk",
    "Rustmarch",
    "Saltwalkers",
    "Thornwell",
    "Kestrels",
];

impl TribeId {
    #[must_use]
    pub const fn name(self) -> &'static str {
        NAMES[self.index() % NAMES.len()]
    }
}

/// How well a tribe led by the simulation plays. It never gets anything for free: the levels are
/// different [`crate::rival::Doctrine`]s under the same rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Difficulty {
    Easy,
    Normal,
    Hard,
}

impl Difficulty {
    pub const ALL: [Self; 3] = [Self::Easy, Self::Normal, Self::Hard];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Easy => "Easy",
            Self::Normal => "Normal",
            Self::Hard => "Hard",
        }
    }
}

/// Everything that fixes how a match begins.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Setup {
    pub seed: u64,
    pub land: LandSize,
    /// The enemy tribes, each with its own skill.
    pub rivals: Vec<Difficulty>,
    /// How the land is known, for every tribe alike.
    pub fog: FogOfWar,
}

impl Setup {
    /// One ordinary enemy on the smallest land.
    #[must_use]
    pub fn duel(seed: u64) -> Self {
        Self {
            seed,
            land: LandSize::Small,
            rivals: vec![Difficulty::Normal],
            fog: FogOfWar::default(),
        }
    }

    /// `count` enemies of one skill.
    #[must_use]
    pub fn against(seed: u64, land: LandSize, count: usize, skill: Difficulty) -> Self {
        Self {
            seed,
            land,
            rivals: vec![skill; count],
            fog: FogOfWar::default(),
        }
        .fitted()
    }

    /// The same with another fog.
    #[must_use]
    pub fn under(mut self, fog: FogOfWar) -> Self {
        self.fog = fog;
        self
    }

    #[must_use]
    pub fn tribes(&self) -> usize {
        self.rivals.len() + 1
    }

    /// The same with at least one enemy and no more than the land has room for.
    #[must_use]
    pub fn fitted(mut self) -> Self {
        self.rivals.truncate(self.land.tribes() - 1);
        if self.rivals.is_empty() {
            self.rivals.push(Difficulty::Normal);
        }
        self
    }
}
