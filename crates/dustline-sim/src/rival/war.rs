//! What a leader does with its soldiers: raid whoever takes what the tribe needs, strike whom it
//! can beat, and come home when that is not so.

use glam::Vec2;
use serde::{Deserialize, Serialize};

use super::{DESPERATE, Mind, is_frail, is_fresh};
use crate::body::Sex;
use crate::building::Base;
use crate::command::{Command, Order, Source};
use crate::ids::{BaseId, PersonId, TribeId, Unit};
use crate::people::{Person, Profession};
use crate::sight::{HOME, Memory, power};
use crate::world::{BASE_REACH, World};

/// Seconds raiders wait at the place they were sent to.
const LURKING: f32 = 95.0;
/// Metres a party covers in a second, with a margin.
const MARCH: f32 = 3.0;
/// How near to a camp enemies are met, how strong they have to be for that, and how far before the
/// camp the defenders gather.
const APPROACH: f32 = 125.0;
const ALARMING: f32 = 3.0;
const AHEAD: f32 = 22.0;
/// How far around raiders those they fight are counted.
const SKIRMISH: f32 = 48.0;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
enum Aim {
    /// To the site, until so many seconds of the match.
    Raid(u32, f32),
    Strike(TribeId),
    /// Back to the camp, to defend it or to get away.
    Home(BaseId),
    /// Together before the camp, while enemies come near.
    Stand(BaseId),
}

/// Soldiers sent out together.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Party {
    people: Vec<PersonId>,
    sent: usize,
    aim: Aim,
}

/// The armed of `foe` that `tribe` saw a short while ago: where they were, and what each is worth.
fn armed(world: &World, tribe: TribeId, foe: TribeId) -> impl Iterator<Item = (Vec2, f32)> + '_ {
    world
        .view(tribe)
        .foes()
        .filter(move |s| s.tribe == foe && s.power > 0.0)
        .map(|s| (s.at, s.power))
}

/// Where to meet those who come near `camp`, if they are enough to be met.
fn post_before(world: &World, tribe: TribeId, camp: Vec2) -> Option<Vec2> {
    let foes = world.view(tribe).foes();
    let near: Vec<(Vec2, f32)> = foes
        .filter(|s| s.power > 0.0 && s.at.distance(camp) < APPROACH)
        .map(|s| (s.at, s.power))
        .collect();
    let power: f32 = near.iter().map(|(_, power)| power).sum();
    if power < ALARMING {
        return None;
    }
    let middle = near.iter().map(|(at, power)| *at * *power).sum::<Vec2>() / power;
    let ahead = middle - camp;
    Some(camp + ahead.clamp_length_max(AHEAD))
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
        if self.doctrine.covers
            && let Some(home) = home
        {
            self.stand(world, tribe, home, orders);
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

    /// Wakes and gathers whoever can fight where enemies come from: one by one they would fall.
    fn stand(&mut self, world: &World, tribe: TribeId, home: BaseId, orders: &mut Vec<Command>) {
        let camp = world.bases[home.index()].at;
        let Some(at) = post_before(world, tribe, camp) else {
            return;
        };
        let near = |p: &&Person| p.is_soldier() && p.is_up() && p.spot().distance(camp) < HOME;
        let ready = world.folk(tribe).filter(near);
        let people: Vec<PersonId> = ready
            .filter(|p| p.order.is_none() && p.carrying.is_none() && p.health > 40.0)
            .map(|p| p.id)
            .collect();
        if people.is_empty() {
            return;
        }
        orders.push(go(units(&people), at));
        let standing = |party: &&mut Party| matches!(party.aim, Aim::Stand(_));
        if let Some(party) = self.parties.iter_mut().find(standing) {
            party.people.extend(people);
            party.sent = party.people.len();
        } else {
            self.parties.push(Party {
                sent: people.len(),
                people,
                aim: Aim::Stand(home),
            });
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
        if let Aim::Stand(home) = party.aim {
            let home = &world.bases[home.index()];
            let Some(at) = post_before(world, tribe, home.at).filter(|_| !home.lost) else {
                orders.push(Command::Release {
                    units: units(&party.people),
                });
                return None;
            };
            let astray = |id: &&PersonId| match world.people[id.index()].order {
                Some(Order::Go { to, .. }) => to.distance(at) > 18.0,
                _ => false,
            };
            let astray: Vec<PersonId> = party.people.iter().filter(astray).copied().collect();
            if !astray.is_empty() {
                orders.push(go(units(&astray), at));
            }
            return Some(party);
        }
        let person = |id: &PersonId| &world.people[id.index()];
        let middle = party
            .people
            .iter()
            .map(|id| person(id).spot())
            .sum::<Vec2>()
            / alive as f32;
        let ours: f32 = party.people.iter().map(|id| power(person(id))).sum();
        let view = world.view(tribe);
        // Who has the camp before them as good as empty sees it through, tired and hurt.
        let wins = matches!(party.aim, Aim::Strike(_))
            && view.nearest_camp(middle).is_some_and(|camp| {
                camp.at.distance(middle) < HOME && view.threat(camp.at, HOME) < 0.5 * ours
            });
        let enough = if wins { 1.3 } else { 1.0 };
        let spent = |id: &&PersonId| {
            let p = person(id);
            p.thirst > enough || p.hunger > enough || p.is_wounded() && !wins
        };
        let worn = party.people.iter().filter(spent).count();
        let mut over = alive * 5 < party.sent * 2 || worn * 2 > alive;
        match party.aim {
            Aim::Raid(_, until) => over |= world.seconds() > until,
            Aim::Home(base) => {
                let base = &world.bases[base.index()];
                over |= base.lost || base.at.distance(middle) < 30.0;
            }
            Aim::Strike(foe) => over |= world.tribes[foe.index()].defeat.is_some(),
            Aim::Stand(_) => {}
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
        if let (Some(home), false) = (home, matches!(party.aim, Aim::Home(_))) {
            let at = world.bases[home.index()].at;
            // Nobody storms a camp while their own falls, unless they are about to win.
            let attacked = self.doctrine.covers
                && middle.distance(at) > HOME
                && view.threat(at, 70.0) > 1.0 + view.strength(at, HOME)
                && !matches!(party.aim, Aim::Strike(foe) if view.is_helpless(foe, 4));
            let losing = self.doctrine.weighs
                && middle.distance(at) > HOME
                && view.threat(middle, SKIRMISH) > 1.7 * view.strength(middle, SKIRMISH).max(ours);
            if attacked || losing {
                orders.push(go(units(&party.people), at));
                party.aim = Aim::Home(home);
                return Some(party);
            }
        }
        // On to whatever is left when a camp has fallen.
        if let Aim::Strike(foe) = party.aim {
            let near = |a: &Vec2, b: &Vec2| a.distance(middle).total_cmp(&b.distance(middle));
            let camps = view.camps().filter(|camp| camp.tribe == foe);
            let camp = camps.map(|camp| camp.at).min_by(near);
            let last = || armed(world, tribe, foe).map(|(at, _)| at).min_by(near);
            let next = camp.or_else(last);
            if let Some(next) = next {
                let astray = |id: &&PersonId| match person(id).order {
                    Some(Order::Go { to, .. }) => to.distance(next) > 30.0,
                    _ => true,
                };
                let astray: Vec<PersonId> = party.people.iter().filter(astray).copied().collect();
                if !astray.is_empty() {
                    orders.push(go(units(&astray), next));
                }
            } else {
                // Nobody knows where the others are: scouts have to find them first.
                orders.push(Command::Release {
                    units: units(&party.people),
                });
                self.rest(world);
                return None;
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
        let guns = world.vehicles_of(tribe).filter(|v| v.is_manned());
        let ours = sent.iter().map(|p| power(p)).sum::<f32>()
            + guns.map(|v| crate::sight::gun(v.kind)).sum::<f32>();
        // The longer it lasts and the drier the land, the more it dares.
        let late = ((now - 900.0) / 300.0).max(0.0) + 3.0 * (1.0 - world.humidity());
        let view = world.view(tribe);
        let nearest = |foe: TribeId| {
            let camps = view.camps().filter(|camp| camp.tribe == foe);
            camps.min_by(|a, b| {
                let far = |camp: &Memory| camp.at.distance(home.at);
                far(a).total_cmp(&far(b))
            })
        };
        // How hard each is to beat; what is far away costs a march through others' land.
        let mut foes: Vec<(f32, f32, TribeId, Vec2)> = world
            .rivals_of(tribe)
            .filter_map(|foe| {
                let (need, at) = match nearest(foe) {
                    Some(camp) => (view.defence(camp), camp.at),
                    // Without a camp it is where its last soldiers were seen.
                    None => {
                        let (last, _) = armed(world, tribe, foe).next()?;
                        (armed(world, tribe, foe).map(|(_, power)| power).sum(), last)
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
        let dares = (self.doctrine.advantage - 0.15 * late).max(0.5);
        let enough = sent.len() + 2 * late as usize >= self.doctrine.strike_size
            && sent.len() >= if late > 7.0 { 3 } else { 5 }
            && ours >= need * dares;
        // A tribe that cannot defend itself any more is not left alone.
        let helpless = view.is_helpless(foe, 3)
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
            .filter(|v| v.is_manned())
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
        let view = world.view(tribe);
        let mut best: Option<(f32, u32)> = None;
        for (i, site) in world.sites.iter().enumerate() {
            let i = i as u32;
            let raided = |party: &Party| matches!(party.aim, Aim::Raid(site, _) if site == i);
            if self.parties.iter().any(raided) {
                continue;
            }
            if !view.has_found(i) {
                continue;
            }
            let hauls = |v: &&crate::vehicle::Vehicle| matches!(v.route, Some((r, _)) if r.from == Source::Site(i));
            let ours_there = world.vehicles_of(tribe).filter(hauls).count() as f32;
            let trucks = view
                .vehicles()
                .filter(|(_, at)| at.distance(site.at) < 60.0)
                // Whose people are known is known by what hurts them.
                .map(|(of, _)| view.clan(of).map_or(1.0, |clan| clan.ways().raid_hurts));
            let gather = view.unarmed().filter(|at| at.distance(site.at) < 40.0);
            let camp = view
                .nearest_camp(site.at)
                .is_some_and(|camp| camp.at.distance(site.at) < BASE_REACH);
            let mut worth = 3.0 * trucks.sum::<f32>() + 0.12 * gather.count().min(12) as f32;
            if camp {
                worth += 0.6;
            } else if site.is_contested() {
                // Nobody was seen there, but somebody may come.
                worth += 0.2;
            }
            if self.doctrine.covers {
                worth += 2.0 * ours_there;
            }
            if worth <= 0.0 {
                continue;
            }
            let mut score = worth / (1.0 + site.at.distance(home.at) / 200.0);
            if self.doctrine.weighs {
                let theirs = view.threat(site.at, 65.0);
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
        let left = world.folk(tribe).filter(|p| p.is_soldier() && p.is_up());
        let left: Vec<&Person> = left.collect();
        let Some(first) = left.first() else { return };
        if let Some(camp) = world.view(tribe).nearest_camp(first.spot()) {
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
