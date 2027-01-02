//! What a match is made from: the land, who plays on it and how well.

use serde::{Deserialize, Serialize};

use crate::clan::Clan;
use crate::hash::Chance;
use crate::land::LandSize;
use crate::sight::FogOfWar;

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

/// An enemy tribe.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Rival {
    /// Which people it is; `None` is drawn when the match begins, and nobody is told.
    pub clan: Option<Clan>,
    pub skill: Difficulty,
}

impl From<Difficulty> for Rival {
    fn from(skill: Difficulty) -> Self {
        Self { clan: None, skill }
    }
}

/// Everything that fixes how a match begins.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Setup {
    pub seed: u64,
    pub land: LandSize,
    /// Whom the player leads.
    pub clan: Clan,
    /// The enemy tribes, each with its own skill.
    pub rivals: Vec<Rival>,
    /// How the land is known, for every tribe alike.
    pub fog: FogOfWar,
    /// Whether every tribe has a small camp beside its first one, as in every match that is played; see
    /// `outpost.rs`.
    pub outposts: bool,
}

impl Setup {
    /// Lanternfolk against ordinary Rustmarch on the smallest land.
    #[must_use]
    pub fn duel(seed: u64) -> Self {
        Self::between(seed, Clan::Lanternfolk, Clan::Rustmarch)
    }

    /// `clan` against an ordinary `other` on the smallest land.
    #[must_use]
    pub fn between(seed: u64, clan: Clan, other: Clan) -> Self {
        Self {
            seed,
            land: LandSize::Small,
            clan,
            rivals: vec![Rival {
                clan: Some(other),
                skill: Difficulty::Normal,
            }],
            fog: FogOfWar::default(),
            outposts: true,
        }
    }

    /// Lanternfolk against `count` drawn enemies of one skill.
    #[must_use]
    pub fn against(seed: u64, land: LandSize, count: usize, skill: Difficulty) -> Self {
        Self {
            seed,
            land,
            clan: Clan::Lanternfolk,
            rivals: vec![skill.into(); count],
            fog: FogOfWar::default(),
            outposts: true,
        }
        .fitted()
    }

    /// The same with another fog.
    #[must_use]
    pub fn under(mut self, fog: FogOfWar) -> Self {
        self.fog = fog;
        self
    }

    /// The same with one camp for each tribe, for measurements and tests.
    #[must_use]
    pub fn alone(mut self) -> Self {
        self.outposts = false;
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
            self.rivals.push(Difficulty::Normal.into());
        }
        self
    }

    /// Who plays, the player first. No clan plays twice: those left open, and whoever is named a
    /// second time, are drawn by the seed from the clans that are not in the match yet.
    #[must_use]
    pub fn clans(&self) -> Vec<Clan> {
        let mut chance = Chance::new(self.seed, 5);
        let mut free = Clan::ALL.to_vec();
        free.retain(|clan| *clan != self.clan);
        let chosen: Vec<Option<Clan>> = self
            .rivals
            .iter()
            .map(|rival| {
                let named = rival.clan.filter(|clan| free.contains(clan))?;
                free.retain(|clan| *clan != named);
                Some(named)
            })
            .collect();
        let mut clans = vec![self.clan];
        for named in chosen {
            clans.push(named.unwrap_or_else(|| {
                if free.is_empty() {
                    free = Clan::ALL.to_vec();
                }
                free.remove(chance.below(free.len()))
            }));
        }
        clans
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_is_left_open_is_drawn_and_never_twice() {
        let mut seen = Vec::new();
        for seed in 0..40 {
            let mut setup = Setup::against(seed, LandSize::Large, 4, Difficulty::Easy);
            setup.rivals[2].clan = Some(Clan::Kestrels);
            let clans = setup.clans();
            assert_eq!(clans, setup.clans());
            setup.rivals[1].clan = Some(Clan::Lanternfolk);
            assert_eq!(clans, setup.clans(), "nobody is named twice");
            assert_eq!((clans[0], clans[3]), (Clan::Lanternfolk, Clan::Kestrels));
            assert!(Clan::ALL.iter().all(|clan| clans.contains(clan)));
            if !seen.contains(&clans) {
                seen.push(clans);
            }
        }
        assert_eq!(seen.len(), 6, "every order of the other three");
    }
}
