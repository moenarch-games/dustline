//! What somebody is born with: a woman or a man, and the attributes that make one better at a
//! task than another. Men and women differ in the averages; individuals differ more, so that many
//! a woman is stronger than many a man. No profession is closed to either.

use serde::{Deserialize, Serialize};
use std::ops::Index;

use crate::hash::Chance;
use crate::people::Profession;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Sex {
    Woman,
    Man,
}

impl Sex {
    pub const ALL: [Self; 2] = [Self::Woman, Self::Man];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Woman => "woman",
            Self::Man => "man",
        }
    }
}

/// Something a body is good or bad at; 1 is what is usual, and most are within a quarter of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Attribute {
    /// How much somebody carries and loads, how fast they build, what they take and deal in a
    /// fight. The strong eat more.
    Strength,
    /// How long somebody lasts before they need sleep, how fast they walk and how soon they heal.
    Stamina,
    /// How well somebody shoots, and how fast they make a vehicle.
    Steadiness,
    /// How fast and how well somebody treats others and how much grows in their greenhouse.
    Care,
    /// How far somebody sees.
    Eyes,
}

impl Attribute {
    pub const ALL: [Self; 5] = [
        Self::Strength,
        Self::Stamina,
        Self::Steadiness,
        Self::Care,
        Self::Eyes,
    ];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Strength => "Strength",
            Self::Stamina => "Stamina",
            Self::Steadiness => "Steadiness",
            Self::Care => "Care",
            Self::Eyes => "Eyes",
        }
    }

    /// What it is good for, in a line.
    #[must_use]
    pub const fn purpose(self) -> &'static str {
        match self {
            Self::Strength => {
                "carries and loads more, builds faster, holds out in a fight; eats more"
            }
            Self::Stamina => "tires later, walks faster, heals sooner",
            Self::Steadiness => "shoots better, makes vehicles faster",
            Self::Care => "treats the hurt faster, grows more food",
            Self::Eyes => "sees farther, on foot, on a guard post and as a scout",
        }
    }

    /// The average of a sex.
    #[must_use]
    pub const fn mean(self, sex: Sex) -> f32 {
        let (women, men) = match self {
            Self::Strength => (0.88, 1.14),
            Self::Stamina => (1.06, 0.97),
            Self::Steadiness => (1.03, 0.98),
            Self::Care => (1.07, 0.95),
            Self::Eyes => (1.0, 1.0),
        };
        match sex {
            Sex::Woman => women,
            Sex::Man => men,
        }
    }

    /// How far individuals are from the average of their sex: the standard deviation.
    #[must_use]
    pub const fn spread(self) -> f32 {
        match self {
            Self::Strength | Self::Steadiness | Self::Care => 0.12,
            Self::Stamina | Self::Eyes => 0.10,
        }
    }
}

/// The least and the most of an attribute anybody has.
pub const LIMITS: (f32, f32) = (0.55, 1.55);

/// A draw around 0 with a standard deviation of 1, never beyond 3.
fn scatter(chance: &mut Chance) -> f32 {
    chance.between(-1.0, 1.0) + chance.between(-1.0, 1.0) + chance.between(-1.0, 1.0)
}

/// How much of every attribute somebody has.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Attributes([f32; Attribute::ALL.len()]);

impl Index<Attribute> for Attributes {
    type Output = f32;
    fn index(&self, attribute: Attribute) -> &f32 {
        &self.0[attribute as usize]
    }
}

impl Attributes {
    /// The averages of a sex.
    #[must_use]
    pub fn usual(sex: Sex) -> Self {
        Self(Attribute::ALL.map(|attribute| attribute.mean(sex)))
    }

    /// Somebody of this sex.
    pub fn draw(sex: Sex, chance: &mut Chance) -> Self {
        Self(Attribute::ALL.map(|attribute| {
            let off = attribute.spread() * scatter(chance);
            (attribute.mean(sex) + off).clamp(LIMITS.0, LIMITS.1)
        }))
    }

    /// A child of these two: half of what sets its parents apart from their sex, and its own.
    pub fn inherit(sex: Sex, parents: [(Sex, Self); 2], chance: &mut Chance) -> Self {
        Self(Attribute::ALL.map(|attribute| {
            let off = |(sex, gifts): (Sex, Self)| gifts[attribute] - attribute.mean(sex);
            let handed = 0.35 * (off(parents[0]) + off(parents[1]));
            let own = 0.85 * attribute.spread() * scatter(chance);
            (attribute.mean(sex) + handed + own).clamp(LIMITS.0, LIMITS.1)
        }))
    }

    /// The same with `attribute` at `value`.
    #[must_use]
    pub fn with(mut self, attribute: Attribute, value: f32) -> Self {
        self.0[attribute as usize] = value;
        self
    }

    /// An attribute that counts for `weight` of a task and leaves the rest as it is.
    #[must_use]
    pub fn share(&self, attribute: Attribute, weight: f32) -> f32 {
        1.0 - weight + weight * self[attribute]
    }

    /// How well they are made for a profession: the attributes its work uses, weighed.
    #[must_use]
    pub fn suit(&self, trade: Profession) -> f32 {
        counts_for(trade)
            .iter()
            .map(|(what, weight)| self[*what] * weight)
            .sum()
    }
}

/// What counts in a profession, the most important first; the weights add up to 1.
#[must_use]
pub const fn counts_for(trade: Profession) -> [(Attribute, f32); 2] {
    use Attribute as A;
    match trade {
        Profession::Hand => [(A::Strength, 0.7), (A::Stamina, 0.3)],
        Profession::Soldier => [(A::Steadiness, 0.6), (A::Strength, 0.4)],
        Profession::Farmer => [(A::Care, 0.6), (A::Stamina, 0.4)],
        Profession::Driver => [(A::Strength, 0.6), (A::Stamina, 0.4)],
        Profession::Mechanic => [(A::Steadiness, 0.5), (A::Strength, 0.5)],
        Profession::Medic => [(A::Care, 0.8), (A::Stamina, 0.2)],
        Profession::Scout => [(A::Eyes, 0.7), (A::Stamina, 0.3)],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The averages come out as the table says, and the sexes overlap in every attribute.
    #[test]
    fn men_and_women_differ_on_average_and_overlap() {
        let mut chance = Chance::new(4, 9);
        let mut draw = |sex| -> Vec<Attributes> {
            (0..4000)
                .map(|_| Attributes::draw(sex, &mut chance))
                .collect()
        };
        let all = Sex::ALL.map(|sex| (sex, draw(sex)));
        for attribute in Attribute::ALL {
            for (sex, people) in &all {
                let mean = people.iter().map(|p| p[attribute]).sum::<f32>() / 4000.0;
                assert!(
                    (mean - attribute.mean(*sex)).abs() < 0.01,
                    "{attribute:?} {mean}"
                );
                let off = |p: &Attributes| (p[attribute] - mean) * (p[attribute] - mean);
                let spread = (people.iter().map(off).sum::<f32>() / 4000.0).sqrt();
                assert!((spread - attribute.spread()).abs() < 0.01, "{spread}");
            }
            let [(_, women), (_, men)] = &all;
            let above = women
                .iter()
                .zip(men)
                .filter(|(w, m)| w[attribute] > m[attribute]);
            let share = above.count() as f32 / 4000.0;
            assert!(share > 0.03 && share < 0.97, "{attribute:?}: {share}");
        }
    }

    /// Strong parents have stronger children, though not as strong as themselves on average.
    #[test]
    fn children_take_after_their_parents() {
        let mut chance = Chance::new(4, 10);
        let strong = |sex: Sex| {
            let more = Attribute::Strength.mean(sex) + 0.2;
            (sex, Attributes::usual(sex).with(Attribute::Strength, more))
        };
        let parents = [strong(Sex::Woman), strong(Sex::Man)];
        for sex in Sex::ALL {
            let mut above = 0.0;
            for _ in 0..4000 {
                let child = Attributes::inherit(sex, parents, &mut chance);
                above += child[Attribute::Strength] - Attribute::Strength.mean(sex);
            }
            assert!((above / 4000.0 - 0.14).abs() < 0.01, "{}", above / 4000.0);
        }
    }

    #[test]
    fn what_counts_adds_up() {
        for trade in Profession::ALL {
            let whole: f32 = counts_for(trade).iter().map(|(_, weight)| weight).sum();
            assert!((whole - 1.0).abs() < 1e-6, "{trade:?}");
        }
    }
}
