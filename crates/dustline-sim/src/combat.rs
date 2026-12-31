//! Fighting: who aims at whom, whether a shot can pass, and what it does.

use glam::{Vec2, Vec3};

use crate::body::Attribute;
use crate::building::BuildingKind;
use crate::command::Order;
use crate::family::ALARM;
use crate::ids::{Target, TribeId, Unit};
use crate::land::bearing;
use crate::people::{Cause, Person, Place, Profession, Task};
use crate::vehicle::VehicleKind;
use crate::world::{Event, World};

/// What somebody shoots with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weapon {
    pub range: f32,
    pub damage: f32,
    /// Metres over the ground it is held.
    pub height: f32,
    /// Seconds between shots.
    pub pause: f32,
    /// The chance to hit somebody standing in the open at no distance, without skill.
    pub aim: f32,
    /// Whether it goes through plates.
    pub pierces: bool,
}

/// A soldier's rifle.
pub const RIFLE: Weapon = Weapon {
    range: 28.0,
    height: 1.35,
    damage: 13.0,
    pause: 1.1,
    aim: 0.38,
    pierces: false,
};
/// What a marksman shoots with.
pub const LONG_RIFLE: Weapon = Weapon {
    range: 40.0,
    height: 1.35,
    damage: 24.0,
    pause: 3.0,
    aim: 0.46,
    pierces: true,
};
/// What everybody else has at hand.
pub const SCRAP_PISTOL: Weapon = Weapon {
    range: 11.0,
    height: 1.35,
    damage: 6.0,
    pause: 1.6,
    aim: 0.25,
    pierces: false,
};
/// The gun of a buggy.
pub const MOUNTED_GUN: Weapon = Weapon {
    range: 36.0,
    height: 2.1,
    damage: 14.0,
    pause: 0.32,
    aim: 0.3,
    pierces: true,
};
/// The gun of a ram.
pub const RAM_GUN: Weapon = Weapon {
    range: 32.0,
    height: 2.1,
    damage: 15.0,
    pause: 0.45,
    aim: 0.28,
    pierces: true,
};
/// What a ram's gun does to a building beyond what another would.
const BREACH: f32 = 2.8;
/// What a rifle's butt or a tool does to somebody within arm's reach; strength decides.
pub const BLOW: Weapon = Weapon {
    range: 2.4,
    height: 1.35,
    damage: 15.0,
    pause: 1.1,
    aim: 0.7,
    pierces: false,
};
/// Within this a marksman hits less than half as often.
const UNWIELDY: f32 = 16.0;
/// A guard post adds to the range and takes from the chance to be hit.
const POST_RANGE: f32 = 12.0;
const EYRIE_RANGE: f32 = 16.0;
const POST_COVER: f32 = 0.35;
/// What plates let through of a shot that does not pierce them, and the scrap an ordinary mechanic makes
/// a set from.
const PLATED: f32 = 0.6;
pub const PLATES: f32 = 10.0;
/// Scrap in the gear of somebody who bore arms.
pub const GEAR: f32 = 6.0;
/// How far somebody on foot, and a gun on wheels, goes after who can be caught.
const PURSUIT: f32 = 32.0;
const CHASE: f32 = 60.0;
/// How near to a camp of their own people count as at home.
pub const HOMELAND: f32 = 90.0;
/// Seconds a badly wounded person bleeds before they die.
pub const BLEEDING: f32 = 80.0;
const EYES: f32 = 1.45;

/// The share of what a building cost, and of the store of a camp, that is left where it was shot down.
const RUBBLE: f32 = 0.4;

impl World {
    #[must_use]
    pub fn target_tribe(&self, target: Target) -> Option<TribeId> {
        match target {
            Target::Person(id) => self.people.get(id.index()).map(|p| p.tribe),
            Target::Vehicle(id) => self.vehicles.get(id.index()).map(|v| v.tribe),
            Target::Building(id) => self.buildings.get(id.index()).map(|b| b.tribe),
        }
    }

    /// Where `target` is, while it can be shot at.
    #[must_use]
    pub fn target_spot(&self, target: Target) -> Option<Vec2> {
        match target {
            Target::Person(id) => {
                let person = self.people.get(id.index())?;
                // Children are no targets, for anybody.
                (person.is_up() && person.is_outside() && person.is_grown()).then(|| person.spot())
            }
            Target::Vehicle(id) => {
                let vehicle = self.vehicles.get(id.index())?;
                (!vehicle.gone).then(|| vehicle.spot())
            }
            Target::Building(id) => {
                let building = self.buildings.get(id.index())?;
                (!building.gone).then_some(building.at)
            }
        }
    }

    /// Where `target` is, while it can be shot at and `tribe` sees it.
    pub(crate) fn sighted(&self, tribe: TribeId, target: Target) -> Option<Vec2> {
        self.target_spot(target)
            .filter(|_| self.sees(tribe, target))
    }

    /// How far `target`'s surface is from `at`, and the point to aim for.
    fn aim_point(&self, target: Target, at: Vec2) -> Option<(f32, Vec3)> {
        let spot = self.target_spot(target)?;
        Some(match target {
            Target::Person(_) => (spot.distance(at), self.land.above(spot, 1.1)),
            Target::Vehicle(_) => (spot.distance(at), self.land.above(spot, 1.2)),
            Target::Building(id) => {
                let building = &self.buildings[id.index()];
                let up = building.kind.spec().half.y;
                (building.footprint().gap(at), self.land.above(spot, up))
            }
        })
    }

    /// Whether a shot from `at` reaches `target` past the ground, the scenery and the buildings.
    fn is_clear(&self, at: Vec2, target: Target) -> bool {
        let Some((_, to)) = self.aim_point(target, at) else {
            return false;
        };
        let spare = match target {
            Target::Building(id) => Some(id.0),
            _ => None,
        };
        !self
            .physics
            .is_blocked(self.land.above(at, EYES), to, spare)
    }

    /// The living enemies `tribe` sees and where they are, the unarmed weighed as farther away, and
    /// left out where it gives quarter.
    fn foes(&self, tribe: TribeId) -> impl Iterator<Item = (Target, Vec2, f32)> {
        let quarter = self.tribes[tribe.index()].quarter;
        let people = self
            .people
            .iter()
            .filter(move |p| p.is_up() && p.is_outside() && p.is_grown())
            .filter(move |p| self.is_hostile(tribe, p.tribe))
            .filter(move |p| !quarter || self.fights(p))
            .filter(move |p| self.sees(tribe, Target::Person(p.id)))
            .map(|p| {
                let weight = if p.is_soldier() { 1.0 } else { 1.5 };
                (Target::Person(p.id), p.spot(), weight)
            });
        let vehicles = self
            .vehicles
            .iter()
            .filter(move |v| !v.gone && self.is_hostile(tribe, v.tribe))
            // What does not fight is worth more whole.
            .filter(move |v| !quarter || v.is_manned())
            .filter(move |v| self.sees(tribe, Target::Vehicle(v.id)))
            .map(|v| {
                let weight = if v.driver.is_none() { 2.5 } else { 1.0 };
                (Target::Vehicle(v.id), v.spot(), weight)
            });
        people.chain(vehicles)
    }

    /// The enemy of `tribe` nearest to `at` within `reach`.
    pub(crate) fn nearest_foe_to(&self, tribe: TribeId, at: Vec2, reach: f32) -> Option<Target> {
        self.foes(tribe)
            .filter(|(_, spot, _)| spot.distance(at) < reach)
            .min_by(|a, b| (a.1.distance(at) * a.2).total_cmp(&(b.1.distance(at) * b.2)))
            .map(|(target, ..)| target)
    }

    /// The enemy nearest to person `i`: one they can shoot now before one they have to walk to.
    pub(crate) fn nearest_foe(&self, i: usize, reach: f32) -> Option<Target> {
        let person = &self.people[i];
        self.pick(person.tribe, person.spot(), RIFLE.range, reach, false)
    }

    fn pick(
        &self,
        tribe: TribeId,
        at: Vec2,
        range: f32,
        reach: f32,
        buildings: bool,
    ) -> Option<Target> {
        let quarter = self.tribes[tribe.index()].quarter;
        let mut near: Vec<(f32, Target)> = self
            .foes(tribe)
            .filter_map(|(target, spot, weight)| {
                let distance = spot.distance(at);
                (distance < reach).then_some((distance * weight, target))
            })
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let open = near
            .iter()
            .take(6)
            .find(|(distance, target)| *distance < range * 1.5 && self.is_clear(at, *target));
        open.or(near.first())
            .map(|(_, target)| *target)
            .or_else(|| {
                buildings
                    .then(|| {
                        self.buildings
                            .iter()
                            .filter(|b| !b.gone && self.is_hostile(tribe, b.tribe))
                            // Whoever gives quarter wants the camp whole.
                            .filter(|_| !quarter)
                            .map(|b| (b.footprint().gap(at), b))
                            .filter(|(gap, b)| {
                                *gap < reach && self.sees(tribe, Target::Building(b.id))
                            })
                            .min_by(|a, b| {
                                // The camp decides; what guards it comes first.
                                let rank =
                                    |(gap, b): &(f32, &crate::building::Building)| match b.kind {
                                        kind if kind.is_post() => gap * 0.5,
                                        BuildingKind::Camp => gap * 0.6,
                                        _ => *gap,
                                    };
                                rank(a).total_cmp(&rank(b))
                            })
                            .map(|(_, b)| Target::Building(b.id))
                    })
                    .flatten()
            })
    }

    #[must_use]
    pub fn weapon(&self, person: &Person) -> Weapon {
        if !self.bears_rifle(person) {
            return SCRAP_PISTOL;
        }
        let post = self.post_of(person);
        let farther = match post {
            Some(BuildingKind::Eyrie) => EYRIE_RANGE,
            Some(_) => POST_RANGE,
            None => 0.0,
        };
        let own = match person.profession {
            Profession::Marksman => LONG_RIFLE,
            _ => RIFLE,
        };
        Weapon {
            range: own.range + self.ways(person.tribe).reach + farther,
            height: own.height + post.map_or(0.0, BuildingKind::deck),
            ..own
        }
    }

    /// Whether `person` has a rifle: a soldier, and a scout of a clan that arms its scouts.
    #[must_use]
    pub fn bears_rifle(&self, person: &Person) -> bool {
        let scouts = self.ways(person.tribe).armed_scouts;
        person.is_soldier() || scouts && person.is_scout()
    }

    /// The post `person` stands on.
    #[must_use]
    pub fn post_of(&self, person: &Person) -> Option<BuildingKind> {
        match person.task {
            Task::Work { building, .. } if person.velocity == Vec2::ZERO => {
                Some(self.buildings[building.index()].kind).filter(|kind| kind.is_post())
            }
            _ => None,
        }
    }

    /// Whether `at` is near a camp of `tribe`.
    #[must_use]
    pub fn is_at_home(&self, tribe: TribeId, at: Vec2) -> bool {
        let mut camps = self.bases_of(tribe);
        camps.any(|base| base.at.distance_squared(at) < HOMELAND * HOMELAND)
    }

    /// How well `tribe` shoots at the place `at`.
    fn nerve(&self, tribe: TribeId, at: Vec2) -> f32 {
        let ways = self.ways(tribe);
        if self.is_at_home(tribe, at) {
            ways.aim_at_home
        } else {
            ways.aim_abroad
        }
    }

    /// Whom somebody without a rifle shoots at within `range`: nobody who would spare them.
    fn pick_merciless(&self, tribe: TribeId, at: Vec2, range: f32) -> Option<Target> {
        let mercy = |target| {
            self.target_tribe(target)
                .is_none_or(|foe| self.tribes[foe.index()].quarter)
        };
        self.foes(tribe)
            .filter(|(target, spot, _)| {
                spot.distance(at) < range && !mercy(*target) && self.is_clear(at, *target)
            })
            .min_by(|a, b| (a.1.distance(at) * a.2).total_cmp(&(b.1.distance(at) * b.2)))
            .map(|(target, ..)| target)
    }

    /// Moves person `i` to where they can shoot what they aim at, and stands there.
    pub(crate) fn close_in(&mut self, i: usize, speed: f32) {
        let person = &self.people[i];
        let at = person.spot();
        let range = self.weapon(person).range;
        let Some((aim, (distance, _))) = person
            .aim
            .and_then(|aim| Some((aim, self.aim_point(aim, at)?)))
        else {
            self.people[i].aim = None;
            self.people[i].velocity = Vec2::ZERO;
            return;
        };
        if matches!(aim, Target::Person(_) | Target::Vehicle(_))
            && self.is_spared(person.tribe, aim)
        {
            // Not to be shot at but to be caught.
            let to = self.target_spot(aim).unwrap_or(at);
            self.walk(i, to, speed, 2.5);
            return;
        }
        // Asked a few times a second: a ray for everybody on every tick would be wasteful.
        let stands = person.velocity == Vec2::ZERO;
        if (self.tick + i as u64).is_multiple_of(4) || !stands {
            let near = if stands { 0.95 } else { 0.85 };
            if distance < range * near && self.is_clear(at, aim) {
                self.people[i].velocity = Vec2::ZERO;
                return;
            }
            let to = self.target_spot(aim).unwrap_or(at);
            if self.walk(i, to, speed, 1.5) {
                self.people[i].velocity = Vec2::ZERO;
            }
        }
    }

    /// Everybody who fights picks a target and shoots.
    pub(crate) fn fight(&mut self) {
        for i in 0..self.people.len() {
            let person = &self.people[i];
            if !person.is_up() || !person.is_outside() || !person.is_grown() {
                continue;
            }
            if (self.tick + i as u64).is_multiple_of(6) {
                self.take_aim(i);
            }
            let person = &self.people[i];
            if person.reload > 0.0 {
                continue;
            }
            let Some(aim) = person.aim else { continue };
            if self.is_spared(person.tribe, aim) && !matches!(aim, Target::Building(_)) {
                continue;
            }
            let strength = person.attributes[Attribute::Strength];
            let close = matches!(aim, Target::Person(_))
                && self
                    .target_spot(aim)
                    .is_some_and(|at| at.distance(person.spot()) < BLOW.range);
            let weapon = if close {
                Weapon {
                    damage: BLOW.damage * strength * strength,
                    ..BLOW
                }
            } else {
                self.weapon(person)
            };
            let steady = if person.velocity == Vec2::ZERO {
                1.0
            } else if person.profession == Profession::Marksman && !close {
                0.15
            } else {
                0.45
            };
            // A long rifle is unwieldy up close.
            let near = self
                .target_spot(aim)
                .is_some_and(|at| at.distance(person.spot()) < UNWIELDY);
            let steady = if person.profession == Profession::Marksman && near && !close {
                0.4 * steady
            } else {
                steady
            };
            let sure = match person.profession {
                _ if close => 1.0,
                trade if trade.is_armed() => person.attributes.gift(trade),
                _ => person.attributes[Attribute::Steadiness],
            };
            let hand = (0.6 + 0.5 * person.morale) * person.vigour() * sure;
            let chance = (weapon.aim
                + 0.45 * person.skill * f32::from(u8::from(self.bears_rifle(person))))
                * steady
                * hand;
            let (at, tribe) = (person.spot(), person.tribe);
            let chance = chance * self.nerve(tribe, at);
            if self.shoot(tribe, at, aim, weapon, chance, Unit::Person(person.id)) {
                let person = &mut self.people[i];
                person.reload = weapon.pause;
                person.practise(8.0);
                if let Some(to) = self.target_spot(aim) {
                    self.people[i].facing = bearing(to - at);
                }
            }
        }
        for i in 0..self.vehicles.len() {
            let vehicle = &self.vehicles[i];
            let Some(gun) = vehicle.kind.build().gun else {
                continue;
            };
            if vehicle.gone || !vehicle.is_manned() {
                continue;
            }
            let (at, tribe) = (vehicle.spot(), vehicle.tribe);
            if (self.tick + i as u64).is_multiple_of(5) {
                let ordered = match vehicle.order {
                    Some(Order::Attack { target }) => Some(target),
                    _ => None,
                };
                let engages = matches!(vehicle.order, Some(Order::Go { engage: true, .. }));
                let aim = ordered
                    .filter(|target| self.sighted(tribe, *target).is_some())
                    .or_else(|| self.pick(tribe, at, gun.range, 45.0, engages))
                    .or_else(|| self.quarry(tribe, at, CHASE));
                self.vehicles[i].aim = aim;
            }
            let vehicle = &self.vehicles[i];
            if vehicle.reload > 0.0 {
                continue;
            }
            let Some(aim) = vehicle.aim else { continue };
            if self.is_spared(tribe, aim) && !matches!(aim, Target::Building(_)) {
                continue;
            }
            let gunner = &self.people[vehicle.riders[0].index()];
            let steady = 1.0 - 0.45 * (vehicle.speed.abs() / 13.0).min(1.0);
            let chance = (gun.aim + 0.3 * gunner.skill)
                * steady
                * gunner.vigour()
                * gunner.attributes[Attribute::Steadiness]
                * self.nerve(tribe, at);
            if self.shoot(tribe, at, aim, gun, chance, Unit::Vehicle(vehicle.id)) {
                self.vehicles[i].reload = gun.pause;
            }
        }
    }

    fn take_aim(&mut self, i: usize) {
        let person = &self.people[i];
        let (at, tribe) = (person.spot(), person.tribe);
        let range = self.weapon(person).range;
        let aim = match (person.order, person.task) {
            (Some(Order::Attack { target }), Task::March)
                if self.sighted(tribe, target).is_some() =>
            {
                Some(target)
            }
            (Some(Order::Go { engage, .. }), Task::March) if person.is_soldier() => {
                let reach = if engage { 42.0 } else { range };
                self.pick(tribe, at, range, reach, engage)
                    .or_else(|| self.quarry(tribe, at, PURSUIT).filter(|_| engage))
            }
            (Some(Order::Guard { .. }), Task::March) if person.is_soldier() => self
                .pick(tribe, at, range, 42.0, false)
                .or_else(|| self.quarry(tribe, at, PURSUIT)),
            (Some(Order::Escort { .. }), _) if person.is_soldier() => {
                self.pick(tribe, at, range, 38.0, false)
            }
            // A soldier who defends the base goes for whom they were told of.
            (_, Task::Fight) if person.is_soldier() => self
                .pick(tribe, at, range, range, false)
                .or(person.aim.filter(|aim| self.sighted(tribe, *aim).is_some())),
            _ if self.fights(person) => self.pick(tribe, at, range, range, false),
            _ => self.pick_merciless(tribe, at, range),
        };
        self.people[i].aim = aim;
    }

    /// Fires at `aim` if it is within reach and in the open; whether a shot was fired.
    fn shoot(
        &mut self,
        tribe: TribeId,
        at: Vec2,
        aim: Target,
        weapon: Weapon,
        chance: f32,
        source: Unit,
    ) -> bool {
        let from = match source {
            Unit::Person(_) => None,
            Unit::Vehicle(id) => Some(self.vehicles[id.index()].kind),
        };
        let heavy = from.is_some();
        // Whoever was aimed at may have been taken in since.
        if self.target_tribe(aim) == Some(tribe) {
            return false;
        }
        let Some((distance, to)) = self.aim_point(aim, at) else {
            return false;
        };
        if distance > weapon.range || !self.is_clear(at, aim) {
            return false;
        }
        // A marksman does not shoot at a gun on wheels but at whoever mans it.
        let gunner = match aim {
            Target::Vehicle(id) if !heavy && weapon.pierces => {
                let vehicle = &self.vehicles[id.index()];
                vehicle.is_manned().then(|| vehicle.riders[0])
            }
            _ => None,
        };
        let far = distance / weapon.range;
        let mut chance = chance * (1.0 - 0.5 * far * far);
        match aim {
            Target::Person(id) => {
                let foe = &self.people[id.index()];
                if foe.velocity != Vec2::ZERO {
                    chance *= 0.8;
                }
                if self.post_of(foe).is_some() {
                    chance *= POST_COVER;
                } else if self.physics.is_blocked(
                    self.land.above(at, EYES),
                    foe.at + Vec3::Y * 0.35,
                    None,
                ) {
                    // Only the head shows over whatever they stand behind.
                    chance *= 0.5;
                }
            }
            Target::Vehicle(_) if gunner.is_some() => {}
            Target::Vehicle(_) => chance = (chance * 1.4).min(0.95),
            Target::Building(_) => chance = 1.0,
        }
        let hit = self.chance.unit() < chance;
        let mut end = to;
        if !hit {
            let off = |chance: &mut crate::hash::Chance| chance.between(-1.6, 1.6);
            end += Vec3::new(off(&mut self.chance), -0.6, off(&mut self.chance));
        }
        let muzzle = self.land.above(at, weapon.height);
        let against = self.target_tribe(aim).unwrap_or(tribe);
        self.flash(against, at);
        self.events.push(Event::Shot {
            shooter: (weapon.range > BLOW.range).then_some(source),
            from: muzzle,
            to: end,
            hit,
            heavy,
            by: tribe,
            against,
        });
        if hit {
            self.tribes[against.index()].struck_by = Some(tribe);
            let damage = weapon.damage * self.chance.between(0.7, 1.3);
            match aim {
                Target::Person(id) => {
                    let plated = self.people[id.index()].plated && !weapon.pierces;
                    let through = if plated { PLATED } else { 1.0 };
                    self.hurt(Unit::Person(id), damage * through, tribe);
                }
                Target::Vehicle(id) => match gunner {
                    Some(gunner) => self.hurt(Unit::Person(gunner), damage, tribe),
                    None => self.hurt(Unit::Vehicle(id), damage * 0.7, tribe),
                },
                Target::Building(id) => {
                    let walls = self.ways(against).walls;
                    let breach = if from == Some(VehicleKind::Ram) {
                        BREACH
                    } else {
                        1.0
                    };
                    let building = &mut self.buildings[id.index()];
                    building.health -= damage * 0.55 * breach / walls;
                    if building.health <= 0.0 {
                        self.wreck_building(id.index());
                    }
                }
            }
        }
        true
    }

    /// Takes `damage` off `unit`, dealt by `by`.
    pub(crate) fn hurt(&mut self, unit: Unit, damage: f32, by: TribeId) {
        match unit {
            Unit::Person(id) => {
                let i = id.index();
                let person = &mut self.people[i];
                if !person.is_up() || !person.is_grown() {
                    return;
                }
                person.health -= damage / person.toughness();
                let (alive, home) = (person.health > 0.0, person.base);
                if person.spot().distance(self.bases[home.index()].at) < 70.0 {
                    let fear = &mut self.tribes[person.tribe.index()].fear;
                    *fear = fear.max(ALARM);
                }
                self.shock(i);
                if alive {
                    return;
                }
                self.tribes[by.index()].kills += 1;
                // Whoever falls at a gun falls out beside it.
                if matches!(self.people[i].place, Place::Aboard(_)) {
                    self.get_out(i);
                }
                let person = &mut self.people[i];
                person.load = None;
                person.aim = None;
                person.velocity = Vec2::ZERO;
                person.task = Task::Idle;
                person.way.clear();
                person.health = 1.0;
                person.down = Some(BLEEDING);
                self.events.push(Event::Down(id));
                if self.chance.unit() < 0.25 {
                    self.die(i, Cause::Wounds);
                }
            }
            Unit::Vehicle(id) => {
                let vehicle = &mut self.vehicles[id.index()];
                vehicle.health -= damage;
                if vehicle.health <= 0.0 && !vehicle.gone {
                    self.wreck_vehicle(id.index(), by);
                }
            }
        }
    }

    fn wreck_vehicle(&mut self, i: usize, by: TribeId) {
        let vehicle = &self.vehicles[i];
        let id = vehicle.id;
        let at = vehicle.spot();
        let scrap = vehicle.kind.build().scrap * 0.3;
        let cargo = vehicle.cargo;
        let crew: Vec<_> = vehicle
            .driver
            .into_iter()
            .chain(vehicle.riders.clone())
            .collect();
        for person in crew {
            self.get_out(person.index());
            let person = &mut self.people[person.index()];
            if matches!(person.order, Some(Order::Man { .. })) {
                person.order = Some(Order::Guard { at });
            }
            let id = person.id;
            self.hurt(Unit::Person(id), 30.0, by);
        }
        let vehicle = &mut self.vehicles[i];
        vehicle.gone = true;
        vehicle.speed = 0.0;
        vehicle.route = None;
        vehicle.order = None;
        vehicle.founding = None;
        self.physics.remove(Unit::Vehicle(id));
        self.events.push(Event::Destroyed(Target::Vehicle(id)));
        // The wreck and what it carried can be salvaged.
        self.add_deposit(crate::Resource::Scrap, at, scrap, None);
        for good in crate::Resource::ALL {
            if cargo[good] > 4.0 {
                self.add_deposit(good, at + Vec2::new(1.5, 1.5), cargo[good] * 0.6, None);
            }
        }
    }

    pub(crate) fn wreck_building(&mut self, i: usize) {
        let building = &mut self.buildings[i];
        if building.gone {
            return;
        }
        // Whoever tears it down themselves clears it first.
        let torn = building.health <= 0.0 && building.built >= 1.0;
        building.gone = true;
        building.health = 0.0;
        building.making = None;
        let (id, base, kind, box_) = (
            building.id,
            building.base,
            building.kind,
            building.footprint(),
        );
        let tribe = building.tribe;
        self.nav.unblock(&box_);
        self.physics.remove_building(id.0);
        if kind.is_home() && torn {
            self.mourn_home(id, tribe);
        }
        for p in 0..self.people.len() {
            if self.people[p].is_here() && self.people[p].place == Place::Inside(id) {
                self.get_out(p);
                self.people[p].task = Task::Idle;
                self.hurt(Unit::Person(self.people[p].id), 25.0, tribe);
            }
        }
        if torn {
            let scrap = kind.spec().scrap * RUBBLE;
            if scrap > 4.0 {
                self.add_deposit(crate::Resource::Scrap, box_.at, scrap, None);
            }
        }
        if kind == BuildingKind::Camp {
            let camp = &mut self.bases[base.index()];
            camp.lost = true;
            let (at, stock) = (camp.at, camp.stock);
            if torn {
                self.bases[base.index()].stock = crate::Stock::default();
                self.spill(at, stock, RUBBLE);
            }
        }
        self.events.push(Event::Destroyed(Target::Building(id)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BaseId, Setup};

    #[test]
    fn only_a_clear_discharge_names_a_firing_unit() {
        let mut world = World::new(&Setup::duel(2));
        let camp = world.bases[0].at;
        let us = TribeId(0);
        let at = camp - Vec2::X * 7.;
        let unit = Unit::Person(world.recruit(us, BaseId(0), at));
        let enemy = |world: &mut World, position| {
            Target::Person(world.recruit(TribeId(1), BaseId(1), position))
        };
        let behind = enemy(&mut world, camp + Vec2::X * 7.);
        let near = enemy(&mut world, at + Vec2::Y * 1.7);
        let _ = world.take_events();
        assert!(!world.is_clear(at, behind));
        assert!(!world.shoot(us, at, behind, RIFLE, 1., unit));
        assert!(
            !world
                .take_events()
                .iter()
                .any(|e| matches!(e, Event::Shot { .. }))
        );
        assert!(world.shoot(us, at, near, RIFLE, 0., unit));
        let shots = world.take_events();
        assert!(
            matches!(shots.as_slice(),[Event::Shot{shooter:Some(who),hit:false,..}] if *who==unit)
        );
        assert!(world.shoot(us, at, near, BLOW, 0., unit));
        assert!(matches!(
            world.take_events().as_slice(),
            [Event::Shot { shooter: None, .. }]
        ));
    }
}
