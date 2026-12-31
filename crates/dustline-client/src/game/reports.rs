//! News for the player from what happens in the match, and how fast the stores fill or empty.

use super::US;
use crate::hud::News;
use crate::words;
use dustline_sim::people::{Cause, Fate};
use dustline_sim::world::Defeat;
use dustline_sim::{
    BaseId, Event, FogOfWar, Known, Order, Person, Profession, Resource, Sex, TICKS_PER_SECOND,
    Target, TribeId, VehicleKind, World,
};
use render_engine::glam::Vec2;

/// Ticks between two looks at the store, and how many are kept.
const LOOK_EVERY: u64 = 2 * TICKS_PER_SECOND as u64;
const LOOKS: usize = 16;
/// A store that loses more than this between two looks paid for something.
const PAID: f32 = 9.0;
/// So many shots make a fight worth telling of, once in so many seconds.
const CLASH: f32 = 14.0;
const CLASH_EVERY: f32 = 70.0;
/// How near the enemy's soldiers are when it is worth an alarm, and seconds between alarms.
const CLOSE: f32 = 58.0;
const ALARM_EVERY: f32 = 25.0;

#[derive(Default)]
pub struct Reports {
    news: Vec<News>,
    /// What the shown base had, the newest last.
    looks: Vec<[f32; 4]>,
    base: Option<BaseId>,
    alarmed: Option<f32>,
    /// How many of beaten tribes came.
    taken: u32,
    /// The camps and the sites that were found.
    camps: Vec<BaseId>,
    sites: Vec<u32>,
    /// The tribes whose people are known.
    met: Vec<TribeId>,
    /// Fights between two other tribes.
    clashes: Vec<Clash>,
}

/// Two tribes shooting at each other, neither of them the player's.
struct Clash {
    between: (TribeId, TribeId),
    /// Shots that count, fewer with every second.
    heat: f32,
    told: Option<f32>,
}

/// Whether the player's tribe sees or hears of `event`.
pub fn is_noticed(world: &World, event: &Event) -> bool {
    let known = |at: Vec2| world.known(US, at) == Known::Now;
    let person = |id: dustline_sim::PersonId| {
        let person = &world.people[id.index()];
        person.tribe == US || known(person.spot())
    };
    let building = |id: dustline_sim::BuildingId| {
        let building = &world.buildings[id.index()];
        building.tribe == US || known(building.at)
    };
    let vehicle = |id: dustline_sim::VehicleId| {
        let vehicle = &world.vehicles[id.index()];
        vehicle.tribe == US || known(vehicle.spot())
    };
    match *event {
        Event::Shot {
            from,
            to,
            by,
            against,
            ..
        } => by == US || against == US || [from, to].iter().any(|at| known(Vec2::new(at.x, at.z))),
        Event::Down(id)
        | Event::Died(id)
        | Event::Saved { person: id, .. }
        | Event::Left(id)
        | Event::Joined(id)
        | Event::Born(id)
        | Event::HardBirth(id)
        | Event::Stillborn(id)
        | Event::Miscarried(id)
        | Event::Grown(id)
        | Event::Trained(id) => person(id),
        Event::TakenIn { person: id, by } => by == US || person(id),
        Event::Ran { person: id, from } => from == US || person(id),
        Event::Caught { target, of, by } => {
            let at = world.target_spot(target);
            of == US || by == US || at.is_some_and(known)
        }
        Event::Placed(id) | Event::Finished(id) => building(id),
        Event::Made(id) | Event::Delivered(id) | Event::RouteEnded(id) => vehicle(id),
        Event::Destroyed(Target::Person(id)) => person(id),
        Event::Destroyed(Target::Vehicle(id)) => vehicle(id),
        Event::Destroyed(Target::Building(id)) => building(id),
        Event::Dry(id) => known(world.deposits[id.index()].at),
        Event::Burnt(id) => {
            let base = &world.bases[id.index()];
            base.tribe == US || known(base.at)
        }
        Event::Founded(id) => {
            let base = &world.bases[id.index()];
            base.tribe == US || known(base.at)
        }
        // The word of these goes round.
        Event::DryAir | Event::Defeated { .. } | Event::Yielded { .. } => true,
    }
}

impl Reports {
    pub fn news(&self) -> &[News] {
        &self.news
    }

    /// The change of every good in a minute, from the last half: what comes in and is used up,
    /// without what was paid at once for a building or a training.
    pub fn trend(&self) -> [f32; 4] {
        if self.looks.len() < 6 {
            return [0.0; 4];
        }
        let seconds = (self.looks.len() - 1) as f32 * 2.0;
        std::array::from_fn(|i| {
            let steps = self.looks.windows(2).map(|two| two[1][i] - two[0][i]);
            steps.filter(|step| *step > -PAID).sum::<f32>() * 60.0 / seconds
        })
    }

    /// Lets the news grow old.
    pub fn pass(&mut self, seconds: f32) {
        for news in &mut self.news {
            news.age += seconds;
        }
        self.news.retain(|news| news.age < 20.0);
    }

    fn say(&mut self, text: String, bad: bool, at: Option<Vec2>) {
        // The same again only makes it new.
        self.news.retain(|news| news.text != text);
        self.news.push(News {
            text,
            bad,
            age: 0.0,
            at,
        });
        if self.news.len() > 12 {
            self.news.remove(0);
        }
    }

    /// Reads a tick; whether the enemy has just been seen.
    pub fn tick(&mut self, world: &World, events: &[Event], base: BaseId) -> bool {
        if self.base != Some(base) {
            self.base = Some(base);
            self.looks.clear();
        }
        if world.tick.is_multiple_of(LOOK_EVERY) {
            let stock = world.bases[base.index()].stock;
            self.looks.push(Resource::ALL.map(|good| stock[good]));
            if self.looks.len() > LOOKS {
                self.looks.remove(0);
            }
        }
        for event in events {
            self.hear(world, *event);
        }
        if !world.tick.is_multiple_of(u64::from(TICKS_PER_SECOND)) {
            return false;
        }
        for clash in &mut self.clashes {
            clash.heat *= 0.9;
        }
        self.discover(world);
        self.watch(world)
    }

    /// Tells of camps and sites that were not known before.
    fn discover(&mut self, world: &World) {
        let first = self.sites.is_empty() && self.camps.is_empty() && world.seconds() < 3.0;
        if first {
            let text = format!("Only we have it. {}", world.clan(US).lore().only);
            self.say(text, false, None);
        }
        for tribe in world.rivals_of(US) {
            if let Some(clan) = world.view(US).clan(tribe)
                && !self.met.contains(&tribe)
            {
                self.met.push(tribe);
                if world.setup.fog != FogOfWar::Off {
                    let text = format!("We met the {}. {}", clan.name(), clan.lore().fights);
                    self.say(text, true, None);
                }
            }
        }
        for camp in world.view(US).camps() {
            if !self.camps.contains(&camp.base) {
                self.camps.push(camp.base);
                if world.setup.fog != FogOfWar::Off {
                    let place = words::beside(world, camp.at);
                    let text = format!(
                        "We found the camp of the {} {place}",
                        words::people(world, US, camp.tribe)
                    );
                    self.say(text, true, Some(camp.at));
                }
            }
        }
        for site in 0..world.sites.len() as u32 {
            if !self.sites.contains(&site) && world.view(US).has_found(site) {
                self.sites.push(site);
                if !first && world.sites[site as usize].is_contested() {
                    let text = format!("We found {}", words::site(world, site));
                    self.say(text, false, Some(world.sites[site as usize].at));
                }
            }
        }
    }

    fn hear(&mut self, world: &World, event: Event) {
        let person = |id: dustline_sim::PersonId| {
            let person = &world.people[id.index()];
            (person.tribe == US).then_some(person)
        };
        match event {
            Event::Down(id) => {
                if let Some(person) = person(id) {
                    let text = format!("{} is bleeding to death", person.name);
                    self.say(text, true, Some(person.spot()));
                }
            }
            Event::Died(id) => {
                if let Some(person) = person(id) {
                    let how = match person.fate {
                        Fate::Dead(cause) => words::cause(cause),
                        _ => "died",
                    };
                    let alone = person.fate == Fate::Dead(Cause::Wounds)
                        && person.down.is_some_and(|left| left < 1.0);
                    let alone = if alone {
                        words::unattended(world, person)
                    } else {
                        ""
                    };
                    let text = format!("{} {how}{alone}", person.name);
                    self.say(text, true, Some(person.spot()));
                }
            }
            Event::Saved { person: id, by } => {
                if let Some(person) = person(id) {
                    let medic = &world.people[by.index()].name;
                    let fit = if person.is_wounded() {
                        ""
                    } else {
                        ", who is back on their feet"
                    };
                    let text = format!("{medic} saved {}{fit}", person.name);
                    self.say(text, false, Some(person.spot()));
                }
            }
            Event::Left(id) => {
                if let Some(person) = person(id) {
                    let text = format!("{} has had enough and leaves the tribe", person.name);
                    self.say(text, true, Some(person.spot()));
                }
            }
            Event::Born(id) => {
                if let Some(child) = person(id) {
                    let what = match child.sex {
                        Sex::Woman => "a girl",
                        Sex::Man => "a boy",
                    };
                    let mother = child
                        .parents
                        .map_or("", |[mother, _]| world.people[mother.index()].name.as_str());
                    let first = child.name.split(' ').next().unwrap_or("");
                    let text = format!("{mother} has {what}, {first}");
                    self.say(text, false, Some(child.spot()));
                }
            }
            Event::HardBirth(id) => {
                if let Some(mother) = person(id) {
                    let text = format!("{} bleeds after a hard birth", mother.name);
                    self.say(text, true, Some(mother.spot()));
                }
            }
            Event::Stillborn(id) | Event::Miscarried(id) => {
                if let Some(mother) = person(id) {
                    let text = format!("{} lost her child", mother.name);
                    self.say(text, true, Some(mother.spot()));
                }
            }
            Event::Grown(id) => {
                if let Some(person) = person(id) {
                    let best = words::callings(person, None);
                    let raised = if person.is_nursed() {
                        ", raised by a nurse"
                    } else {
                        ""
                    };
                    let text = format!("{} is grown up{raised}: {best}", person.name);
                    self.say(text, false, Some(person.spot()));
                }
            }
            Event::TakenIn { person: id, by } => {
                if by == US {
                    self.taken += 1;
                    let from = world.people[id.index()].spot();
                    let text = match self.taken {
                        1 => "One of the beaten is taken in".to_owned(),
                        n => format!("{n} of the beaten are taken in"),
                    };
                    self.news.retain(|news| !news.text.ends_with("taken in"));
                    self.say(text, false, Some(from));
                }
            }
            Event::Ran { person: id, from } => {
                let person = &world.people[id.index()];
                let to = person.tribe;
                let text = if from == US {
                    let name = words::people(world, US, to);
                    let whither = match to {
                        US => "into the wasteland".to_owned(),
                        _ if to == person.origin => {
                            format!("back to the {name}, told them of us and bears arms now")
                        }
                        _ => format!("to the {name}, told them of us and bears arms now"),
                    };
                    format!("{} ran away from us, {whither}", person.name)
                } else if to == US {
                    let from = words::people(world, US, from);
                    let back = if person.origin == US {
                        "is back"
                    } else {
                        "came to us"
                    };
                    format!("{} got away from the {from} and {back}", person.name)
                } else {
                    return;
                };
                self.say(text, from == US, Some(person.spot()));
            }
            Event::Caught { target, of, by } => {
                let name = |tribe| words::people(world, US, tribe);
                let what = match target {
                    Target::Person(id) => world.people[id.index()].name.clone(),
                    Target::Vehicle(id) => {
                        let kind = world.vehicles[id.index()].kind.build().name;
                        format!("the {}", kind.to_lowercase())
                    }
                    Target::Building(_) => return,
                };
                let text = if by == US {
                    self.news.retain(|news| !news.text.ends_with("taken in"));
                    format!("We caught {what} of the {}", name(of))
                } else if of == US {
                    format!("The {} caught {what} of ours out on the land", name(by))
                } else {
                    return;
                };
                self.say(text, of == US, world.target_spot(target));
            }
            Event::Yielded { base, of, people } => {
                let base = &world.bases[base.index()];
                let name = |tribe| words::people(world, US, tribe);
                let text = if base.tribe == US {
                    self.news.retain(|news| !news.text.ends_with("taken in"));
                    format!(
                        "A camp of the {} is ours now, and {people} people with it",
                        name(of)
                    )
                } else if of == US {
                    format!(
                        "The {} took our camp and {people} of us: win it back",
                        name(base.tribe)
                    )
                } else {
                    format!("The {} took a camp of the {}", name(base.tribe), name(of))
                };
                self.say(text, of == US, Some(base.at));
            }
            Event::Burnt(id) => {
                let base = &world.bases[id.index()];
                let whose = match base.tribe {
                    US => "We burnt the camp and carry home what we can".to_owned(),
                    of => format!(
                        "The {} burnt a camp of theirs",
                        words::people(world, US, of)
                    ),
                };
                self.say(whose, false, Some(base.at));
            }
            Event::Joined(id) => {
                if let Some(person) = person(id) {
                    let text = format!("{}, a wanderer, joins the tribe", person.name);
                    self.say(text, false, Some(person.spot()));
                }
            }
            Event::Trained(id) => {
                if let Some(person) = person(id) {
                    let trade = person.profession.name().to_lowercase();
                    let text = format!("{} is a {trade} now", person.name);
                    self.say(text, false, Some(person.spot()));
                }
            }
            Event::Finished(id) => {
                let building = &world.buildings[id.index()];
                if building.tribe == US {
                    let text = format!("{} finished", building.kind.spec().name);
                    self.say(text, false, Some(building.at));
                }
            }
            Event::Made(id) => {
                let vehicle = &world.vehicles[id.index()];
                if vehicle.tribe == US {
                    let text = format!("A new {}", vehicle.kind.build().name.to_lowercase());
                    self.say(text, false, Some(vehicle.spot()));
                }
            }
            Event::RouteEnded(id) => {
                let vehicle = &world.vehicles[id.index()];
                if vehicle.tribe == US {
                    let text = "A truck has nothing left to haul".to_owned();
                    self.say(text, true, Some(vehicle.spot()));
                }
            }
            Event::Dry(id) => {
                let deposit = &world.deposits[id.index()];
                let ours = world
                    .bases_of(US)
                    .any(|b| b.at.distance(deposit.at) < dustline_sim::world::CARRY_REACH);
                let more = world
                    .deposits
                    .iter()
                    .any(|d| d.site == deposit.site && d.good == deposit.good && d.amount > 0.0);
                if ours && deposit.site.is_some() && !more {
                    let good = deposit.good.name().to_lowercase();
                    let text = format!("The {good} near the base is used up");
                    self.say(text, true, Some(deposit.at));
                }
            }
            Event::Destroyed(target) => {
                let (tribe, what, at) = match target {
                    Target::Building(id) => {
                        let building = &world.buildings[id.index()];
                        (building.tribe, building.kind.spec().name, building.at)
                    }
                    Target::Vehicle(id) => {
                        let vehicle = &world.vehicles[id.index()];
                        (vehicle.tribe, vehicle.kind.build().name, vehicle.spot())
                    }
                    Target::Person(_) => return,
                };
                let what = what.to_lowercase();
                let text = if tribe == US {
                    format!("Our {what} is destroyed")
                } else {
                    format!("The {} lose a {what}", words::people(world, US, tribe))
                };
                self.say(text, tribe == US, Some(at));
            }
            Event::Founded(id) => {
                let base = &world.bases[id.index()];
                // Another's is news when somebody sees it.
                if base.tribe == US {
                    let text = "A new base: send people to live there".to_owned();
                    self.say(text, false, Some(base.at));
                }
            }
            Event::Shot {
                to, by, against, ..
            } => self.shot(world, by, against, Vec2::new(to.x, to.z)),
            Event::Defeated { tribe, by } => {
                let how = match world.tribes[tribe.index()].defeat {
                    Some(Defeat::Conquered) => "are conquered",
                    Some(Defeat::Deserted) => "have nobody left",
                    Some(Defeat::Childless) => "have no future and give up",
                    _ => "are beaten",
                };
                let by = by.filter(|by| *by != tribe);
                let by = by.map_or(String::new(), |by| {
                    format!(", by the hand of the {}", words::people(world, US, by))
                });
                let left = world.tribes.iter().filter(|t| t.defeat.is_none()).count();
                let left = if left > 1 {
                    format!(": {left} tribes are left")
                } else {
                    String::new()
                };
                let at = world.bases.iter().find(|b| b.tribe == tribe).map(|b| b.at);
                let text = format!("The {} {how}{by}{left}", words::people(world, US, tribe));
                self.say(text, tribe == US, at);
            }
            Event::DryAir => {
                let text =
                    "The air grows dry: condensers draw less, and fewer dare to have children"
                        .to_owned();
                self.say(text, true, None);
            }
            Event::Placed(_) | Event::Delivered(_) => {}
        }
    }

    fn shot(&mut self, world: &World, by: TribeId, against: TribeId, at: Vec2) {
        if by == US || against == US || by == against {
            return;
        }
        let between = (by.min(against), by.max(against));
        let known = self.clashes.iter().position(|c| c.between == between);
        let known = known.unwrap_or_else(|| {
            self.clashes.push(Clash {
                between,
                heat: 0.0,
                told: None,
            });
            self.clashes.len() - 1
        });
        let now = world.seconds();
        let clash = &mut self.clashes[known];
        clash.heat += 1.0;
        let silent = clash.told.is_none_or(|last| now - last > CLASH_EVERY);
        if clash.heat > CLASH && silent {
            clash.told = Some(now);
            let (a, b) = between;
            let place = words::whereabouts(world, US, at);
            let [a, b] = [a, b].map(|tribe| words::people(world, US, tribe));
            let text = format!("The {a} and the {b} fight {place}");
            self.say(text, false, Some(at));
        }
    }

    /// Looks for enemies near the camps and the vehicles.
    fn watch(&mut self, world: &World) -> bool {
        let now = world.seconds();
        if self.alarmed.is_some_and(|last| now - last < ALARM_EVERY) {
            return false;
        }
        let armed = |at: Vec2, reach: f32| {
            let mut foes = world
                .people
                .iter()
                .filter(|p| world.is_hostile(US, p.tribe))
                .filter(|p| world.sees(US, Target::Person(p.id)));
            foes.find(|p| p.is_soldier() && p.is_up() && p.spot().distance(at) < reach)
                .map(|p| p.tribe)
        };
        let camp = world
            .bases_of(US)
            .find_map(|base| Some((armed(base.at, CLOSE)?, "come to", "our camp", base.at)));
        let vehicle = || {
            let mut driven = world.vehicles_of(US).filter(|v| v.driver.is_some());
            driven.find_map(|v| {
                let what = match v.kind {
                    VehicleKind::Truck => "our truck",
                    VehicleKind::Wain => "our wain",
                    _ => "our gun",
                };
                Some((armed(v.spot(), 40.0)?, "are at", what, v.spot()))
            })
        };
        // Whoever is out alone, and who guards a place.
        let people = || {
            let far = |p: &&Person| p.is_up() && p.is_outside() && !world.is_at_home(US, p.spot());
            let mut out = world.folk(US).filter(far);
            out.find_map(|p| {
                let what = match (p.order, p.profession) {
                    (Some(Order::Guard { .. }), _) => "our guards",
                    (Some(_), _) | (_, Profession::Scout) => return None,
                    (_, trade) if trade.is_armed() => return None,
                    _ => "our people",
                };
                Some((armed(p.spot(), 34.0)?, "are at", what, p.spot()))
            })
        };
        let Some((tribe, come, what, at)) = camp.or_else(vehicle).or_else(people) else {
            return false;
        };
        self.alarmed = Some(now);
        let place = match what {
            "our camp" => String::new(),
            _ => format!(" {}", words::whereabouts(world, US, at)),
        };
        let mercy = if world.view(US).quarter(tribe) == Some(false) {
            ", and spare nobody"
        } else {
            ""
        };
        let name = words::people(world, US, tribe);
        self.say(
            format!("The {name} {come} {what}{place}{mercy}"),
            true,
            Some(at),
        );
        true
    }
}
