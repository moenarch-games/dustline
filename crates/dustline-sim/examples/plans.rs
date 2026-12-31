//! What each way of playing is worth: the same careful leader with one thing done otherwise, against
//! ordinary and hard tribes.
//!
//! `cargo run --release -p dustline-sim --example plans -- [LAND] [LEVEL] [x3] [PLAN…] FIRST LAST` plays
//! the seeds FIRST to LAST with every PLAN (all of them by default; `weighs+no-scouts` is two in one) and prints a line of JSON for each
//! match. Twenty seeds in a row meet every pairing of two peoples once. `x3` stands for three enemy
//! tribes instead of one, `clear` for a day without fog; `JOBS` is how many matches run at once.
//! `… --example plans -- table FILE…` sums such lines up as Markdown.
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use dustline_sim::land::LandSize;
use dustline_sim::rival::{Camps, Doctrine, Mind, THINKS_EVERY};
use dustline_sim::{
    Attribute, Clan, Command, Difficulty, Event, FogOfWar, Person, PersonId, Profession, Resource,
    Rival, Setup, Sex, TICKS_PER_SECOND, Target, Task, TribeId, World,
};
use glam::Vec2;
use serde::{Deserialize, Serialize};

const LONGEST: f32 = 7200.0;
const STEADY: Doctrine = Doctrine::STEADY;

/// Whom it teaches a trade.
#[derive(Clone, Copy, PartialEq)]
enum Placing {
    /// Whom the leader picks.
    Best,
    /// Anybody, without looking.
    Anybody,
    /// Whoever is the worst at it.
    Worst,
    /// Men out on the land and to the front, women into the camp, whoever they are.
    BySex,
}

/// Where whoever was taken from their people is put to work.
#[derive(Clone, Copy, PartialEq)]
enum Captives {
    /// Where the leader puts them.
    Led,
    /// Out on the land, all of them: they learn no trade of the camp.
    Out,
    /// Anywhere, without looking who they are or whether they might run.
    Anywhere,
}

/// What is left of the first camp it takes, to see what that is worth: the same match goes on with
/// less.
#[derive(Clone, Copy, PartialEq)]
enum Booty {
    All,
    Nothing,
    /// The people come along, the camp is gone.
    People,
    /// The camp stands, and nobody comes with it but the children.
    Camp,
}

/// What it is given after twenty minutes, to see what that is worth to whoever leads it.
#[derive(Clone, Copy, PartialEq)]
enum Present {
    /// People without a trade.
    Hands(usize),
    Soldiers(usize),
    /// So much of each good.
    Goods([f32; 4]),
}

/// A way of playing: the careful leader but for one thing.
#[derive(Clone, Copy)]
struct Plan {
    name: &'static str,
    change: fn(&mut Doctrine),
    children: bool,
    placing: Placing,
    quarter: bool,
    captives: Captives,
    booty: Booty,
    present: Option<Present>,
    /// Of whom it loses three after five minutes.
    loses: Option<Sex>,
}

const fn plan(name: &'static str, change: fn(&mut Doctrine)) -> Plan {
    Plan {
        name,
        change,
        children: true,
        placing: Placing::Best,
        quarter: true,
        captives: Captives::Led,
        booty: Booty::All,
        present: None,
        loses: None,
    }
}

/// One plan, or several joined with `+`: `weighs+no-scouts`.
struct Way {
    name: String,
    plans: Vec<Plan>,
}

impl Way {
    fn of(plan: &Plan) -> Self {
        Self {
            name: plan.name.into(),
            plans: vec![*plan],
        }
    }

    fn named(arg: &str) -> Self {
        let name = arg.replace('-', " ").to_lowercase();
        let find = |part: &str| {
            let plan = PLANS.iter().find(|plan| plan.name == part);
            *plan.unwrap_or_else(|| panic!("what is {part}?"))
        };
        let plans = name.split('+').map(find).collect();
        Self { name, plans }
    }

    fn doctrine(&self) -> Doctrine {
        let mut doctrine = STEADY;
        for plan in &self.plans {
            (plan.change)(&mut doctrine);
        }
        doctrine
    }
}

const PLANS: &[Plan] = &[
    plan("steady", |_| {}),
    plan("few soldiers", |d| {
        d.soldiers = 0.25;
        d.strike_size = 9;
    }),
    plan("many soldiers", |d| {
        d.soldiers = 0.6;
    }),
    plan("arms first", |d| {
        d.arms_first = 8;
    }),
    plan("early strike", |d| {
        d.arms_first = 8;
        d.strike_size = 9;
        d.advantage = 1.0;
    }),
    plan("late strike", |d| {
        d.strike_size = 28;
    }),
    plan("no medic", |d| {
        d.medics = 0;
        d.shuns = Some(Profession::Medic);
    }),
    plan("no scouts", |d| {
        d.scouts = 0;
        d.shuns = Some(Profession::Scout);
    }),
    plan("no drivers", |d| {
        d.trucks = 0;
        d.buggies = 0;
        d.shuns = Some(Profession::Driver);
    }),
    plan("four scouts", |d| {
        d.scouts = 4;
    }),
    Plan {
        children: false,
        ..plan("no children", |_| {})
    },
    Plan {
        placing: Placing::Worst,
        ..plan("misfits", |_| {})
    },
    Plan {
        placing: Placing::Anybody,
        ..plan("anybody", |_| {})
    },
    Plan {
        placing: Placing::BySex,
        ..plan("by sex", |_| {})
    },
    plan("women to the front", |d| d.armed_women = 1.0),
    plan("no women at the front", |d| d.armed_women = 0.0),
    Plan {
        quarter: false,
        ..plan("no quarter", |_| {})
    },
    plan("lets captives out", |d| {
        d.trusts = 1.0;
    }),
    plan("keeps captives in", |d| {
        d.trusts = 0.0;
    }),
    Plan {
        captives: Captives::Out,
        ..plan("captives outside", |d| {
            d.trusts = 10.0;
        })
    },
    Plan {
        captives: Captives::Anywhere,
        ..plan("captives anywhere", |d| {
            d.trusts = 10.0;
        })
    },
    plan("holds camps", |d| d.camps = Camps::Hold),
    plan("burns camps", |d| d.camps = Camps::Burn),
    plan("scatters camps", |d| d.camps = Camps::Scatter),
    plan("employs nobody", |d| d.employs = false),
    Plan {
        booty: Booty::Nothing,
        ..plan("no booty", |_| {})
    },
    Plan {
        booty: Booty::People,
        ..plan("people alone", |_| {})
    },
    Plan {
        booty: Booty::Camp,
        ..plan("camp alone", |_| {})
    },
    // What a hard enemy does otherwise than an ordinary one, one thing at a time taken back.
    plan("a quarter armed", |d| d.soldiers = 0.24),
    plan("strikes late", |d| {
        d.strike_size = 20;
        d.advantage = 1.7;
    }),
    plan("one scout", |d| d.scouts = 1),
    plan("no escorts", |d| d.escorts = false),
    plan("slow", |d| d.tempo = 2),
    Plan {
        present: Some(Present::Hands(20)),
        ..plan("twenty hands", |_| {})
    },
    Plan {
        present: Some(Present::Soldiers(10)),
        ..plan("ten soldiers", |_| {})
    },
    Plan {
        present: Some(Present::Goods([250.0, 0.0, 0.0, 0.0])),
        ..plan("much water", |_| {})
    },
    Plan {
        present: Some(Present::Goods([0.0, 0.0, 0.0, 250.0])),
        ..plan("much scrap", |_| {})
    },
    // Raids and guards, and leaves every camp alone.
    plan("no strikes", |d| {
        d.strike_size = usize::MAX;
    }),
    plan("drifts", |d| {
        *d = Doctrine::DRIFTERS;
    }),
    plan("by the book", |d| d.reads = false),
    plan("no farmers", |d| d.shuns = Some(Profession::Farmer)),
    plan("no miners", |d| d.shuns = Some(Profession::Miner)),
    plan("no mechanic", |d| d.shuns = Some(Profession::Mechanic)),
    plan("no soldiers", |d| d.shuns = Some(Profession::Soldier)),
    plan("no nurse", |d| {
        d.nurses = 0;
        d.shuns = Some(Profession::Nurse);
    }),
    plan("no scavengers", |d| {
        d.scavengers = 0;
        d.shuns = Some(Profession::Scavenger);
    }),
    plan("three scavengers", |d| {
        d.scavengers = 3;
    }),
    plan("two miners", |d| {
        d.miners = 2;
    }),
    plan("a full mine", |d| {
        d.miners = 4;
    }),
    plan("no marksmen", |d| {
        d.marksmen = 0.0;
        d.shuns = Some(Profession::Marksman);
    }),
    plan("mostly marksmen", |d| {
        d.marksmen = 0.7;
    }),
    plan("no plates", |d| {
        d.plates = false;
    }),
    plan("no introducing", |d| {
        d.matches = false;
    }),
    Plan {
        loses: Some(Sex::Woman),
        ..plan("three women lost", |_| {})
    },
    Plan {
        loses: Some(Sex::Man),
        ..plan("three men lost", |_| {})
    },
    plan("no guns on wheels", |d| {
        d.buggies = 0;
    }),
    plan("one gun on wheels", |d| {
        d.buggies = 1;
    }),
    plan("four guns on wheels", |d| {
        d.buggies = 4;
    }),
    plan("no hauling", |d| {
        d.trucks = 0;
    }),
    plan("one truck", |d| {
        d.trucks = 1;
    }),
    plan("three trucks", |d| {
        d.trucks = 3;
    }),
    plan("second base", |d| {
        d.trucks = 1;
        d.expands = Some(300.0);
    }),
    plan("late base", |d| {
        d.expands = Some(900.0);
    }),
    plan("base and trucks", |d| {
        d.trucks = 2;
        d.expands = Some(300.0);
    }),
    plan("raids", |d| {
        d.raids = Some((280.0, 150.0));
    }),
    // The ordinary enemy's own way.
    plan("ordinary", |d| {
        *d = Doctrine::RAIDERS;
    }),
    plan("escorts", |d| {
        d.escorts = true;
    }),
    // Raids where nobody guards, guards where it hauls, and strikes when it is a third stronger: how a
    // hard enemy plays.
    plan("weighs", |d| {
        *d = Doctrine::WARLORDS;
    }),
    // Hauls and looks around, but its soldiers never leave the camp.
    plan("guards only", |d| {
        d.strike_size = usize::MAX;
        d.buggies = 0;
        d.posts = 4;
    }),
    // Nobody goes farther than they carry on foot.
    plan("stays home", |d| {
        d.strike_size = usize::MAX;
        d.buggies = 0;
        d.trucks = 0;
        d.scouts = 0;
        d.scavengers = 0;
        d.posts = 4;
    }),
];

/// Who fell, and where.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
struct Fallen {
    /// Beside their own camp, beside an enemy's, at a site between, and on the way.
    home: u32,
    abroad: u32,
    site: u32,
    way: u32,
}

impl Fallen {
    fn all(self) -> u32 {
        self.home + self.abroad + self.site + self.way
    }

    fn add(&mut self, world: &World, tribe: TribeId, at: Vec2) {
        let near = |own: bool, reach: f32| {
            let mut camps = world.bases.iter().filter(|b| (b.tribe == tribe) == own);
            camps.any(|b| b.at.distance(at) < reach)
        };
        let sites = world.sites.iter().filter(|s| s.is_contested());
        if near(true, 75.0) {
            self.home += 1;
        } else if near(false, 95.0) {
            self.abroad += 1;
        } else if { sites }.any(|s| s.at.distance(at) < 60.0) {
            self.site += 1;
        } else {
            self.way += 1;
        }
    }
}

/// Somebody who was taken from their people.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Captive {
    id: u32,
    when: f32,
    /// Whether with a camp, and not out on the land.
    camp: bool,
    grown: bool,
    trade: String,
    risk: f32,
    /// Seconds of the time in which they might run that they spent at closed work, out in the open,
    /// and with nothing to do.
    closed: u32,
    open: u32,
    idle: u32,
    /// When they ran, and whether to their own people.
    ran: Option<(f32, bool)>,
    /// When they died.
    died: Option<f32>,
}

/// A camp it took.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Taken {
    when: f32,
    /// Its own people then, and the grown and the children who came with it.
    folk: usize,
    grown: usize,
    women: usize,
    children: usize,
    buildings: usize,
    /// Water, food, fuel and scrap in the store that came with it, and in its own.
    store: [f32; 4],
    own: [f32; 4],
    /// Tribes that are still to be beaten, and whether that was the last camp of this one.
    left: usize,
    last: bool,
    /// Metres from its own first camp.
    far: f32,
    /// When it was lost again.
    lost: Option<f32>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Side {
    clan: String,
    won: bool,
    end: Option<String>,
    fighters: Fallen,
    others: Fallen,
    haulers: Fallen,
    guns: Fallen,
    /// Minutes somebody of a party was out for, and who of them fell: on raids, and on the way to
    /// take a camp.
    raiding: (f32, u32),
    striking: (f32, u32),
    /// Its own people medics saved, those who bled to death, and heirs whom nurses raised.
    saved: u32,
    bled: u32,
    nursed: u32,
    /// Scrap spent on buildings and on vehicles.
    built: f32,
    made: f32,
    /// Parties it sent out, by what for, and how many of them turned back.
    sent: Vec<(String, u32)>,
    delivered: f32,
    /// Dug out of the ground under its first camp.
    dug: f32,
    /// Vehicles and people it took from others out on the land.
    seized: u32,
    caught: u32,
    camps: u32,
    lost_camps: u32,
    born: u32,
    /// People and camps of others it took.
    taken_in: u32,
    /// Those of them who ran away.
    ran: u32,
    taken_camps: u32,
    captives: Vec<Captive>,
    took: Vec<Taken>,
    /// Its people after every five minutes.
    folk: Vec<usize>,
    /// What kept its first camp from having children, in seconds.
    held: Vec<(String, u32)>,
    /// How many it had of each trade in all.
    trades: Vec<(String, u32)>,
    /// Soldiers it had in all, and those of them who were born in the match.
    soldiers: u32,
    raised: u32,
    left: u32,
    /// The share of its people's time with low morale, and with a need that does harm.
    gloom: f32,
    want: f32,
    /// The share of its grown people's time in which they had nothing to do.
    idle: f32,
    /// The scrap in its stores after 10, 20 and 30 minutes.
    scrap: Vec<f32>,
    /// The share of its soldiers' time far from their camp.
    afield: f32,
    /// How well suited to what they are best at its founders were on average, and those who were
    /// born to it in the match and grew up.
    founders: f32,
    heirs: f32,
    /// The furthest one attribute of those born to it is on average from that of its founders.
    drift: f32,
    /// The second it first saw an enemy's camp.
    found: Option<f32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Played {
    plan: String,
    land: String,
    level: String,
    seed: u64,
    seconds: f32,
    /// Minutes in which somebody shot at somebody.
    embattled: u32,
    first_blood: f32,
    sides: Vec<Side>,
}

/// What the parties of a led tribe are out for, read from what a save would keep of its leader.
fn aims(mind: &Mind) -> Vec<String> {
    let value = serde_json::to_value(mind).expect("a mind can be saved");
    let parties = value["parties"].as_array().cloned().unwrap_or_default();
    let name = |party: &serde_json::Value| match &party["aim"] {
        serde_json::Value::Object(aim) => aim.keys().next().cloned().unwrap_or_default(),
        aim => aim.as_str().unwrap_or_default().to_owned(),
    };
    parties.iter().map(name).collect()
}

/// Who is out for `what`.
fn out_for(mind: &Mind, what: &str) -> Vec<u64> {
    let value = serde_json::to_value(mind).expect("a mind can be saved");
    let parties = value["parties"].as_array().cloned().unwrap_or_default();
    let out = parties.iter().filter(|p| p["aim"].get(what).is_some());
    let people = out.flat_map(|p| p["people"].as_array().cloned().unwrap_or_default());
    people.filter_map(|id| id.as_u64()).collect()
}

/// Whom of the hands of the same base who may learn `to` this way of placing people picks.
fn placed(world: &World, best: PersonId, to: Profession, placing: Placing) -> PersonId {
    let base = world.people[best.index()].base;
    // A child who begins to learn is one of the children.
    let young = !world.people[best.index()].is_grown();
    let free = |p: &&Person| {
        p.is_up()
            && (p.is_grown() == !young)
            && p.profession == Profession::Hand
            && p.order.is_none()
            && (to.is_closed() || !p.kept)
            && world.may_learn(p, to).is_ok()
    };
    let hands: Vec<&Person> = world.residents(base).filter(free).collect();
    let suit = |p: &Person| p.attributes.suit(to);
    let one = match placing {
        Placing::Best => None,
        Placing::Worst => hands
            .iter()
            .min_by(|a, b| suit(a).total_cmp(&suit(b)))
            .copied(),
        Placing::Anybody | Placing::BySex => {
            let sex = if to.is_closed() { Sex::Woman } else { Sex::Man };
            let by_sex: Vec<&Person> = hands.iter().filter(|p| p.sex == sex).copied().collect();
            let hands = if placing == Placing::BySex && !by_sex.is_empty() {
                by_sex
            } else {
                hands
            };
            // The same draw for the same match, whatever machine plays it.
            let draw =
                (world.tick / THINKS_EVERY + world.setup.seed).wrapping_mul(0x9e37_79b9_7f4a_7c15);
            hands
                .get((draw >> 33) as usize % hands.len().max(1))
                .copied()
        }
    };
    one.map_or(best, |p| p.id)
}

/// Who learns `to` instead of `best`, where those who were taken are all put out on the land or
/// anywhere; `None` if nobody does.
fn resettled(
    world: &World,
    best: PersonId,
    to: Profession,
    captives: Captives,
) -> Option<PersonId> {
    let one = &world.people[best.index()];
    if captives == Captives::Led || !one.is_grown() {
        return Some(best);
    }
    let free = |p: &&Person| {
        p.is_up()
            && p.is_grown()
            && p.profession == Profession::Hand
            && p.order.is_none()
            && world.may_learn(p, to).is_ok()
    };
    let hands: Vec<&Person> = world.residents(one.base).filter(free).collect();
    if captives == Captives::Out {
        let own = hands.iter().filter(|p| p.uprooted <= 0.0);
        let best_of = own.max_by(|a, b| {
            let suit = |p: &Person| p.attributes.suit(to);
            suit(a).total_cmp(&suit(b))
        });
        return match one.uprooted > 0.0 && to.is_closed() {
            true => best_of.map(|p| p.id),
            false => Some(best),
        };
    }
    // As many of them as there are among the hands, whoever they are.
    let taken: Vec<&&Person> = hands.iter().filter(|p| p.uprooted > 0.0).collect();
    let draw = (world.tick / THINKS_EVERY + world.setup.seed).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    let draw = (draw >> 33) as usize;
    match taken.is_empty() || draw % hands.len() >= taken.len() {
        true => Some(best),
        false => Some(taken[draw / 7 % taken.len()].id),
    }
}

/// Gives `tribe` a `present`, out of nothing.
fn give(world: &mut World, tribe: TribeId, present: Present) {
    let Some((base, at)) = world.bases_of(tribe).next().map(|b| (b.id, b.at)) else {
        return;
    };
    let (count, trade) = match present {
        Present::Hands(count) => (count, None),
        Present::Soldiers(count) => (count, Some(Profession::Soldier)),
        Present::Goods(goods) => {
            for (good, amount) in Resource::ALL.into_iter().zip(goods) {
                world.bases[base.index()].stock[good] += amount;
            }
            return;
        }
    };
    for _ in 0..count {
        let id = world.recruit(tribe, base, at + Vec2::X * 8.0);
        if let Some(trade) = trade {
            let person = &mut world.people[id.index()];
            (person.profession, person.skill) = (trade, 0.3);
        }
    }
}

/// What is known of `who` as the last one who took them.
fn last(captives: &mut [Captive], who: PersonId) -> Option<&mut Captive> {
    captives.iter_mut().rev().find(|c| c.id == who.0)
}

/// What came with `base`, which was `of`'s.
fn taken(world: &World, base: dustline_sim::BaseId, of: TribeId) -> Taken {
    let camp = &world.bases[base.index()];
    let stock = |base: &dustline_sim::Base| Resource::ALL.map(|good| base.stock[good]);
    let first = world.bases_of(camp.tribe).find(|b| b.id != base);
    let new = |p: &&Person| p.base == base && p.origin == of;
    let folk = || world.folk(camp.tribe);
    Taken {
        when: world.seconds(),
        folk: folk().filter(|p| !new(p)).count(),
        grown: folk().filter(new).filter(|p| p.is_grown()).count(),
        women: { folk().filter(new) }
            .filter(|p| p.is_grown() && p.sex == Sex::Woman)
            .count(),
        children: folk().filter(new).filter(|p| !p.is_grown()).count(),
        buildings: world.buildings_of(base).count(),
        store: stock(camp),
        own: first.map_or([0.0; 4], stock),
        left: world.rivals_of(camp.tribe).count(),
        last: world.bases_of(of).next().is_none(),
        far: first.map_or(0.0, |b| b.at.distance(camp.at)),
        lost: None,
    }
}

/// Leaves only `booty` of what came with `base`.
fn spoil(world: &mut World, base: dustline_sim::BaseId, booty: Booty) {
    if matches!(booty, Booty::Nothing | Booty::Camp) {
        let tribe = world.bases[base.index()].tribe;
        let new = world.residents(base).filter(|p| p.origin != tribe);
        let new = new.filter(|p| booty == Booty::Nothing || p.is_grown());
        let new: Vec<PersonId> = new.map(|p| p.id).collect();
        for person in new {
            world.send_away(person);
        }
    }
    if matches!(booty, Booty::Nothing | Booty::People) {
        world.clear_away(base);
    }
}

/// How well suited somebody is to what they are best at.
fn talent(person: &Person) -> f32 {
    let suits = Profession::TRADES.map(|trade| person.attributes.suit(trade));
    suits.into_iter().fold(0.0, f32::max)
}

/// The mean of `value` over `people`.
fn mean(people: &[&Person], value: impl Fn(&Person) -> f32) -> f32 {
    people.iter().map(|p| value(p)).sum::<f32>() / people.len().max(1) as f32
}

/// Where a match is played, against whom.
struct Match {
    land: LandSize,
    level: Difficulty,
    enemies: usize,
    fog: FogOfWar,
}

fn note(sent: &mut Vec<(String, u32)>, what: &str) {
    match sent.iter_mut().find(|(name, _)| name == what) {
        Some((_, count)) => *count += 1,
        None => sent.push((what.to_owned(), 1)),
    }
}

fn play(way: &Way, on: &Match, seed: u64) -> Played {
    let &Match {
        land,
        level,
        enemies,
        fog,
    } = on;
    let pair = seed as usize;
    let clan = Clan::ALL[pair % 5];
    let first = 1 + (pair / 5) % 4;
    let others = (0..enemies).map(|i| Clan::ALL[(pair + 1 + (first - 1 + i) % 4) % 5]);
    let rivals = others.map(|clan| Rival {
        clan: Some(clan),
        skill: level,
    });
    let setup = Setup {
        seed,
        land,
        clan,
        rivals: rivals.collect(),
        fog,
    };
    let mut world = World::new(&setup.fitted());
    let us = TribeId(0);
    let placing = way.plans.iter().map(|p| p.placing);
    let placing = { placing }
        .find(|placing| *placing != Placing::Best)
        .unwrap_or(Placing::Best);
    let loses = way.plans.iter().find_map(|p| p.loses);
    let captives = way.plans.iter().map(|p| p.captives);
    let captives = { captives }.find(|c| *c != Captives::Led);
    let captives = captives.unwrap_or(Captives::Led);
    let booty = way.plans.iter().map(|p| p.booty);
    let booty = { booty }.find(|b| *b != Booty::All).unwrap_or(Booty::All);
    let merciful = way.plans.iter().all(|p| p.quarter);
    let mut mind = Mind::new(way.doctrine());
    // Whoever goes without a trade does so from the first day.
    let without = mind.doctrine.shuns;
    let founders = world.people.iter_mut().filter(|p| p.tribe == us);
    for person in founders.filter(|p| Some(p.profession) == without) {
        (person.profession, person.skill) = (Profession::Hand, 0.0);
    }
    let _ = world.apply(
        us,
        &Command::Children {
            welcome: way.plans.iter().all(|p| p.children),
        },
    );
    let _ = world.apply(us, &Command::Quarter { give: merciful });
    let mut sides: Vec<Side> = world
        .tribes
        .iter()
        .map(|t| Side {
            clan: t.clan.name().into(),
            ..Side::default()
        })
        .collect();
    let mut before: Vec<Vec<String>> = vec![Vec::new(); sides.len()];
    let mut out: Vec<[Vec<u64>; 2]> = vec![Default::default(); sides.len()];
    let mut people = vec![0.0_f32; sides.len()];
    let mut grown = people.clone();
    let mut soldiers = people.clone();
    let mut minutes = Vec::new();
    let mut first_blood = 0.0;
    let mut armed: Vec<bool> = Vec::new();
    let mut trades: Vec<Option<Profession>> = Vec::new();
    let mut hauled: Vec<f32> = Vec::new();
    while !world.is_over() && world.seconds() < LONGEST {
        if world.tick.is_multiple_of(THINKS_EVERY) && world.tribes[0].defeat.is_none() {
            for mut command in mind.think(&world, us) {
                if let Command::Train { people, to } = &mut command {
                    *people = vec![placed(&world, people[0], *to, placing)];
                    match resettled(&world, people[0], *to, captives) {
                        Some(one) => *people = vec![one],
                        None => continue,
                    }
                }
                // One who gives no quarter never does.
                if merciful || !matches!(command, Command::Quarter { .. }) {
                    let _ = world.apply(us, &command);
                }
            }
        }
        if let (Some(sex), 6000) = (loses, world.tick) {
            let lost = world
                .folk(us)
                .filter(|p| p.sex == sex && p.is_grown() && p.is_up());
            let lost: Vec<PersonId> = lost.take(3).map(|p| p.id).collect();
            for id in lost {
                let person = &mut world.people[id.index()];
                (person.health, person.hunger) = (-1.0, 1.4);
            }
        }
        if world.tick == 1200 * u64::from(TICKS_PER_SECOND) {
            for present in way.plans.iter().filter_map(|p| p.present) {
                give(&mut world, us, present);
            }
        }
        world.tick();
        // A vehicle may change hands: what it brings counts for whom it brings it to.
        hauled.resize(world.vehicles.len(), 0.0);
        for (vehicle, before) in world.vehicles.iter().zip(&mut hauled) {
            sides[vehicle.tribe.index()].delivered += vehicle.delivered - *before;
            *before = vehicle.delivered;
        }
        for event in world.take_events() {
            match event {
                Event::Shot { .. } => {
                    let minute = (world.seconds() / 60.0) as u32;
                    if minutes.last() != Some(&minute) {
                        minutes.push(minute);
                    }
                    if first_blood == 0.0 {
                        first_blood = world.seconds();
                    }
                }
                Event::Down(id) => {
                    let person = &world.people[id.index()];
                    let side = &mut sides[person.tribe.index()];
                    let fallen = if person.profession.is_armed() {
                        &mut side.fighters
                    } else {
                        &mut side.others
                    };
                    fallen.add(&world, person.tribe, person.spot());
                    let [raid, strike] = &out[person.tribe.index()];
                    let of = |party: &[u64]| u32::from(party.contains(&u64::from(id.0)));
                    side.raiding.1 += of(raid);
                    side.striking.1 += of(strike);
                }
                Event::Placed(id) => {
                    let building = &world.buildings[id.index()];
                    sides[building.tribe.index()].built += building.kind.spec().scrap;
                }
                Event::Made(id) => {
                    let vehicle = &world.vehicles[id.index()];
                    let price = world.price(vehicle.tribe, vehicle.kind)[Resource::Scrap];
                    sides[vehicle.tribe.index()].made += price;
                }
                Event::Destroyed(Target::Vehicle(id)) => {
                    let vehicle = &world.vehicles[id.index()];
                    let side = &mut sides[vehicle.tribe.index()];
                    let lost = if vehicle.kind.hauls() {
                        &mut side.haulers
                    } else {
                        &mut side.guns
                    };
                    lost.add(&world, vehicle.tribe, vehicle.spot());
                }
                Event::Caught { target, by, .. } => match target {
                    Target::Vehicle(_) => {
                        sides[by.index()].seized += 1;
                        // Its crew was taken with it, just now.
                        let now = world.seconds();
                        let crew = sides[by.index()].captives.iter_mut();
                        for captive in crew.filter(|c| c.when == now) {
                            captive.camp = false;
                        }
                    }
                    Target::Person(id) => {
                        sides[by.index()].caught += 1;
                        if let Some(captive) = last(&mut sides[by.index()].captives, id) {
                            captive.camp = false;
                        }
                    }
                    Target::Building(_) => {}
                },
                Event::Yielded { base, of, .. } => {
                    let by = world.bases[base.index()].tribe;
                    let took = taken(&world, base, of);
                    let side = &mut sides[by.index()];
                    side.taken_camps += 1;
                    side.took.push(took);
                    if by == us && side.taken_camps == 1 {
                        spoil(&mut world, base, booty);
                    }
                }
                Event::TakenIn { person, by } => {
                    let person = &world.people[person.index()];
                    if person.uprooted > 0.0 {
                        sides[by.index()].captives.push(Captive {
                            id: person.id.0,
                            when: world.seconds(),
                            grown: person.is_grown(),
                            trade: person.profession.name().into(),
                            risk: person.uprooted,
                            camp: true,
                            ..Captive::default()
                        });
                    }
                }
                Event::Ran { person, from } => {
                    let home = world.people[person.index()].is_here();
                    let now = world.seconds();
                    if let Some(captive) = last(&mut sides[from.index()].captives, person) {
                        captive.ran = Some((now, home));
                    }
                }
                Event::Died(id) => {
                    let of = world.people[id.index()].tribe;
                    let now = world.seconds();
                    if let Some(captive) = last(&mut sides[of.index()].captives, id) {
                        captive.died = Some(now);
                    }
                }
                Event::Defeated { tribe, .. } => {
                    let how = world.tribes[tribe.index()].defeat;
                    sides[tribe.index()].end = how.map(|how| format!("{how:?}"));
                }
                _ => {}
            }
        }
        if !world.tick.is_multiple_of(u64::from(TICKS_PER_SECOND)) {
            continue;
        }
        armed.resize(world.people.len(), false);
        trades.resize(world.people.len(), None);
        for person in world.people.iter().filter(|p| p.is_here()) {
            let i = person.tribe.index();
            people[i] += 1.0;
            sides[i].gloom += f32::from(u8::from(person.morale < 0.5));
            let want = person.hunger >= 1.0 || person.thirst >= 1.0;
            sides[i].want += f32::from(u8::from(want));
            if person.uprooted > 0.0
                && person.is_up()
                && person.is_grown()
                && let Some(captive) = last(&mut sides[i].captives, person.id)
            {
                match person.task {
                    _ if world.is_in_the_open(person) => captive.open += 1,
                    Task::Idle => captive.idle += 1,
                    _ => captive.closed += 1,
                }
            }
            if person.is_up() && person.is_grown() {
                grown[i] += 1.0;
                let idles = person.task == Task::Idle && person.order.is_none();
                sides[i].idle += f32::from(u8::from(idles));
            }
            if trades[person.id.index()] != Some(person.profession) {
                trades[person.id.index()] = Some(person.profession);
                note(&mut sides[i].trades, person.profession.name());
            }
            if person.is_soldier() && person.is_up() {
                soldiers[i] += 1.0;
                let home = world.bases[person.base.index()].at;
                let afield = home.distance(person.spot()) > 95.0;
                sides[i].afield += f32::from(u8::from(afield));
            }
            if person.is_soldier() && !armed[person.id.index()] {
                armed[person.id.index()] = true;
                sides[i].soldiers += 1;
                sides[i].raised += u32::from(person.parents.is_some());
            }
        }
        for (i, side) in sides.iter_mut().enumerate() {
            let tribe = &world.tribes[i];
            if (world.seconds() as u32).is_multiple_of(300) {
                side.folk.push(world.folk(tribe.id).count());
            }
            for took in side.took.iter_mut().filter(|t| t.lost.is_none()) {
                let has = |b: &dustline_sim::Base| !b.lost && b.tribe == tribe.id;
                let camps = world.bases.iter().filter(|b| has(b)).count();
                // Where it is matters less than that there is none but the first any more.
                if camps < 2 {
                    took.lost = Some(world.seconds());
                }
            }
            if let Some(home) = world.bases_of(tribe.id).next() {
                let held = world.hindrance(home.id);
                note(
                    &mut side.held,
                    &held.map_or("nothing".into(), |h| h.to_string()),
                );
            }
            if [600, 1200, 1800].contains(&(world.seconds() as u32)) {
                let stores = world.bases_of(tribe.id);
                side.scrap
                    .push(stores.map(|b| b.stock[Resource::Scrap]).sum());
            }
            if side.found.is_none() && world.view(tribe.id).camps().next().is_some() {
                side.found = Some(world.seconds());
            }
            let led = if i == 0 {
                Some(&mind)
            } else {
                tribe.mind.as_ref()
            };
            let now = led.map(aims).unwrap_or_default();
            out[i] = ["Raid", "Strike"]
                .map(|what| led.map(|mind| out_for(mind, what)).unwrap_or_default());
            side.raiding.0 += out[i][0].len() as f32 / 60.0;
            side.striking.0 += out[i][1].len() as f32 / 60.0;
            for what in &now {
                let count = |all: &[String]| all.iter().filter(|other| *other == what).count();
                if count(&now) > count(&before[i]) {
                    note(&mut side.sent, what);
                }
            }
            before[i] = now;
        }
    }
    let founders = world.setup.clone();
    let founders = World::new(&founders);
    for (i, side) in sides.iter_mut().enumerate() {
        let tribe = &world.tribes[i];
        let all = world.people.iter();
        let heirs: Vec<&Person> = all
            .filter(|p| p.origin == tribe.id && p.parents.is_some() && p.is_grown())
            .collect();
        let first: Vec<&Person> = founders.folk(tribe.id).collect();
        (side.founders, side.heirs) = (mean(&first, talent), mean(&heirs, talent));
        let off = |a: Attribute| move |p: &Person| p.attributes[a] - a.mean(p.sex);
        let moved = |a: Attribute| (mean(&heirs, off(a)) - mean(&first, off(a))).abs();
        if !heirs.is_empty() {
            side.drift = Attribute::ALL.map(moved).into_iter().fold(0.0, f32::max);
        }
        side.won = world.winner == Some(tribe.id);
        let own = || world.bases.iter().filter(|b| b.tribe == tribe.id);
        side.camps = own().count() as u32;
        side.lost_camps = own().filter(|b| b.lost).count() as u32;
        (side.born, side.left) = (tribe.born, tribe.left);
        side.taken_in = tribe.taken_in;
        side.ran = tribe.ran;
        side.dug = dustline_sim::building::SEAM - world.bases[i].seam;
        (side.saved, side.bled) = (tribe.saved, tribe.bled);
        side.nursed = heirs.iter().filter(|p| p.nursed > 4.0).count() as u32;
        side.gloom /= people[i].max(1.0);
        side.want /= people[i].max(1.0);
        side.idle /= grown[i].max(1.0);
        side.afield /= soldiers[i].max(1.0);
    }
    Played {
        plan: way.name.clone(),
        land: land.name().into(),
        level: match fog {
            FogOfWar::Off => format!("{}, clear day", level.name()),
            _ => level.name().into(),
        },
        seed,
        seconds: world.seconds(),
        embattled: minutes.len() as u32,
        first_blood,
        sides,
    }
}

/// A side of every match of a group, and the match.
type Group<'a> = Vec<(&'a Side, &'a Played)>;

fn describe(name: &str, group: &Group) {
    let n = group.len().max(1) as f32;
    let mean = |value: &dyn Fn(&Side) -> f32| group.iter().map(|(s, _)| value(s)).sum::<f32>() / n;
    let fallen = |of: &dyn Fn(&Side) -> Fallen| {
        let part = |part: &dyn Fn(Fallen) -> u32| mean(&|s| part(of(s)) as f32);
        format!(
            "{:.1}: {:.1}/{:.1}/{:.1}/{:.1}",
            part(&Fallen::all),
            part(&|f| f.home),
            part(&|f| f.abroad),
            part(&|f| f.site),
            part(&|f| f.way)
        )
    };
    let mut lengths: Vec<f32> = group.iter().map(|(_, g)| g.seconds / 60.0).collect();
    lengths.sort_by(f32::total_cmp);
    let mut aims: Vec<(String, u32)> = Vec::new();
    let mut ends: Vec<(String, u32)> = Vec::new();
    for (side, game) in group {
        for (what, count) in &side.sent {
            match aims.iter_mut().find(|(name, _)| name == what) {
                Some((_, all)) => *all += count,
                None => aims.push((what.clone(), *count)),
            }
        }
        for other in game.sides.iter().filter_map(|s| s.end.as_ref()) {
            note(&mut ends, other);
        }
    }
    aims.sort_by_key(|a| std::cmp::Reverse(a.1));
    ends.sort_by_key(|a| std::cmp::Reverse(a.1));
    let aims: Vec<String> = aims
        .iter()
        .map(|(what, count)| format!("{what} {:.1}", *count as f32 / n))
        .collect();
    let ends: Vec<String> = ends
        .iter()
        .map(|(how, count)| format!("{how} {count}"))
        .collect();
    let found: Vec<f32> = group.iter().filter_map(|(s, _)| s.found).collect();
    let scrap: Vec<String> = (0..3)
        .map(|i| {
            let there = group.iter().filter_map(|(s, _)| s.scrap.get(i));
            let there: Vec<f32> = there.copied().collect();
            format!(
                "{:.0}",
                there.iter().sum::<f32>() / there.len().max(1) as f32
            )
        })
        .collect();
    let rounds = group.iter().map(|(_, g)| g.embattled as f32).sum::<f32>() / n;
    println!(
        "| {name} | **{:.0}** ({}) | {:.0} ({:.0}–{:.0}) | {:.0} | {} | {} | {} | {} | {} | {:.0} ({:.1}), {:.0} ({:.1}) | {:.0} | {:.1}, {:.1} | {:.1} (−{:.1}, +{:.1}) | {:.1} ({:.1}) | {:.1}, {:.1} | {:.1} ({:.1}) | {:.1} of {:.1} | {:.1} | {:.0}/{:.0}/{:.0} | {} | {:.0}, {:.0} | {:.0} | {:.0} s | {:.0}, {:.0} ({:.0}) | {} |",
        100.0 * mean(&|s| f32::from(u8::from(s.won))),
        group.len(),
        lengths[lengths.len() / 2],
        lengths[lengths.len() / 10],
        lengths[lengths.len() * 9 / 10],
        rounds,
        fallen(&|s| s.fighters),
        fallen(&|s| s.others),
        fallen(&|s| s.haulers),
        fallen(&|s| s.guns),
        aims.join(", "),
        mean(&|s| s.raiding.0),
        mean(&|s| s.raiding.1 as f32),
        mean(&|s| s.striking.0),
        mean(&|s| s.striking.1 as f32),
        mean(&|s| s.delivered),
        mean(&|s| s.seized as f32),
        mean(&|s| s.caught as f32),
        mean(&|s| s.camps as f32),
        mean(&|s| s.lost_camps as f32),
        mean(&|s| s.taken_camps as f32),
        mean(&|s| s.taken_in as f32),
        mean(&|s| s.ran as f32),
        mean(&|s| s.saved as f32),
        mean(&|s| s.bled as f32),
        mean(&|s| s.born as f32),
        mean(&|s| s.nursed as f32),
        mean(&|s| s.raised as f32),
        mean(&|s| s.soldiers as f32),
        mean(&|s| s.left as f32),
        100.0 * mean(&|s| s.gloom),
        100.0 * mean(&|s| s.want),
        100.0 * mean(&|s| s.idle),
        scrap.join("/"),
        mean(&|s| s.built),
        mean(&|s| s.made),
        100.0 * mean(&|s| s.afield),
        found.iter().sum::<f32>() / found.len().max(1) as f32,
        100.0 * mean(&|s| s.founders),
        100.0 * mean(&|s| s.heirs),
        100.0 * mean(&|s| s.drift),
        ends.join(", "),
    );
}

/// What each `a+b` wins more or less than `a` on the same seeds, and how far chance alone moves that.
fn worth(games: &[&Played]) {
    let won = |plan: &str, seed: u64| {
        let game = games.iter().find(|g| g.plan == plan && g.seed == seed)?;
        Some(f32::from(u8::from(game.sides[0].won)))
    };
    let mut names: Vec<&str> = games.iter().map(|g| &*g.plan).collect();
    names.sort_unstable();
    names.dedup();
    println!(
        "\n| on the same seeds | matches | won more, in 100 | may be off by |\n|---|---|---|---|"
    );
    for name in names {
        // Against the same without the last thing, or without any if nobody played that.
        let Some((less, _)) = name.rsplit_once('+') else {
            continue;
        };
        let played = games.iter().any(|g| g.plan == less);
        let base = if played {
            less
        } else {
            name.split('+').next().unwrap_or(less)
        };
        let mine = games.iter().filter(|g| g.plan == name);
        let more: Vec<f32> = mine
            .filter_map(|g| Some(won(name, g.seed)? - won(base, g.seed)?))
            .collect();
        if more.is_empty() {
            continue;
        }
        let n = more.len() as f32;
        let mean = more.iter().sum::<f32>() / n;
        let spread = more.iter().map(|m| (m - mean) * (m - mean)).sum::<f32>() / n;
        let off = 1.96 * (spread / n).sqrt();
        println!(
            "| {name} | {n} | {:+.0} | {:.0} |",
            100.0 * mean,
            100.0 * off
        );
    }
    println!();
}

fn tables(files: &[String]) {
    let mut all: Vec<Played> = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(file).expect("a file of matches");
        all.extend(
            text.lines()
                .map(|line| serde_json::from_str(line).expect("a match")),
        );
    }
    let mut keys: Vec<(String, String, usize)> = Vec::new();
    let key = |game: &Played| (game.land.clone(), game.level.clone(), game.sides.len());
    for game in &all {
        if !keys.contains(&key(game)) {
            keys.push(key(game));
        }
    }
    for of in keys {
        let games: Vec<&Played> = all.iter().filter(|game| key(game) == of).collect();
        println!(
            "\n### {} land, against {} {}\n",
            of.0,
            of.2 - 1,
            of.1.to_lowercase()
        );
        println!("Fallen and lost: in all: at home/at an enemy's camp/at a site/on the way.\n");
        println!(
            "| plan | won % | minutes (80 % between) | minutes with shots | soldiers fallen | others fallen | haulers lost | guns lost | parties | minutes of a person on raids (fell), on strikes (fell) | hauled | vehicles, people caught out on the land | camps (lost, taken) | people taken in (ran away) | saved by medics, bled to death | born (raised by nurses) | soldiers born here | left | % of time low morale/in want/idle | scrap in store at 10/20/30 min | scrap built, made into vehicles | % of soldiers' time afield | camp found | best at their best trade: founders, heirs (attribute moved most) | ends |"
        );
        println!("|---|{}", "---|".repeat(24));
        let mut names: Vec<&str> = PLANS.iter().map(|plan| plan.name).collect();
        for game in &games {
            if !names.contains(&&*game.plan) {
                names.push(&game.plan);
            }
        }
        for name in names {
            let games = games.iter().filter(|game| game.plan == name);
            let group: Group = games.map(|game| (&game.sides[0], *game)).collect();
            if !group.is_empty() {
                describe(name, &group);
            }
        }
        let foes: Group = games
            .iter()
            .flat_map(|game| game.sides[1..].iter().map(move |s| (s, *game)))
            .collect();
        describe("*their enemies*", &foes);
        worth(&games);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|arg| arg == "table") {
        return tables(&args[1..]);
    }
    let mut on = Match {
        land: LandSize::Small,
        level: Difficulty::Normal,
        enemies: 1,
        fog: FogOfWar::Unknown,
    };
    let (mut range, mut chosen): (Vec<u64>, Vec<Way>) = (Vec::new(), Vec::new());
    for arg in &args {
        let named = |name: &str| arg.eq_ignore_ascii_case(name);
        let count = arg.strip_prefix('x').and_then(|n| n.parse().ok());
        if let Ok(seed) = arg.parse() {
            range.push(seed);
        } else if let Some(count) = count {
            on.enemies = count;
        } else if named("clear") {
            on.fog = FogOfWar::Off;
        } else if let Some(size) = LandSize::ALL.into_iter().find(|size| named(size.name())) {
            on.land = size;
        } else if let Some(skill) = Difficulty::ALL
            .into_iter()
            .find(|skill| named(skill.name()))
        {
            on.level = skill;
        } else {
            chosen.push(Way::named(arg));
        }
    }
    if chosen.is_empty() {
        chosen = PLANS.iter().map(Way::of).collect();
    }
    let number = |name: &str| {
        std::env::var(name)
            .ok()
            .and_then(|n| n.parse::<usize>().ok())
    };
    let first = range.first().copied().unwrap_or(1);
    let last = range.get(1).copied().unwrap_or(first);
    let games: Vec<(&Way, u64)> = (first..=last)
        .flat_map(|seed| chosen.iter().map(move |way| (way, seed)))
        .collect();
    let jobs = number("JOBS")
        .unwrap_or_else(|| std::thread::available_parallelism().map_or(4, Into::into));
    let next = AtomicUsize::new(0);
    let print = Mutex::new(());
    std::thread::scope(|scope| {
        for _ in 0..jobs {
            scope.spawn(|| {
                while let Some((way, seed)) = games.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let played = play(way, &on, *seed);
                    let line = serde_json::to_string(&played).expect("a line");
                    let _one = print.lock().expect("nobody panicked");
                    println!("{line}");
                }
            });
        }
    });
}
