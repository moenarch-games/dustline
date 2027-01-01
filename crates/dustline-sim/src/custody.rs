//! The unwilling: whoever was taken from their own people may run away until they have settled.
//!
//! Not from *closed* work, though: in the buildings of the camp they are under everybody's eyes. Whoever is taken
//! is kept at the camp ([`Person::kept`]), from where nobody runs either, until their leader lets them out: from
//! then on they can go whenever they are not at closed work. Whoever runs goes to their own people, or to
//! the next others if those have no camp any more, tells them what they saw and takes up arms. Whoever is let
//! go does neither.

use glam::Vec2;

use crate::building::Base;
use crate::combat::HOMELAND;
use crate::command::Refusal;
use crate::goods::Resource;
use crate::ids::{BaseId, PersonId, TribeId, Unit};
use crate::people::{DAY, Person, Place, Profession, Task};
use crate::world::{Event, THIRST, World};

/// How often in a day of open work somebody would run whose tribe mourned nobody when it was taken: about
/// half of them do on the first day. What it mourned comes on top. It fades as they settle
/// ([`crate::people::SETTLING`]).
pub const UPROOTED: f32 = 0.8;

/// Metres to a soldier of who took them within which nobody runs on the way home.
pub const LED: f32 = 30.0;
/// How many of those who are let go stay of their own accord if their people have no camp any more.
pub const STAYS: f32 = 0.5;

/// What holding, burning or letting go of a camp that was just taken turns on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stake {
    /// The grown who were taken and did not settle yet, and the grown who belong to the tribe.
    pub taken: usize,
    pub own: usize,
    /// At the camp they would be brought to: free beds, free places of closed work, and for how many days food and
    /// water last with them.
    pub beds: usize,
    pub places: usize,
    pub days: f32,
    /// Whether their own people have no camp any more.
    pub homeless: bool,
    /// How many of them have nothing to do there from which they cannot run, and how many soldiers of ours are there
    /// to watch them.
    pub idle: usize,
    pub soldiers: usize,
}

/// How many captives without closed work a soldier who lives at their camp keeps an eye on; anybody else of ours
/// who is grown watches one.
pub const WATCHED: usize = 3;

/// Who is kept in at a camp without closed work, and how many of them nobody watches.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Watch {
    pub idle: usize,
    pub loose: usize,
}

impl Profession {
    /// Whether the work of it is done in the camp, where nobody can run away.
    #[must_use]
    pub const fn is_closed(self) -> bool {
        matches!(
            self,
            Self::Farmer | Self::Miner | Self::Mechanic | Self::Medic | Self::Nurse
        )
    }
}

impl World {
    /// Whether `person` is where nobody has an eye on them: far from the camp, or let out and not at closed work.
    #[must_use]
    pub fn is_in_the_open(&self, person: &Person) -> bool {
        if matches!(person.place, Place::Inside(_)) {
            return false;
        }
        let far = |at: glam::Vec2| at.distance(person.spot()) > HOMELAND;
        if self.bases_of(person.tribe).all(|base| far(base.at)) {
            return !(person.kept && self.is_led_away(person));
        }
        match person.task {
            Task::Gather { .. } | Task::Deliver | Task::Ride | Task::Scout { .. } => true,
            Task::Work { building, .. } => {
                let trade = self.buildings[building.index()].kind.spec().trade;
                !trade.is_some_and(Profession::is_closed)
            }
            Task::Treat { .. } => false,
            _ => !person.kept,
        }
    }

    /// Whether one of those who took `person` walks beside them with a rifle.
    #[must_use]
    pub fn is_led_away(&self, person: &Person) -> bool {
        let near =
            |p: &&Person| p.spot().distance_squared(person.spot()) < LED * LED && p.is_outside();
        self.folk(person.tribe)
            .any(|p| p.uprooted <= 0.0 && near(&p) && self.is_fit(p))
    }

    /// How fast somebody who was taken settles: faster among many who belong here than among their own, and faster
    /// with closed work they are good at than with nothing to do.
    #[must_use]
    pub fn ease(&self, person: &Person) -> f32 {
        let (mut ours, mut all) = (0.0, 0.0);
        for one in self.residents(person.base).filter(|p| p.is_grown()) {
            all += 1.0;
            ours += f32::from(u8::from(one.uprooted <= 0.0));
        }
        let trade = person.training.map_or(person.profession, |t| t.to);
        let work = if trade.is_closed() {
            let places = self.places_for(person.base, trade) as f32;
            let hands = self.hands_for(person.base, trade).max(1) as f32;
            (places / hands).min(1.0) * person.attributes.gift(trade).min(2.0)
        } else {
            0.0
        };
        let all: f32 = all;
        (0.5 + ours / all.max(1.0)) * (0.5 + work)
    }

    /// How well those are watched at `base` who are kept in and have no closed work.
    #[must_use]
    pub fn watch_over(&self, base: BaseId) -> Watch {
        let (mut idle, mut eyes) = (0, 0);
        let mut at_work = [0_usize; Profession::ALL.len()];
        for person in self.residents(base).filter(|p| p.is_up() && p.is_grown()) {
            let trade = person.training.map_or(person.profession, |t| t.to);
            match person.uprooted > 0.0 {
                true if !person.kept => {}
                true if trade.is_closed() => at_work[trade as usize] += 1,
                true => idle += 1,
                false if person.is_soldier() => eyes += WATCHED,
                false => eyes += 1,
            }
        }
        let closed = Profession::TRADES.into_iter().filter(|t| t.is_closed());
        for trade in closed {
            idle += at_work[trade as usize].saturating_sub(self.places_for(base, trade));
        }
        Watch {
            idle,
            loose: idle.saturating_sub(eyes),
        }
    }

    /// How easily `person`, who was taken, can run now: 1 in the open, less where too few watch over those who
    /// have nothing to do, 0 elsewhere.
    fn freedom(&self, person: &Person, watches: &[Watch]) -> f32 {
        if self.is_in_the_open(person) {
            return 1.0;
        }
        let watch = watches[person.base.index()];
        let busy = person.training.map_or(person.profession, |t| t.to);
        let inside = matches!(person.place, Place::Inside(_));
        if !person.kept || busy.is_closed() || inside || watch.loose == 0 {
            return 0.0;
        }
        watch.loose as f32 / watch.idle as f32
    }

    /// Once a second: who of the unwilling runs from where they work.
    pub(crate) fn keep_custody(&mut self) {
        let bases = (0..self.bases.len()).map(|base| BaseId(base as u32));
        let watches: Vec<Watch> = bases.map(|base| self.watch_over(base)).collect();
        for i in 0..self.people.len() {
            let person = &self.people[i];
            if person.uprooted > 0.0 && (self.tick / 20 + i as u64).is_multiple_of(5) {
                self.people[i].ease = self.ease(person);
            }
        }
        for i in 0..self.people.len() {
            let person = &self.people[i];
            if person.uprooted > 0.0
                && person.is_up()
                && person.is_grown()
                && let free = self.freedom(person, &watches)
                && free > 0.0
                && self.chance.unit() < free * person.uprooted / DAY
            {
                self.run_away(i);
            }
        }
    }

    /// Whom somebody taken from `own` would run to from `from`: their own people if they still have a camp,
    /// or else the nearest others who give quarter.
    #[must_use]
    pub fn refuge(&self, own: TribeId, from: TribeId, at: Vec2) -> Option<BaseId> {
        let near = |a: &&Base, b: &&Base| a.at.distance(at).total_cmp(&b.at.distance(at));
        let others = self.bases.iter().filter(|b| {
            !b.lost && self.is_hostile(b.tribe, from) && self.tribes[b.tribe.index()].quarter
        });
        let home = self.bases_of(own).min_by(near);
        home.or_else(|| others.min_by(near)).map(|base| base.id)
    }

    /// `i` runs, and tells those they come to about the camp they were kept in; without anybody to run to
    /// they are gone.
    fn run_away(&mut self, i: usize) {
        let person = &self.people[i];
        let (id, from, camp) = (person.id, person.tribe, person.base);
        let refuge = self.refuge(person.origin, from, person.spot());
        self.tribes[from.index()].ran += 1;
        self.release(Unit::Person(id));
        match refuge {
            Some(refuge) => {
                self.join(i, refuge);
                // They came of their own accord.
                (self.people[i].uprooted, self.people[i].kept) = (0.0, false);
                self.take_up_arms(i);
                self.tell_about(self.bases[refuge.index()].tribe, camp);
            }
            None => self.leave(i),
        }
        self.events.push(Event::Ran { person: id, from });
    }

    /// `i` wants to fight those they ran from, where the customs of who took them in allow it.
    fn take_up_arms(&mut self, i: usize) {
        let person = &self.people[i];
        let may = self.ways(person.tribe).bear_arms.contains(&person.sex);
        if may && !person.profession.is_armed() {
            self.people[i].graduate(Profession::Soldier, 0.0);
        }
    }

    /// `tribe` lets `people` go who have not settled: to their own, or away if those are no more. Their
    /// children go with them.
    pub(crate) fn let_go(&mut self, tribe: TribeId, people: &[PersonId]) -> Result<(), Refusal> {
        let mut go: Vec<PersonId> = people.to_vec();
        go.sort_unstable();
        go.dedup();
        go.retain(|id| {
            let person = self.people.get(id.index());
            person
                .is_some_and(|p| p.tribe == tribe && p.is_up() && p.is_grown() && p.uprooted > 0.0)
        });
        if go.is_empty() {
            return Err(Refusal::NobodyFree);
        }
        for id in go {
            let i = id.index();
            let person = &self.people[i];
            let home = self.next_of_kin(person.origin, person.spot());
            if home.is_none() && self.chance.unit() < STAYS {
                // Nobody waits for them, and nobody holds them: they stay with who let them choose.
                let person = &mut self.people[i];
                (person.uprooted, person.kept) = (0.0, false);
                continue;
            }
            self.release(Unit::Person(id));
            let Some(home) = home else {
                self.leave(i);
                continue;
            };
            self.join(i, home);
            for child in 0..self.people.len() {
                let of = self.people[child].parents.is_some_and(|p| p.contains(&id));
                let child_ = &self.people[child];
                if of && child_.tribe == tribe && child_.is_here() && !child_.is_grown() {
                    self.join(child, home);
                }
            }
        }
        Ok(())
    }

    /// The nearest camp the people of `own` still have.
    fn next_of_kin(&self, own: TribeId, at: Vec2) -> Option<BaseId> {
        let camps = self.bases_of(own);
        let near = camps.min_by(|a, b| a.at.distance(at).total_cmp(&b.at.distance(at)));
        near.map(|base| base.id)
    }

    /// What becoming of `base`, a camp of ours, turns on; nothing without captives there or without another camp.
    #[must_use]
    pub fn stake(&self, base: BaseId) -> Option<Stake> {
        let home = self.next_camp(base)?;
        let tribe = self.bases[base.index()].tribe;
        let captive = |p: &&Person| p.uprooted > 0.0 && p.is_grown();
        let origin = self.residents(base).find(captive)?.origin;
        let taken = self.residents(base).filter(captive).count();
        let own = self
            .folk(tribe)
            .filter(|p| p.uprooted <= 0.0 && p.is_grown());
        let at = self.bases[base.index()].at;
        let soldiers = self.folk(tribe).filter(|p| {
            p.is_soldier() && p.uprooted <= 0.0 && p.is_up() && p.spot().distance(at) < HOMELAND
        });
        let mouths = self.residents(home).count() + self.residents(base).count();
        let stock = &self.bases[home.index()].stock;
        let days =
            (stock[Resource::Water] / (THIRST * DAY)).min(stock[Resource::Food]) / mouths as f32;
        Some(Stake {
            taken,
            own: own.count(),
            beds: self.beds(home).saturating_sub(self.sleepers(home)),
            places: self.closed_places(home).0,
            days,
            homeless: self.bases_of(origin).next().is_none(),
            idle: taken.saturating_sub(self.closed_places(base).1),
            soldiers: soldiers.count(),
        })
    }

    /// The places of closed work at `base`: how many of them nobody has learnt the trade for, and all.
    #[must_use]
    pub fn closed_places(&self, base: BaseId) -> (usize, usize) {
        let mut free = 0;
        let mut all = 0;
        for trade in Profession::TRADES.into_iter().filter(|t| t.is_closed()) {
            let places = self.places_for(base, trade);
            all += places;
            free += places.saturating_sub(self.hands_for(base, trade));
        }
        (free, all)
    }

    /// The places at `base` for the work of `trade`.
    #[must_use]
    pub fn places_for(&self, base: BaseId, trade: Profession) -> usize {
        let there = self.buildings_of(base).filter(|b| b.is_ready());
        there
            .map(|b| b.kind.spec())
            .filter(|spec| spec.trade == Some(trade))
            .map(|spec| spec.places)
            .sum()
    }

    /// Who lives at `base` and knows `trade` or learns it.
    #[must_use]
    pub fn hands_for(&self, base: BaseId, trade: Profession) -> usize {
        let knows = |p: &&Person| p.training.map_or(p.profession, |t| t.to) == trade;
        self.residents(base).filter(knows).count()
    }
}
