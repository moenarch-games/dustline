//! What a leader does with its soldiers, and what for: cut off what others live from, keep what its
//! own tribe lives from, take the camp it gains the most from for the least blood, and fall back when a
//! fight is lost.

use glam::Vec2;
use serde::{Deserialize, Serialize};

use super::{Camps, DESPERATE, Mind, is_frail, is_fresh};
use crate::body::Sex;
use crate::building::Base;
use crate::combat::HOMELAND;
use crate::command::{Command, Order, Source};
use crate::conquest::HOLDERS;
use crate::ids::{BaseId, PersonId, TribeId, Unit};
use crate::people::{DAY, Person, Profession, Task};
use crate::sight::{HOME, Memory, power};
use crate::vehicle::TANK;
use crate::world::{BASE_REACH, World};

/// Metres between two camps from one of which help comes to the other in time.
const BESIDE: f32 = 150.0;
/// Seconds raiders wait at the place they were sent to.
const LURKING: f32 = 95.0;
/// Metres a party covers in a second, with a margin.
const MARCH: f32 = 3.0;
/// Soldiers who guard where the tribe hauls: enough that a truck there has to be fought for.
const KEEPERS: usize = 3;
/// How far around raiders those they fight are counted.
const SKIRMISH: f32 = 48.0;
/// Seconds a leader reckons with a route or an enemy it saw at a site, and how near to it that was.
const RUMOURS: f32 = 600.0;
const AROUND: f32 = 60.0;
/// Seconds since the last prey after which raiders do not wait any longer.
const HOPE: f32 = 60.0;
/// How hungry or thirsty a soldier may be on coming home, at most.
const PARCHED: f32 = 1.0;
/// Metres to an enemy's camp beyond which a truck with food and water goes along.
const FAR: f32 = 220.0;
/// Of those who took a camp so many stay there, at least.
const GARRISON: usize = 4;
/// Days there has to be enough to eat and drink at home, with them, before a leader brings captives there.
const FED: f32 = 2.0;
/// From how many grown captives for each grown of its own on a camp is worth holding, and from how many they
/// are worth keeping at all.
const MANY: f32 = 0.7;
const SOME: f32 = 0.35;
/// With so many people a tribe burns camps instead of feeding more.
const PLENTY: usize = 130;

/// The second of a match from which a leader goes for small camps, how many people make a small one, and how
/// many soldiers it sends at least.
const FORAYS: f32 = 240.0;
const SMALL: usize = 16;
const FORAY: usize = 5;
/// The strength it takes for a small camp up to which a leader saves its soldiers for it.
const WITHIN_REACH: f32 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
enum Aim {
    /// To the site, until so many seconds of the match or longer if it pays.
    Raid(u32, f32),
    /// On guard at a site the tribe hauls from.
    Keep(u32),
    Strike(TribeId),
    /// For a small camp of theirs, and no farther.
    Foray(BaseId),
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

/// What a leader remembers of a site for longer than its people remember who was there.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Rumour {
    site: u32,
    of: TribeId,
    /// Whether they haul from it, or were only seen there with weapons.
    hauls: bool,
    when: f32,
}

/// Where somebody under orders is to be.
fn goal(order: Option<Order>) -> Option<Vec2> {
    match order {
        Some(Order::Go { to: at, .. } | Order::Guard { at }) => Some(at),
        _ => None,
    }
}

/// The armed of `foe` that `tribe` saw a short while ago: where they were, and what each is worth.
fn armed(world: &World, tribe: TribeId, foe: TribeId) -> impl Iterator<Item = (Vec2, f32)> + '_ {
    world
        .view(tribe)
        .foes()
        .filter(move |s| s.tribe == foe && s.power > 0.0)
        .map(|s| (s.at, s.power))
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
        let sorties =
            |party: &Party| matches!(party.aim, Aim::Strike(_) | Aim::Foray(_) | Aim::Raid(..));
        let had_sortie = parties.iter().any(sorties);
        for party in parties {
            if let Some(party) = self.keep_up(world, tribe, home, party, orders) {
                self.parties.push(party);
            }
        }
        self.listen(world, tribe);
        self.show_mercy(world, tribe, orders);
        self.call_back(world, tribe, orders);
        let strikes = |party: &Party| matches!(party.aim, Aim::Strike(_) | Aim::Foray(_));
        if had_sortie && !self.parties.iter().any(sorties) {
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
        // Enough stay at every other camp to hold it.
        for base in world.bases_of(tribe).filter(|base| base.id != home.id) {
            let mut guards = 0;
            fresh.retain(|p| {
                let there = p.base == base.id;
                guards += usize::from(there);
                !there || guards > GARRISON
            });
        }
        // The best go; who shoots from afar is worth most behind walls and goes last.
        let stays = |p: &Person| p.profession == Profession::Marksman;
        fresh.sort_by(|a, b| {
            let strong = power(b).total_cmp(&power(a));
            stays(a).cmp(&stays(b)).then(strong).then(a.id.cmp(&b.id))
        });
        if self.foray(world, tribe, home, &fresh, orders)
            || self.strike(world, tribe, home, &fresh, orders)
            || self.keep(world, tribe, &fresh, orders)
        {
            return;
        }
        let raids = self
            .parties
            .iter()
            .filter(|p| !matches!(p.aim, Aim::Keep(_)));
        if raids.count() < self.doctrine.parties {
            self.raid(world, tribe, home, &fresh, orders);
        }
    }

    /// Whom a medic brought back on their feet goes on with the others, or home if nobody is out.
    fn call_back(&mut self, world: &World, tribe: TribeId, orders: &mut Vec<Command>) {
        let arrived = world
            .folk(tribe)
            .filter(|p| Self::leads(world, p) == Some(false));
        let arrived: Vec<PersonId> = arrived.map(|p| p.id).collect();
        if !arrived.is_empty() {
            orders.push(Command::Order {
                units: units(&arrived),
                order: Order::Home,
            });
        }
        let known: Vec<PersonId> = self.parties.iter().flat_map(|p| p.people.clone()).collect();
        let astray = world.folk(tribe).filter(|p| {
            p.is_soldier() && p.is_up() && goal(p.order).is_some() && !known.contains(&p.id)
        });
        let astray: Vec<PersonId> = astray.map(|p| p.id).collect();
        if astray.is_empty() {
            return;
        }
        let mut out = self.parties.iter_mut();
        match out.find(|p| matches!(p.aim, Aim::Strike(_) | Aim::Foray(_) | Aim::Raid(..))) {
            Some(party) => party.people.extend(astray),
            None => orders.push(Command::Order {
                units: units(&astray),
                order: Order::Home,
            }),
        }
    }

    /// Takes note of who hauls from where and whose soldiers were seen there.
    fn listen(&mut self, world: &World, tribe: TribeId) {
        let now = world.seconds();
        self.rumours
            .retain(|r| now - r.when < RUMOURS && world.tribes[r.of.index()].defeat.is_none());
        for foe in world.view(tribe).foes() {
            let hauls = matches!(foe.unit, Unit::Vehicle(_)) && foe.power == 0.0;
            if !hauls && foe.power == 0.0 {
                continue;
            }
            let near = |site: &crate::world::Site| site.at.distance(foe.at) < AROUND;
            let sites = world.sites.iter().enumerate();
            for (site, _) in sites.filter(|(_, site)| site.is_contested() && near(site)) {
                let site = site as u32;
                let same =
                    |r: &&mut Rumour| r.site == site && r.of == foe.tribe && r.hauls == hauls;
                match self.rumours.iter_mut().find(same) {
                    Some(rumour) => rumour.when = rumour.when.max(foe.when),
                    None => self.rumours.push(Rumour {
                        site,
                        of: foe.tribe,
                        hauls,
                        when: foe.when,
                    }),
                }
            }
        }
    }

    /// Decides what becomes of a camp it took, once.
    pub(super) fn judge(&mut self, world: &World, tribe: TribeId, orders: &mut Vec<Command>) {
        let new: Vec<BaseId> = world
            .bases_of(tribe)
            .map(|base| base.id)
            .filter(|base| !self.judged.contains(base))
            .collect();
        let first = world.bases_of(tribe).map(|base| base.id);
        let first = first.filter(|base| self.judged.contains(base)).min();
        for base in new {
            self.judged.push(base);
            // The first camp, or one that was founded.
            let strangers = world.residents(base).filter(|p| p.origin != tribe);
            let founded = strangers.count() == 0 && world.buildings_of(base).count() < 2;
            if founded || first.is_none() {
                continue;
            }
            let fate = match self.doctrine.camps {
                Camps::Weigh => Self::weigh_camp(world, base),
                fixed => fixed,
            };
            let burns = format!("{}.b.burns", world.clan(tribe).name().to_lowercase());
            let fate = if crate::knob::on(&burns) {
                Camps::Burn
            } else {
                fate
            };
            if fate == Camps::Scatter {
                let people = world.residents(base).filter(|p| p.uprooted > 0.0);
                orders.push(Command::LetGo {
                    people: people.filter(|p| p.is_grown()).map(|p| p.id).collect(),
                });
            }
            if fate != Camps::Hold {
                orders.push(Command::Burn { base });
            }
        }
    }

    /// Has the soldiers at a camp it burns walk home beside those who were taken there, each with others: nobody
    /// runs next to a rifle. It comes after all other orders, which it replaces.
    pub(super) fn lead_away(world: &World, tribe: TribeId, orders: &mut Vec<Command>) {
        let burnt = orders.iter().find_map(|order| match order {
            Command::Burn { base } => Some(*base),
            _ => None,
        });
        let frees = |order: &Command| matches!(order, Command::LetGo { .. });
        let Some(base) = burnt.filter(|_| !orders.iter().any(frees)) else {
            return;
        };
        let at = world.bases[base.index()].at;
        let near = |p: &&Person| p.is_up() && p.spot().distance(at) < HOME;
        let taken = world.residents(base).filter(near);
        let taken = taken.filter(|p| p.uprooted > 0.0 && p.is_grown());
        let taken: Vec<PersonId> = taken.map(|p| p.id).collect();
        let soldiers = world.folk(tribe).filter(near);
        let soldiers = soldiers.filter(|p| p.is_soldier() && !p.is_wounded());
        let soldiers: Vec<PersonId> = soldiers.map(|p| p.id).collect();
        for (i, soldier) in soldiers.iter().enumerate() {
            let Some(with) = taken.get(i * taken.len() / soldiers.len()) else {
                return;
            };
            orders.push(Command::Order {
                units: units(&[*soldier]),
                order: Order::Escort {
                    unit: Unit::Person(*with),
                },
            });
        }
    }

    /// Whether `person` walks beside somebody who was taken, and whom if they still have to.
    fn leads(world: &World, person: &Person) -> Option<bool> {
        let Some(Order::Escort {
            unit: Unit::Person(with),
        }) = person.order
        else {
            return None;
        };
        let with = &world.people[with.index()];
        let far = |at: Vec2| at.distance(with.spot()) > HOMELAND;
        let underway = world.bases_of(person.tribe).all(|base| far(base.at));
        person.is_soldier().then_some(
            with.tribe == person.tribe && with.uprooted > 0.0 && with.is_up() && underway,
        )
    }

    /// What is best done with `base`, which it took just now. Many captives beside few of its own are worth a camp and
    /// the soldiers who hold it. Some come home if there is food for them. Few beside many are not worth the trouble.
    fn weigh_camp(world: &World, base: BaseId) -> Camps {
        let Some(stake) = world.stake(base) else {
            return Camps::Hold;
        };
        let share = stake.taken as f32 / stake.own.max(1) as f32;
        if share < SOME {
            Camps::Scatter
        } else if share < MANY && stake.days >= FED {
            Camps::Burn
        } else {
            Camps::Hold
        }
    }

    /// Spares whom it can take in, as long as it can feed more.
    fn show_mercy(&self, world: &World, tribe: TribeId, orders: &mut Vec<Command>) {
        let holds = |p: &&Person| p.profession == Profession::Soldier && p.is_soldier();
        let room = self.doctrine.camps == Camps::Weigh || world.folk(tribe).count() < PLENTY;
        let give = room
            && (world.folk(tribe).filter(holds).count() >= HOLDERS
                || self.doctrine.soldiers <= 0.0);
        if world.tribes[tribe.index()].quarter != give {
            orders.push(Command::Quarter { give });
        }
    }

    /// Posts a guard where the tribe hauls, if others were seen there or all hangs on it.
    fn keep(
        &mut self,
        world: &World,
        tribe: TribeId,
        fresh: &[&Person],
        orders: &mut Vec<Command>,
    ) -> bool {
        let size = KEEPERS;
        let kept = self.parties.iter().any(|p| matches!(p.aim, Aim::Keep(_)));
        let minds = self.doctrine.escorts || world.ways(tribe).raid_hurts > 1.0;
        if kept || !minds || self.doctrine.soldiers <= 0.0 || fresh.len() < 2 * size {
            return false;
        }
        let threatened = |site: u32| self.rumours.iter().any(|r| r.site == site);
        let site = world.vehicles_of(tribe).find_map(|v| match v.route {
            Some((route, _)) => match route.from {
                Source::Site(site) => Some(site).filter(|site| threatened(*site)),
                Source::Base(_) => None,
            },
            None => None,
        });
        let Some(site) = site else { return false };
        let at = world.sites[site as usize].at;
        let guards = &fresh[..size];
        let ours: f32 = guards.iter().map(|p| power(p)).sum();
        if world.view(tribe).threat(at, 65.0) > ours {
            return false;
        }
        let people = guards.iter().map(|p| p.id).collect();
        self.send(people, at, Aim::Keep(site), orders);
        true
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
            let sent = person.order.is_some() && Self::leads(world, person).is_none();
            person.is_up() && sent && person.tribe == tribe
        });
        let alive = party.people.len();
        if alive == 0 {
            self.rest(world);
            return None;
        }
        let person = |id: &PersonId| &world.people[id.index()];
        // Whoever would starve out there goes home while they still can: once they lost heart on the way
        // they leave the tribe, whatever is in its store.
        if self.doctrine.cares && !matches!(party.aim, Aim::Home(_)) {
            let view = world.view(tribe);
            let must = |id: &PersonId| {
                let p = person(id);
                let far = world
                    .nearest_own_camp(tribe, p.spot())
                    .map_or(0.0, |camp| camp.distance(p.spot()));
                let fights = view.threat(p.spot(), SKIRMISH) > 0.0;
                let need = p.hunger.max(p.thirst) + far / MARCH / DAY;
                need > PARCHED && far > 30.0 && p.rations <= 0.0 && !fights
            };
            let (home, stay): (Vec<_>, Vec<_>) = party.people.iter().copied().partition(must);
            if !home.is_empty() {
                orders.push(Command::Order {
                    units: units(&home),
                    order: Order::Home,
                });
                party.people = stay;
                party.sent -= home.len();
                if party.people.is_empty() {
                    self.rest(world);
                    return None;
                }
            }
        }
        let alive = party.people.len();
        // Whoever goes home to eat or heal does not count for where the others are.
        let there = |id: &&PersonId| !matches!(person(id).task, Task::Supper | Task::Rest { .. });
        let mut spots: Vec<Vec2> = party
            .people
            .iter()
            .filter(there)
            .map(|id| person(id).spot())
            .collect();
        if spots.is_empty() {
            spots = party.people.iter().map(|id| person(id).spot()).collect();
        }
        let middle = spots.iter().sum::<Vec2>() / spots.len() as f32;
        if matches!(party.aim, Aim::Strike(_)) {
            Self::lead_wheels(world, tribe, party.people[0], orders);
        }
        let ours: f32 = party.people.iter().map(|id| power(person(id))).sum();
        let view = world.view(tribe);
        // Who has the camp before them as good as empty sees it through, tired and hurt.
        let wins = matches!(party.aim, Aim::Strike(_) | Aim::Foray(_))
            && view.nearest_camp(middle).is_some_and(|camp| {
                camp.at.distance(middle) < HOME && view.threat(camp.at, HOME) < 0.5 * ours
            });
        let enough = if wins { 1.3 } else { 1.0 };
        let spent = |id: &&PersonId| {
            let p = person(id);
            p.thirst > enough || p.hunger > enough || p.is_wounded() && !wins
        };
        let worn = party.people.iter().filter(spent).count();
        let bears = if self.doctrine.weighs {
            self.doctrine.bent(world.clan(tribe)).bears
        } else {
            0.4
        };
        let broken = (alive as f32) < bears * party.sent as f32 && !wins;
        let mut over = broken || worn * 2 > alive;
        match &mut party.aim {
            // It pays to wait where somebody still comes.
            Aim::Raid(site, until) if world.seconds() > *until => {
                let fresh =
                    |r: &Rumour| r.site == *site && r.hauls && world.seconds() - r.when < HOPE;
                if self.rumours.iter().any(fresh) {
                    *until = world.seconds() + HOPE;
                } else {
                    over = true;
                }
            }
            Aim::Raid(..) => {}
            Aim::Keep(site) => {
                // Guards go home by turns; they are no longer needed where nobody hauls.
                let from = Source::Site(*site);
                let hauls = |v: &crate::vehicle::Vehicle| {
                    v.route.is_some_and(|(route, _)| route.from == from)
                };
                over = broken || !world.vehicles_of(tribe).any(hauls);
            }
            Aim::Home(base) => {
                let base = &world.bases[base.index()];
                over |= base.lost || base.at.distance(middle) < 30.0;
            }
            Aim::Strike(foe) => over |= world.tribes[foe.index()].defeat.is_some(),
            Aim::Foray(camp) => over |= !view.camps().any(|known| known.base == *camp),
        }
        if over {
            self.garrison(world, home, middle, &party, orders);
            // Whoever is far from home does not stop on the way back.
            let back = |id: &PersonId| {
                let camp = world.nearest_own_camp(tribe, person(id).spot());
                camp.is_some_and(|camp| camp.distance(person(id).spot()) > HOME)
            };
            let (far, near): (Vec<_>, Vec<_>) = party.people.iter().copied().partition(back);
            if !far.is_empty() {
                orders.push(Command::Order {
                    units: units(&far),
                    order: Order::Home,
                });
            }
            if !near.is_empty() {
                orders.push(Command::Release {
                    units: units(&near),
                });
            }
            if !matches!(party.aim, Aim::Home(_)) {
                self.rest(world);
            }
            return None;
        }
        if let (Some(home), false) = (home, matches!(party.aim, Aim::Home(_))) {
            let at = world.bases[home.index()].at;
            let losing = self.doctrine.weighs
                && middle.distance(at) > HOME
                && view.threat(middle, SKIRMISH) > 1.7 * view.strength(middle, SKIRMISH).max(ours);
            if losing {
                orders.push(Command::Order {
                    units: units(&party.people),
                    order: Order::Home,
                });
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
                let astray = |id: &&PersonId| {
                    goal(person(id).order).is_none_or(|to| to.distance(next) > 30.0)
                };
                let astray: Vec<PersonId> = party.people.iter().filter(astray).copied().collect();
                // Whoever took one camp weighs the next before going for it.
                let firm = view
                    .camps()
                    .filter(|camp| camp.tribe == foe && camp.at == next)
                    .map(|camp| view.defence(camp))
                    .fold(0.0, f32::max);
                if crate::knob::on("rejudge")
                    && self.doctrine.weighs
                    && !astray.is_empty()
                    && ours < crate::knob::knob("rejudge", 1.0) * firm
                {
                    self.garrison(world, home, middle, &party, orders);
                    orders.push(Command::Order {
                        units: units(&party.people),
                        order: Order::Home,
                    });
                    self.rest(world);
                    return None;
                }
                if !astray.is_empty() {
                    orders.push(go(units(&astray), next));
                }
            } else {
                // Nobody knows where the others are: scouts have to find them first.
                self.garrison(world, home, middle, &party, orders);
                orders.push(Command::Release {
                    units: units(&party.people),
                });
                self.rest(world);
                return None;
            }
        }
        Some(party)
    }

    /// Has some of those who took a camp live there: a camp without soldiers is taken again.
    fn garrison(
        &self,
        world: &World,
        home: Option<BaseId>,
        middle: Vec2,
        party: &Party,
        orders: &mut Vec<Command>,
    ) {
        if !matches!(party.aim, Aim::Strike(_) | Aim::Foray(_)) {
            return;
        }
        let Some(first) = party.people.first() else {
            return;
        };
        let tribe = world.people[first.index()].tribe;
        let taken = world
            .bases_of(tribe)
            .find(|base| Some(base.id) != home && base.at.distance(middle) < HOME);
        if let Some(base) = taken {
            let count = (party.people.len() / 2).max(GARRISON);
            orders.push(Command::Settle {
                people: party.people.iter().take(count).copied().collect(),
                base: base.id,
            });
        }
    }

    fn rest(&mut self, world: &World) {
        let pause = self.doctrine.raids.map_or(70.0, |(_, every)| every);
        self.rests_until = world.seconds() + pause;
    }

    /// Has the vehicles that went along follow somebody else when whom they followed has fallen.
    fn lead_wheels(world: &World, tribe: TribeId, to: PersonId, orders: &mut Vec<Command>) {
        let fell = |unit: &Unit| match unit {
            Unit::Person(id) => {
                let person = &world.people[id.index()];
                !person.is_up() || person.tribe != tribe || person.order.is_none()
            }
            Unit::Vehicle(_) => false,
        };
        let lost = |v: &&crate::Vehicle| match v.order {
            Some(Order::Escort { unit }) => fell(&unit),
            Some(Order::Guard { at }) => world
                .nearest_own_camp(tribe, at)
                .is_none_or(|camp| camp.distance(at) > HOME),
            _ => false,
        };
        let units: Vec<Unit> = world
            .vehicles_of(tribe)
            .filter(lost)
            .map(|v| Unit::Vehicle(v.id))
            .collect();
        if !units.is_empty() {
            let unit = Unit::Person(to);
            orders.push(Command::Order {
                units,
                order: Order::Escort { unit },
            });
        }
    }

    /// Medics and vehicles that went along come back.
    fn stand_down(&self, world: &World, tribe: TribeId, orders: &mut Vec<Command>) {
        let medics = world.folk(tribe).filter(|p| {
            p.profession == Profession::Medic
                && p.is_up()
                && matches!(p.order, Some(Order::Escort { .. } | Order::Guard { .. }))
        });
        let with_party = |v: &&crate::Vehicle| {
            let beside = matches!(
                v.order,
                Some(Order::Escort {
                    unit: Unit::Person(_)
                })
            );
            v.kind.build().gun.is_some() && (beside || goal(v.order).is_some())
        };
        let guns = world.vehicles_of(tribe).filter(with_party);
        let along: Vec<Unit> = medics
            .map(|p| Unit::Person(p.id))
            .chain(guns.map(|v| Unit::Vehicle(v.id)))
            .collect();
        if !along.is_empty() {
            orders.push(Command::Release { units: along });
        }
        let wagon = |v: &&crate::Vehicle| {
            let out = matches!(v.order, Some(Order::Escort { .. })) || goal(v.order).is_some();
            v.kind.hauls() && out
        };
        let wagons: Vec<Unit> = world
            .vehicles_of(tribe)
            .filter(wagon)
            .map(|v| Unit::Vehicle(v.id))
            .collect();
        if !wagons.is_empty() {
            orders.push(Command::Order {
                units: wagons,
                order: Order::Home,
            });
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
            let own = format!("{}.b.guard", world.clan(tribe).name().to_lowercase());
            let only = if world.bases_of(tribe).count() < 2 {
                crate::knob::knob("single", 0.0)
            } else {
                0.0
            };
            let share = crate::knob::knob(&own, only);
            (share * fresh.len() as f32).ceil() as usize
        };
        let sent = &fresh[..fresh.len().saturating_sub(guards)];
        let guns = world.vehicles_of(tribe).filter(|v| v.is_manned());
        let nerve = if crate::knob::on("reckon") {
            world.ways(tribe).aim_abroad
        } else {
            1.0
        };
        let ours = nerve * sent.iter().map(|p| power(p)).sum::<f32>()
            + guns.map(|v| crate::sight::gun(v.kind)).sum::<f32>();
        // The longer it lasts and the drier the land, the more it dares.
        let late = ((now - 900.0) / 300.0).max(0.0) + 3.0 * (1.0 - world.humidity());
        let water: f32 = world
            .bases_of(tribe)
            .map(|b| b.stock[crate::goods::Resource::Water])
            .sum();
        let parched = water < 1.5 * 1.2 * world.folk(tribe).count() as f32;
        let late = late
            + if parched {
                crate::knob::knob("parched", 0.0)
            } else {
                0.0
            };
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
                    Some(camp) => {
                        // Whoever is at the next camp of theirs is there at once.
                        let beside = view.camps().filter(|other| {
                            crate::knob::on("near")
                                && other.tribe == foe
                                && other.base != camp.base
                                && other.at.distance(camp.at) < BESIDE
                        });
                        let more: f32 = beside.map(|other| view.defence(other)).sum();
                        (view.defence(camp) + more, camp.at)
                    }
                    // Without a camp it is where its last soldiers were seen.
                    None => {
                        let (last, _) = armed(world, tribe, foe).next()?;
                        (armed(world, tribe, foe).map(|(_, power)| power).sum(), last)
                    }
                };
                let far = at.distance(home.at);
                let rank = if self.doctrine.weighs {
                    // Whoever has many who do not fight is worth more.
                    let count = view.count(foe).unwrap_or_default();
                    let prize = count.people.saturating_sub(count.soldiers) as f32;
                    (need + 2.0) * (1.0 + far / 400.0) / (1.0 + prize / 50.0)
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
        // Whoever is strong enough for what is known to be there does not wait to be many.
        let due = crate::knob::knob("due", 0.0);
        let enough = enough
            || due > 0.0
                && self.doctrine.weighs
                && sent.len() >= 8
                && self.doctrine.strike_size < usize::MAX
                && now > 600.0
                && ours >= due * need * dares;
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
        Self::bring_medics(world, tribe, (first, sent.len()), orders);
        // On a long way they would arrive parched.
        let wagon = world.vehicles_of(tribe).filter(|v| {
            at.distance(home.at) > FAR
                && v.kind.hauls()
                && v.founding.is_none()
                && v.driver.is_some()
                && v.cargo.total() < 15.0
        });
        let near = |v: &&crate::Vehicle| v.spot().distance(home.at);
        let wagon = wagon.min_by(|a, b| near(a).total_cmp(&near(b)));
        let wheels: Vec<Unit> = world
            .vehicles_of(tribe)
            .filter(|v| v.is_manned())
            .chain(wagon)
            .map(|v| Unit::Vehicle(v.id))
            .collect();
        // They arrive with the others: ahead of them they would fall alone.
        if !wheels.is_empty() {
            orders.push(Command::Order {
                units: wheels,
                order: Order::Escort { unit: first },
            });
        }
        true
    }

    /// Sends as many as it takes against a small camp somebody counted, long before it dares more.
    fn foray(
        &mut self,
        world: &World,
        tribe: TribeId,
        home: &Base,
        fresh: &[&Person],
        orders: &mut Vec<Command>,
    ) -> bool {
        if world.seconds() < FORAYS
            || !self.doctrine.weighs
            || self.doctrine.strike_size == usize::MAX
        {
            return false;
        }
        let view = world.view(tribe);
        let small = view.camps().filter_map(|camp| {
            let report = world.knowledge(tribe).report(camp.base)?;
            let need = view.defence(camp);
            (report.people <= SMALL)
                .then(|| (need * (1.0 + camp.at.distance(home.at) / 400.0), need, camp))
        });
        let Some((_, need, camp)) = small.min_by(|a, b| a.0.total_cmp(&b.0)) else {
            return false;
        };
        let holds = |p: &Person| p.profession == Profession::Soldier;
        let soldiers = fresh.iter();
        let mut ours = 0.0;
        let mut people = Vec::new();
        for person in soldiers {
            if people.len() >= FORAY && ours >= need * self.doctrine.advantage + 1.0 {
                break;
            }
            ours += power(person)
                * if crate::knob::on("reckon") {
                    world.ways(tribe).aim_abroad
                } else {
                    1.0
                };
            people.push(person.id);
        }
        let enough = fresh.iter().take(people.len()).filter(|p| holds(p)).count() > HOLDERS;
        if !enough || people.len() < FORAY || ours < need * self.doctrine.advantage + 1.0 {
            // Whoever could have it soon does not send them elsewhere.
            return need * self.doctrine.advantage < WITHIN_REACH;
        }
        let (first, count) = (Unit::Person(people[0]), people.len());
        self.send(people, camp.at, Aim::Foray(camp.base), orders);
        Self::bring_medics(world, tribe, (first, count), orders);
        true
    }

    /// Has medics go with the `sent` who follow `first`, one for every ten.
    fn bring_medics(
        world: &World,
        tribe: TribeId,
        (first, sent): (Unit, usize),
        orders: &mut Vec<Command>,
    ) {
        let ready = |p: &&Person| {
            p.profession == Profession::Medic
                && p.training.is_none()
                && p.is_up()
                && !p.kept
                && p.order.is_none()
                && p.thirst < 0.6
        };
        let medics = world.folk(tribe).filter(ready).take(sent.div_ceil(10));
        let medics: Vec<Unit> = medics.map(|p| Unit::Person(p.id)).collect();
        if !medics.is_empty() {
            orders.push(Command::Order {
                units: medics,
                order: Order::Escort { unit: first },
            });
        }
    }

    /// Sends a few to where others take what they live from.
    fn raid(
        &mut self,
        world: &World,
        tribe: TribeId,
        home: &Base,
        fresh: &[&Person],
        orders: &mut Vec<Command>,
    ) {
        let size = self.doctrine.raid_size;
        if self.doctrine.raids.is_none() || fresh.len() <= size {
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
            let routes = self.rumours.iter().filter(|r| r.hauls && r.site == i);
            // Whose people are known is known by what hurts them.
            let routes = routes.map(|r| view.clan(r.of).map_or(1.0, |clan| clan.ways().raid_hurts));
            let gather = view.unarmed().filter(|at| at.distance(site.at) < 40.0);
            let camp = view
                .nearest_camp(site.at)
                .is_some_and(|camp| camp.at.distance(site.at) < BASE_REACH);
            let mut worth = 3.0 * routes.sum::<f32>() + 0.12 * gather.count().min(12) as f32;
            if camp {
                worth += 0.6;
            } else if site.is_contested() {
                // Nobody was seen there, but somebody may come.
                worth += 0.2;
            }
            if worth <= 0.0 {
                continue;
            }
            let mut score = worth / (1.0 + site.at.distance(home.at) / 200.0);
            if self.doctrine.weighs {
                let theirs = view.threat(site.at, 65.0);
                // Nobody throws them away on a guarded place.
                if theirs > 0.6 * ours {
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
            let people: Vec<PersonId> = raiders.iter().map(|p| p.id).collect();
            let first = Unit::Person(people[0]);
            self.send(people, at, Aim::Raid(site, until), orders);
            Self::bring_medics(world, tribe, (first, size), orders);
            // Nobody outruns a gun on wheels.
            let guns = world.vehicles_of(tribe).filter(|v| {
                v.is_manned() && v.fuel > 0.4 * TANK && v.spot().distance(home.at) < HOME
            });
            let guns: Vec<Unit> = guns.map(|v| Unit::Vehicle(v.id)).collect();
            if !guns.is_empty() {
                orders.push(go(guns, at));
            }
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
