//! What a leader does at home: teach, build, make vehicles, haul and found.

use glam::Vec2;

use super::{DESPERATE, Doctrine, Mind, is_frail, is_fresh};
use crate::body::Sex;
use crate::building::{Base, BuildingKind};
use crate::command::{Command, Order, Route, Source};
use crate::family::NURSED;
use crate::goods::Resource;
use crate::ids::{BaseId, PersonId, TribeId, Unit, VehicleId};
use crate::land::{LandSize, bearing};
use crate::people::{Person, Profession, Task, terms};
use crate::sight::Sighting;
use crate::vehicle::{Leg, VehicleKind};
use crate::world::{CARRY_REACH, Deposit, FORAY, World};

/// A site with less than this is not worth a drive.
const DREGS: f32 = 20.0;
/// How much what somebody is best at counts against teaching them something else.
const ELSEWHERE: f32 = 0.5;
/// How much sooner somebody who might run gets closed work than one of the own people as good at it.
const WITHIN: f32 = 0.25;
/// Scrap a leader keeps for what the camp needs when it buys plates.
const THRIFT: f32 = 25.0;
/// Scrap left beside the camp when it is time to look for more, and scrap in store beyond which it lies idle.
const DWINDLING: f32 = 150.0;
const PLENTY: f32 = 170.0;
/// Camps nearer to each other than this fight among tents and walls more than on open land.
const CLOSE: f32 = 250.0;
/// Free beds a leader builds ahead: couples do not wait for a roof.
const SPARE: usize = 5;
/// People a second base starts with, and the soldiers among them: without them it is a gift.
const SETTLERS: usize = 10;
const WATCH: usize = 4;

/// How far the match has come to its last days, 1 when they are there. Peaceful tribes have none.
fn share_of_war(world: &World, doctrine: &Doctrine) -> f32 {
    if doctrine.soldiers <= 0.0 {
        return 0.0;
    }
    (world.seconds() / DESPERATE).max((1.0 - world.humidity()) / 0.75)
}

/// How much somebody should do `to` rather than anything else: how well they would do it, less for
/// what they would be better at. Whoever would do everything well is kept for what few can do.
fn calling(person: &Person, to: Profession) -> f32 {
    let suit = |trade: Profession| person.attributes.suit(trade);
    let others = Profession::TRADES.into_iter().filter(|trade| *trade != to);
    suit(to) - ELSEWHERE * others.map(suit).fold(0.0, f32::max)
}

/// The same for whoever might run: they are worth nothing but at closed work, and leave the own people free
/// for everything else.
fn calling_within(person: &Person, to: Profession) -> f32 {
    let suit = |trade: Profession| person.attributes.suit(trade);
    let others = Profession::TRADES.into_iter();
    let others = others.filter(|trade| *trade != to && trade.is_closed());
    WITHIN + suit(to) - ELSEWHERE * others.map(suit).fold(0.0, f32::max)
}

/// How many mines captives fill at one camp.
const MINES: usize = 2;
/// Soldiers a leader teaches before the first marksman: only they can take a camp.
const TAKERS: usize = 8;
/// Who bears arms.
const ARMED: [Profession; 2] = [Profession::Soldier, Profession::Marksman];

impl Mind {
    /// The scrap a tribe sets aside that lost its last truck: nothing else is bought for it until there is a new
    /// one, for without one it lives on what lies around the camp. What it has beyond that is not kept back: the
    /// truck may be waiting for fuel.
    fn set_aside(&self, world: &World, tribe: TribeId) -> f32 {
        let is_truck = |v: &crate::vehicle::Vehicle| v.kind.hauls();
        let stranded = self.doctrine.trucks > 0
            && !world.vehicles_of(tribe).any(is_truck)
            && world
                .bases_of(tribe)
                .flat_map(|base| world.buildings_of(base.id))
                .any(|b| b.kind == BuildingKind::Workshop && b.is_ready());
        if stranded {
            world.price(tribe, self.doctrine.bent(world.clan(tribe)).hauler)[Resource::Scrap]
        } else {
            0.0
        }
    }

    /// Remembers whether an enemy has guns on wheels.
    pub(super) fn look_for_guns(&mut self, world: &World, tribe: TribeId) {
        let gun = |s: &Sighting| matches!(s.unit, Unit::Vehicle(_)) && s.power > 0.0;
        self.met_guns = self.met_guns || world.view(tribe).foes().any(gun);
    }

    /// The doctrine with as many of each of the finer trades as the match asks for: medics for those who
    /// fight, nurses for the children, marksmen against guns on wheels, scavengers for the wrecks in
    /// reach, miners where nobody hauls anything home, and guns on wheels from what lies idle.
    pub(super) fn read(&self, world: &World, tribe: TribeId, home: BaseId) -> Doctrine {
        let doctrine = self.doctrine;
        if !doctrine.reads {
            return doctrine;
        }
        let base = &world.bases[home.index()];
        let view = world.view(tribe);
        let near = |reach: f32| {
            let there = world.deposits.iter();
            there.filter(move |d| d.good == Resource::Scrap && d.at.distance(base.at) < reach)
        };
        let left = |d: &Deposit| view.left_of(d.id);
        let wrecks: f32 = near(FORAY).filter(|d| d.is_wreck()).map(left).sum();
        let beside: f32 = near(CARRY_REACH).filter(|d| !d.is_wreck()).map(left).sum();
        let coming = |p: &&Person| !p.is_grown() || p.carrying.is_some();
        let children = world.residents(home).filter(coming).count();
        let armed = world.folk(tribe).filter(|p| p.is_soldier()).count();
        let has = |usual: usize, count: usize| if usual > 0 { count } else { 0 };
        let stock = base.stock[Resource::Scrap];
        let mut wheels = world.vehicles.iter().filter(|v| v.tribe == tribe);
        let hauls = doctrine.trucks > 0
            && wheels.any(|v| v.kind.hauls())
            && !self.sites_for(world, tribe, home).is_empty();
        // Whoever hauls nothing sinks a mine while there is still scrap for one.
        let poor = !hauls && beside < DWINDLING;
        // When the air dries up, water is left only under the ground.
        let dry = world.humidity() < 0.5 && base.seam > 0.0;
        let foe = view.nearest_camp(base.at);
        let close = foe.is_some_and(|camp| camp.at.distance(base.at) < CLOSE);
        let idle = if stock > PLENTY { 2 } else { 0 };
        // Where camps are far apart more has to be hauled and found, and whoever marches so long is to come home
        // before they starve, and to be more when they arrive.
        let wide = doctrine.fits_land && world.setup.land != LandSize::Small;
        let farther = usize::from(wide);
        Doctrine {
            trucks: has(doctrine.trucks, doctrine.trucks + farther),
            scouts: has(doctrine.scouts, doctrine.scouts + farther),
            cares: doctrine.cares || wide,
            strike_size: match doctrine.strike_size {
                size if wide && size < usize::MAX => size + 3,
                size => size,
            },
            advantage: doctrine.advantage * if wide { 1.25 } else { 1.0 },
            medics: has(doctrine.medics, 1 + armed / 12),
            nurses: has(doctrine.nurses, children.div_ceil(NURSED as usize).min(3)),
            // What lies idle in the store need not be fetched.
            scavengers: has(
                doctrine.scavengers,
                if stock > PLENTY {
                    0
                } else {
                    (wrecks / 60.0).ceil().min(3.0) as usize
                },
            ),
            marksmen: match doctrine.marksmen {
                none if none <= 0.0 => none,
                _ if self.met_guns => doctrine.against_guns,
                // Between camps this near, most fights are at close quarters.
                usual if close => usual.min(0.1),
                usual => usual,
            },
            miners: doctrine.miners.max(if poor || dry { 3 } else { 0 }),
            buggies: has(doctrine.buggies, doctrine.buggies + farther + idle),
            ..doctrine
        }
    }

    /// How many of its people it wants to bear arms by now.
    fn arms_wanted(&self, world: &World, tribe: TribeId, home: BaseId) -> usize {
        let mut share = self.doctrine.soldiers;
        if share > 0.0 {
            // What a rich tribe has too much of, and a war that does not end, become rifles.
            let rich = world.bases[home.index()].stock[Resource::Scrap] > 150.0;
            let late = ((world.seconds() - 1200.0) / 300.0).clamp(0.0, 4.0);
            share = (share * (1.0 + if rich { 0.25 } else { 0.0 } + 0.14 * late)).min(0.58);
        }
        let aside = self.set_aside(world, tribe);
        if aside > 0.0 && world.bases[home.index()].stock[Resource::Scrap] < aside + 10.0 {
            return 0;
        }
        (world.census(tribe).grown() as f32 * share) as usize
    }

    pub(super) fn train(
        &self,
        world: &World,
        tribe: TribeId,
        home: BaseId,
        orders: &mut Vec<Command>,
    ) {
        let doctrine = self.doctrine;
        let people = world.folk(tribe).count();
        let grown = world.census(tribe).grown();
        let count = |trade: Profession| {
            world
                .folk(tribe)
                .filter(|p| p.is_grown())
                .filter(|p| p.training.map_or(p.profession, |t| t.to) == trade)
                .count()
        };
        let learning = world
            .folk(tribe)
            .filter(|p| p.is_grown() && p.training.is_some())
            .count();
        let ways = world.ways(tribe);
        let may = |sex: Sex, to: Profession| !to.is_armed() || ways.bear_arms.contains(&sex);
        let hands: Vec<&Person> = world
            .residents(home)
            .filter(|p| p.is_up() && p.is_grown() && p.profession == Profession::Hand)
            .filter(|p| p.training.is_none() && p.order.is_none() && !p.is_wounded())
            .collect();
        // A second base grows its own food.
        let farms = self.doctrine.shuns != Some(Profession::Farmer);
        let others = world.bases_of(tribe).filter(|base| base.id != home);
        for base in others.filter(|_| farms) {
            let farmers = world
                .residents(base.id)
                .filter(|p| p.training.map_or(p.profession, |t| t.to) == Profession::Farmer);
            let hand = world
                .residents(base.id)
                .filter(|p| p.is_up() && p.is_grown())
                .find(|p| p.profession == Profession::Hand && p.training.is_none());
            if let (true, Some(hand)) = (farmers.count() < 2, hand) {
                orders.push(Command::Train {
                    people: vec![hand.id],
                    to: Profession::Farmer,
                });
            }
        }
        // Late, or when the land dries up, nothing is left to wait for: whoever can, bears arms.
        let last_days = share_of_war(world, &self.doctrine) >= 1.0;
        let kept_free = if crate::knob::on("hands") {
            (grown / 6).min(5)
        } else {
            5
        };
        if learning >= 5 || hands.len() <= if last_days { 1 } else { kept_free } {
            return;
        }
        let farmers = people.div_ceil(self.doctrine.mouths) + 1;
        let soldiers = self.arms_wanted(world, tribe, home);
        let drivers = self.doctrine.trucks + self.doctrine.buggies;
        let scouts = if world.is_clear_day() {
            0
        } else {
            self.doctrine.scouts
        };
        // Of everybody it arms some shoot from afar.
        let armed: usize = ARMED.iter().map(|trade| count(*trade)).sum();
        let arms = |goal: usize| {
            let marksmen = (goal as f32 * doctrine.marksmen) as usize;
            let shuns = self.doctrine.shuns == Some(Profession::Soldier);
            let next = if shuns
                || armed >= 4
                    && count(Profession::Marksman) < marksmen
                    && count(Profession::Soldier) >= TAKERS
            {
                Profession::Marksman
            } else {
                Profession::Soldier
            };
            (next, if armed < goal { usize::MAX } else { 0 })
        };
        // Whoever might run and has nothing to do in the camp digs.
        let kept = hands.iter().filter(|p| p.kept).count();
        let miners = if world.bases[home.index()].seam > 0.0 {
            let more = (count(Profession::Miner) + kept).min(BuildingKind::Mine.spec().places);
            let stands = world
                .buildings_of(home)
                .any(|b| b.kind == BuildingKind::Mine && b.is_ready());
            let dig = if stands {
                crate::knob::knob("dig", 0.0) as usize
            } else {
                0
            };
            doctrine.miners.max(more).max(dig)
        } else {
            0
        };
        let first = if last_days {
            soldiers.max(6)
        } else {
            self.doctrine.arms_first
        };
        let goals = [
            (Profession::Farmer, 2),
            arms(first),
            (Profession::Mechanic, 1),
            (Profession::Farmer, 4),
            (Profession::Scout, scouts.min(1)),
            (Profession::Driver, 1),
            (Profession::Scavenger, 1.min(doctrine.scavengers)),
            arms(4.min(soldiers)),
            (Profession::Nurse, 1.min(doctrine.nurses)),
            (Profession::Medic, 1.min(doctrine.medics)),
            // Where there are few, rifles come before the second of everything.
            arms(if grown < crate::knob::knob("few", 0.0) as usize {
                soldiers
            } else {
                0
            }),
            (Profession::Farmer, farmers),
            (Profession::Miner, miners),
            (Profession::Mechanic, 2),
            (Profession::Driver, 2),
            (Profession::Scout, scouts),
            (Profession::Scavenger, doctrine.scavengers),
            arms(soldiers.div_ceil(2)),
            (Profession::Driver, drivers),
            arms(soldiers),
            (Profession::Medic, doctrine.medics),
            (Profession::Nurse, doctrine.nurses),
        ];
        let short = goals
            .into_iter()
            .filter(|(trade, _)| self.doctrine.shuns != Some(*trade))
            .filter(|(trade, goal)| count(*trade) < *goal)
            // Without the scrap for a rifle there is other work to learn.
            .filter(|(trade, _)| {
                let scrap = terms(Profession::Hand, 0.0, *trade).scrap;
                world.bases[home.index()].stock[Resource::Scrap] >= scrap
            });
        for (to, _) in short {
            // Women are armed up to the doctrine's share, and none while the future hangs on them.
            let women = || {
                world
                    .folk(tribe)
                    .filter(|p| p.sex == Sex::Woman && p.is_grown())
            };
            let armed = women().filter(|p| p.training.map_or(p.profession, |t| t.to).is_armed());
            // Where men are few, women who would find no husband bear arms.
            let (women_here, men_here) = (women().count(), grown - women().count());
            let spare = women_here.saturating_sub(2 * men_here) as f32;
            let most = (self.doctrine.armed_women * women_here as f32).max(spare);
            let men_only =
                to.is_armed() && (armed.count() as f32 + 1.0 > most || is_frail(world, tribe));
            let best = hands
                .iter()
                .filter(|p| may(p.sex, to))
                .filter(|p| to.is_closed() || !p.kept)
                .filter(|p| !to.is_armed() || p.uprooted <= 0.0)
                .filter(|p| p.sex == Sex::Man || !men_only && p.carrying.is_none())
                // Where only some may bear arms, the others do what else there is to do; whoever
                // might run gets the work in the camp before them.
                .max_by(|a, b| {
                    let free = |p: &Person| !to.is_armed() && !may(p.sex, Profession::Soldier);
                    let first = |p: &Person| p.kept && !doctrine.employs;
                    let worth = |p: &Person| match p.kept && doctrine.employs {
                        true => calling_within(p, to),
                        false => calling(p, to),
                    };
                    first(a)
                        .cmp(&first(b))
                        .then(free(a).cmp(&free(b)))
                        .then(worth(a).total_cmp(&worth(b)))
                        .then(b.id.cmp(&a.id))
                });
            if let Some(best) = best {
                orders.push(Command::Train {
                    people: vec![best.id],
                    to,
                });
                return;
            }
        }

        // Where only some may bear arms, they leave other work to those who may not.
        if crate::knob::on("swap") && ways.bear_arms.len() == 1 && armed < soldiers {
            let women = hands.iter().filter(|p| !may(p.sex, Profession::Soldier));
            let idle = women.filter(|p| p.carrying.is_none() && p.uprooted <= 0.0);
            let scrap = world.bases[home.index()].stock[Resource::Scrap];
            let busy = world.residents(home).filter(|p| {
                may(p.sex, Profession::Soldier)
                    && p.is_up()
                    && p.is_grown()
                    && p.uprooted <= 0.0
                    && p.training.is_none()
                    && p.order.is_none()
                    && !p.is_wounded()
                    && p.is_outside()
                    && !p.profession.is_armed()
                    && p.profession != Profession::Hand
                    && scrap >= terms(p.profession, p.skill, Profession::Soldier).scrap + THRIFT
            });
            let worth = |p: &Person| calling(p, Profession::Soldier) - 0.5 * p.skill;
            let one = busy.max_by(|a, b| worth(a).total_cmp(&worth(b)).then(b.id.cmp(&a.id)));
            if let Some(one) = one.filter(|_| idle.count() >= 4) {
                orders.push(Command::Train {
                    people: vec![one.id],
                    to: Profession::Soldier,
                });
            }
        }
    }

    /// Has whoever might run learn the closed work they are best at, where they live and as long as there is
    /// a place for it and something to do.
    pub(super) fn employ(&self, world: &World, tribe: TribeId, orders: &mut Vec<Command>) {
        if !self.doctrine.employs {
            return;
        }
        for base in world.bases_of(tribe) {
            let ready = |p: &&Person| {
                p.kept
                    && p.is_up()
                    && p.is_grown()
                    && p.profession == Profession::Hand
                    && p.training.is_none()
                    && p.order.is_none()
                    && !p.is_wounded()
            };
            let people = world.residents(base.id).count();
            let children = world.residents(base.id).filter(|p| !p.is_grown()).count();
            let of = |p: &Person| p.training.map_or(p.profession, |t| t.to);
            let needed = |trade: Profession| match trade {
                Profession::Farmer => people.div_ceil(self.doctrine.mouths) + 1,
                Profession::Miner if base.seam > 0.0 => usize::MAX,
                Profession::Nurse => children.div_ceil(NURSED as usize),
                Profession::Medic => 1 + people / 20,
                Profession::Mechanic => 1 + people / 20,
                _ => 0,
            };
            // Those who might run take over from the own people, who can bear arms instead.
            let theirs = |trade: Profession| {
                let there = world.residents(base.id).filter(|p| p.uprooted > 0.0);
                there.filter(|p| of(p) == trade).count()
            };
            let places = |trade: Profession| world.places_for(base.id, trade);
            let room = |trade: Profession| world.hands_for(base.id, trade) < places(trade);
            let wanted =
                |trade: Profession| room(trade) || theirs(trade) < needed(trade).min(places(trade));
            let spare = |trade: Profession| {
                theirs(trade) > 0 && world.hands_for(base.id, trade) > needed(trade)
            };
            self.relieve(world, tribe, base.id, &spare, orders);
            let open: Vec<Profession> = Profession::TRADES
                .into_iter()
                .filter(|trade| trade.is_closed() && self.doctrine.shuns != Some(*trade))
                .filter(|trade| wanted(*trade))
                .collect();
            let pairs = world
                .residents(base.id)
                .filter(ready)
                .flat_map(|p| open.iter().map(move |trade| (p, *trade)));
            let suit = |(p, trade): &(&Person, Profession)| p.attributes.suit(*trade);
            if let Some((one, to)) = pairs.max_by(|a, b| suit(a).total_cmp(&suit(b))) {
                orders.push(Command::Train {
                    people: vec![one.id],
                    to,
                });
            }
        }
    }

    /// Has one of the own people whose closed work at `base` others do by now bear arms.
    fn relieve(
        &self,
        world: &World,
        tribe: TribeId,
        base: BaseId,
        spare: &impl Fn(Profession) -> bool,
        orders: &mut Vec<Command>,
    ) {
        let armed = world.folk(tribe).filter(|p| p.is_grown());
        let armed = armed.filter(|p| p.training.map_or(p.profession, |t| t.to).is_armed());
        if armed.count() >= self.arms_wanted(world, tribe, base) {
            return;
        }
        let bears = &world.ways(tribe).bear_arms;
        let scrap = world.bases[base.index()].stock[Resource::Scrap];
        let free = |p: &&Person| {
            p.uprooted <= 0.0
                && p.sex == Sex::Man
                && bears.contains(&p.sex)
                && p.is_up()
                && p.is_grown()
                && p.training.is_none()
                && p.order.is_none()
                && !p.is_wounded()
                && p.profession.is_closed()
                && self.doctrine.shuns != Some(Profession::Soldier)
                && scrap >= terms(p.profession, p.skill, Profession::Soldier).scrap + THRIFT
                && spare(p.profession)
        };
        let one = world.residents(base).filter(free).max_by(|a, b| {
            let worth = |p: &Person| calling(p, Profession::Soldier) - 0.5 * p.skill;
            worth(a).total_cmp(&worth(b)).then(b.id.cmp(&a.id))
        });
        if let Some(one) = one {
            orders.push(Command::Train {
                people: vec![one.id],
                to: Profession::Soldier,
            });
        }
    }

    /// Arms whoever has settled at another camp than `home`.
    pub(super) fn arm_the_settled(
        &self,
        world: &World,
        tribe: TribeId,
        home: BaseId,
        orders: &mut Vec<Command>,
    ) {
        if !self.doctrine.employs || self.doctrine.shuns == Some(Profession::Soldier) {
            return;
        }
        let armed = world.folk(tribe).filter(|p| p.is_grown());
        let armed = armed.filter(|p| p.training.map_or(p.profession, |t| t.to).is_armed());
        if armed.count() >= self.arms_wanted(world, tribe, home) {
            return;
        }
        let bears = &world.ways(tribe).bear_arms;
        for base in world.bases_of(tribe).filter(|base| base.id != home) {
            let scrap = terms(Profession::Hand, 0.0, Profession::Soldier).scrap;
            let free = |p: &&Person| {
                p.profession == Profession::Hand
                    && p.uprooted <= 0.0
                    && p.sex == Sex::Man
                    && bears.contains(&p.sex)
                    && p.is_up()
                    && p.is_grown()
                    && p.training.is_none()
                    && p.order.is_none()
                    && !p.is_wounded()
            };
            let best = world.residents(base.id).filter(free).max_by(|a, b| {
                let worth = |p: &Person| calling(p, Profession::Soldier);
                worth(a).total_cmp(&worth(b)).then(b.id.cmp(&a.id))
            });
            if let Some(best) = best.filter(|_| base.stock[Resource::Scrap] >= scrap) {
                orders.push(Command::Train {
                    people: vec![best.id],
                    to: Profession::Soldier,
                });
                return;
            }
        }
    }

    /// Lets out whoever it trusts not to run by now.
    pub(super) fn let_out(&self, world: &World, tribe: TribeId, orders: &mut Vec<Command>) {
        let settled = |p: &&Person| p.kept && p.uprooted <= self.doctrine.trusts;
        let people: Vec<_> = world.folk(tribe).filter(settled).map(|p| p.id).collect();
        if !people.is_empty() {
            orders.push(Command::Keep {
                people,
                kept: false,
            });
        }
    }

    /// Brings a single woman together with the man their children would gain the most from.
    fn introduce_one(world: &World, tribe: TribeId, home: BaseId) -> Option<Command> {
        let single = |sex| {
            let all = world.residents(home);
            all.filter(move |p| p.sex == sex && p.is_single())
                .map(|p| p.id)
        };
        for a in single(Sex::Woman) {
            let men = single(Sex::Man).filter(|b| world.may_unite(tribe, a, *b).is_ok());
            let gain = |b: &PersonId| world.promise(a, *b).1;
            let best = men.max_by(|x, y| gain(x).total_cmp(&gain(y)).then(y.cmp(x)));
            if let Some(b) = best {
                return Some(Command::Introduce { a, b });
            }
        }
        None
    }

    pub(super) fn introduce(
        &self,
        world: &World,
        tribe: TribeId,
        home: BaseId,
        orders: &mut Vec<Command>,
    ) {
        if self.doctrine.matches {
            orders.extend(Self::introduce_one(world, tribe, home));
        }
    }

    /// Has children who already lend a hand learn a trade where somebody teaches them: half of them
    /// to fight, the others what they are best at of what the tribe can use more of.
    pub(super) fn teach_the_young(&self, world: &World, home: BaseId, orders: &mut Vec<Command>) {
        let tribe = world.bases[home.index()].tribe;
        let people = world.folk(tribe).count();
        let known = |p: &Person| p.training.map_or(p.profession, |t| t.to);
        let useful = [
            (Profession::Farmer, people / 5),
            (Profession::Scavenger, people / 8),
            (Profession::Nurse, people / 12),
            (Profession::Mechanic, people / 16),
            (Profession::Medic, people / 20),
        ];
        let wanted = |trade: Profession| match trade {
            _ if self.doctrine.shuns == Some(trade) => false,
            Profession::Scavenger => self.doctrine.scavengers > 0,
            Profession::Nurse => self.doctrine.nurses > 0,
            Profession::Medic => self.doctrine.medics > 0,
            _ => true,
        };
        let useful = useful.into_iter().filter(|(trade, _)| wanted(*trade));
        let short = useful.filter(|(trade, most)| {
            world.folk(tribe).filter(|p| known(p) == *trade).count() < *most
        });
        let short: Vec<Profession> = short.map(|(trade, _)| trade).collect();
        let bears = |p: &&Person| known(p).is_armed();
        let enough = crate::knob::on("young")
            && world.folk(tribe).filter(bears).count() >= self.arms_wanted(world, tribe, home);
        for child in world.residents(home).filter(|p| p.is_helping()) {
            let arms = if self.doctrine.shuns == Some(Profession::Soldier) {
                Profession::Marksman
            } else {
                Profession::Soldier
            };
            let suit = |trade: &Profession| child.attributes.suit(*trade);
            let best = short.iter().copied();
            let best = best.max_by(|a, b| suit(a).total_cmp(&suit(b)));
            // Whoever looks at them has those fight who are better at it than at anything it lacks.
            let fights = self.doctrine.soldiers > 0.0
                && !enough
                && if self.doctrine.matches {
                    best.is_none_or(|best| suit(&arms) > suit(&best))
                        && (child.sex == Sex::Man || !child.id.0.is_multiple_of(3))
                } else {
                    child.id.0.is_multiple_of(2)
                };
            let to = match best {
                _ if fights => arms,
                Some(best) => best,
                None => continue,
            };
            if world.may_learn(child, to).is_ok() {
                orders.push(Command::Train {
                    people: vec![child.id],
                    to,
                });
                return;
            }
        }
    }

    /// Builds what `home` lacks: everything at the `main` base, what people need to live at another.
    pub(super) fn build(&self, world: &World, home: BaseId, main: bool, orders: &mut Vec<Command>) {
        let base = &world.bases[home.index()];
        let count = |kind| world.buildings_of(home).filter(|b| b.kind == kind).count();
        let unfinished = world.buildings_of(home).filter(|b| b.built < 1.0).count();
        if unfinished >= 2 {
            return;
        }
        let people = world.residents(home).count();
        let farmers = world
            .residents(home)
            .filter(|p| p.training.map_or(p.profession, |t| t.to) == Profession::Farmer)
            .count();
        let children = world.residents(home).filter(|p| !p.is_grown()).count();
        let beds: usize = world.buildings_of(home).map(|b| b.kind.spec().beds).sum();
        // More beds mean more mouths: none are added where water runs short.
        let brake = crate::knob::knob("brake", 0.0);
        let lasts = base.stock[Resource::Water] / (1.2 * people as f32);
        let waters = people < 50 || lasts >= brake;
        let shelters = count(BuildingKind::Shelter)
            + usize::from(waters && beds < world.sleepers(home) + children / 2 + SPARE);
        let well: f32 = world
            .deposits
            .iter()
            .filter(|d| d.good == Resource::Water && d.at.distance(base.at) < CARRY_REACH)
            .map(|d| world.view(base.tribe).left_of(d.id))
            .sum();
        let deep = count(BuildingKind::DeepWell) > 0
            && world.tribes[base.tribe.index()].groundwater > 100.0;
        let condensers = if well < 130.0 {
            // A deep well does the work of two.
            (people.div_ceil(13) + 1)
                .saturating_sub(if deep { 2 } else { 0 })
                .max(1)
        } else {
            1
        };
        // Captives need work from which they cannot run.
        let idle = |p: &&Person| p.kept && !matches!(p.task, Task::Work { .. });
        let digs = |p: &Person| p.profession == Profession::Miner;
        let dig = self.doctrine.miners > 0
            || world.residents(home).any(digs)
            || world.residents(home).filter(idle).count() >= 2;
        let mine = usize::from(dig && base.seam > 0.0);
        let first = if self.doctrine.miners > 0 { mine } else { 0 };
        let kept = world.residents(home).filter(idle).count();
        let captive_mine = if self.doctrine.employs && kept >= 2 && base.seam > 0.0 {
            // As many as they fill, sooner than other walls.
            (count(B::Mine) + 1).min(MINES)
        } else {
            0
        };
        let mine = mine.max(captive_mine);
        let nursery = usize::from(self.doctrine.nurses > 0 && children >= 4);
        use BuildingKind as B;
        let goals = [
            (B::Greenhouse, 1),
            (B::Shelter, 1),
            (B::Condenser, 1),
            (B::Greenhouse, farmers.div_ceil(3)),
            (B::Condenser, condensers),
            (
                B::Mine,
                if self.doctrine.employs {
                    first.max(mine)
                } else {
                    first
                },
            ),
            (B::Barracks, 1),
            (B::Shelter, shelters),
            (B::Workshop, 1),
            (B::GuardPost, 1),
            (B::Infirmary, 1),
            (B::Mine, mine),
            (B::Nursery, nursery),
            (B::GuardPost, 2.min(self.doctrine.posts)),
            (B::Storehouse, 1),
            (B::GuardPost, self.doctrine.posts),
        ];
        let modest = [
            (B::GuardPost, 1),
            (B::Greenhouse, 1),
            (B::Condenser, 2),
            (B::Shelter, usize::from(beds < world.sleepers(home))),
            (B::Mine, captive_mine),
            (B::GuardPost, 2),
        ];
        // What only they build comes as soon as it is any use.
        let mut goals = if main {
            goals.to_vec()
        } else {
            modest.to_vec()
        };
        let clan = world.clan(base.tribe);
        let after = self.doctrine.bent(clan).own_after;
        let may = |own: &B| main && world.may_build(base.tribe, *own).is_ok();
        for own in world.buildings_for(base.tribe).filter(may) {
            if let Some(whose) = own.owner() {
                // What they learnt from others comes when all the rest stands.
                let place = goals.iter().position(|(kind, _)| *kind == after);
                let place = place.filter(|_| whose == clan);
                goals.insert(place.map_or(goals.len(), |i| i + 1), (own, 1));
            }
        }
        // A vehicle only they make comes before what is not needed yet.
        if let (true, Some(own)) = (main && self.doctrine.buggies > 0, clan.own_vehicle()) {
            let has = world.vehicles_of(base.tribe).any(|v| v.kind == own);
            if !has && own.build().gun.is_some() && count(B::Workshop) > 0 {
                let place = goals.iter().position(|(kind, _)| *kind == after);
                goals.truncate(place.map_or(goals.len(), |i| i + 1));
            }
        }
        if main && beds < world.sleepers(home) + SPARE {
            // Nobody is born where there is no bed: before more fields and wells.
            goals.insert(3, (B::Shelter, shelters));
        }
        // Where the enemy is known to be, else towards the middle of the land.
        let foe = world.view(base.tribe).nearest_camp(base.at);
        let foe = foe.map_or(Vec2::ZERO, |camp| camp.at);
        let ahead = (foe - base.at).normalize_or(Vec2::X);
        let mut full = Vec::new();
        let bears = |p: &&Person| p.training.map_or(p.profession, |t| t.to).is_armed();
        let armed = world.folk(base.tribe).filter(bears).count();
        let bare = crate::knob::on("first")
            && main
            && 3 * armed < 2 * self.arms_wanted(world, base.tribe, home);
        for (kind, goal) in goals {
            if count(kind) >= goal || full.contains(&kind) {
                continue;
            }
            // Comforts wait until there are rifles.
            if bare && matches!(kind, B::Infirmary | B::Storehouse | B::Nursery) {
                continue;
            }
            let aside = match kind {
                B::Greenhouse | B::Condenser | B::DeepWell => 0.0,
                _ => self.set_aside(world, base.tribe),
            };
            // Something is always kept back for rifles.
            if base.stock[Resource::Scrap] < kind.spec().scrap + 10.0 + aside {
                return;
            }
            let about = match kind {
                B::Eyrie => base.at + ahead * 16.0,
                B::GuardPost => {
                    // Beside each other, the later ones farther out.
                    let before = count(kind);
                    let side = if before.is_multiple_of(2) { 1.0 } else { -1.0 };
                    base.at + ahead * 24.0 + ahead.perp() * side * (9.0 + 9.0 * (before / 2) as f32)
                }
                _ => base.at - ahead * 6.0,
            };
            if let Some(at) = world.find_place(home, kind, about) {
                orders.push(Command::Build {
                    base: home,
                    kind,
                    at,
                    yaw: bearing(at - base.at) + std::f32::consts::FRAC_PI_2,
                });
                return;
            }
            // No room for it: what comes after it may still find some.
            full.push(kind);
        }
    }

    pub(super) fn motor_pool(
        &self,
        world: &World,
        tribe: TribeId,
        home: BaseId,
        orders: &mut Vec<Command>,
    ) {
        let base = &world.bases[home.index()];
        let haulers = || world.vehicles_of(tribe).filter(|v| v.kind.hauls());
        let guns = || {
            world
                .vehicles_of(tribe)
                .filter(|v| v.kind.build().gun.is_some())
        };
        let bent = self.doctrine.bent(world.clan(tribe));
        let workshop = world
            .buildings_of(home)
            .find(|b| b.kind == BuildingKind::Workshop && b.is_ready() && b.making.is_none());
        if let Some(workshop) = workshop {
            // What brings something in comes before guns; the ram is worth the wait.
            let owns = bent.gun.owner().is_some() && !guns().any(|v| v.kind == bent.gun);
            let next = if haulers().count() < self.doctrine.trucks.min(1) {
                Some(VehicleKind::Truck)
            } else if self.doctrine.buggies > 0 && owns {
                Some(bent.gun)
            } else if haulers().count() < self.doctrine.trucks {
                Some(bent.hauler)
            } else if guns().count() < self.doctrine.buggies {
                Some(bent.gun)
            } else {
                None
            };
            if let Some(kind) = next
                && base.stock[Resource::Scrap] > world.price(tribe, kind)[Resource::Scrap] + 15.0
            {
                orders.push(Command::Make {
                    workshop: workshop.id,
                    kind,
                });
            }
        }
        // Trucks haul once the walls of the base stand.
        let mut haul: Vec<VehicleId> = Vec::new();
        let mut hauled = Vec::new();
        for truck in haulers() {
            if let Some((route, leg)) = truck.route {
                // Whoever looks ahead does not send an empty truck into a fight.
                if self.doctrine.weighs
                    && leg == Leg::Fetch
                    && truck.cargo.total() < 1.0
                    && let Source::Site(site) = route.from
                    && self.is_risky(world, tribe, site)
                    && truck.spot().distance(world.sites[site as usize].at) > 60.0
                {
                    orders.push(Command::Release {
                        units: vec![Unit::Vehicle(truck.id)],
                    });
                    continue;
                }
                haul.push(truck.id);
                hauled.push(route.from);
            } else if self.doctrine.trucks > 0
                && !truck.is_wanted()
                && world.seconds() > 110.0
                && let Some(from) = self.source(world, tribe, home, &hauled)
            {
                hauled.push(from);
                orders.push(Command::Haul {
                    vehicle: truck.id,
                    route: Route {
                        from,
                        to: home,
                        good: None,
                    },
                });
            }
        }
        // A buggy with a gunner goes with each of them.
        let beside = |hauler: VehicleId| {
            let with = Order::Escort {
                unit: Unit::Vehicle(hauler),
            };
            guns()
                .filter(|v| v.is_manned() && v.order == Some(with))
                .count()
        };
        haul.sort_by_key(|hauler| beside(*hauler));
        let mut alone = haul.iter().cycle();
        for buggy in guns() {
            let crew = Order::Man { vehicle: buggy.id };
            let has_gunner = world
                .folk(tribe)
                .any(|p| p.is_up() && p.order == Some(crew));
            if !has_gunner {
                let gunner = world.residents(home).find(|p| is_fresh(p));
                let soldiers = world.folk(tribe).filter(|p| p.is_soldier()).count();
                if let (Some(gunner), true) = (gunner, soldiers >= 4) {
                    orders.push(Command::Board {
                        people: vec![gunner.id],
                        vehicle: buggy.id,
                    });
                }
            } else if buggy.order.is_none()
                && let Some(hauler) = alone.next()
            {
                orders.push(Command::Order {
                    units: vec![Unit::Vehicle(buggy.id)],
                    order: Order::Escort {
                        unit: Unit::Vehicle(*hauler),
                    },
                });
            }
        }
    }

    /// Puts plates on those who fight, the best first, with the scrap nothing else needs.
    fn outfit_one(world: &World, base: &Base) -> Option<PersonId> {
        let bare = world
            .residents(base.id)
            .filter(|p| world.may_wear_plates(p));
        let best = bare.max_by(|a, b| a.skill.total_cmp(&b.skill).then(b.id.cmp(&a.id)));
        best.map(|p| p.id)
    }

    pub(super) fn outfit(&self, world: &World, tribe: TribeId, orders: &mut Vec<Command>) {
        if !self.doctrine.plates {
            return;
        }
        // Whoever still lacks a truck saves for it: what it brings is worth more than plates.
        let haulers = world.vehicles_of(tribe).filter(|v| v.kind.hauls());
        let hauler = self.doctrine.bent(world.clan(tribe)).hauler;
        let truck = world.price(tribe, hauler)[Resource::Scrap] + 15.0;
        let lacks = haulers.count() < self.doctrine.trucks;
        let kept = if lacks { truck } else { THRIFT };
        let Some(price) = world.plates_cost(tribe) else {
            return;
        };
        // Rifles come before plates.
        let armed = world.folk(tribe).filter(|p| p.is_soldier()).count();
        let home = world.bases_of(tribe).next().map(|b| b.id);
        let wants = home.map_or(0, |home| self.arms_wanted(world, tribe, home));
        if crate::knob::on("rifles") && armed < wants {
            return;
        }
        for base in world.bases_of(tribe) {
            if base.stock[Resource::Scrap] < price + kept {
                continue;
            }
            if let Some(best) = Self::outfit_one(world, base) {
                orders.push(Command::Plate { people: vec![best] });
            }
        }
    }

    /// Whether other tribes' soldiers were seen at `site` and ours do not outweigh them.
    fn is_risky(&self, world: &World, tribe: TribeId, site: u32) -> bool {
        let at = world.sites[site as usize].at;
        let view = world.view(tribe);
        view.threat(at, 60.0) > 1.0 + view.strength(at, 60.0)
    }

    /// The contested sites worth going to from `home`, the best first.
    fn sites_for(&self, world: &World, tribe: TribeId, home: BaseId) -> Vec<u32> {
        let home = world.bases[home.index()].at;
        let view = world.view(tribe);
        let mut sites: Vec<(f32, u32)> = (0..world.sites.len() as u32)
            .filter(|i| world.sites[*i as usize].is_contested())
            .filter(|i| view.has_found(*i) && view.left_at(*i).total() > DREGS)
            .filter(|i| !(self.doctrine.weighs && self.is_risky(world, tribe, *i)))
            .map(|i| {
                let at = world.sites[i as usize].at;
                let taken = view
                    .nearest_camp(at)
                    .is_some_and(|camp| camp.at.distance(at) < CARRY_REACH);
                let held = world
                    .bases_of(tribe)
                    .any(|b| b.at.distance(at) < CARRY_REACH);
                // What lies at another tribe's door is as good as farther away, and where the own people
                // stand guard nobody is caught.
                let risk = if taken { 250.0 } else { 0.0 } - if held { 150.0 } else { 0.0 };
                (at.distance(home) + risk, i)
            })
            .collect();
        sites.sort_by(|a, b| a.0.total_cmp(&b.0));
        sites.into_iter().map(|(_, site)| site).collect()
    }

    /// Where the next truck loads: at another base that has plenty, or at the best site.
    fn source(
        &self,
        world: &World,
        tribe: TribeId,
        home: BaseId,
        hauled: &[Source],
    ) -> Option<Source> {
        let plenty = |base: &&Base| {
            let from = Source::Base(base.id);
            base.id != home
                && !hauled.contains(&from)
                && base.stock[Resource::Scrap] + base.stock[Resource::Fuel] > 120.0
        };
        // First what still lies about: the store of another camp is safe where it is.
        let sites = self.sites_for(world, tribe, home);
        let base = || {
            world
                .bases_of(tribe)
                .find(plenty)
                .map(|b| Source::Base(b.id))
        };
        let site = sites.first().map(|site| Source::Site(*site));
        site.or_else(base)
    }

    /// Starts a second base at the best site and sends people there.
    pub(super) fn expand(
        &self,
        world: &World,
        tribe: TribeId,
        home: BaseId,
        orders: &mut Vec<Command>,
    ) {
        if self.doctrine.expands.is_none_or(|at| world.seconds() < at) {
            return;
        }
        let second = world.bases_of(tribe).find(|base| base.id != home);
        if let Some(second) = second {
            let watch = world.residents(second.id).filter(|p| p.is_soldier());
            let watch = watch.count();
            let others = world.residents(second.id).count() - watch;
            if world.residents(home).count() > 2 * SETTLERS {
                let ready = |p: &&Person| p.is_up() && p.is_grown() && !p.is_spared();
                let guards = world
                    .residents(home)
                    .filter(|p| ready(p) && is_fresh(p))
                    .take(WATCH.saturating_sub(watch));
                let hands = world
                    .residents(home)
                    .filter(ready)
                    .filter(|p| p.profession == Profession::Hand && p.training.is_none())
                    .take((SETTLERS - WATCH).saturating_sub(others));
                let people: Vec<PersonId> = guards.chain(hands).map(|p| p.id).collect();
                if !people.is_empty() {
                    orders.push(Command::Settle {
                        people,
                        base: second.id,
                    });
                }
            }
            return;
        }
        if world.vehicles_of(tribe).any(|v| v.founding.is_some()) {
            return;
        }
        let truck = world
            .vehicles_of(tribe)
            .find(|v| v.kind.hauls() && !v.is_wanted());
        let sites = self.sites_for(world, tribe, home);
        // Nobody founds what they cannot guard.
        let armed = world.residents(home).filter(|p| is_fresh(p)).count();
        if armed < 2 * WATCH && self.doctrine.soldiers > 0.0 {
            return;
        }
        if let Some((needs, _)) = &world.ways(tribe).founding
            && world.bases[home.index()].stock.covers(needs)
            && let Some(truck) = truck
            && let Some(at) = sites
                .into_iter()
                .find_map(|site| world.find_founding(tribe, world.sites[site as usize].at))
        {
            orders.push(Command::Found {
                vehicle: truck.id,
                at,
            });
        }
    }
}
