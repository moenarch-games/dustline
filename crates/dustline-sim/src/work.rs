//! What people do by themselves: look after their needs, follow their profession, and carry out
//! orders on foot.
//!
//! [`World::decide`] picks a [`Task`] a few times a second; [`World::act`] carries it on every
//! tick. A task ends by becoming [`Task::Idle`], after which the next is picked.

use glam::Vec2;

use crate::body::Attribute;
use crate::building::{BuildingKind, SICKBEDS};
use crate::command::Order;
use crate::goods::Resource;
use crate::ids::{BaseId, BuildingId, DepositId, PersonId, Target, TribeId, Unit, VehicleId};
use crate::land::{Land, bearing, heading};
use crate::nav::Mover;
use crate::people::{DAY, Lack, PATIENCE, Person, Place, Profession, Task};
use crate::sight::Known;
use crate::vehicle::VehicleKind;
use crate::world::{CARRY_REACH, Event, FARMING, FOOD_PER_WATER, FORAY, THIRST, TICK, World};

const WALK: f32 = 2.7;
const RUN: f32 = 3.7;
/// Seconds of filling a pack.
const GATHERING: f32 = 5.0;
/// Seconds of a meal, and of a rest in a bed.
const MEAL: f32 = 5.0;
const NIGHT: f32 = 42.0;
/// What an ordinary miner digs in a second.
const DIGGING: f32 = 0.15;
/// How much of it is water where that is what they dig for: it only seeps.
const SEEPING: f32 = 0.5;
/// Days for which food is grown whatever water is left.
const LARDER: f32 = 2.5;
/// Needs beyond which people stop working and see to them.
const PECKISH: f32 = 0.55;
/// Need for which people go to the store under fire, and how far they do.
const DIRE: f32 = 0.85;
const BESIDE: f32 = 30.0;
const SLEEPY: f32 = 0.8;
/// How near to a post its guard still climbs up when enemies come.
const TO_ARMS: f32 = 14.0;
/// Within this of a camp somebody under orders goes to eat by themselves.
const NEAR_HOME: f32 = 70.0;
/// How close to a building's wall its door is.
const DOOR: f32 = 2.4;
/// An armed enemy this near scares people without weapons.
const FRIGHT: f32 = 24.0;
/// Seconds a medic needs at a bleeding person's side.
const BANDAGING: f32 = 4.0;
/// The health of somebody an ordinary medic saved.
const MENDED: f32 = 30.0;
/// How far from their place guards go for somebody.
const GUARDED: f32 = 36.0;
/// How near to a camp whoever falls back is there.
const BACK: f32 = 18.0;
/// Builders on one site, beyond which others look for something else.
const CREW: usize = 5;

impl World {
    /// Whether an armed enemy of `person` is within `reach`.
    pub(crate) fn in_danger(&self, person: &Person, reach: f32) -> bool {
        self.is_near_foe(person, reach, false)
    }

    /// The same, of the `merciless` alone if asked: those who give no quarter.
    fn is_near_foe(&self, person: &Person, reach: f32, merciless: bool) -> bool {
        let at = person.spot();
        let counts = |tribe: TribeId| !merciless || !self.tribes[tribe.index()].quarter;
        self.people.iter().any(|p| {
            p.is_soldier()
                && counts(p.tribe)
                && p.is_up()
                && p.is_outside()
                && p.spot().distance_squared(at) < reach * reach
                && self.is_hostile(person.tribe, p.tribe)
                && self.sees(person.tribe, Target::Person(p.id))
        }) || self.vehicles.iter().any(|v| {
            !v.gone
                && counts(v.tribe)
                && v.is_manned()
                && v.spot().distance_squared(at) < reach * reach
                && self.is_hostile(person.tribe, v.tribe)
                && self.sees(person.tribe, Target::Vehicle(v.id))
        })
    }

    /// Whether `person`'s base can still feed them.
    fn served(&self, person: &Person) -> bool {
        let base = &self.bases[person.base.index()];
        let has = |good, need: f32| need > 0.05 && base.stock[good] > 0.05;
        !base.lost
            && (has(Resource::Food, person.hunger) || has(Resource::Water, person.thirst))
            // One need being met does not wait for the other's supply.
            && (person.hunger > PECKISH && base.stock[Resource::Food] > 0.05
                || person.thirst > PECKISH && base.stock[Resource::Water] > 0.05
                || person.task == Task::Supper)
    }

    /// Whether hunger or thirst drives somebody to the store beside them past any enemy.
    fn must_eat(&self, person: &Person) -> bool {
        let store = &self.buildings[self.bases[person.base.index()].camp.index()];
        self.served(person)
            && (person.task == Task::Supper || person.hunger.max(person.thirst) > DIRE)
            && store.footprint().gap(person.spot()) < BESIDE
    }

    pub(crate) fn decide(&mut self, i: usize) {
        let person = &self.people[i];
        if !person.is_up() || person.task == Task::Leave {
            return;
        }
        if person.is_infant() {
            if person.is_outside() {
                self.cradle(i);
            }
            return;
        }
        if person.despair > PATIENCE {
            self.get_out(i);
            let person = &mut self.people[i];
            person.order = None;
            person.squad = None;
            person.training = None;
            person.way.clear();
            person.task = Task::Leave;
            return;
        }
        if self.bases[person.base.index()].lost {
            let tribe = person.tribe;
            let at = person.spot();
            let next = self
                .bases_of(tribe)
                .min_by(|a, b| a.at.distance(at).total_cmp(&b.at.distance(at)))
                .map(|b| b.id);
            if let Some(next) = next {
                self.people[i].base = next;
                self.people[i].task = Task::Idle;
            }
        }
        let task = self.choose(i);
        let person = &mut self.people[i];
        let changed = std::mem::discriminant(&person.task) != std::mem::discriminant(&task);
        if changed || person.task != task {
            let aboard = matches!(person.place, Place::Aboard(_)) && task == Task::Ride;
            if changed {
                person.way.clear();
            }
            person.task = task;
            if !aboard && !person.is_outside() {
                self.get_out(i);
            }
        }
    }

    #[allow(clippy::too_many_lines)]
    fn choose(&mut self, i: usize) -> Task {
        let person = &self.people[i];
        let base = &self.bases[person.base.index()];
        let home = base.at.distance(person.spot()) < NEAR_HOME && !base.lost;
        // A scout lives on the pack until it is empty, and sleeps when there is no more going on.
        let away = matches!(person.task, Task::Scout { .. }) && !home;
        let served = self.served(person) && !(away && person.rations > 0.3);
        let tired = person.fatigue > if away { 1.1 } else { SLEEPY }
            || matches!(person.task, Task::Rest { .. }) && person.fatigue > 0.06;
        let ill = person.is_wounded()
            || person.sick
            || person.is_in_labour()
            || matches!(person.task, Task::Rest { .. }) && person.health < 85.0;
        let weak = !person.is_grown() || person.is_spared();

        if let Place::Aboard(vehicle) = person.place {
            let vehicle = &self.vehicles[vehicle.index()];
            let drives = vehicle.driver == Some(person.id);
            let still = vehicle.speed.abs() < 0.5;
            // Whoever rides along does not get off when it is about to go somewhere.
            let leaves = !drives
                && vehicle.order.is_some_and(|order| match order {
                    Order::Guard { .. } => false,
                    // As long as whom it goes along with is still here, so is it.
                    Order::Escort { unit } => self
                        .unit_spot(unit)
                        .is_none_or(|at| base.at.distance(at) > NEAR_HOME),
                    _ => true,
                });
            // Nobody starves in their seat beside a full store.
            let starves = served && person.hunger.max(person.thirst) > DIRE;
            let breather = home
                && still
                && (!leaves || starves)
                && (served || tired)
                && !self.in_danger(person, 60.0);
            let done = drives && !vehicle.is_wanted() || !drives && person.order.is_none();
            if still && (done || breather) {
                return Task::Idle;
            }
            return Task::Ride;
        }

        let soldier = person.is_soldier();
        if let Some(order) = person.order {
            // A medic with a squad looks after it.
            if person.profession == Profession::Medic
                && let Some(task) = self.rescue(i)
            {
                return match person.task {
                    Task::Treat { patient, .. } if self.needs_medic(patient) => person.task,
                    _ => task,
                };
            }
            let calm = |world: &Self| !world.in_danger(person, 60.0);
            let settled = person.velocity == Vec2::ZERO
                || matches!(person.task, Task::Supper | Task::Rest { .. });
            let waits = match order {
                Order::Go { to, .. } => settled && person.spot().distance(to) < 90.0,
                Order::Man { .. } => true,
                Order::Guard { .. } | Order::Escort { .. } => settled,
                Order::Attack { .. } | Order::Home => false,
            };
            if let Order::Guard { at } = order
                && let Some(task) = self.relief(i, at)
            {
                return task;
            }
            if home && waits && (served || tired || person.is_wounded()) && calm(self) {
                if served {
                    return Task::Supper;
                }
                return self.rest(i);
            }
            return Task::March;
        }

        if soldier {
            let near = base.at;
            let foe = self.nearest_foe(i, 55.0).or_else(|| {
                (person.spot().distance(near) < 90.0)
                    .then(|| self.nearest_foe_to(person.tribe, near, 62.0))
                    .flatten()
            });
            if foe.is_some() && !person.is_wounded() {
                // Who guards from a post stays up there: it is what the post is for.
                if let Task::Work { building, .. } = person.task {
                    let post = &self.buildings[building.index()];
                    let near = post.at.distance(person.spot()) < TO_ARMS;
                    if post.kind.is_post() && post.is_ready() && near {
                        return person.task;
                    }
                }
                self.people[i].aim = foe;
                return Task::Fight;
            }
        } else if person.is_outside() && !self.must_eat(person) {
            let reach = if person.task == Task::Flee { 1.4 } else { 1.0 } * FRIGHT;
            let camp = base.camp;
            let cornered =
                base.lost || self.buildings[camp.index()].footprint().gap(person.spot()) < 7.0;
            if self.in_danger(person, reach) {
                if weak && let Some(haven) = self.haven(i) {
                    return Task::Hide { haven };
                }
                return if !person.is_grown() {
                    Task::Flee
                } else if cornered && self.is_near_foe(person, reach, true) {
                    // Nobody will spare them: they fight with what they have.
                    Task::Fight
                } else {
                    Task::Flee
                };
            }
        }

        if let Task::Hide { haven } = person.task
            && self.buildings[haven.index()].is_ready()
            && self.in_danger(person, 2.0 * FRIGHT)
            && !self.must_eat(person)
        {
            return person.task;
        }
        if served {
            return Task::Supper;
        }
        if tired || ill {
            return self.rest(i);
        }
        self.duty(i)
    }

    /// What a guard of a place too far from home to eat there does instead of guarding: goes home when it
    /// is their turn, sees to all their needs there, and only then comes back.
    fn relief(&self, i: usize, at: Vec2) -> Option<Task> {
        let person = &self.people[i];
        let base = &self.bases[person.base.index()];
        if base.lost || base.at.distance(at) < NEAR_HOME {
            return None;
        }
        let off = |p: &Person| matches!(p.task, Task::Supper | Task::Rest { .. });
        let away = off(person) || base.at.distance(person.spot()) < NEAR_HOME;
        let has = |good| base.stock[good] > 1.0;
        let eats = |need: f32| {
            person.hunger > need && has(Resource::Food)
                || person.thirst > need && has(Resource::Water)
        };
        let stocked = base.stock[Resource::Food].min(base.stock[Resource::Water]) > 15.0;
        if away {
            if self.in_danger(person, 30.0) {
                return None;
            }
            let packs = person.takes_rations() && person.rations < person.pack() && stocked;
            if eats(0.3) || packs || person.task == Task::Supper && eats(0.05) {
                return Some(Task::Supper);
            }
            return (person.fatigue > 0.3 || person.health < 85.0 || person.sick)
                .then(|| self.rest(i));
        }
        // The first go while there is still something in the packs, so that not all are hungry at once.
        let half = person.takes_rations() && person.rations < person.pack() / 2.0 && stocked;
        let worn = eats(0.75) || person.fatigue > 0.95 || person.is_wounded();
        if !worn && !half || self.in_danger(person, 45.0) {
            return None;
        }
        // Never more than half at once, and who has the least left goes first. Nobody starves for it.
        let starves = person.rations <= 0.0 && eats(0.8);
        let guards = self.folk(person.tribe).filter(|p| match p.order {
            Some(Order::Guard { at: other }) => {
                p.id != person.id && p.is_up() && other.distance(at) < 20.0
            }
            _ => false,
        });
        let left = |p: &Person| p.rations - p.hunger.max(p.thirst);
        let (mut all, mut gone) = (1_usize, 0);
        for guard in guards {
            all += 1;
            let first = (left(guard), guard.id) < (left(person), person.id);
            gone += usize::from(first || off(guard) || guard.spot().distance(at) > 45.0);
        }
        if all == 1 && !worn || gone >= all.div_ceil(2) && !starves {
            return None;
        }
        Some(if half || eats(0.3) {
            Task::Supper
        } else {
            self.rest(i)
        })
    }

    /// A bed for `i`, or the ground beside the camp.
    fn rest(&self, i: usize) -> Task {
        let person = &self.people[i];
        if let Task::Rest { bed } = person.task
            && bed.is_none_or(|bed| self.buildings[bed.index()].is_ready())
        {
            return person.task;
        }
        let taken = |building: BuildingId| {
            let there = self.people.iter().filter(|p| {
                p.is_here()
                    && p.is_grown()
                    && matches!(p.task, Task::Rest { bed: Some(bed) } if bed == building)
            });
            there.count()
        };
        let free = |kind: Option<BuildingKind>, beds: fn(BuildingKind) -> usize| {
            self.buildings_of(person.base)
                .filter(|b| b.is_ready() && kind.is_none_or(|kind| b.kind == kind))
                // Children sleep beside their parents.
                .filter(|b| beds(b.kind) > if person.is_grown() { taken(b.id) } else { 0 })
                .min_by(|a, b| {
                    let far = |at: Vec2| at.distance_squared(person.spot());
                    far(a.at).total_cmp(&far(b.at))
                })
                .map(|b| b.id)
        };
        let ill = person.is_wounded() || person.sick || person.is_in_labour();
        let bed = ill
            .then(|| free(Some(BuildingKind::Infirmary), |_| SICKBEDS))
            .flatten()
            .or_else(|| free(None, |kind| kind.spec().beds));
        Task::Rest { bed }
    }

    /// The work of `i`'s profession, or what they do for want of it.
    fn duty(&mut self, i: usize) -> Task {
        let person = &self.people[i];
        if self.bases[person.base.index()].lost {
            self.people[i].lack = Some(Lack::Homeless);
            return Task::Idle;
        }
        // Whoever learned a trade as a child lends a hand until they are grown.
        if let Some(training) = person.training
            && (training.left > 0.0 || person.is_grown())
        {
            let school = if training.young {
                Some(BuildingKind::LanternHouse)
            } else {
                training.to.is_armed().then_some(BuildingKind::Barracks)
            };
            let school = school.and_then(|kind| self.nearest_ready(person.base, kind));
            let camp = self.bases[person.base.index()].camp;
            self.people[i].lack = None;
            return Task::Learn {
                building: school.unwrap_or(camp),
            };
        }
        if !person.is_grown() && !person.is_helping() {
            // At play around the camp.
            self.people[i].lack = None;
            return Task::Idle;
        }
        if person.is_spared() {
            return self.light_duty(i);
        }
        if self.is_going_on(i) {
            return self.people[i].task;
        }
        if self.people[i].load.is_some() {
            return Task::Deliver;
        }
        let trade = match self.people[i].profession {
            Profession::Hand => Ok(Task::Idle),
            Profession::Farmer => self.farm(i),
            Profession::Mechanic => self
                .build(i)
                .or_else(|| self.make(i))
                .ok_or(Lack::NothingToBuild),
            Profession::Driver | Profession::Scout if self.people[i].kept => Err(Lack::Kept),
            Profession::Driver => self.find_wheel(i),
            Profession::Medic => self.heal(i),
            Profession::Miner => self.dig(i),
            Profession::Nurse => self.nurse(i),
            Profession::Scavenger => Ok(Task::Idle),
            Profession::Scout => {
                self.people[i].lack = None;
                return self.explore(i);
            }
            Profession::Soldier | Profession::Marksman => {
                self.people[i].lack = None;
                return self.watch(i);
            }
        };
        match trade {
            Ok(Task::Idle) => self.people[i].lack = None,
            Ok(task) => {
                self.people[i].lack = None;
                return task;
            }
            Err(lack) => self.people[i].lack = Some(lack),
        }
        // Everybody lends a hand rather than stand about.
        if let Some(task) = self.build(i) {
            return task;
        }
        let gathers = if self.people[i].kept {
            Err(Lack::Kept)
        } else {
            self.gather(i)
        };
        match gathers {
            Ok(task) => task,
            Err(lack) => {
                let person = &mut self.people[i];
                if person.lack.is_none() || person.profession == Profession::Hand {
                    person.lack = Some(lack);
                }
                Task::Idle
            }
        }
    }

    /// What a woman does shortly before and after a birth: her own work where it is done sitting,
    /// and nothing heavy.
    fn light_duty(&mut self, i: usize) -> Task {
        let person = &self.people[i];
        if matches!(person.task, Task::Work { .. } | Task::Treat { .. }) && self.is_going_on(i) {
            return person.task;
        }
        if person.load.is_some() {
            return Task::Deliver;
        }
        let task = match person.profession {
            Profession::Farmer => self.farm(i).ok(),
            Profession::Mechanic => self.make(i),
            Profession::Medic => self.heal(i).ok(),
            Profession::Nurse => self.nurse(i).ok(),
            _ => None,
        };
        self.people[i].lack = task.is_none().then_some(Lack::Spared);
        task.unwrap_or(Task::Idle)
    }

    /// Whether the present task is still worth carrying on.
    fn is_going_on(&self, i: usize) -> bool {
        let person = &self.people[i];
        match person.task {
            Task::Gather { deposit, .. } => self.deposits[deposit.index()].amount > 0.0,
            Task::Deliver => person.load.is_some(),
            Task::Build { building } => {
                let building = &self.buildings[building.index()];
                !building.gone
                    && (building.built < 1.0 || building.health < building.kind.spec().toughness)
            }
            Task::Work { building, .. } => {
                let building = &self.buildings[building.index()];
                building.is_ready()
                    && match building.kind {
                        BuildingKind::Workshop => building.making.is_some(),
                        BuildingKind::Mine => {
                            self.bases[building.base.index()].seam > 0.0
                                && self.seam(building.base).is_some()
                        }
                        BuildingKind::Greenhouse => {
                            self.bases[building.base.index()].stock[Resource::Water] > 0.5
                                && self.has_water_for_fields(building.base, 0.0)
                        }
                        // Whoever drills looks for a post, and a medic for the hurt.
                        BuildingKind::Barracks | BuildingKind::Infirmary => false,
                        _ => true,
                    }
            }
            Task::Treat { patient, .. } => self.needs_medic(patient),
            Task::Board { vehicle } => {
                let vehicle = &self.vehicles[vehicle.index()];
                !vehicle.gone && vehicle.is_wanted() && vehicle.driver.is_none()
            }
            _ => false,
        }
    }

    fn nearest_ready(&self, base: BaseId, kind: BuildingKind) -> Option<BuildingId> {
        self.buildings_of(base)
            .find(|b| b.kind == kind && b.is_ready())
            .map(|b| b.id)
    }

    /// A free place to work at in one of the base's buildings of `kind`.
    fn free_place(&self, i: usize, kind: BuildingKind) -> Option<Task> {
        let person = &self.people[i];
        for building in self.buildings_of(person.base) {
            if building.kind != kind || !building.is_ready() {
                continue;
            }
            for spot in 0..kind.spec().places as u32 {
                let taken = self.people.iter().any(|p| {
                    p.id != person.id
                        && p.is_up()
                        && p.task
                            == (Task::Work {
                                building: building.id,
                                spot,
                            })
                });
                if !taken {
                    return Some(Task::Work {
                        building: building.id,
                        spot,
                    });
                }
            }
        }
        None
    }

    /// Whether water at `base` is better grown into food than kept: there is little food, or water for
    /// `spare` days more than that. Else people would die of thirst beside full larders.
    fn has_water_for_fields(&self, base: BaseId, spare: f32) -> bool {
        let people = self.residents(base).count().max(1) as f32;
        let stock = &self.bases[base.index()].stock;
        let food = stock[Resource::Food] / people;
        let water = stock[Resource::Water] / (THIRST * DAY * people);
        food < LARDER || food + spare <= water
    }

    fn farm(&self, i: usize) -> Result<Task, Lack> {
        let place = self
            .free_place(i, BuildingKind::Greenhouse)
            .ok_or(Lack::NoGreenhouse)?;
        let base = &self.bases[self.people[i].base.index()];
        if base.stock[Resource::Water] < 2.0 {
            return Err(Lack::NoWater);
        }
        if !self.has_water_for_fields(base.id, 0.5) {
            return Err(Lack::EnoughFood);
        }
        if base.stock[Resource::Food] >= self.capacity(base.id) - 0.5 {
            return Err(Lack::StoreFull);
        }
        Ok(place)
    }

    /// Something to build or mend that is not crowded yet.
    fn build(&self, i: usize) -> Option<Task> {
        let person = &self.people[i];
        let mechanic = person.profession == Profession::Mechanic;
        self.buildings_of(person.base)
            .filter(|b| {
                let worn = b.health < b.kind.spec().toughness * 0.95;
                b.built < 1.0 || worn && mechanic
            })
            .filter(|b| {
                let crew = self
                    .people
                    .iter()
                    .filter(|p| p.is_up() && p.task == Task::Build { building: b.id });
                mechanic || crew.count() < CREW
            })
            .min_by(|a, b| {
                let rank = |b: &crate::building::Building| {
                    let worn = if b.built < 1.0 { 0.0 } else { 1000.0 };
                    worn + b.id.0 as f32
                };
                rank(a).total_cmp(&rank(b))
            })
            .map(|b| Task::Build { building: b.id })
    }

    fn make(&self, i: usize) -> Option<Task> {
        let person = &self.people[i];
        let busy = self
            .buildings_of(person.base)
            .any(|b| b.kind == BuildingKind::Workshop && b.making.is_some());
        busy.then(|| self.free_place(i, BuildingKind::Workshop))
            .flatten()
            .filter(|task| match task {
                Task::Work { building, .. } => self.buildings[building.index()].making.is_some(),
                _ => false,
            })
    }

    /// The nearest vehicle that waits for a driver.
    fn find_wheel(&self, i: usize) -> Result<Task, Lack> {
        let person = &self.people[i];
        let mut any = false;
        let mut best: Option<(f32, VehicleId)> = None;
        for vehicle in self.vehicles_of(person.tribe) {
            any = true;
            let promised = self.people.iter().any(|p| {
                p.id != person.id
                    && p.is_up()
                    && p.task
                        == (Task::Board {
                            vehicle: vehicle.id,
                        })
            });
            if vehicle.driver.is_some() || promised || !vehicle.is_wanted() {
                continue;
            }
            let distance = vehicle.spot().distance(person.spot());
            if best.is_none_or(|(least, _)| distance < least) {
                best = Some((distance, vehicle.id));
            }
        }
        match best {
            Some((_, vehicle)) => Ok(Task::Board { vehicle }),
            None if any => Err(Lack::NoErrand),
            None => Err(Lack::NoVehicle),
        }
    }

    /// Whether a medic can do something for `patient` where they are: they bleed, or are wounded and
    /// still on their feet out there.
    fn needs_medic(&self, patient: PersonId) -> bool {
        let person = &self.people[patient.index()];
        let stands = person.is_wounded()
            && person.is_outside()
            && !matches!(person.task, Task::Supper | Task::Rest { .. });
        person.is_here() && (person.down.is_some() || stands)
    }

    /// The nearest who needs a medic and nobody is with: whoever bleeds of their own first, then the
    /// wounded who fight on, then who bleeds of an enemy who has nobody left there to fight for them.
    fn rescue(&self, i: usize) -> Option<Task> {
        let person = &self.people[i];
        let home = self.bases[person.base.index()].at;
        let fights_on = |p: &Person| p.down.is_none() && p.tribe == person.tribe && p.is_soldier();
        self.people
            .iter()
            .filter(|p| {
                p.is_here()
                    && p.id != person.id
                    && (p.down.is_some() || fights_on(p))
                    && self.needs_medic(p.id)
                    && (p.tribe == person.tribe || self.is_left_behind(person.tribe, p))
                    && (p.spot().distance(home) < 75.0 || p.spot().distance(person.spot()) < 40.0)
                    && !self.people.iter().any(|other| {
                        other.id != person.id
                            && other.is_up()
                            && matches!(other.task, Task::Treat { patient, .. } if patient == p.id)
                    })
            })
            .min_by(|a, b| {
                let far = |p: &Person| p.spot().distance_squared(person.spot());
                let last = |p: &Person| (p.tribe != person.tribe, p.down.is_none());
                last(a).cmp(&last(b)).then(far(a).total_cmp(&far(b)))
            })
            .map(|patient| Task::Treat {
                patient: patient.id,
                done: 0.0,
            })
    }

    /// Whoever bleeds, or a place in the infirmary while anybody needs one.
    fn heal(&self, i: usize) -> Result<Task, Lack> {
        let hurt = |p: &Person| p.is_wounded() || p.sick || p.is_in_labour();
        let needed = self.residents(self.people[i].base).any(hurt);
        self.rescue(i)
            .or_else(|| {
                needed
                    .then(|| self.free_place(i, BuildingKind::Infirmary))
                    .flatten()
            })
            .ok_or(Lack::NobodyHurt)
    }

    /// A place in the nursery as long as there are children.
    fn nurse(&self, i: usize) -> Result<Task, Lack> {
        let base = self.people[i].base;
        if self.residents(base).all(Person::is_grown) {
            return Err(Lack::NobodyHurt);
        }
        self.free_place(i, BuildingKind::Nursery)
            .ok_or(Lack::NoNursery)
    }

    /// A place in the mine as long as there is something to dig for and room for it.
    fn dig(&self, i: usize) -> Result<Task, Lack> {
        let base = self.people[i].base;
        if self.seam(base).is_none() {
            return Err(Lack::StoreFull);
        }
        self.free_place(i, BuildingKind::Mine)
            .filter(|_| self.bases[base.index()].seam > 0.0)
            .ok_or(Lack::NoMine)
    }

    /// What miners at `base` dig for: water, scrap or fuel, whatever it is shortest of and still fits in.
    fn seam(&self, base: BaseId) -> Option<Resource> {
        self.shortest(base, |good| good != Resource::Food)
    }

    /// On to the next place to look at, or a round about the camp when all is known.
    fn explore(&mut self, i: usize) -> Task {
        let person = &self.people[i];
        let (id, tribe, at) = (person.id, person.tribe, person.spot());
        if let Task::Scout { to, unknown } = person.task {
            if person.way.lost {
                self.give_up(tribe, to);
            } else if at.distance(to) > 6.0 && !(unknown && self.known(tribe, to) != Known::No) {
                return person.task;
            }
        }
        match self.next_look(id) {
            Some((to, unknown)) => Task::Scout { to, unknown },
            None => Task::Guard,
        }
    }

    /// A guard post, the drill ground, or a round about the camp.
    fn watch(&self, i: usize) -> Task {
        self.free_place(i, BuildingKind::Eyrie)
            .or_else(|| self.free_place(i, BuildingKind::GuardPost))
            .or_else(|| {
                (self.people[i].skill < 0.6)
                    .then(|| self.free_place(i, BuildingKind::Barracks))
                    .flatten()
            })
            .unwrap_or(Task::Guard)
    }

    /// The deposit to go to for what the base needs most.
    fn gather(&self, i: usize) -> Result<Task, Lack> {
        let person = &self.people[i];
        let base = &self.bases[person.base.index()];
        // Without a truck, and without the scrap for one, people walk to the far site: slow and
        // dangerous, but the way out of ruin.
        let stranded = base.stock[Resource::Scrap] < VehicleKind::Truck.build().scrap + 20.0
            && !self.vehicles_of(person.tribe).any(|v| v.kind.hauls());
        let scavenger = person.profession == Profession::Scavenger;
        let reach = if scavenger { FORAY } else { CARRY_REACH };
        let view = self.view(person.tribe);
        let within = |good: Resource| {
            self.deposits.iter().filter(move |d| {
                let far = d
                    .site
                    .is_none_or(|site| self.sites[site as usize].is_contested());
                d.good == good
                    && (scavenger || !d.is_wreck())
                    && view.left_of(d.id) > 0.0
                    && (d.at.distance(base.at) < reach
                        || stranded && far && good == Resource::Scrap)
            })
        };
        let offered = |good: Resource| within(good).next().is_some();
        if !Resource::ALL.into_iter().any(offered) {
            return Err(Lack::NothingToGather);
        }
        let capacity = self.capacity(base.id);
        // Scavengers bring what they are there for, as long as there is any.
        let theirs = |good: Resource| {
            matches!(good, Resource::Scrap | Resource::Fuel)
                && offered(good)
                && base.stock[good] < capacity - 1.0
        };
        let own = scavenger.then(|| self.shortest(base.id, theirs)).flatten();
        let good = own
            .or(base.focus)
            .filter(|good| offered(*good) && base.stock[*good] < capacity - 1.0)
            // Not everybody for the same: each eighth person takes the next best.
            .or_else(|| {
                let first = self.shortest(base.id, offered)?;
                if person.id.0.is_multiple_of(3) {
                    self.shortest(base.id, |good| good != first && offered(good))
                        .or(Some(first))
                } else {
                    Some(first)
                }
            })
            .ok_or(Lack::StoreFull)?;
        within(good)
            .min_by(|a, b| {
                let crowd = |id: DepositId| {
                    self.people
                        .iter()
                        .filter(|p| matches!(p.task, Task::Gather { deposit, .. } if deposit == id))
                        .count() as f32
                };
                let cost = |d: &crate::Deposit| d.at.distance(base.at) + 3.0 * crowd(d.id);
                cost(a).total_cmp(&cost(b))
            })
            .map(|d| Task::Gather {
                deposit: d.id,
                done: 0.0,
            })
            .ok_or(Lack::NothingToGather)
    }

    // Carrying tasks on.

    #[allow(clippy::too_many_lines)]
    pub(crate) fn act(&mut self, i: usize) {
        let person = &self.people[i];
        if !person.is_here() {
            return;
        }
        if person.down.is_some() {
            self.people[i].velocity = Vec2::ZERO;
            return;
        }
        let id = person.id;
        let base = person.base;
        let camp = self.bases[base.index()].camp;
        let home = self.bases[base.index()].at;
        let load = self.ways(person.tribe).load;
        match person.task {
            Task::Idle | Task::Guard => {
                let round = if person.task == Task::Guard {
                    17.0
                } else {
                    10.0
                };
                let to = home + heading(id.0 as f32 * 2.4) * (round + (id.0 % 5) as f32);
                self.walk(i, to, WALK * 0.8, 2.5);
            }
            Task::Supper => {
                if self.reach_building(i, camp, WALK) {
                    self.eat(i);
                }
            }
            Task::Rest { bed: Some(bed) } => {
                if person.place == Place::Inside(bed) {
                    self.sleep(i, 1.0);
                } else if !self.buildings[bed.index()].is_ready() {
                    self.people[i].task = Task::Idle;
                } else if self.reach_building(i, bed, WALK) {
                    self.people[i].velocity = Vec2::ZERO;
                    self.people[i].place = Place::Inside(bed);
                    self.physics.remove(Unit::Person(id));
                }
            }
            Task::Rest { bed: None } => {
                let to = home + heading(id.0 as f32 * 2.4) * 11.0;
                if self.walk(i, to, WALK, 4.0) {
                    self.sleep(i, 0.55);
                }
            }
            Task::Gather { deposit, done } => {
                let found = &self.deposits[deposit.index()];
                if found.amount <= 0.0 {
                    self.people[i].task = Task::Idle;
                    return;
                }
                let good = found.good;
                let scavenges = person.profession == Profession::Scavenger
                    && matches!(good, Resource::Scrap | Resource::Fuel);
                let at = found.at + heading(id.0 as f32 * 1.7) * 2.6;
                if self.walk(i, at, WALK, 1.6) {
                    let person = &self.people[i];
                    let able = if scavenges {
                        2.0 * person.attributes.gift(Profession::Scavenger)
                    } else {
                        person.attributes[Attribute::Strength]
                    };
                    let done = done + TICK * person_vigour(person) * able;
                    self.people[i].task = Task::Gather { deposit, done };
                    if done >= GATHERING {
                        let found = &mut self.deposits[deposit.index()];
                        let limit = self.people[i].load_limit() * load;
                        let amount = limit.min(found.amount);
                        found.amount -= amount;
                        if found.amount <= 0.0 {
                            self.events.push(Event::Dry(deposit));
                        }
                        self.people[i].load = Some((good, amount));
                        self.people[i].task = Task::Deliver;
                        self.people[i].way.clear();
                    }
                }
            }
            Task::Deliver => {
                let Some((good, amount)) = person.load else {
                    self.people[i].task = Task::Idle;
                    return;
                };
                if self.reach_building(i, camp, WALK * 0.85) {
                    self.store(base, good, amount);
                    self.people[i].load = None;
                    self.people[i].task = Task::Idle;
                }
            }
            Task::Work { building, spot } => self.work(i, building, spot),
            Task::Build { building } => {
                let found = &self.buildings[building.index()];
                let whole = found.kind.spec().toughness;
                if found.gone || found.built >= 1.0 && found.health >= whole {
                    self.people[i].task = Task::Idle;
                    return;
                }
                if self.reach_building(i, building, WALK) {
                    self.raise(i, building);
                }
            }
            Task::Learn { building } => {
                let found = &self.buildings[building.index()];
                let quick = found.kind == BuildingKind::Barracks;
                if self.reach_building(i, building, WALK)
                    && let Some(mut training) = self.people[i].training
                {
                    training.left -= TICK * if quick { 2.0 } else { 1.0 };
                    self.people[i].training = Some(training);
                    if training.left <= 0.0 && self.people[i].is_grown() {
                        let trained = self.ways(self.people[i].tribe).trained;
                        self.people[i].graduate(training.to, trained);
                        self.events.push(Event::Trained(id));
                    }
                }
            }
            Task::Board { vehicle } => self.climb_in(i, vehicle, true),
            Task::Ride => {
                self.people[i].velocity = Vec2::ZERO;
                if self.people[i].is_outside() {
                    self.people[i].task = Task::Idle;
                }
            }
            Task::Treat { patient, done } => self.treat(i, patient, done),
            Task::March => self.march(i),
            Task::Fight => {
                if self.people[i].aim.is_none() {
                    self.people[i].velocity = Vec2::ZERO;
                    self.people[i].task = Task::Idle;
                } else {
                    self.close_in(i, RUN);
                }
            }
            Task::Hide { haven } => {
                if !self.buildings[haven.index()].is_ready() {
                    self.people[i].task = Task::Idle;
                } else if self.people[i].is_outside() && self.reach_building(i, haven, RUN) {
                    self.people[i].place = Place::Inside(haven);
                    self.physics.remove(Unit::Person(id));
                }
            }
            Task::Scout { to, .. } => {
                self.walk(i, to, RUN, 5.0);
            }
            Task::Flee => {
                self.reach_building(i, camp, RUN);
            }
            Task::Leave => {
                let away = (person.spot() - home).normalize_or(Vec2::X);
                self.people[i].despair += TICK;
                let gone = person_far(&self.land, &self.people[i], home, 75.0)
                    || self.people[i].despair > PATIENCE + 60.0;
                if gone {
                    self.leave(i);
                } else {
                    let to = home + away * 80.0;
                    let edge = self.land.size() / 2.0 - 18.0;
                    self.walk(
                        i,
                        to.clamp(Vec2::splat(-edge), Vec2::splat(edge)),
                        WALK,
                        3.0,
                    );
                }
            }
        }
    }

    fn eat(&mut self, i: usize) {
        let person = &mut self.people[i];
        let stock = &mut self.bases[person.base.index()].stock;
        let bite = TICK * 1.2 / MEAL;
        person.hunger -= stock.take(Resource::Food, person.hunger.min(bite));
        person.thirst -= stock.take(Resource::Water, person.thirst.min(bite));
        let done = |need: f32, good| need < 0.02 || stock[good] <= 0.0;
        if done(person.hunger, Resource::Food) && done(person.thirst, Resource::Water) {
            let day = (person.pack() - person.rations).max(0.0);
            // The last of the store is for those who are hungry now.
            if person.takes_rations() && stock[Resource::Food].min(stock[Resource::Water]) > 15.0 {
                stock.take(Resource::Food, day);
                stock.take(Resource::Water, day);
                person.rations = person.pack();
            }
            person.task = Task::Idle;
        }
    }

    fn sleep(&mut self, i: usize, comfort: f32) {
        let person = &mut self.people[i];
        person.velocity = Vec2::ZERO;
        person.bedded = comfort >= 1.0;
        person.fatigue = (person.fatigue - comfort * TICK / NIGHT).max(0.0);
    }

    /// The work at a place of a building.
    fn work(&mut self, i: usize, building: BuildingId, spot: u32) {
        let found = &self.buildings[building.index()];
        if !found.is_ready() {
            self.people[i].task = Task::Idle;
            return;
        }
        let (kind, base, at) = (found.kind, found.base, found.spot(spot));
        let inwards = found.at - at;
        if !self.walk(i, at, WALK, 1.3) {
            return;
        }
        self.people[i].facing = bearing(inwards);
        let worker = &self.people[i];
        match kind {
            BuildingKind::Greenhouse => {
                let ways = self.ways(worker.tribe);
                let grown = ways.farming * FARMING * worker.craft() * TICK;
                let water = self.bases[base.index()]
                    .stock
                    .take(Resource::Water, grown / FOOD_PER_WATER);
                self.store(base, Resource::Food, water * FOOD_PER_WATER);
                self.people[i].practise(1.0);
            }
            BuildingKind::Workshop => {
                if let Some((made, done)) = self.buildings[building.index()].making {
                    let craft = worker.craft() * self.ways(worker.tribe).vehicle_making;
                    let share = craft * TICK / made.build().labour;
                    self.buildings[building.index()].making = Some((made, done + share));
                    self.people[i].practise(1.0);
                }
            }
            BuildingKind::Mine => {
                let craft = worker.craft();
                if let Some(good) = self.seam(base) {
                    let seam = &mut self.bases[base.index()].seam;
                    let pace = if good == Resource::Water {
                        SEEPING
                    } else {
                        1.0
                    };
                    let dug = (DIGGING * pace * craft * TICK).min(*seam);
                    *seam -= dug;
                    self.store(base, good, dug);
                    self.people[i].practise(1.0);
                }
            }
            BuildingKind::Barracks => self.people[i].practise(1.6),
            BuildingKind::Infirmary | BuildingKind::Nursery => self.people[i].practise(1.0),
            _ => {}
        }
    }

    /// Builds, or mends what stands.
    fn raise(&mut self, i: usize, id: BuildingId) {
        let person = &mut self.people[i];
        let mechanic = person.profession == Profession::Mechanic;
        let share = if mechanic {
            person.practise(1.0);
            person.craft()
        } else {
            let child = if person.is_grown() { 1.0 } else { 0.4 };
            0.35 * child * person.vigour() * person.attributes.share(Attribute::Strength, 0.6)
        };
        let share = share * self.tribes[person.tribe.index()].clan.ways().building;
        let building = &mut self.buildings[id.index()];
        let spec = building.kind.spec();
        person.facing = bearing(building.at - person.spot());
        if building.built < 1.0 {
            let step = share * TICK / spec.labour;
            building.built += step;
            building.health = (building.health + step * 0.9 * spec.toughness).min(spec.toughness);
            if building.built >= 1.0 {
                building.built = 1.0;
                self.events.push(Event::Finished(id));
            }
        } else {
            building.health = (building.health + share * 7.0 * TICK).min(spec.toughness);
        }
    }

    fn treat(&mut self, i: usize, patient: PersonId, done: f32) {
        let hurt = &self.people[patient.index()];
        let tribe = self.people[i].tribe;
        let theirs = hurt.tribe != tribe;
        if !self.needs_medic(patient) || theirs && !self.is_left_behind(tribe, hurt) {
            self.people[i].task = Task::Idle;
            return;
        }
        if !self.walk(i, hurt.spot(), RUN, 1.9) {
            return;
        }
        let able = self.people[i].craft();
        let done = done + TICK * able;
        self.people[i].task = Task::Treat { patient, done };
        self.people[i].practise(4.0);
        // Pressure on the wound: nobody bleeds out in a medic's hands.
        let hurt = &mut self.people[patient.index()];
        let bled = hurt.down.is_some();
        hurt.down = hurt.down.map(|left| left + TICK);
        if done >= BANDAGING && !bled {
            // Still on their feet: patched up, they fight on.
            hurt.health = (hurt.health + MENDED * able).min(75.0);
            self.people[i].task = Task::Idle;
            return;
        }
        if done >= BANDAGING {
            hurt.down = None;
            // Whom a master bandages gets up and does on what they were told to.
            hurt.health = (MENDED * able).clamp(15.0, 75.0);
            hurt.task = Task::Idle;
            if theirs || hurt.is_wounded() {
                hurt.order = None;
            }
            self.people[i].task = Task::Idle;
            if theirs {
                self.take_wounded(patient, tribe);
            } else {
                self.tribes[tribe.index()].saved += 1;
                let by = self.people[i].id;
                self.events.push(Event::Saved {
                    person: patient,
                    by,
                });
            }
        }
    }

    /// Carries the player's order out.
    fn march(&mut self, i: usize) {
        let person = &self.people[i];
        let Some(order) = person.order else {
            self.people[i].task = Task::Idle;
            return;
        };
        match order {
            Order::Go { to, engage } => {
                let near = person.aim.and_then(|aim| self.target_spot(aim));
                let near = near.is_some_and(|at| at.distance(person.spot()) < 42.0);
                if engage && near && (person.is_soldier() || person.spot().distance(to) < 12.0) {
                    self.close_in(i, RUN);
                } else {
                    let still = person.velocity == Vec2::ZERO;
                    if self.walk(i, to, RUN, if still { 3.0 } else { 1.0 }) {
                        self.people[i].order = Some(Order::Guard { at: to });
                    }
                }
            }
            Order::Guard { at } => {
                let near = person.aim.and_then(|aim| self.target_spot(aim));
                let near = near.is_some_and(|foe| foe.distance(at) < GUARDED);
                if near && person.is_soldier() {
                    self.close_in(i, RUN);
                } else {
                    let still = person.velocity == Vec2::ZERO;
                    self.walk(i, at, RUN, if still { 3.0 } else { 1.0 });
                }
            }
            Order::Home => {
                let at = person.spot();
                let camp = self.nearest_own_camp(person.tribe, at);
                match camp.filter(|camp| camp.distance(at) > BACK) {
                    Some(camp) => {
                        self.walk(i, camp, RUN * 1.1, BACK);
                    }
                    None => self.release(Unit::Person(person.id)),
                }
            }
            Order::Attack { target } => {
                let tribe = person.tribe;
                let last = self.believed(tribe, target);
                if self.sighted(tribe, target).is_some() {
                    self.people[i].aim = Some(target);
                    self.close_in(i, RUN);
                } else {
                    // Out of sight: to where it was, and whoever is there.
                    let to = last.unwrap_or(person.spot());
                    self.people[i].order = Some(Order::Go { to, engage: true });
                }
            }
            Order::Escort { unit } => {
                if let Some(at) = self.unit_spot(unit) {
                    let beside = at + heading(person.id.0 as f32 * 2.4) * 6.0;
                    let still = person.velocity == Vec2::ZERO;
                    self.walk(i, beside, RUN * 1.1, if still { 5.0 } else { 1.5 });
                } else {
                    let at = person.spot();
                    self.people[i].order = Some(Order::Guard { at });
                }
            }
            Order::Man { vehicle } => self.climb_in(i, vehicle, false),
        }
    }

    /// Walks to `vehicle` and gets in.
    fn climb_in(&mut self, i: usize, vehicle: VehicleId, drive: bool) {
        let found = &self.vehicles[vehicle.index()];
        if found.gone || drive && found.driver.is_some() {
            let person = &mut self.people[i];
            person.velocity = Vec2::ZERO;
            person.task = Task::Idle;
            if !drive {
                person.order = None;
            }
            return;
        }
        // Around it, on the side one comes from.
        if !self.walk(i, found.spot(), RUN, 3.4) {
            return;
        }
        let id = self.people[i].id;
        let found = &mut self.vehicles[vehicle.index()];
        if drive {
            found.driver = Some(id);
        } else {
            found.riders.push(id);
        }
        let person = &mut self.people[i];
        person.velocity = Vec2::ZERO;
        person.place = Place::Aboard(vehicle);
        person.task = Task::Ride;
        person.way.clear();
        self.physics.remove(Unit::Person(id));
    }

    /// The nearest camp `tribe` still has.
    pub(crate) fn nearest_own_camp(&self, tribe: TribeId, at: Vec2) -> Option<Vec2> {
        self.bases_of(tribe)
            .map(|base| base.at)
            .min_by(|a, b| a.distance_squared(at).total_cmp(&b.distance_squared(at)))
    }

    /// Puts `i` back on their feet beside the vehicle or the building they are in.
    pub(crate) fn get_out(&mut self, i: usize) {
        let id = self.people[i].id;
        let beside = match self.people[i].place {
            Place::Outside => return,
            Place::Inside(building) => {
                let building = &self.buildings[building.index()];
                building.spot(id.0)
            }
            Place::Aboard(vehicle) => {
                let vehicle = &mut self.vehicles[vehicle.index()];
                vehicle.riders.retain(|rider| *rider != id);
                if vehicle.driver == Some(id) {
                    vehicle.driver = None;
                }
                let side = heading(vehicle.heading + std::f32::consts::FRAC_PI_2);
                let side = if id.0.is_multiple_of(2) { side } else { -side };
                vehicle.spot() + side * 2.3
            }
        };
        let at = self.nav.open_near(beside, Mover::Foot).unwrap_or(beside);
        let feet = self.land.above(at, 0.05);
        let person = &mut self.people[i];
        person.place = Place::Outside;
        person.at = feet;
        person.velocity = Vec2::ZERO;
        person.way.clear();
        if person.task == Task::Ride {
            person.task = Task::Idle;
        }
        self.physics.add(Unit::Person(id), feet);
    }

    /// Walks to `building`'s door; whether `i` stands there.
    fn reach_building(&mut self, i: usize, building: BuildingId, speed: f32) -> bool {
        let found = &self.buildings[building.index()];
        let at = self.people[i].spot();
        if found.footprint().gap(at) < DOOR {
            self.people[i].velocity = Vec2::ZERO;
            return true;
        }
        // A spot of their own on the side they come from, so that a crowd spreads out.
        let id = self.people[i].id.0;
        let to = if self.people[i].way.corners.is_empty() {
            (0..3)
                .map(|k| found.spot(id * 5 + k * 3))
                .min_by(|a, b| a.distance_squared(at).total_cmp(&b.distance_squared(at)))
                .unwrap_or(found.at)
        } else {
            self.people[i].way.goal
        };
        // Where the wall stands close to the next one, the nearest open place is a little farther.
        self.walk(i, to, speed, 0.8) && self.gap_to(i, building) < 2.0 * DOOR
    }

    fn gap_to(&self, i: usize, building: BuildingId) -> f32 {
        let at = self.people[i].spot();
        self.buildings[building.index()].footprint().gap(at)
    }

    /// Walks towards `to` and says whether `i` is within `reach` of it, standing then.
    pub(crate) fn walk(&mut self, i: usize, to: Vec2, speed: f32, reach: f32) -> bool {
        let person = &mut self.people[i];
        let at = person.spot();
        if at.distance(to) <= reach {
            person.velocity = Vec2::ZERO;
            person.way.clear();
            return true;
        }
        let moved_on = person.way.goal.distance(to) > 1.0;
        let stuck = person.way.stuck > 0.9;
        let searches = person.way.corners.is_empty() && !person.way.lost || moved_on || stuck;
        if searches && self.searches == 0 {
            // A crowd that sets out at once finds its ways over a few ticks.
            if person.way.corners.is_empty() {
                person.velocity = Vec2::ZERO;
                return false;
            }
        } else if searches {
            self.searches -= 1;
            // Whoever is stuck steps aside first.
            let from = at;
            let found = self.nav.way(from, to, Mover::Foot);
            let person = &mut self.people[i];
            person.way.clear();
            person.way.goal = to;
            match found {
                Some(mut corners) => {
                    if stuck {
                        let ahead = (corners[0] - at).normalize_or(Vec2::X);
                        let side = if (self.tick / 20 + u64::from(person.id.0)).is_multiple_of(2) {
                            1.6
                        } else {
                            -1.6
                        };
                        let aside = at + ahead.perp() * side;
                        if self.nav.is_open(aside, Mover::Foot) {
                            corners.insert(0, aside);
                        }
                    }
                    person.way.corners = corners;
                }
                None => person.way.lost = true,
            }
        }
        let person = &mut self.people[i];
        if person.way.lost {
            person.lack = Some(Lack::NoWay);
            person.velocity = Vec2::ZERO;
            // Look again after a while.
            person.way.stuck += TICK;
            if person.way.stuck > 0.9 {
                person.way.lost = false;
                person.way.stuck = 0.0;
                person.task = if person.order.is_some() {
                    person.task
                } else {
                    Task::Idle
                };
            }
            return false;
        }
        while person.way.next + 1 < person.way.corners.len()
            && at.distance(person.way.corners[person.way.next]) < 1.0
        {
            person.way.next += 1;
        }
        let corner = person.way.corners[person.way.next.min(person.way.corners.len() - 1)];
        let off = corner - at;
        let last = person.way.next + 1 >= person.way.corners.len();
        if last && off.length() < 0.4 {
            // The nearest open place to somewhere that cannot be stood on.
            person.velocity = Vec2::ZERO;
            person.way.clear();
            return true;
        }
        let slow = if person.is_wounded() { 0.55 } else { 1.0 }
            * if person.is_spared() { 0.75 } else { 1.0 }
            * if person.is_grown() { 1.0 } else { 0.9 }
            * if person.is_scout() { 1.2 } else { 1.0 };
        let ways = self.tribes[person.tribe.index()].clan.ways();
        let legs = ways.pace * person.attributes[Attribute::Swiftness];
        let pace = speed * slow * legs * (0.7 + 0.3 * person.vigour());
        let climb = self.land.gradient(at, 1.0).dot(off.normalize_or_zero());
        person.velocity = off.normalize_or_zero() * pace * (1.0 - 0.6 * climb.clamp(0.0, 0.8));
        false
    }
}

fn person_vigour(person: &Person) -> f32 {
    person.vigour().max(0.2)
}

fn person_far(land: &Land, person: &Person, from: Vec2, distance: f32) -> bool {
    person.spot().distance(from) > distance || !land.contains(person.spot(), 20.0)
}
