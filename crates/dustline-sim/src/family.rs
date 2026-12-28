//! How a tribe goes on: couples, children on the way, births, growing up, and what is left of a
//! tribe that ends.
//!
//! A childhood fits into a match: a child's year lasts [`YEAR`] seconds and a pregnancy
//! [`PREGNANCY`]. The years of grown people are not counted.

use serde::{Deserialize, Serialize};
use std::fmt;

use crate::body::{Attributes, Sex};
use crate::building::{Building, BuildingKind};
use crate::command::Refusal;
use crate::goods::Resource;
use crate::ids::{BaseId, BuildingId, PersonId, TribeId, Unit};
use crate::people::{Cause, DAY, Fate, Person, Place, Profession, Task};
use crate::world::{CROWD, Defeat, Event, TICK, TICKS_PER_SECOND, World};

/// Seconds of a child's year.
pub const YEAR: f32 = 22.0;
/// Until this age, in years, a child is carried and stays indoors.
pub const INFANCY: f32 = 3.0;
/// From this age on a child lends a hand.
pub const HELPING: f32 = 10.0;
/// From this age on somebody is grown and can learn a profession.
pub const GROWN: f32 = 16.0;
/// Seconds from conception to birth.
pub const PREGNANCY: f32 = 150.0;
/// The share of it from which an expecting woman does no heavy work and does not fight.
pub const HEAVY: f32 = 0.5;
/// The share of it from which she waits for the birth in a bed, an infirmary's if there is one.
const LABOUR: f32 = 0.93;
/// Seconds after a birth in which she is spared, and does not conceive.
pub const RECOVERY: f32 = 60.0;
/// Seconds a couple waits for a child on average while nothing speaks against one.
const WAIT: f32 = 110.0;
/// The chance that a single woman finds somebody by herself in a second.
const MEETING: f32 = 0.0125;
/// The chance that a birth goes wrong: without help, with a nurse near, and in an infirmary with a
/// nurse near.
pub const BIRTH_RISKS: [f32; 3] = [0.10, 0.05, 0.015];
/// Children one nurse in a nursery looks after, and how much faster they grow up then.
pub const NURSED: f32 = 8.0;
pub const REARED: f32 = 0.7;
/// How much of what a child lacks against the better of its parents a childhood with a nurse makes up for.
pub const BROUGHT_OUT: f32 = 0.7;
/// How near a nurse has to be to help.
const CALL: f32 = 70.0;
/// Seconds a tribe without a future lasts before the last of them give up.
pub const FADING: f32 = 340.0;
/// How long nobody dares to have a child after shots at the camp, and after a home fell.
pub const ALARM: f32 = 25.0;
pub const TERROR: f32 = DAY;
/// The chance that a child in a building that falls is lost.
const RUINS: f32 = 0.25;

/// A child on the way.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Carrying {
    /// 0 to 1.
    pub done: f32,
    pub father: PersonId,
}

/// Why no child comes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Hindrance {
    NoWomen,
    NoMen,
    Unwanted,
    Afraid,
    NoFood,
    NoWater,
    NoBeds,
    Unhappy,
    Crowded,
    NoCouples,
}

impl fmt::Display for Hindrance {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NoWomen => "no woman here",
            Self::NoMen => "no man here",
            Self::Unwanted => "they are to wait",
            Self::Afraid => "not safe here",
            Self::NoFood => "too little food",
            Self::NoWater => "too little water",
            Self::NoBeds => "no free bed",
            Self::Unhappy => "low morale",
            Self::Crowded => "too many to care for",
            Self::NoCouples => "no couple at home",
        })
    }
}

/// Who a tribe is made of, and how it goes on.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Census {
    pub women: usize,
    pub men: usize,
    pub girls: usize,
    pub boys: usize,
    pub couples: usize,
    pub expecting: usize,
}

impl Census {
    #[must_use]
    pub fn grown(&self) -> usize {
        self.women + self.men
    }

    #[must_use]
    pub fn children(&self) -> usize {
        self.girls + self.boys
    }

    /// Whether another generation is possible: somebody of both sexes, or a child on the way.
    #[must_use]
    pub fn has_future(&self) -> bool {
        self.expecting > 0 || self.women + self.girls > 0 && self.men + self.boys > 0
    }
}

impl Person {
    #[must_use]
    pub fn is_grown(&self) -> bool {
        self.years >= GROWN
    }

    #[must_use]
    pub fn is_infant(&self) -> bool {
        self.years < INFANCY
    }

    /// A child old enough to help.
    #[must_use]
    pub fn is_helping(&self) -> bool {
        (HELPING..GROWN).contains(&self.years)
    }

    /// Whether she is so far on that heavy work and fighting are over until the birth, or gave
    /// birth just now.
    #[must_use]
    pub fn is_spared(&self) -> bool {
        self.recovery > 0.0 || self.carrying.is_some_and(|c| c.done > HEAVY)
    }

    /// Whether the birth is so near that she looks for a bed.
    #[must_use]
    pub fn is_in_labour(&self) -> bool {
        self.carrying.is_some_and(|c| c.done > LABOUR)
    }

    /// Whether they are free for somebody, and in the mood: grown, on their feet, mourning nobody
    /// close, and not among people they serve unwillingly.
    #[must_use]
    pub fn is_single(&self) -> bool {
        self.is_grown()
            && self.is_up()
            && self.partner.is_none()
            && self.loss <= 0.1
            && self.uprooted <= 0.1
    }

    /// Whether `other` is a parent, a child, a brother or a sister.
    #[must_use]
    pub fn is_kin(&self, other: &Self) -> bool {
        let has = |a: &Self, b: &Self| a.parents.is_some_and(|p| p.contains(&b.id));
        let siblings = match (self.parents, other.parents) {
            (Some(a), Some(b)) => a.iter().any(|parent| b.contains(parent)),
            _ => false,
        };
        siblings || has(self, other) || has(other, self)
    }

    /// The share of a grown body's size and needs a child has.
    #[must_use]
    pub fn growth(&self) -> f32 {
        0.4 + 0.6 * (self.years / GROWN).min(1.0)
    }
}

impl World {
    #[must_use]
    pub fn census(&self, tribe: TribeId) -> Census {
        let mut census = Census::default();
        for person in self.folk(tribe) {
            *match (person.sex, person.is_grown()) {
                (Sex::Woman, true) => &mut census.women,
                (Sex::Man, true) => &mut census.men,
                (Sex::Woman, false) => &mut census.girls,
                (Sex::Man, false) => &mut census.boys,
            } += 1;
            census.expecting += usize::from(person.carrying.is_some());
            census.couples += usize::from(person.sex == Sex::Woman && person.partner.is_some());
        }
        census
    }

    /// What keeps `base` from having children now, the first thing to change.
    #[must_use]
    pub fn hindrance(&self, base: BaseId) -> Option<Hindrance> {
        let base = &self.bases[base.index()];
        let tribe = &self.tribes[base.tribe.index()];
        let mut here = 0;
        let mut coming = 0;
        let mut morale = 0.0;
        let mut grown = [0; 2];
        for person in self.residents(base.id) {
            here += 1;
            coming += usize::from(person.carrying.is_some());
            morale += person.morale;
            grown[person.sex as usize] += usize::from(person.is_grown());
        }
        let few = here as f32 * 0.7;
        Some(match () {
            () if grown[Sex::Woman as usize] == 0 => Hindrance::NoWomen,
            () if grown[Sex::Man as usize] == 0 => Hindrance::NoMen,
            () if !tribe.welcomes_children => Hindrance::Unwanted,
            () if tribe.fear > 0.0 => Hindrance::Afraid,
            () if base.stock[Resource::Food] < few => Hindrance::NoFood,
            () if base.stock[Resource::Water] < few => Hindrance::NoWater,
            () if here + coming >= self.beds(base.id) => Hindrance::NoBeds,
            () if morale < 0.5 * here as f32 => Hindrance::Unhappy,
            () if self.folk(base.tribe).count() >= CROWD => Hindrance::Crowded,
            () if !self.residents(base.id).any(|p| self.can_conceive(p)) => Hindrance::NoCouples,
            () => return None,
        })
    }

    /// How much the couples of `tribe` trust in the days to come, 0 to 1: as the air dries, fewer
    /// dare to have a child, but for those who drink from a well of their own.
    #[must_use]
    pub fn hope(&self, tribe: TribeId) -> f32 {
        let well = |b: &Building| {
            b.tribe == tribe && !b.gone && b.kind == BuildingKind::DeepWell && b.is_ready()
        };
        let draws = self.tribes[tribe.index()].groundwater > 0.0;
        if draws && self.buildings.iter().any(well) {
            1.0
        } else {
            (self.humidity() * self.humidity()).max(0.05)
        }
    }

    /// Whether she could conceive now, as far as it is up to her and her partner.
    fn can_conceive(&self, woman: &Person) -> bool {
        let well = |p: &Person| {
            p.is_up()
                && p.is_grown()
                && !p.is_wounded()
                && !p.sick
                && p.hunger < 0.9
                && p.thirst < 0.9
                && p.morale > 0.45
                && p.spot().distance(self.bases[p.base.index()].at) < CALL
        };
        woman.sex == Sex::Woman
            && woman.carrying.is_none()
            && woman.recovery <= 0.0
            && well(woman)
            && woman.partner.is_some_and(|id| {
                let partner = &self.people[id.index()];
                partner.base == woman.base && well(partner)
            })
    }

    /// How likely the birth of `mother` goes wrong where she is now.
    #[must_use]
    pub fn birth_risk(&self, mother: &Person) -> f32 {
        let home = self.bases[mother.base.index()].at;
        let ways = self.ways(mother.tribe);
        let away = mother.spot().distance(home) > CALL && !ways.born_on_the_road;
        // The best of the nurses who can come.
        let nurse = self
            .folk(mother.tribe)
            .filter(|p| p.profession == Profession::Nurse && p.is_up() && p.id != mother.id)
            .filter(|p| p.spot().distance(mother.spot()) < CALL)
            .map(|p| p.attributes.gift(Profession::Nurse) * (0.8 + 0.8 * p.skill))
            .fold(0.0, f32::max);
        let infirmary = self
            .buildings_of(mother.base)
            .any(|b| b.kind == BuildingKind::Infirmary && b.is_ready());
        let mut risk = match (nurse > 0.0, infirmary && !away) {
            (false, _) => BIRTH_RISKS[0],
            (true, false) => BIRTH_RISKS[1] / nurse,
            (true, true) => BIRTH_RISKS[2] / nurse,
        };
        if mother.hunger > 0.9 || mother.thirst > 0.9 || mother.is_wounded() || mother.sick {
            risk *= 2.0;
        }
        if away {
            risk *= 1.5;
        }
        (risk * ways.birth_risk / mother.toughness()).min(0.6)
    }

    /// Once a second: how many of the children of each base nurses look after.
    pub(crate) fn look_after(&mut self) {
        for i in 0..self.bases.len() {
            let id = self.bases[i].id;
            let nurses = |b: &Building| b.kind == BuildingKind::Nursery && b.is_ready();
            let nurseries = self.buildings_of(id).filter(|b| nurses(b));
            let able: f32 = nurseries
                .flat_map(|b| self.staff(b.id))
                .map(|p| NURSED * p.attributes.gift(Profession::Nurse))
                .sum();
            let children = self.residents(id).filter(|p| !p.is_grown()).count();
            self.bases[i].reared = (able / children.max(1) as f32).min(1.0);
        }
    }

    /// What a tick does to a child, a couple and a woman who expects.
    pub(crate) fn grow(&mut self, i: usize) {
        let ways = self.ways(self.people[i].tribe);
        let reared = self.bases[self.people[i].base.index()].reared;
        let person = &mut self.people[i];
        if !person.is_up() {
            return;
        }
        // Where somebody looks after the children, mothers are up sooner, and sooner have the next.
        person.recovery = (person.recovery - TICK * (1.0 + reared)).max(0.0);
        person.loss = (person.loss - 0.16 * TICK / (4.0 * DAY)).max(0.0);
        if !person.is_grown() {
            // A hungry child does not grow.
            if person.hunger < 1.0 {
                let before = person.years;
                let aged = (1.0 + REARED * reared) * TICK / (YEAR * ways.childhood);
                person.years += aged;
                person.nursed += aged * reared;
                let (id, now) = (person.id, person.years);
                if before < INFANCY && now >= INFANCY {
                    self.get_out(i);
                    self.people[i].task = Task::Idle;
                }
                if now >= GROWN {
                    self.bring_out(i);
                    self.events.push(Event::Grown(id));
                }
            }
            return;
        }
        if let Some(carrying) = &mut person.carrying {
            carrying.done += TICK / PREGNANCY;
            if carrying.done >= 1.0 {
                self.give_birth(i);
                return;
            }
        }
        if !(self.tick + i as u64).is_multiple_of(u64::from(TICKS_PER_SECOND)) {
            return;
        }
        self.pair(i);
        let mother = &self.people[i];
        // Marching so late can cost the child.
        let marches = mother.task == Task::March && mother.velocity != glam::Vec2::ZERO;
        if marches
            && mother.is_spared()
            && !ways.born_on_the_road
            && self.chance.unit() < 1.0 / 180.0
        {
            self.miscarry(i);
        }
        let mother = &self.people[i];
        if self.can_conceive(mother)
            && self.hindrance(mother.base).is_none()
            && self.chance.unit() < self.hope(mother.tribe) * (1.0 + reared) / (WAIT * ways.wait)
        {
            let mother = &mut self.people[i];
            mother.carrying = mother.partner.map(|father| Carrying { done: 0.0, father });
        }
    }

    /// Whom a nurse looked after has more of what the better of their parents has, now that they are
    /// grown: the more, the more of their childhood they were in good hands.
    fn bring_out(&mut self, i: usize) {
        let child = &self.people[i];
        let Some([mother, father]) = child.parents else {
            return;
        };
        let share = BROUGHT_OUT * (child.nursed / GROWN).min(1.0);
        let parents = [mother, father].map(|id| {
            let parent = &self.people[id.index()];
            (parent.sex, parent.attributes)
        });
        let grown = child.attributes.brought_out(child.sex, &parents, share);
        self.people[i].attributes = grown;
    }

    /// Finds a partner for `i`, or lets go of one who is gone.
    fn pair(&mut self, i: usize) {
        let person = &self.people[i];
        if let Some(partner) = person.partner {
            let partner = &self.people[partner.index()];
            if !partner.is_here() || partner.tribe != person.tribe {
                self.people[i].partner = None;
            }
            return;
        }
        if person.sex != Sex::Woman || self.chance.unit() > MEETING {
            return;
        }
        let partner = self
            .residents(person.base)
            .find(|p| p.sex == Sex::Man && self.may_unite(person.tribe, person.id, p.id).is_ok());
        if let Some(partner) = partner.map(|p| p.id) {
            self.unite(self.people[i].id, partner);
        }
    }

    /// Whether the two would become a couple.
    ///
    /// # Errors
    ///
    /// If either is not of `tribe`, or they would not.
    pub fn may_unite(&self, tribe: TribeId, a: PersonId, b: PersonId) -> Result<(), Refusal> {
        let find = |id: PersonId| {
            let person = self.people.get(id.index());
            person
                .filter(|p| p.tribe == tribe && p.is_here())
                .ok_or(Refusal::NotYours)
        };
        let (a, b) = (find(a)?, find(b)?);
        let match_ = a.is_single() && b.is_single() && a.sex != b.sex;
        (match_ && a.base == b.base && !a.is_kin(b))
            .then_some(())
            .ok_or(Refusal::NoMatch)
    }

    /// What the children of `a` and `b` would be best at, and how well suited they would be on
    /// average.
    #[must_use]
    pub fn promise(&self, a: PersonId, b: PersonId) -> (Profession, f32) {
        let (a, b) = (&self.people[a.index()], &self.people[b.index()]);
        let (mother, father) = if a.sex == Sex::Woman { (a, b) } else { (b, a) };
        let children =
            Sex::ALL.map(|sex| Attributes::expected(sex, &mother.attributes, &father.attributes));
        let suit = |trade: Profession| children.iter().map(|c| c.suit(trade)).sum::<f32>() / 2.0;
        let all = Profession::TRADES.map(|trade| (trade, suit(trade)));
        let first = all[0];
        all.into_iter()
            .fold(first, |best, one| if one.1 > best.1 { one } else { best })
    }

    pub(crate) fn unite(&mut self, a: PersonId, b: PersonId) {
        self.people[a.index()].partner = Some(b);
        self.people[b.index()].partner = Some(a);
    }

    fn miscarry(&mut self, i: usize) {
        let mother = &mut self.people[i];
        if mother.carrying.take().is_some() {
            mother.recovery = RECOVERY;
            mother.loss = 0.16;
            let id = mother.id;
            self.events.push(Event::Miscarried(id));
        }
    }

    /// A wound can cost an expecting woman the child.
    pub(crate) fn shock(&mut self, i: usize) {
        let person = &self.people[i];
        if person.carrying.is_some() {
            let risk = if person.is_spared() { 0.25 } else { 0.1 };
            if self.chance.unit() < risk {
                self.miscarry(i);
            }
        }
    }

    fn give_birth(&mut self, i: usize) {
        let risk = self.birth_risk(&self.people[i]);
        let mother = &mut self.people[i];
        let Some(carrying) = mother.carrying.take() else {
            return;
        };
        let (id, tribe, base) = (mother.id, mother.tribe, mother.base);
        self.people[i].recovery = RECOVERY * self.ways(tribe).recovery;
        if self.chance.unit() < risk {
            // She bleeds, and a medic can still save her.
            self.get_out(i);
            let mother = &mut self.people[i];
            mother.health = 1.0;
            mother.down = Some(crate::combat::BLEEDING);
            mother.task = Task::Idle;
            mother.velocity = glam::Vec2::ZERO;
            mother.order = None;
            mother.way.clear();
            mother.recovery = 3.0 * RECOVERY;
            self.events.push(Event::HardBirth(id));
            if self.chance.unit() < 0.35 {
                self.people[i].loss = 0.16;
                self.events.push(Event::Stillborn(id));
                return;
            }
        }
        let sex = Sex::ALL[self.chance.below(2)];
        let parents = [id, carrying.father];
        let [mother, father] = parents.map(|p| self.people[p.index()].attributes);
        let (attributes, gifts) = Attributes::inherit(sex, &mother, &father, &mut self.chance);
        let at = self.people[i].spot();
        let child = self.add_person(tribe, base, at, sex);
        let last = self.people[i].name.split(' ').nth(1).map(str::to_owned);
        let child = &mut self.people[child.index()];
        if let (Some(last), Some(first)) = (last, child.name.split(' ').next()) {
            child.name = format!("{first} {last}");
        }
        child.attributes = attributes;
        child.gifts = Some(gifts);
        child.years = 0.0;
        child.parents = Some(parents);
        child.hunger = 0.2;
        child.thirst = 0.2;
        child.fatigue = 0.0;
        let child = child.id;
        self.tribes[tribe.index()].born += 1;
        self.events.push(Event::Born(child));
        self.cradle(child.index());
    }

    /// Where children are kept: the nearest shelter or camp of `i`'s base.
    pub(crate) fn haven(&self, i: usize) -> Option<BuildingId> {
        let person = &self.people[i];
        let far = |at: glam::Vec2| at.distance_squared(person.spot());
        self.buildings_of(person.base)
            .filter(|b| b.is_ready())
            .filter(|b| b.kind.is_home())
            .min_by(|a, b| far(a.at).total_cmp(&far(b.at)))
            .map(|b| b.id)
    }

    /// Carries the infant `i` indoors.
    pub(crate) fn cradle(&mut self, i: usize) {
        let haven = self.haven(i);
        let infant = &mut self.people[i];
        infant.velocity = glam::Vec2::ZERO;
        if let Some(haven) = haven
            && infant.is_outside()
        {
            infant.place = Place::Inside(haven);
            infant.task = Task::Hide { haven };
            self.physics.remove(Unit::Person(infant.id));
        }
    }

    /// What it does to a tribe when a building people live in falls: some of the children in it
    /// are lost, and for a long time nobody dares to have another.
    pub(crate) fn mourn_home(&mut self, building: BuildingId, tribe: TribeId) {
        let there = |p: &Person| !p.is_grown() && p.place == Place::Inside(building);
        for i in 0..self.people.len() {
            if self.people[i].is_here() && there(&self.people[i]) && self.chance.unit() < RUINS {
                self.die(i, Cause::Ruins);
            }
        }
        let weight = self.ways(tribe).grief;
        let tribe = &mut self.tribes[tribe.index()];
        tribe.fear = TERROR;
        tribe.grief = (tribe.grief + 0.08 * weight).min(0.25 * weight);
    }

    /// Those close to `i` mourn more than the others.
    pub(crate) fn mourn(&mut self, i: usize) {
        let gone = self.people[i].clone();
        for person in self.people.iter_mut().filter(|p| p.is_here()) {
            if person.partner == Some(gone.id)
                || person.parents.is_some_and(|p| p.contains(&gone.id))
                || gone.parents.is_some_and(|p| p.contains(&person.id))
            {
                person.loss = 0.16;
            }
        }
    }

    /// The children only `i` looked after go where `i` goes.
    pub(crate) fn take_children(&mut self, i: usize) {
        let id = self.people[i].id;
        for c in 0..self.people.len() {
            let child = &self.people[c];
            let Some(parents) = child.parents else {
                continue;
            };
            if !child.is_here() || child.is_grown() || !parents.contains(&id) {
                continue;
            }
            let tribe = child.tribe;
            let stays = parents.iter().any(|p| {
                let parent = &self.people[p.index()];
                *p != id && parent.is_here() && parent.tribe == tribe && parent.task != Task::Leave
            });
            if !stays {
                self.leave(c);
            }
        }
    }

    /// Asked once a second: whether `tribe` is over because no other generation can follow.
    pub(crate) fn fade(&mut self, tribe: TribeId) -> Option<Defeat> {
        let lasts = self.census(tribe).has_future();
        let tribe = &mut self.tribes[tribe.index()];
        tribe.fading = if lasts { 0.0 } else { tribe.fading + 1.0 };
        (tribe.fading >= FADING).then_some(Defeat::Childless)
    }

    /// Everybody `tribe` lost, by what became of them.
    pub fn lost(&self, tribe: TribeId) -> impl Iterator<Item = &Person> {
        self.people
            .iter()
            .filter(move |p| p.tribe == tribe && p.fate != Fate::Here)
    }
}
