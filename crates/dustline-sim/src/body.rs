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
    /// How fast somebody gathers and how much they carry and load, how fast they build, and what
    /// their blows do. The strong eat more.
    Strength,
    /// How much somebody takes before they fall, how soon they heal, how long they last before they
    /// need sleep, and how safely a mother gives birth.
    Toughness,
    /// How fast somebody walks and runs.
    Swiftness,
    /// How well somebody shoots, and how fast they make and mend a vehicle.
    Steadiness,
    /// How fast and how well somebody treats others and how much grows in their greenhouse.
    Care,
    /// How far somebody sees, and how fast they learn.
    Wits,
}

impl Attribute {
    pub const ALL: [Self; 6] = [
        Self::Strength,
        Self::Toughness,
        Self::Swiftness,
        Self::Steadiness,
        Self::Care,
        Self::Wits,
    ];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Strength => "Strength",
            Self::Toughness => "Toughness",
            Self::Swiftness => "Swiftness",
            Self::Steadiness => "Steadiness",
            Self::Care => "Care",
            Self::Wits => "Wits",
        }
    }

    /// The name where there is little room.
    #[must_use]
    pub const fn short(self) -> &'static str {
        match self {
            Self::Strength => "Str",
            Self::Toughness => "Tou",
            Self::Swiftness => "Swi",
            Self::Steadiness => "Ste",
            Self::Care => "Care",
            Self::Wits => "Wits",
        }
    }

    /// What it is good for, in a line.
    #[must_use]
    pub const fn purpose(self) -> &'static str {
        match self {
            Self::Strength => "gathers faster, carries and loads more, builds faster; eats more",
            Self::Toughness => "takes more wounds, heals sooner, tires later, safer births",
            Self::Swiftness => "walks and runs faster",
            Self::Steadiness => "shoots better, makes vehicles faster",
            Self::Care => "treats the hurt faster, grows more food",
            Self::Wits => "sees farther, learns a trade and gets better at it faster",
        }
    }

    /// The average of a sex. Over all six the sexes come out even.
    #[must_use]
    pub const fn mean(self, sex: Sex) -> f32 {
        let (women, men) = match self {
            Self::Strength => (0.90, 1.12),
            Self::Toughness => (1.05, 0.97),
            Self::Swiftness => (0.97, 1.03),
            Self::Steadiness => (1.02, 0.98),
            Self::Care => (1.07, 0.94),
            Self::Wits => (1.02, 0.99),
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
            Self::Swiftness => 0.15,
            _ => 0.20,
        }
    }
}

/// Whom a child has an attribute from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Gift {
    Mother,
    Father,
    /// From neither.
    Own,
}

/// How often a child has an attribute from neither of its parents.
pub const OWN: f32 = 0.2;
/// How far a child is from the parent it takes after, as a share of the usual spread.
const LIKENESS: f32 = 0.2;

/// The least and the most of an attribute anybody has.
pub const LIMITS: (f32, f32) = (0.4, 1.7);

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

    /// A child of a mother and a father: each attribute comes from one of the two or, one time in
    /// five, from neither. What is handed down is what sets the parent apart from its sex: a father
    /// who is strong for a man has a daughter who is strong for a woman.
    pub fn inherit(
        sex: Sex,
        mother: &Self,
        father: &Self,
        chance: &mut Chance,
    ) -> (Self, [Gift; Attribute::ALL.len()]) {
        let gifts = Attribute::ALL.map(|_| match chance.unit() {
            draw if draw < OWN => Gift::Own,
            draw if draw < OWN + (1.0 - OWN) / 2.0 => Gift::Mother,
            _ => Gift::Father,
        });
        let mut own = |attribute: Attribute| attribute.spread() * scatter(chance);
        let all = Attribute::ALL.map(|attribute| {
            let off = match gifts[attribute as usize] {
                Gift::Mother => mother[attribute] - attribute.mean(Sex::Woman),
                Gift::Father => father[attribute] - attribute.mean(Sex::Man),
                Gift::Own => own(attribute),
            };
            let close = LIKENESS * own(attribute);
            (attribute.mean(sex) + off + close).clamp(LIMITS.0, LIMITS.1)
        });
        (Self(all), gifts)
    }

    /// Somebody of `sex` once good hands brought out `share` of what they lack, in each attribute, against
    /// the better of their parents.
    #[must_use]
    pub fn brought_out(self, sex: Sex, parents: &[(Sex, Self); 2], share: f32) -> Self {
        Self(Attribute::ALL.map(|attribute| {
            let off = |(sex, of): &(Sex, Self)| of[attribute] - attribute.mean(*sex);
            let best = attribute.mean(sex) + off(&parents[0]).max(off(&parents[1]));
            let own = self[attribute];
            (own + share * (best - own).max(0.0)).min(LIMITS.1)
        }))
    }

    /// What children of this mother and this father have on average, as `sex`.
    #[must_use]
    pub fn expected(sex: Sex, mother: &Self, father: &Self) -> Self {
        Self(Attribute::ALL.map(|attribute| {
            let off = mother[attribute] - attribute.mean(Sex::Woman) + father[attribute]
                - attribute.mean(Sex::Man);
            attribute.mean(sex) + off * (1.0 - OWN) / 2.0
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

    /// How well they do the work of a trade for being who they are; 1 is usual. Small
    /// differences tell: whoever is made for it by a tenth more than others gets a third more done.
    #[must_use]
    pub fn gift(&self, trade: Profession) -> f32 {
        let suit = self.suit(trade);
        suit * suit * suit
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
        Profession::Hand => [(A::Strength, 0.6), (A::Swiftness, 0.4)],
        Profession::Soldier => [(A::Steadiness, 0.6), (A::Toughness, 0.4)],
        Profession::Farmer => [(A::Care, 0.7), (A::Toughness, 0.3)],
        Profession::Scavenger => [(A::Strength, 0.5), (A::Swiftness, 0.5)],
        Profession::Driver => [(A::Strength, 0.6), (A::Wits, 0.4)],
        Profession::Marksman => [(A::Steadiness, 0.6), (A::Wits, 0.4)],
        Profession::Miner => [(A::Strength, 0.6), (A::Toughness, 0.4)],
        Profession::Nurse => [(A::Care, 0.8), (A::Wits, 0.2)],
        Profession::Mechanic => [(A::Steadiness, 0.5), (A::Strength, 0.5)],
        Profession::Medic => [(A::Care, 0.7), (A::Swiftness, 0.3)],
        Profession::Scout => [(A::Wits, 0.6), (A::Swiftness, 0.4)],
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

    /// Neither sex is better on the whole, and none is nearly as good as the other at everything.
    #[test]
    fn the_sexes_come_out_even() {
        let whole = |sex| Attribute::ALL.iter().map(|a| a.mean(sex)).sum::<f32>();
        assert!((whole(Sex::Woman) - whole(Sex::Man)).abs() < 1e-4);
        for sex in Sex::ALL {
            let other = Sex::ALL.into_iter().find(|s| *s != sex).unwrap();
            let suits = |trade: &Profession| {
                Attributes::usual(sex).suit(*trade) > Attributes::usual(other).suit(*trade)
            };
            assert!(Profession::ALL.iter().filter(|t| suits(t)).count() >= 3);
        }
    }

    /// A child takes after one of its parents in each attribute, and one can say after whom.
    #[test]
    fn children_take_after_their_parents() {
        let mut chance = Chance::new(4, 10);
        let more = Attribute::Strength.mean(Sex::Man) + 0.3;
        let mother = Attributes::usual(Sex::Woman);
        let father = Attributes::usual(Sex::Man).with(Attribute::Strength, more);
        for sex in Sex::ALL {
            let usual = Attribute::Strength.mean(sex);
            let (mut above, mut handed) = (0.0, [0_usize; 3]);
            for _ in 0..4000 {
                let (child, gifts) = Attributes::inherit(sex, &mother, &father, &mut chance);
                let off = child[Attribute::Strength] - usual;
                let gift = gifts[Attribute::Strength as usize];
                handed[gift as usize] += 1;
                match gift {
                    Gift::Father => assert!((off - 0.3).abs() < 0.13, "{off}"),
                    Gift::Mother => assert!(off.abs() < 0.13, "{off}"),
                    Gift::Own => {}
                }
                above += off / 4000.0;
            }
            let expected = Attributes::expected(sex, &mother, &father)[Attribute::Strength];
            assert!((above - (expected - usual)).abs() < 0.02, "{above}");
            assert!(handed[0].abs_diff(handed[1]) < 200, "{handed:?}");
            assert!(handed[2].abs_diff(800) < 120, "{handed:?}");
        }
    }

    /// Over generations people neither become all the same nor drift apart.
    #[test]
    fn differences_last() {
        let mut chance = Chance::new(4, 11);
        let mut all: Vec<_> = (0..600)
            .map(|i| Attributes::draw(Sex::ALL[i % 2], &mut chance))
            .collect();
        for _ in 0..12 {
            all = (0..600)
                .map(|i| {
                    let mother = all[2 * chance.below(300)];
                    let father = all[2 * chance.below(300) + 1];
                    Attributes::inherit(Sex::ALL[i % 2], &mother, &father, &mut chance).0
                })
                .collect();
        }
        for attribute in Attribute::ALL {
            let off = |i: usize| all[i][attribute] - attribute.mean(Sex::ALL[i % 2]);
            let spread = ((0..600).map(|i| off(i) * off(i)).sum::<f32>() / 600.0).sqrt();
            let usual = attribute.spread();
            assert!(spread > 0.6 * usual && spread < 1.5 * usual, "{spread}");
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
