//! What a leader does with its soldiers: raid whoever takes what the tribe needs, strike whom it
//! can beat, and come home when that is not so.

use glam::Vec2;
use serde::{Deserialize, Serialize};

use super::{Mind, is_frail, is_fresh};
use crate::body::Sex;
use crate::building::{Base, BuildingKind};
use crate::command::{Command, Order, Source};
use crate::ids::{BaseId, PersonId, TribeId, Unit};
use crate::people::{Person, Profession};
use crate::vehicle::VehicleKind;
use crate::world::{BASE_REACH, World};

/// Seconds raiders wait at the place they were sent to.
const LURKING: f32 = 95.0;
/// Metres a party covers in a second, with a margin.
const MARCH: f32 = 3.0;
/// How far around a camp its defenders are counted, and around raiders those they fight.
const HOME: f32 = 95.0;
const SKIRMISH: f32 = 48.0;
/// After so many seconds a tribe stops sparing those its future hangs on.
const DESPERATE: f32 = 3000.0;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
enum Aim {
    /// To the site, until so many seconds of the match.
    Raid(u32, f32),
    Strike(TribeId),
    /// Back to the camp, to defend it or to get away.
    Home(BaseId),
}

/// Soldiers sent out together.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Party {
    people: Vec<PersonId>,
    sent: usize,
    aim: Aim,
}

/// What a soldier is worth in a fight; 1 is a healthy one of some practice.
fn power(person: &Person) -> f32 {
    if person.is_soldier() && person.is_up() {
        (0.7 + 0.8 * person.skill) * (person.health / 100.0).max(0.3)
    } else {
        0.0
    }
}

/// The soldiers and manned guns within `reach` of `at` whose tribe is `counted`.
pub(super) fn power_near(
    world: &World,
    at: Vec2,
    reach: f32,
    counted: impl Fn(TribeId) -> bool,
) -> f32 {
    let near = |spot: Vec2| spot.distance_squared(at) < reach * reach;
    let people = world
        .people
        .iter()
        .filter(|p| p.is_soldier() && near(p.spot()) && counted(p.tribe));
    let guns = world
        .vehicles
        .iter()
        .filter(|v| !v.gone && v.is_manned() && near(v.spot()) && counted(v.tribe));
    people.map(power).sum::<f32>() + 2.5 * guns.count() as f32
}

/// The camp nearest to `at` of a tribe that is `tribe`'s enemy.
pub(super) fn nearest_camp(world: &World, tribe: TribeId, at: Vec2) -> Option<&Base> {
    world
        .bases
        .iter()
        .filter(|b| !b.lost && world.is_hostile(tribe, b.tribe))
        .min_by(|a, b| a.at.distance(at).total_cmp(&b.at.distance(at)))
}

fn soldiers(world: &World, tribe: TribeId) -> impl Iterator<Item = &Person> {
    world.folk(tribe).filter(|p| p.is_soldier() && p.is_up())
}

/// What stands between an attacker and `camp`: who is there or can be, and its guard posts.
fn defence(world: &World, camp: &Base) -> f32 {
    let there = power_near(world, camp.at, HOME, |tribe| tribe == camp.tribe);
    let all: f32 = soldiers(world, camp.tribe).map(power).sum();
    let posts = world
        .buildings_of(camp.id)
        .filter(|b| b.kind == BuildingKind::GuardPost && b.is_ready());
    there.max(0.6 * all) + 0.5 * posts.count() as f32
}

fn go(units: Vec<Unit>, to: Vec2) -> Command {
    Command::Order {
        units,
        order: Order::Go { to, engage: true },
    }
}

fn units(people: &[PersonId]) -> Vec<Unit> {
    people.iter().map(|id| Unit::Person(*id)).collect()
}

impl Mind {
    pub(super) fn war(
        &mut self,
        world: &World,
        tribe: TribeId,
        home: Option<BaseId>,
        orders: &mut Vec<Command>,
    ) {
        let parties = std::mem::take(&mut self.parties);
        let had_strike = parties.iter().any(|p| matches!(p.aim, Aim::Strike(_)));
        for party in parties {
            if let Some(party) = self.keep_up(world, tribe, home, party, orders) {
                self.parties.push(party);
            }
        }
        let strikes = |party: &Party| matches!(party.aim, Aim::Strike(_));
        if had_strike && !self.parties.iter().any(strikes) {
            self.stand_down(world, tribe, orders);
        }
        if world.seconds() < self.rests_until || self.parties.iter().any(strikes) {
            return;
        }
        let Some(home) = home.map(|home| &world.bases[home.index()]) else {
            return self.last_stand(world, tribe, orders);
        };
        // Whoever could be the last to have children stays at home.
        let frail = is_frail(world, tribe) && world.seconds() < DESPERATE;
        let census = world.census(tribe);
        let rarer = if census.women < census.men {
            Sex::Woman
        } else {
            Sex::Man
        };
        let mut fresh: Vec<&Person> = world
            .folk(tribe)
            .filter(|p| is_fresh(p) && !(frail && p.sex == rarer))
            .collect();
        // The best go.
        fresh.sort_by(|a, b| power(b).total_cmp(&power(a)).then(a.id.cmp(&b.id)));
        if !self.strike(world, tribe, home, &fresh, orders)
            && self.parties.len() < self.doctrine.parties
        {
            self.raid(world, tribe, home, &fresh, orders);
        }
    }

    /// Looks after a party that is out; `None` when it is over.
    fn keep_up(
        &mut self,
        world: &World,
        tribe: TribeId,
        home: Option<BaseId>,
        mut party: Party,
        orders: &mut Vec<Command>,
    ) -> Option<Party> {
        party.people.retain(|id| {
            let person = &world.people[id.index()];
            person.is_up() && person.order.is_some()
        });
        let alive = party.people.len();
        if alive == 0 {
            self.rest(world);
            return None;
        }
        let person = |id: &PersonId| &world.people[id.index()];
        let spent = |id: &&PersonId| {
            let p = person(id);
            p.thirst > 1.0 || p.hunger > 1.0 || p.is_wounded()
        };
        let worn = party.people.iter().filter(spent).count();
        let middle = party
            .people
            .iter()
            .map(|id| person(id).spot())
            .sum::<Vec2>()
            / alive as f32;
        let mut over = alive * 5 < party.sent * 2 || worn * 2 > alive;
        match party.aim {
            Aim::Raid(_, until) => over |= world.seconds() > until,
            Aim::Home(base) => {
                let base = &world.bases[base.index()];
                over |= base.lost || base.at.distance(middle) < 30.0;
            }
            Aim::Strike(foe) => over |= world.tribes[foe.index()].defeat.is_some(),
        }
        if over {
            orders.push(Command::Release {
                units: units(&party.people),
            });
            if !matches!(party.aim, Aim::Home(_)) {
                self.rest(world);
            }
            return None;
        }
        let ours: f32 = party.people.iter().map(|id| power(person(id))).sum();
        if let (Some(home), false) = (home, matches!(party.aim, Aim::Home(_))) {
            let at = world.bases[home.index()].at;
            let foe = |other| world.is_hostile(tribe, other);
            let friend = |other| other == tribe;
            // Nobody storms a camp while their own falls, unless they are about to win.
            let attacked = self.doctrine.covers
                && middle.distance(at) > HOME
                && power_near(world, at, 70.0, foe) > 1.0 + power_near(world, at, HOME, friend)
                && !matches!(party.aim, Aim::Strike(foe) if soldiers(world, foe).count() < 4);
            let losing = self.doctrine.weighs
                && middle.distance(at) > HOME
                && power_near(world, middle, SKIRMISH, foe)
                    > 1.7 * power_near(world, middle, SKIRMISH, friend).max(ours);
            if attacked || losing {
                orders.push(go(units(&party.people), at));
                party.aim = Aim::Home(home);
                return Some(party);
            }
        }
        // On to whatever is left when a camp has fallen.
        if let Aim::Strike(foe) = party.aim {
            let camp = world.bases_of(foe).map(|base| base.at);
            let camp = camp.min_by(|a, b| a.distance(middle).total_cmp(&b.distance(middle)));
            let last = || soldiers(world, foe).map(Person::spot).next();
            if let Some(next) = camp.or_else(last) {
                let astray = |id: &&PersonId| match person(id).order {
                    Some(Order::Go { to, .. }) => to.distance(next) > 30.0,
                    _ => true,
                };
                let astray: Vec<PersonId> = party.people.iter().filter(astray).copied().collect();
                if !astray.is_empty() {
                    orders.push(go(units(&astray), next));
                }
            }
        }
        Some(party)
    }

    fn rest(&mut self, world: &World) {
        let pause = self.doctrine.raids.map_or(70.0, |(_, every)| every);
        self.rests_until = world.seconds() + pause;
    }

    /// Medics and buggies that went along come back.
    fn stand_down(&self, world: &World, tribe: TribeId, orders: &mut Vec<Command>) {
        let medics = world.folk(tribe).filter(|p| {
            p.profession == Profession::Medic
                && p.is_up()
                && matches!(p.order, Some(Order::Escort { .. } | Order::Hold))
        });
        let guns = world
            .vehicles_of(tribe)
            .filter(|v| matches!(v.order, Some(Order::Go { .. })));
        let along: Vec<Unit> = medics
            .map(|p| Unit::Person(p.id))
            .chain(guns.map(|v| Unit::Vehicle(v.id)))
            .collect();
        if !along.is_empty() {
            orders.push(Command::Release { units: along });
        }
    }

    /// Sends all who can be spared against an enemy they can beat, if there is one.
    fn strike(
        &mut self,
        world: &World,
        tribe: TribeId,
        home: &Base,
        fresh: &[&Person],
        orders: &mut Vec<Command>,
    ) -> bool {
        let now = world.seconds();
        let guards = if world.rivals_of(tribe).count() > 1 {
            (self.doctrine.guard * fresh.len() as f32).ceil() as usize
        } else {
            0
        };
        let sent = &fresh[..fresh.len().saturating_sub(guards)];
        let ours: f32 = sent.iter().map(|p| power(p)).sum();
        // The longer it lasts, the more it dares.
        let late = ((now - 900.0) / 300.0).max(0.0);
        let nearest = |foe: TribeId| {
            let camps = world.bases_of(foe);
            camps.min_by(|a, b| {
                let far = |base: &Base| base.at.distance(home.at);
                far(a).total_cmp(&far(b))
            })
        };
        // How hard each is to beat; what is far away costs a march through others' land.
        let mut foes: Vec<(f32, f32, TribeId, Vec2)> = world
            .rivals_of(tribe)
            .filter_map(|foe| {
                let (need, at) = match nearest(foe) {
                    Some(camp) => (defence(world, camp), camp.at),
                    // Without a camp it is where its last soldiers are.
                    None => {
                        let last = soldiers(world, foe).next()?.spot();
                        (soldiers(world, foe).map(power).sum(), last)
                    }
                };
                let far = at.distance(home.at);
                let rank = if self.doctrine.weighs {
                    (need + 2.0) * (1.0 + far / 400.0)
                } else {
                    far
                };
                Some((rank, need, foe, at))
            })
            .collect();
        foes.sort_by(|a, b| a.0.total_cmp(&b.0));
        let Some((_, need, foe, at)) = foes.first().copied() else {
            return false;
        };
        let dares = (self.doctrine.advantage - 0.15 * late).max(0.6);
        let enough = sent.len() + 2 * late as usize >= self.doctrine.strike_size
            && sent.len() >= 5
            && ours >= need * dares;
        // A tribe that cannot defend itself any more is not left alone.
        let helpless = soldiers(world, foe).count() < 3
            && sent.len() >= 6
            && now > 240.0
            && self.doctrine.strike_size < usize::MAX;
        if !(enough || helpless) {
            return false;
        }
        let people: Vec<PersonId> = sent.iter().map(|p| p.id).collect();
        let first = Unit::Person(people[0]);
        self.send(people, at, Aim::Strike(foe), orders);
        let medic = world.folk(tribe).find(|p| {
            p.profession == Profession::Medic && p.training.is_none() && p.is_up() && p.thirst < 0.6
        });
        if let Some(medic) = medic {
            orders.push(Command::Order {
                units: vec![Unit::Person(medic.id)],
                order: Order::Escort { unit: first },
            });
        }
        let buggies: Vec<Unit> = world
            .vehicles_of(tribe)
            .filter(|v| v.kind == VehicleKind::Buggy && v.is_manned())
            .map(|v| Unit::Vehicle(v.id))
            .collect();
        if !buggies.is_empty() {
            orders.push(go(buggies, at));
        }
        true
    }

    /// Sends a few to where others take what the tribe could use, or to guard its own haulers.
    fn raid(
        &mut self,
        world: &World,
        tribe: TribeId,
        home: &Base,
        fresh: &[&Person],
        orders: &mut Vec<Command>,
    ) {
        let size = self.doctrine.raid_size;
        // Whoever thinks of its camp raids with those it does not need for the great attack.
        let stay = if self.doctrine.covers {
            self.doctrine.strike_size
        } else {
            1
        };
        if self.doctrine.raids.is_none() || fresh.len() < size + stay {
            return;
        }
        let raiders = &fresh[..size];
        let ours: f32 = raiders.iter().map(|p| power(p)).sum();
        let foe = |other| world.is_hostile(tribe, other);
        let mut best: Option<(f32, u32)> = None;
        for (i, site) in world.sites.iter().enumerate() {
            let i = i as u32;
            let raided = |party: &Party| matches!(party.aim, Aim::Raid(site, _) if site == i);
            if self.parties.iter().any(raided) {
                continue;
            }
            let hauls = |theirs: bool| {
                world
                    .vehicles
                    .iter()
                    .filter(|v| {
                        !v.gone
                            && (if theirs {
                                foe(v.tribe)
                            } else {
                                v.tribe == tribe
                            })
                            && matches!(v.route, Some((r, _)) if r.from == Source::Site(i))
                    })
                    .count() as f32
            };
            let gather = world.people.iter().filter(|p| {
                p.is_up()
                    && p.is_grown()
                    && !p.is_soldier()
                    && foe(p.tribe)
                    && p.spot().distance(site.at) < 40.0
            });
            let camp = nearest_camp(world, tribe, site.at)
                .is_some_and(|camp| camp.at.distance(site.at) < BASE_REACH);
            let mut worth = 3.0 * hauls(true) + 0.12 * gather.count().min(12) as f32;
            if camp {
                worth += 0.6;
            }
            if self.doctrine.covers {
                worth += 2.0 * hauls(false);
            }
            if worth <= 0.0 {
                continue;
            }
            let mut score = worth / (1.0 + site.at.distance(home.at) / 200.0);
            if self.doctrine.weighs {
                let theirs = power_near(world, site.at, 65.0, foe);
                // Who covers its own does not throw them away on a guarded place.
                if theirs > if self.doctrine.covers { 0.35 } else { 0.9 } * ours {
                    continue;
                }
                score /= 1.0 + theirs / ours;
            }
            if best.is_none_or(|(most, _)| score > most) {
                best = Some((score, i));
            }
        }
        if let Some((_, site)) = best {
            let at = world.sites[site as usize].at;
            let until = world.seconds() + LURKING + at.distance(home.at) / MARCH;
            let people = raiders.iter().map(|p| p.id).collect();
            self.send(people, at, Aim::Raid(site, until), orders);
        }
    }

    /// Without a camp nobody can rest: whoever is left goes for the nearest enemy.
    fn last_stand(&mut self, world: &World, tribe: TribeId, orders: &mut Vec<Command>) {
        let left: Vec<&Person> = soldiers(world, tribe).collect();
        let Some(first) = left.first() else { return };
        if let Some(camp) = nearest_camp(world, tribe, first.spot()) {
            let people = left.iter().map(|p| p.id).collect();
            self.send(people, camp.at, Aim::Strike(camp.tribe), orders);
        }
    }

    fn send(&mut self, people: Vec<PersonId>, to: Vec2, aim: Aim, orders: &mut Vec<Command>) {
        orders.push(go(units(&people), to));
        self.parties.push(Party {
            sent: people.len(),
            people,
            aim,
        });
    }
}
