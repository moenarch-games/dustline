//! What is chosen before a match: the land, the enemies and how well they play, or the match that
//! was left. [`crate::hud`] shows it.

use crate::store::{self, Kept};
use dustline_sim::land::LandSize;
use dustline_sim::save::{self, Outline};
use dustline_sim::{Difficulty, FogOfWar, Setup};

/// A seed has at most so many digits: short enough to read out to somebody.
const DIGITS: u32 = 6;

/// The match that was left.
pub enum Left {
    Nothing,
    Match(Outline),
    /// There is one, but it cannot go on.
    Refused(String),
}

impl Left {
    pub fn read() -> Self {
        store::read(Kept::Match).map_or(Self::Nothing, |text| match save::outline(&text) {
            Ok(outline) => Self::Match(outline),
            Err(why) => Self::Refused(why.to_string()),
        })
    }
}

pub struct Menu {
    pub setup: Setup,
    pub left: Left,
    /// Whether the next digit begins a new seed.
    pub fresh: bool,
}

impl Menu {
    pub fn new(setup: Setup, left: Left) -> Self {
        Self {
            setup,
            left,
            fresh: true,
        }
    }

    /// Three tribes on the medium land, one of them easier than the other.
    pub fn first(seed: u64) -> Setup {
        Setup {
            seed,
            land: LandSize::Medium,
            rivals: vec![Difficulty::Normal, Difficulty::Easy],
            fog: FogOfWar::default(),
        }
    }

    pub fn choose_land(&mut self, land: LandSize) {
        self.setup.land = land;
        self.setup = self.setup.clone().fitted();
    }

    pub fn set_skill(&mut self, rival: usize, skill: Difficulty) {
        if let Some(known) = self.setup.rivals.get_mut(rival) {
            *known = skill;
        }
    }

    pub fn has_room(&self) -> bool {
        self.setup.tribes() < self.setup.land.tribes()
    }

    pub fn add_rival(&mut self) {
        if self.has_room() {
            let like = self.setup.rivals.last().copied();
            self.setup.rivals.push(like.unwrap_or(Difficulty::Normal));
        }
    }

    pub fn drop_rival(&mut self) {
        if self.setup.rivals.len() > 1 {
            self.setup.rivals.pop();
        }
    }

    /// Types a digit of the seed; `None` takes the last one away.
    pub fn type_digit(&mut self, digit: Option<u32>) {
        let seed = &mut self.setup.seed;
        match digit {
            Some(digit) => {
                let before = if self.fresh { 0 } else { *seed };
                let next = before * 10 + u64::from(digit);
                if next < 10_u64.pow(DIGITS) {
                    *seed = next;
                }
            }
            None => *seed /= 10,
        }
        self.fresh = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_are_never_more_tribes_than_the_land_feeds() {
        let mut menu = Menu::new(Menu::first(3), Left::Nothing);
        menu.choose_land(LandSize::Large);
        for _ in 0..9 {
            menu.add_rival();
        }
        assert_eq!(menu.setup.tribes(), LandSize::Large.tribes());
        menu.choose_land(LandSize::Small);
        assert_eq!(menu.setup.tribes(), LandSize::Small.tribes());
        for _ in 0..9 {
            menu.drop_rival();
        }
        assert_eq!(menu.setup.rivals.len(), 1);
    }

    #[test]
    fn a_seed_is_typed_digit_by_digit() {
        let mut menu = Menu::new(Menu::first(991), Left::Nothing);
        for digit in [4, 2, 0] {
            menu.type_digit(Some(digit));
        }
        assert_eq!(menu.setup.seed, 420);
        menu.type_digit(None);
        assert_eq!(menu.setup.seed, 42);
        for _ in 0..20 {
            menu.type_digit(Some(9));
        }
        assert_eq!(menu.setup.seed, 429_999);
    }
}
