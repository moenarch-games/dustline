//! What becomes of those who are beaten: a tribe can be taken, not only wiped out.
//!
//! A tribe that gives quarter ([`Tribe::quarter`]) spares who does not fight, and those do not fight
//! it. When nobody at a camp fights any more and enough of its soldiers stand there for a while, the
//! camp yields: it is theirs with its buildings, its store and everybody near it. They do not stay
//! gladly at first, see [`crate::custody`]. Who gives no quarter shoots everybody, burns
//! what it finds and is fought by everybody to the last; to them only the children come.
//!
//! Out on the land they take single people and vehicles in the same way, see [`crate::capture`].
//!
//! [`Tribe::quarter`]: crate::world::Tribe::quarter

use glam::Vec2;

use crate::building::{Base, Building, BuildingKind};
use crate::clan::Clan;
use crate::combat::HOMELAND;
use crate::command::{Order, Refusal};
use crate::custody::UPROOTED;
use crate::goods::{Resource, Stock};
use crate::ids::{BaseId, BuildingId, PersonId, TribeId, Unit};
use crate::people::{PATIENCE, Person, Place, Profession, Task};
use crate::vehicle::{Vehicle, VehicleKind};
use crate::world::{BASE_REACH, Event, World};

/// Soldiers it takes to hold a camp, and how near to it they stand.
pub const HOLDERS: usize = 3;
pub const HOLD: f32 = 28.0;
/// How near to it one of its own who can fight keeps it from yielding.
pub const DEFENDED: f32 = 48.0;
/// Seconds until it yields.
pub const YIELDING: f32 = 15.0;

impl World {
    /// Whether `person` takes part in fights: with a rifle, or sent to fight without one.
    #[must_use]
    pub fn fights(&self, person: &Person) -> bool {
        self.bears_rifle(person)
            || matches!(
                person.order,
                Some(Order::Attack { .. } | Order::Go { engage: true, .. })
            )
    }

    /// Whether `person` can fight now.
    pub(crate) fn is_fit(&self, person: &Person) -> bool {
        person.is_up() && !person.is_wounded() && self.fights(person)
    }

    /// Who stands in the camp of `base` with enough soldiers while nobody there can fight, if it is one
    /// tribe alone and gives quarter.
    fn holder_of(&self, base: &Base) -> Option<TribeId> {
        let near = |at: Vec2, reach: f32| at.distance_squared(base.at) < reach * reach;
        let mut held: Vec<(TribeId, usize)> = Vec::new();
        for person in self.people.iter().filter(|p| p.is_here()) {
            if person.tribe == base.tribe {
                if near(person.spot(), DEFENDED) && self.is_fit(person) {
                    return None;
                }
            } else if near(person.spot(), HOLD)
                // Whoever shoots from afar holds nothing.
                && person.profession == Profession::Soldier
                && person.is_soldier()
                && person.is_up()
                && self.is_hostile(person.tribe, base.tribe)
            {
                match held.iter_mut().find(|(tribe, _)| *tribe == person.tribe) {
                    Some((_, count)) => *count += 1,
                    None => held.push((person.tribe, 1)),
                }
            }
        }
        let gun = |v: &Vehicle| v.is_manned() && near(v.spot(), DEFENDED);
        if self.vehicles_of(base.tribe).any(gun) {
            return None;
        }
        match held[..] {
            [(by, count)] if count >= HOLDERS && self.tribes[by.index()].quarter => Some(by),
            _ => None,
        }
    }

    /// Once a second: counts for how long camps are held, and lets them yield.
    pub(crate) fn besiege(&mut self) {
        for i in 0..self.bases.len() {
            let base = &self.bases[i];
            if base.lost {
                continue;
            }
            let held = self.holder_of(base).map(|by| match base.held {
                Some((before, seconds)) if before == by => (by, seconds + 1.0),
                _ => (by, 1.0),
            });
            self.bases[i].held = held;
            if let Some((by, seconds)) = held
                && seconds >= YIELDING
            {
                self.take_camp(BaseId(i as u32), by);
            }
        }
    }

    /// `old` becomes a base of `by`, with who is near and does not fight; with a tribe's last camp
    /// goes everybody who does not fight, wherever they are.
    fn take_camp(&mut self, old: BaseId, by: TribeId) {
        let new = BaseId(self.bases.len() as u32);
        let base = &mut self.bases[old.index()];
        let (of, at) = (base.tribe, base.at);
        let taken = Base {
            id: new,
            tribe: by,
            focus: None,
            held: None,
            reared: 0.0,
            ..base.clone()
        };
        base.lost = true;
        base.held = None;
        base.stock = Default::default();
        self.bases.push(taken);
        self.tribes[of.index()].struck_by = Some(by);
        let mut moved = Vec::new();
        for building in &mut self.buildings {
            if building.base == old && !building.gone {
                building.base = new;
                building.tribe = by;
                moved.push(building.id);
                if building.kind == BuildingKind::DeepWell {
                    // The water is under the well, whoever draws it.
                    self.tribes[by.index()].groundwater = self.tribes[of.index()].groundwater;
                }
            }
        }
        self.tell_of(&moved, of, by);
        let last = self.bases_of(of).next().is_none();
        let yields = |spot: Vec2| last || spot.distance(at) < HOMELAND;
        let mut people = 0;
        for i in 0..self.people.len() {
            let person = &self.people[i];
            if person.tribe == of
                && person.is_here()
                && yields(person.spot())
                && !self.is_fit(person)
            {
                self.join(i, new);
                people += 1;
            }
        }
        for i in 0..self.vehicles.len() {
            let vehicle = &self.vehicles[i];
            if vehicle.tribe == of
                && !vehicle.gone
                && yields(vehicle.spot())
                && !vehicle.is_manned()
            {
                self.hand_over(i, new);
            }
        }
        self.events.push(Event::Yielded {
            base: new,
            of,
            people,
        });
    }

    /// The camp people of `base` go to when it is no more: the nearest other one of its tribe.
    #[must_use]
    pub fn next_camp(&self, base: BaseId) -> Option<BaseId> {
        let Base { tribe, at, .. } = self.bases[base.index()];
        self.bases_of(tribe)
            .filter(|other| other.id != base)
            .min_by(|a, b| a.at.distance(at).total_cmp(&b.at.distance(at)))
            .map(|other| other.id)
    }

    /// What burning `base` would leave to carry away: its store, and scrap of its buildings.
    #[must_use]
    pub fn spoils(&self, base: BaseId) -> Stock {
        let of = &self.bases[base.index()];
        let salvage = self.ways(of.tribe).salvage;
        let standing = self.buildings_of(base);
        let scrap: f32 = standing.map(|b| b.kind.spec().scrap * b.built).sum();
        let mut spoils = of.stock;
        spoils[Resource::Scrap] += salvage * scrap;
        spoils
    }

    /// How many shelters those who live at `base` would take along to the next camp if it burnt: as many as they
    /// sleep in, of those that stand there and the camp itself.
    #[must_use]
    pub fn tents(&self, base: BaseId) -> usize {
        let sleeps = |b: &&Building| b.is_ready() && b.kind.spec().beds > 0;
        let standing = self.buildings_of(base).filter(sleeps).count();
        let beds = BuildingKind::Shelter.spec().beds;
        let grown = self.residents(base).filter(|p| p.is_grown()).count();
        standing.min(grown.div_ceil(beds))
    }

    /// `tribe` burns its camp `base` down. Everybody of theirs who is there takes along what the next camp
    /// lacks most, as much as they can carry; the rest stays behind for whoever comes.
    pub(crate) fn burn_camp(&mut self, tribe: TribeId, base: BaseId) -> Result<(), Refusal> {
        let old = self.bases.get(base.index());
        let old = old.filter(|b| b.tribe == tribe && !b.lost);
        let (at, held) = old.map(|b| (b.at, b.held)).ok_or(Refusal::NotYours)?;
        if held.is_some() {
            return Err(Refusal::Beset);
        }
        let next = self.next_camp(base).ok_or(Refusal::LastCamp)?;
        let mut spoils = self.spoils(base);
        let tents = self.tents(base);
        self.clear_away(base);
        for _ in 0..tents {
            self.pitch(next);
        }
        self.bases[base.index()].stock = Stock::default();
        // What each takes along follows from what those before them carry.
        let before = self.bases[next.index()].stock;
        for i in 0..self.people.len() {
            let person = &self.people[i];
            let near = person.spot().distance(at) < BASE_REACH;
            if person.tribe != tribe || !person.is_here() {
                continue;
            }
            let free = person.is_up() && person.is_outside() && person.load.is_none();
            if near && free && !person.is_infant() {
                let most = person.load_limit() * self.ways(tribe).load;
                if let Some(good) = self.shortest(next, |good| spoils[good] >= 1.0) {
                    let load = spoils.take(good, most);
                    self.people[i].load = Some((good, load));
                    self.bases[next.index()].stock[good] += load;
                }
            }
            let person = &mut self.people[i];
            if person.base == base {
                person.base = next;
                person.task = Task::Idle;
                person.way.clear();
            }
        }
        self.bases[next.index()].stock = before;
        for vehicle in &mut self.vehicles {
            if vehicle.base == base {
                vehicle.base = next;
            }
        }
        self.spill(at, spoils, 1.0);
        self.events.push(Event::Burnt(base));
        Ok(())
    }

    /// Leaves a `share` of `goods` lying around `at`.
    pub(crate) fn spill(&mut self, at: Vec2, goods: Stock, share: f32) {
        for (i, good) in Resource::ALL.into_iter().enumerate() {
            let amount = goods[good] * share;
            if amount > 4.0 {
                let aside = crate::land::heading(i as f32 * 1.6) * 3.0;
                self.add_deposit(good, at + aside, amount, None);
            }
        }
    }

    /// Gives the camp `base` to `by` as if it had yielded, for measurements and tests.
    pub fn hand_camp(&mut self, base: BaseId, by: TribeId) -> BaseId {
        self.take_camp(base, by);
        BaseId(self.bases.len() as u32 - 1)
    }

    /// Has somebody leave for good, for measurements and tests.
    pub fn send_away(&mut self, person: PersonId) {
        self.leave(person.index());
    }

    /// Takes the camp `base` off the land with all that is in it. Who lives there goes to another camp.
    pub fn clear_away(&mut self, base: BaseId) {
        let there = self.buildings_of(base).map(|b| b.id);
        for building in there.collect::<Vec<_>>() {
            for i in 0..self.people.len() {
                if self.people[i].place == Place::Inside(building) {
                    self.get_out(i);
                    self.people[i].task = Task::Idle;
                }
            }
            self.wreck_building(building.index());
        }
    }

    /// Everybody hears whose `buildings` of `of` are now; `of` itself knows where it lived.
    fn tell_of(&mut self, buildings: &[BuildingId], of: TribeId, by: TribeId) {
        let now = self.seconds();
        for (tribe, known) in self.known.iter_mut().enumerate() {
            let tribe = TribeId(tribe as u32);
            known.hand_over(buildings, &self.buildings, tribe, (of, by), now);
        }
    }

    /// Whether `tribe` can build and make what only `clan` can: as that people itself, or as long as
    /// one of them who is grown lives with it.
    #[must_use]
    pub fn has_craft(&self, tribe: TribeId, clan: Clan) -> bool {
        let taught = |p: &Person| p.is_grown() && self.clan(p.origin) == clan;
        self.clan(tribe) == clan || self.folk(tribe).any(taught)
    }

    /// What `tribe` can build beside a camp.
    pub fn buildings_for(&self, tribe: TribeId) -> impl Iterator<Item = BuildingKind> {
        let shared = BuildingKind::ALL
            .into_iter()
            .filter(|kind| *kind != BuildingKind::Camp && kind.owner().is_none());
        let owned = BuildingKind::ALL.into_iter();
        let owned = owned.filter(move |k| k.owner().is_some_and(|c| self.has_craft(tribe, c)));
        shared.chain(owned)
    }

    /// What the workshops of `tribe` can make.
    pub fn vehicles_for(&self, tribe: TribeId) -> impl Iterator<Item = VehicleKind> {
        VehicleKind::ALL
            .into_iter()
            .filter(move |k| k.owner().is_none_or(|clan| self.has_craft(tribe, clan)))
    }

    /// `i` belongs to `base` from now on, and to its tribe.
    pub(crate) fn join(&mut self, i: usize, base: BaseId) {
        self.get_out(i);
        let by = self.bases[base.index()].tribe;
        let from = self.people[i].tribe;
        let mourned = self.tribes[from.index()].grief;
        let person = &mut self.people[i];
        person.tribe = by;
        person.base = base;
        person.order = None;
        person.plated = false;
        person.training = None;
        person.squad = None;
        person.aim = None;
        person.load = None;
        person.way.clear();
        person.task = Task::Idle;
        person.despair = 0.0;
        if person.origin == by {
            // Back among their own.
            person.uprooted = 0.0;
            person.kept = false;
            person.morale = person.morale.max(0.6);
        } else {
            person.uprooted = UPROOTED + mourned;
            person.kept = true;
            // Nobody leaves them their rifle.
            if person.profession.is_armed() {
                (person.profession, person.skill) = (Profession::Hand, 0.0);
            }
            person.morale = person.morale.clamp(0.45, 0.6);
        }
        let id = person.id;
        if self.people[i].is_infant() {
            self.cradle(i);
        }
        self.tribes[by.index()].taken_in += 1;
        self.events.push(Event::TakenIn { person: id, by });
    }

    /// Vehicle `i` belongs to `base` from now on.
    pub(crate) fn hand_over(&mut self, i: usize, base: BaseId) {
        let id = self.vehicles[i].id;
        self.release(Unit::Vehicle(id));
        let crew = self.vehicles[i].driver.into_iter();
        let crew: Vec<_> = crew
            .chain(self.vehicles[i].riders.iter().copied())
            .collect();
        for person in crew {
            self.get_out(person.index());
        }
        let vehicle = &mut self.vehicles[i];
        vehicle.tribe = self.bases[base.index()].tribe;
        vehicle.base = base;
        vehicle.aim = None;
    }

    /// Whether the last camp of `tribe` stands and is another's.
    pub(crate) fn is_conquered(&self, tribe: TribeId) -> bool {
        let last = self.bases.iter().rev().find(|b| b.tribe == tribe);
        last.is_some_and(|base| self.buildings[base.camp.index()].tribe != tribe)
    }

    /// Who takes the people of a beaten `tribe` in: whoever struck it last, if they have a camp.
    fn victor(&self, tribe: TribeId) -> Option<BaseId> {
        let by = self.tribes[tribe.index()].struck_by?;
        let alive = by != tribe && self.tribes[by.index()].defeat.is_none();
        let ruins = self.bases.iter().find(|b| b.tribe == tribe)?.at;
        self.bases_of(by)
            .filter(|_| alive)
            .min_by(|a, b| {
                let far = |at: Vec2| at.distance_squared(ruins);
                far(a.at).total_cmp(&far(b.at))
            })
            .map(|b| b.id)
    }

    /// Ends `tribe`. Who gave quarter takes in everybody who is left, with what they drive; else only the
    /// children come, and the others walk away.
    pub(crate) fn scatter(&mut self, tribe: TribeId) {
        let victor = self.victor(tribe);
        let quarter = victor.is_some_and(|base| {
            let by = self.bases[base.index()].tribe;
            self.tribes[by.index()].quarter
        });
        for i in 0..self.people.len() {
            let person = &self.people[i];
            if person.tribe != tribe || !person.is_here() {
                continue;
            }
            let joins = quarter || !person.is_grown();
            match victor.filter(|_| joins) {
                Some(base) => self.join(i, base),
                None if self.people[i].is_infant() => self.leave(i),
                None => {
                    self.release(Unit::Person(self.people[i].id));
                    let person = &mut self.people[i];
                    person.training = None;
                    person.squad = None;
                    person.despair = PATIENCE;
                    person.task = Task::Leave;
                }
            }
        }
        for i in 0..self.vehicles.len() {
            if self.vehicles[i].tribe != tribe || self.vehicles[i].gone {
                continue;
            }
            match victor.filter(|_| quarter) {
                Some(base) => self.hand_over(i, base),
                None => {
                    self.release(Unit::Vehicle(self.vehicles[i].id));
                    self.vehicles[i].aim = None;
                }
            }
        }
    }
}
