//! Who is caught out on the land: raiders bring people, vehicles and loads home, not only shots.
//!
//! Whoever does not fight and is reached far from their camp by an armed enemy who gives quarter
//! gives up, unless somebody of theirs who can fight is near. They go to the captor's camp and are
//! as unwilling there as the conquered ([`crate::custody`]). A vehicle nobody defends is taken in the
//! same way, with its load: its driver has to drive it to the captor's camp.

use glam::Vec2;

use crate::combat::HOMELAND;
use crate::command::Order;
use crate::conquest::DEFENDED;
use crate::ids::{BaseId, PersonId, Target, TribeId, Unit};
use crate::people::{Place, Task};
use crate::world::{Event, World};

/// How near somebody on foot has to come, to people and to a vehicle that is slower than [`SLOW`].
const ARM: f32 = 6.0;
const DOOR: f32 = 10.0;
const SLOW: f32 = 4.0;
/// How near a manned gun on wheels has to come: nobody outruns it.
const GUNPOINT: f32 = 15.0;
/// How near somebody of their own has to fight on for the wounded not to be left to a foreign medic.
const RETRIEVED: f32 = 30.0;

/// Somebody armed who can take others: whose, where, and whether at a gun on wheels.
struct Captor {
    tribe: TribeId,
    at: Vec2,
    wheels: bool,
}

impl World {
    /// Whether `tribe` would rather take `target` than shoot at it: it gives quarter, and `target` does
    /// not fight.
    pub(crate) fn is_spared(&self, tribe: TribeId, target: Target) -> bool {
        self.tribes[tribe.index()].quarter
            && match target {
                Target::Person(id) => !self.fights(&self.people[id.index()]),
                Target::Vehicle(id) => !self.vehicles[id.index()].is_manned(),
                Target::Building(_) => true,
            }
    }

    /// Whether `target` can be caught where it is: far from its camp, with nobody near who defends it.
    fn is_exposed(&self, target: Target) -> bool {
        let Some((tribe, at)) = self.target_tribe(target).zip(self.target_spot(target)) else {
            return false;
        };
        let near = |spot: Vec2| spot.distance_squared(at) < DEFENDED * DEFENDED;
        let guard = |p: &crate::Person| near(p.spot()) && p.is_outside() && self.is_fit(p);
        !self.is_at_home(tribe, at)
            && !self.folk(tribe).any(guard)
            && !self
                .vehicles_of(tribe)
                .any(|v| v.is_manned() && near(v.spot()))
    }

    /// Whether `person`, who bleeds, is an enemy whom `tribe` may save for itself: it gives quarter, and
    /// nobody of theirs near can fight any more.
    pub(crate) fn is_left_behind(&self, tribe: TribeId, person: &crate::Person) -> bool {
        let at = person.spot();
        let near = |spot: Vec2| spot.distance_squared(at) < RETRIEVED * RETRIEVED;
        self.tribes[tribe.index()].quarter
            && self.is_hostile(tribe, person.tribe)
            && self.nearest_base(tribe, at).is_some()
            && !self
                .folk(person.tribe)
                .any(|p| near(p.spot()) && p.is_outside() && self.is_fit(p))
    }

    /// Whom a medic of `tribe` saved goes to its camp.
    pub(crate) fn take_wounded(&mut self, person: PersonId, tribe: TribeId) {
        let of = self.people[person.index()].tribe;
        let Some(camp) = self.nearest_base(tribe, self.people[person.index()].spot()) else {
            return;
        };
        self.join(person.index(), camp);
        self.events.push(Event::Caught {
            target: Target::Person(person),
            of,
            by: tribe,
        });
    }

    /// Whom of those who do not fight `tribe` could catch within `reach` of `at`: the nearest.
    pub(crate) fn quarry(&self, tribe: TribeId, at: Vec2, reach: f32) -> Option<Target> {
        if !self.tribes[tribe.index()].quarter {
            return None;
        }
        let people = self.people.iter().filter(|p| p.is_here());
        let people = people.map(|p| (Target::Person(p.id), p.tribe, p.spot()));
        let vehicles = self.vehicles.iter().filter(|v| !v.gone);
        let vehicles = vehicles.map(|v| (Target::Vehicle(v.id), v.tribe, v.spot()));
        people
            .chain(vehicles)
            .filter(|(_, of, spot)| {
                spot.distance_squared(at) < reach * reach && self.is_hostile(tribe, *of)
            })
            .filter(|(target, ..)| {
                self.is_spared(tribe, *target)
                    && self.sighted(tribe, *target).is_some()
                    && self.is_exposed(*target)
            })
            .min_by(|a, b| a.2.distance(at).total_cmp(&b.2.distance(at)))
            .map(|(target, ..)| target)
    }

    /// Twice a second: whoever is reached out on the land gives up.
    pub(crate) fn round_up(&mut self) {
        let merciful = |tribe: TribeId| self.tribes[tribe.index()].quarter;
        let on_foot = self.people.iter().filter(|p| {
            p.is_soldier() && p.is_outside() && merciful(p.tribe) && p.is_here() && self.is_fit(p)
        });
        let on_foot = on_foot.map(|p| Captor {
            tribe: p.tribe,
            at: p.spot(),
            wheels: false,
        });
        let guns = self
            .vehicles
            .iter()
            .filter(|v| !v.gone && v.driver.is_some() && v.is_manned() && merciful(v.tribe));
        let guns = guns.map(|v| Captor {
            tribe: v.tribe,
            at: v.spot(),
            wheels: true,
        });
        let captors: Vec<Captor> = on_foot.chain(guns).collect();
        let by = |target: Target, of: TribeId, at: Vec2, reach: f32| {
            let near = captors.iter().filter(|c| self.is_hostile(c.tribe, of));
            let near = near.filter(|c| c.at.distance(at) < if c.wheels { GUNPOINT } else { reach });
            let first = near.min_by(|a, b| a.at.distance(at).total_cmp(&b.at.distance(at)))?;
            let camp = self.nearest_base(first.tribe, at)?;
            self.is_exposed(target).then_some((target, camp))
        };
        let people = self.people.iter().filter(|p| {
            p.is_up() && p.is_grown() && p.is_outside() && p.task != Task::Leave && !self.fights(p)
        });
        let people = people.filter_map(|p| by(Target::Person(p.id), p.tribe, p.spot(), ARM));
        let vehicles = self.vehicles.iter().filter(|v| !v.gone && !v.is_manned());
        let vehicles = vehicles.filter_map(|v| {
            let reach = if v.speed.abs() < SLOW { DOOR } else { 0.0 };
            by(Target::Vehicle(v.id), v.tribe, v.spot(), reach)
        });
        let caught: Vec<(Target, BaseId)> = people.chain(vehicles).collect();
        for (target, camp) in caught {
            let Some(of) = self.target_tribe(target) else {
                continue;
            };
            match target {
                Target::Person(id) => self.join(id.index(), camp),
                Target::Vehicle(id) => self.seize(id.index(), camp),
                Target::Building(_) => continue,
            }
            let by = self.bases[camp.index()].tribe;
            self.events.push(Event::Caught { target, of, by });
        }
    }

    fn nearest_base(&self, tribe: TribeId, at: Vec2) -> Option<BaseId> {
        let far = |base: &&crate::Base| base.at.distance(at);
        let bases = self.bases_of(tribe);
        let nearest = bases.min_by(|a, b| far(a).total_cmp(&far(b)));
        nearest.map(|base| base.id)
    }

    /// Vehicle `i` is `camp`'s now, with who was in it. Its driver takes it there; without one it waits
    /// for one of its new owner's.
    fn seize(&mut self, i: usize, camp: BaseId) {
        let driver = self.vehicles[i].driver;
        let mut crew = self.vehicles[i].riders.clone();
        crew.extend(driver);
        self.hand_over(i, camp);
        for person in crew {
            self.join(person.index(), camp);
        }
        if let Some(driver) = driver {
            let person = &mut self.people[driver.index()];
            person.place = Place::Aboard(self.vehicles[i].id);
            person.task = Task::Ride;
            self.vehicles[i].driver = Some(driver);
            self.physics.remove(Unit::Person(driver));
        }
        self.vehicles[i].order = Some(Order::Home);
    }
}

const _: () = assert!(DEFENDED < HOMELAND);
