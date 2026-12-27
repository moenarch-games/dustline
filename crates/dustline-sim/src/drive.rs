//! Vehicles' errands: hauling rounds, orders in the field and founding a base.

use glam::Vec2;

use crate::body::Attribute;
use crate::command::{Order, Route, Source};
use crate::goods::Resource;
use crate::ids::{BaseId, Unit, VehicleId};
use crate::land::heading;
use crate::nav::Mover;
use crate::people::{DAY, Place, Task};
use crate::physics::VEHICLE_RADIUS;
use crate::sight::Known;
use crate::vehicle::{Halt, Leg, TANK, TURNING_RADIUS, Vehicle, VehicleKind};
use crate::world::{DEW, Event, TICK, World};

/// How far from its place a gun on guard goes for somebody.
const ROAMING: f32 = 70.0;
/// Units loaded and unloaded in a second, and fuel filled up.
const LOADING: f32 = 5.0;
const UNLOADING: f32 = 12.0;
const FILLING: f32 = 3.0;
/// How near to a camp's walls a vehicle unloads.
const DOCK: f32 = 7.5;
/// Seconds of setting a camp up.
pub const UNPACKING: f32 = 10.0;
/// A camp keeps this much of a good when it is hauled to another.
const RESERVE: f32 = 25.0;
/// The food and the water each that a truck takes along when it goes with people.
pub const PROVISIONS: f32 = 20.0;

impl World {
    pub(crate) fn run_vehicle(&mut self, i: usize) {
        let vehicle = &self.vehicles[i];
        if vehicle.gone {
            return;
        }
        let manned = vehicle
            .driver
            .is_some_and(|d| self.people[d.index()].is_up());
        self.vehicles[i].reload = (self.vehicles[i].reload - TICK).max(0.0);
        self.fill_up(i);
        self.catch_dew(i);
        self.vehicles[i].halt = None;
        let to = if manned {
            self.errand(i)
        } else {
            if self.vehicles[i].is_wanted() {
                self.vehicles[i].halt = Some(Halt::NoDriver);
            }
            None
        };
        let to = to.and_then(|to| self.follow(i, to));
        let vehicle = &self.vehicles[i];
        let grade = self
            .land
            .gradient(vehicle.spot(), 2.0)
            .dot(heading(vehicle.heading));
        let vehicle = &mut self.vehicles[i];
        vehicle.steer(to, grade, TICK);
        if vehicle.fuel <= 0.0 && vehicle.is_wanted() && vehicle.halt.is_none() {
            vehicle.halt = Some(Halt::NoFuel);
        }
        if vehicle.speed != 0.0
            && let Some(driver) = vehicle.driver
        {
            self.people[driver.index()].practise(1.0);
        }
        // Whoever rides is where the vehicle is.
        let at = self.vehicles[i].at;
        let crew = self.vehicles[i].driver.into_iter();
        let crew: Vec<_> = crew
            .chain(self.vehicles[i].riders.iter().copied())
            .collect();
        for id in crew {
            self.people[id.index()].at = at;
        }
    }

    /// The sails of a wain draw water: beside a camp of its own into its store, else onto its bed.
    fn catch_dew(&mut self, i: usize) {
        let vehicle = &self.vehicles[i];
        if vehicle.kind != VehicleKind::Wain {
            return;
        }
        let drawn = (DEW * self.humidity() * TICK / DAY).min(self.moisture);
        let (at, tribe) = (vehicle.spot(), vehicle.tribe);
        let near =
            |base: &crate::Base| self.buildings[base.camp.index()].footprint().gap(at) < 24.0;
        let camp = self.bases_of(tribe).find(|base| near(base));
        let room = camp.map_or(vehicle.room(), |base| {
            self.capacity(base.id) - base.stock[Resource::Water]
        });
        let drawn = drawn.min(room.max(0.0));
        match camp.map(|base| base.id) {
            Some(base) => self.store(base, Resource::Water, drawn),
            None => self.vehicles[i].cargo[Resource::Water] += drawn,
        }
        self.moisture -= drawn;
    }

    /// Beside a camp of its own a standing vehicle is refuelled, and mended by a workshop there.
    fn fill_up(&mut self, i: usize) {
        let vehicle = &self.vehicles[i];
        if vehicle.speed.abs() > 0.5 {
            return;
        }
        let at = vehicle.spot();
        let tribe = vehicle.tribe;
        let home = self.bases.iter().find(|base| {
            base.tribe == tribe
                && !base.lost
                && self.buildings[base.camp.index()].footprint().gap(at) < 24.0
        });
        let Some(home) = home.map(|base| base.id) else {
            return;
        };
        let mended = self
            .buildings_of(home)
            .any(|b| b.kind == crate::BuildingKind::Workshop && b.is_ready())
            && self
                .residents(home)
                .any(|p| p.profession == crate::Profession::Mechanic && p.is_up());
        let vehicle = &mut self.vehicles[i];
        let wanted = (TANK - vehicle.fuel).min(FILLING * TICK);
        vehicle.fuel += self.bases[home.index()].stock.take(Resource::Fuel, wanted);
        if mended {
            let whole = vehicle.kind.build().toughness;
            vehicle.health = (vehicle.health + 4.0 * TICK).min(whole);
        }
    }

    /// Where the vehicle has to go now; `None` where it is.
    fn errand(&mut self, i: usize) -> Option<Vec2> {
        if self.vehicles[i].founding.is_some() {
            return self.found(i);
        }
        if let Some((route, leg)) = self.vehicles[i].route {
            return self.haul(i, route, leg);
        }
        let with_people = matches!(
            self.vehicles[i].order,
            Some(Order::Escort {
                unit: Unit::Person(_)
            })
        );
        if with_people && self.provision(i) {
            return None;
        }
        let vehicle = &self.vehicles[i];
        let at = vehicle.spot();
        let armed = vehicle.is_manned();
        match vehicle.order? {
            Order::Go { to, engage } => {
                if engage
                    && armed
                    && let Some(to) = self.chase(i)
                {
                    return to;
                }
                let reach = if vehicle.speed == 0.0 { 6.0 } else { 2.5 };
                if at.distance(to) <= reach {
                    self.vehicles[i].order = Some(Order::Guard { at: to });
                    return None;
                }
                Some(to)
            }
            Order::Guard { at: place } => {
                if let Some(home) = self.supplies(i, place) {
                    return (at.distance(home) > 20.0).then_some(home);
                }
                let near = vehicle.aim.and_then(|aim| self.target_spot(aim));
                let near = near.is_some_and(|aim| aim.distance(place) < ROAMING);
                if near
                    && armed
                    && let Some(to) = self.chase(i)
                {
                    return to;
                }
                let reach = if vehicle.speed == 0.0 { 8.0 } else { 3.0 };
                (at.distance(place) > reach).then_some(place)
            }
            Order::Home => {
                let camp = self.nearest_own_camp(vehicle.tribe, at);
                match camp.filter(|camp| camp.distance(at) > 22.0) {
                    Some(camp) => Some(camp),
                    None => {
                        self.unload_home(i);
                        self.release(Unit::Vehicle(self.vehicles[i].id));
                        None
                    }
                }
            }
            Order::Attack { target } => {
                let Some(to) = self.sighted(vehicle.tribe, target) else {
                    let to = self.believed(vehicle.tribe, target).unwrap_or(at);
                    self.vehicles[i].order = Some(Order::Go { to, engage: true });
                    return None;
                };
                if armed {
                    self.vehicles[i].aim = Some(target);
                    self.circle(i, to)
                } else {
                    (at.distance(to) > 6.0).then_some(to)
                }
            }
            Order::Man { .. } => None,
            Order::Escort { unit } => {
                let Some(to) = self.unit_spot(unit) else {
                    self.vehicles[i].order = Some(Order::Guard { at });
                    return None;
                };
                let reach = if vehicle.speed == 0.0 { 14.0 } else { 9.0 };
                (at.distance(to) > reach).then_some(to)
            }
        }
    }

    /// The camp at which a vehicle that guards `place` far away fills up and lets its crew eat, while
    /// either is needed.
    fn supplies(&self, i: usize, place: Vec2) -> Option<Vec2> {
        let vehicle = &self.vehicles[i];
        let at = vehicle.spot();
        let base = self
            .bases_of(vehicle.tribe)
            .min_by(|a, b| a.at.distance(place).total_cmp(&b.at.distance(place)))?;
        if base.at.distance(place) < 60.0 {
            return None;
        }
        let there = at.distance(base.at) < 40.0;
        let aboard = Order::Man {
            vehicle: vehicle.id,
        };
        let crew = self
            .folk(vehicle.tribe)
            .filter(|p| p.is_up() && (p.order == Some(aboard) || vehicle.driver == Some(p.id)));
        let (tank, need) = if there { (0.85, 0.3) } else { (0.3, 0.95) };
        let has = |good| base.stock[good] > 2.0;
        let dry = vehicle.fuel < tank * TANK && has(Resource::Fuel);
        let mut hungry = crew.filter(|p| {
            // Whoever has got off is waited for.
            there && p.is_outside() && p.spot().distance(base.at) < 70.0
                || p.hunger > need && has(Resource::Food)
                || p.thirst > need && has(Resource::Water)
        });
        (dry || hungry.next().is_some()).then_some(base.at)
    }

    /// What a manned gun does about whom it aims at, if they are near: around who fights, and after
    /// who can be caught.
    fn chase(&self, i: usize) -> Option<Option<Vec2>> {
        let vehicle = &self.vehicles[i];
        let aim = vehicle.aim?;
        let to = self.target_spot(aim)?;
        if self.is_spared(vehicle.tribe, aim) {
            return Some(Some(to));
        }
        (to.distance(vehicle.spot()) < 45.0).then(|| self.circle(i, to))
    }

    /// Loads food and water beside a camp for the people it goes with; whether there is more to wait
    /// for. It takes nothing the camp cannot spare.
    fn provision(&mut self, i: usize) -> bool {
        let vehicle = &self.vehicles[i];
        if !vehicle.kind.hauls() || vehicle.speed.abs() > 0.5 {
            return false;
        }
        let at = vehicle.spot();
        let near =
            |base: &&crate::Base| self.buildings[base.camp.index()].footprint().gap(at) < 24.0;
        let Some(home) = self.bases_of(vehicle.tribe).find(near).map(|base| base.id) else {
            return false;
        };
        let mut waits = false;
        for good in [Resource::Food, Resource::Water] {
            let stock = &mut self.bases[home.index()].stock;
            let vehicle = &mut self.vehicles[i];
            let wanted = (PROVISIONS - vehicle.cargo[good]).min(vehicle.room());
            let spare = (stock[good] - RESERVE).max(0.0);
            let moved = stock.take(good, wanted.min(spare).clamp(0.0, LOADING * TICK));
            vehicle.cargo[good] += moved;
            waits |= moved > 0.0;
        }
        waits
    }

    /// Whoever comes home with a load leaves it there.
    fn unload_home(&mut self, i: usize) {
        let vehicle = &self.vehicles[i];
        let at = vehicle.spot();
        let far = |base: &crate::Base| base.at.distance(at);
        let camp = self
            .bases_of(vehicle.tribe)
            .min_by(|a, b| far(a).total_cmp(&far(b)));
        let Some(camp) = camp.map(|base| base.id) else {
            return;
        };
        let cargo = std::mem::take(&mut self.vehicles[i].cargo);
        for good in Resource::ALL {
            self.store(camp, good, cargo[good]);
        }
        self.vehicles[i].delivered += cargo.total();
    }

    /// Where to drive to keep `aim` in the gun's reach without stopping in front of it.
    fn circle(&self, i: usize, aim: Vec2) -> Option<Vec2> {
        let vehicle = &self.vehicles[i];
        let off = vehicle.spot() - aim;
        let distance = off.length();
        if distance > 30.0 {
            return Some(aim);
        }
        if distance < 16.0 {
            // Too close: away, the way it points.
            return Some(vehicle.spot() + heading(vehicle.heading) * 14.0);
        }
        None
    }

    fn haul(&mut self, i: usize, route: Route, leg: Leg) -> Option<Vec2> {
        let vehicle = &self.vehicles[i];
        if self.bases[route.to.index()].lost {
            self.end_route(i);
            return None;
        }
        match leg {
            Leg::Bring => {
                if !self.is_docked(i, route.to) {
                    return Some(self.bases[route.to.index()].at);
                }
                if vehicle.speed.abs() > 0.5 {
                    return None;
                }
                let capacity = self.capacity(route.to);
                let vehicle = &mut self.vehicles[i];
                let stock = &mut self.bases[route.to.index()].stock;
                let mut left = UNLOADING * TICK;
                for good in Resource::ALL {
                    let fits = (capacity - stock[good]).max(0.0);
                    let moved = vehicle.cargo.take(good, left.min(fits));
                    stock[good] += moved;
                    left -= moved;
                    vehicle.delivered += moved;
                }
                if vehicle.cargo.total() < 0.05 {
                    vehicle.cargo = Default::default();
                    vehicle.route = Some((route, Leg::Fetch));
                    vehicle.way.clear();
                    self.events.push(Event::Delivered(self.vehicles[i].id));
                } else if left >= UNLOADING * TICK - 1e-4 {
                    vehicle.halt = Some(Halt::StoreFull);
                }
                None
            }
            Leg::Fetch => {
                if vehicle.room() < 0.5 {
                    self.head_home(i, route);
                    return None;
                }
                match route.from {
                    Source::Site(site) => self.load_at_site(i, route, site),
                    Source::Base(from) => self.load_at_base(i, route, from),
                }
            }
        }
    }

    fn head_home(&mut self, i: usize, route: Route) {
        self.vehicles[i].route = Some((route, Leg::Bring));
        self.vehicles[i].way.clear();
    }

    fn end_route(&mut self, i: usize) {
        self.vehicles[i].route = None;
        self.vehicles[i].way.clear();
        self.events.push(Event::RouteEnded(self.vehicles[i].id));
    }

    fn load_at_site(&mut self, i: usize, route: Route, site: u32) -> Option<Vec2> {
        let at = self.vehicles[i].spot();
        let tribe = self.vehicles[i].tribe;
        let place = self.sites[site as usize].at;
        if self.known(tribe, place) != Known::Now && at.distance(place) > 12.0 {
            // What is left there shows when it comes into sight.
            return Some(place);
        }
        // What it stands at first; then the good the base is shortest of.
        let there = |good: Resource, world: &Self| {
            world
                .deposits
                .iter()
                .filter(|d| d.site == Some(site) && d.good == good && d.amount > 0.0)
                .min_by(|a, b| a.at.distance(at).total_cmp(&b.at.distance(at)))
                .map(|d| d.id)
        };
        // A little dew on the bed is no load yet.
        let vehicle = &self.vehicles[i];
        let begun = vehicle
            .main_cargo()
            .filter(|good| vehicle.cargo[*good] > 6.0);
        let wanted = |good: &Resource| {
            route.good.is_none_or(|only| only == *good) && there(*good, self).is_some()
        };
        let good = begun
            .filter(wanted)
            .or_else(|| self.shortest(route.to, |good| wanted(&good)));
        let Some(deposit) = good.and_then(|good| there(good, self)) else {
            if self.vehicles[i].cargo.total() > 0.5 {
                self.head_home(i, route);
            } else if Resource::ALL.iter().any(wanted) {
                // There is something, but the store is full of it.
                self.vehicles[i].halt = Some(Halt::StoreFull);
            } else {
                self.vehicles[i].halt = Some(Halt::NothingToHaul);
                self.end_route(i);
            }
            return None;
        };
        let deposit = &self.deposits[deposit.index()];
        if deposit.at.distance(at) > 6.5 {
            return Some(deposit.at);
        }
        let (id, good) = (deposit.id, deposit.good);
        let loading = self.loading(i);
        let vehicle = &mut self.vehicles[i];
        if vehicle.speed.abs() < 0.5 {
            let share = loading.min(vehicle.room());
            let deposit = &mut self.deposits[id.index()];
            let share = share.min(deposit.amount);
            deposit.amount -= share;
            vehicle.cargo[good] += share;
            if deposit.amount <= 0.0 {
                self.events.push(Event::Dry(id));
            }
        }
        None
    }

    fn load_at_base(&mut self, i: usize, route: Route, from: BaseId) -> Option<Vec2> {
        if self.bases[from.index()].lost {
            self.end_route(i);
            return None;
        }
        if !self.is_docked(i, from) {
            return Some(self.bases[from.index()].at);
        }
        if self.vehicles[i].speed.abs() > 0.5 {
            return None;
        }
        let spare = |good: Resource| {
            route.good.is_none_or(|only| only == good)
                && self.bases[from.index()].stock[good] > RESERVE
        };
        if let Some(good) = self.shortest(route.to, spare) {
            let loading = self.loading(i);
            let vehicle = &mut self.vehicles[i];
            let share = loading.min(vehicle.room());
            vehicle.cargo[good] += self.bases[from.index()].stock.take(good, share);
        } else if self.vehicles[i].cargo.total() > 1.0 {
            self.head_home(i, route);
        } else {
            self.vehicles[i].halt = Some(Halt::NothingToHaul);
        }
        None
    }

    /// What the driver of `i` loads in a tick.
    fn loading(&self, i: usize) -> f32 {
        let driver = self.vehicles[i].driver.map(|id| &self.people[id.index()]);
        let strong = driver.map_or(1.0, |p| p.attributes.share(Attribute::Strength, 0.6));
        LOADING * TICK * strong
    }

    fn is_docked(&self, i: usize, base: BaseId) -> bool {
        let camp = &self.buildings[self.bases[base.index()].camp.index()];
        camp.footprint().gap(self.vehicles[i].spot()) < DOCK
    }

    fn found(&mut self, i: usize) -> Option<Vec2> {
        let mut founding = self.vehicles[i].founding?;
        let home = self.vehicles[i].base;
        let (needs, _) = self.ways(self.vehicles[i].tribe).founding?;
        if !founding.loaded {
            if self.bases[home.index()].lost {
                self.vehicles[i].founding = None;
                return None;
            }
            if !self.is_docked(i, home) {
                return Some(self.bases[home.index()].at);
            }
            let stock = &mut self.bases[home.index()].stock;
            if !stock.covers(&needs) {
                self.vehicles[i].halt = Some(Halt::NotEnough);
                return None;
            }
            stock.subtract(&needs);
            founding.loaded = true;
            self.vehicles[i].founding = Some(founding);
            self.vehicles[i].way.clear();
            return None;
        }
        let vehicle = &self.vehicles[i];
        if vehicle.spot().distance(founding.at) > 9.0 {
            return Some(founding.at);
        }
        if vehicle.speed.abs() > 0.5 {
            return None;
        }
        founding.unpacked += TICK;
        self.vehicles[i].founding = Some(founding);
        if founding.unpacked >= UNPACKING {
            let tribe = self.vehicles[i].tribe;
            if self.check_founding(tribe, founding.at).is_err() {
                self.unpack(i);
                return None;
            }
            self.vehicles[i].founding = None;
            let mut stock = needs;
            stock[Resource::Scrap] = 0.0;
            let base = self.add_base(tribe, founding.at, stock);
            self.vehicles[i].base = base;
            let crew: Vec<_> = self.vehicles[i].driver.into_iter().collect();
            for id in crew.iter().chain(&self.vehicles[i].riders) {
                self.people[id.index()].base = base;
            }
            self.events.push(Event::Founded(base));
        }
        None
    }

    /// Gives a founding up: what was loaded for it goes back to the store it came from.
    pub(crate) fn unpack(&mut self, i: usize) {
        let founding = self.vehicles[i].founding.take();
        let home = self.vehicles[i].base;
        if let Some((needs, _)) = self.ways(self.vehicles[i].tribe).founding
            && founding.is_some_and(|f| f.loaded)
            && !self.bases[home.index()].lost
        {
            for good in Resource::ALL {
                self.store(home, good, needs[good]);
            }
        }
    }

    /// The next corner on the vehicle's way to `to`, and whether it is the last.
    fn follow(&mut self, i: usize, to: Vec2) -> Option<(Vec2, bool)> {
        let vehicle = &mut self.vehicles[i];
        let at = vehicle.spot();
        let stuck = vehicle.way.stuck > 1.1;
        if stuck && !vehicle.way.lost {
            vehicle.backing = 1.5;
        }
        let moved_on = vehicle.way.goal.distance(to) > 3.0;
        if vehicle.way.corners.is_empty() && !vehicle.way.lost || moved_on || stuck {
            // Walled in where only people have room to spare, it squeezes out between the walls.
            let found = self
                .nav
                .way(at, to, Mover::Wheels)
                .or_else(|| self.nav.way(at, to, Mover::Foot));
            let vehicle = &mut self.vehicles[i];
            vehicle.way.clear();
            vehicle.way.goal = to;
            match found {
                Some(mut corners) => {
                    if stuck {
                        // Another vehicle stands there: around it, on one side and then the other.
                        let ahead = (corners[0] - at).normalize_or(Vec2::X);
                        let left = (self.tick / 64 + i as u64).is_multiple_of(2);
                        let side = if left { 7.0 } else { -7.0 };
                        let aside = at + ahead.perp() * side + ahead * 3.0;
                        if self.nav.is_open(aside, Mover::Wheels) {
                            corners.insert(0, aside);
                        }
                    }
                    vehicle.way.corners = corners;
                }
                None => vehicle.way.lost = true,
            }
        }
        let vehicle = &mut self.vehicles[i];
        if vehicle.way.lost {
            // Look again after a while: something may have been cleared away.
            vehicle.way.stuck += 2.0 * TICK;
            vehicle.halt = Some(Halt::NoWay);
            return None;
        }
        // A corner is passed early enough to turn, but never cut.
        while vehicle.way.next + 1 < vehicle.way.corners.len()
            && at.distance(vehicle.way.corners[vehicle.way.next]) < TURNING_RADIUS * 0.7
        {
            vehicle.way.next += 1;
        }
        let next = vehicle.way.next.min(vehicle.way.corners.len() - 1);
        Some((
            vehicle.way.corners[next],
            next + 1 == vehicle.way.corners.len(),
        ))
    }

    /// Which vehicle of its own tribe each has to get past, and how far those that only stand there
    /// roll aside for it. Two escorts between two houses would keep every truck at home for good.
    pub(crate) fn let_pass(&self) -> (Vec<Option<VehicleId>>, Vec<Vec2>) {
        let mut past = vec![None; self.vehicles.len()];
        let mut aside = vec![Vec2::ZERO; self.vehicles.len()];
        for (i, vehicle) in self.vehicles.iter().enumerate() {
            if vehicle.gone || vehicle.driver.is_none() || !vehicle.is_wanted() {
                continue;
            }
            let at = vehicle.spot();
            let near = |v: &&Vehicle| {
                let reach = if vehicle.way.stuck > 0.5 {
                    4.4
                } else {
                    2.0 * VEHICLE_RADIUS
                };
                !v.gone
                    && v.id != vehicle.id
                    && v.tribe == vehicle.tribe
                    && v.speed.abs() < 1.0
                    && v.spot().distance(at) < reach
            };
            let far = |v: &&Vehicle| v.spot().distance_squared(at);
            let other = self.vehicles.iter().filter(near);
            let Some(other) = other.min_by(|a, b| far(a).total_cmp(&far(b))) else {
                continue;
            };
            past[i] = Some(other.id);
            let across = heading(vehicle.heading).perp();
            let side = if (other.spot() - at).dot(across) < 0.0 {
                -1.0
            } else {
                1.0
            };
            aside[other.id.index()] = across * side * 1.6;
        }
        (past, aside)
    }

    /// People step out of the way of their own vehicles; others are run over.
    pub(crate) fn make_way(&mut self) {
        for i in 0..self.vehicles.len() {
            let vehicle = &self.vehicles[i];
            if vehicle.gone || vehicle.speed.abs() < 1.0 {
                continue;
            }
            let ahead = heading(vehicle.heading) * vehicle.speed.signum();
            let (at, speed, tribe) = (vehicle.spot(), vehicle.speed.abs(), vehicle.tribe);
            for p in 0..self.people.len() {
                let person = &self.people[p];
                if !person.is_here() || person.place != Place::Outside || person.down.is_some() {
                    continue;
                }
                let off = person.spot() - at;
                let (along, aside) = (off.dot(ahead), off.dot(ahead.perp()));
                if along < -1.0 || along > 3.0 + speed || aside.abs() > 2.6 {
                    continue;
                }
                if !self.is_hostile(person.tribe, tribe) {
                    let side = if aside < 0.0 { -1.0 } else { 1.0 };
                    let step = ahead.perp() * side * 3.2;
                    let person = &mut self.people[p];
                    person.velocity = person.velocity * 0.4 + step;
                    if person.task != Task::March {
                        person.way.stuck = 0.0;
                    }
                } else if along < 3.2 && aside.abs() < 1.9 && speed > 4.0 && person.shaken == 0.0 {
                    self.people[p].shaken = 1.5;
                    self.hurt(Unit::Person(self.people[p].id), speed * 5.0, tribe);
                }
            }
        }
    }
}
