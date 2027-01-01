//! Which people beats which, and how: every clan against every other, under the same script.
//!
//! `cargo run --release -p dustline-sim --example tribes -- [pairs|levels|crowd] [LAND] [SCRIPT] FIRST LAST`
//! plays the seeds FIRST to LAST and prints a line of JSON for each match:
//! * `pairs`: every two clans, both led by SCRIPT, each seed from both places;
//! * `levels`: each clan led by `steady`, or by `learning` if that is SCRIPT, against drawn enemies, easy, normal and hard;
//! * `crowd`: all five at once on the large land, each in every place.
//!
//! `… --example tribes -- table FILE…` sums such lines up as Markdown. SCRIPT is `easy`, `normal`
//! (the default), `hard` or `steady`. `JOBS` is how many matches run at once;
//! with `CLAN` only those are played whose first side is that clan.
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use dustline_sim::land::LandSize;
use dustline_sim::rival::{Doctrine, Mind};
use dustline_sim::{
    BuildingKind, Clan, Difficulty, Event, FogOfWar, Resource, Rival, Setup, TICKS_PER_SECOND,
    World,
};
use serde::{Deserialize, Serialize};

/// Matches that last longer count as undecided.
const LONGEST: f32 = 7200.0;
/// The minutes at which people are counted.
const COUNTED: [u32; 8] = [0, 5, 10, 15, 20, 30, 45, 60];

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Side {
    clan: Clan,
    script: String,
    won: bool,
    /// How and when it was defeated.
    end: Option<(String, f32)>,
    people: Vec<usize>,
    born: u32,
    joined: u32,
    dead: u32,
    left: u32,
    kills: u32,
    built: u32,
    own_built: u32,
    made: u32,
    own_made: u32,
    camps: u32,
    /// Seconds it had none of each good in any camp.
    without: [u32; 4],
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Played {
    kind: String,
    land: String,
    seed: u64,
    seconds: f32,
    sides: Vec<Side>,
}

struct Plan {
    kind: &'static str,
    setup: Setup,
    scripts: Vec<&'static str>,
}

fn doctrine(script: &str) -> Option<Doctrine> {
    Some(match script {
        "steady" => Doctrine::STEADY,
        "learning" => Doctrine::LEARNING,
        "easy" => Doctrine::of(Difficulty::Easy),
        "normal" => Doctrine::of(Difficulty::Normal),
        "hard" => Doctrine::of(Difficulty::Hard),
        _ => return None,
    })
}

fn play(plan: &Plan) -> Played {
    let mut world = World::new(&plan.setup);
    let mut sides: Vec<Side> = Vec::new();
    for (tribe, script) in world.tribes.iter_mut().zip(&plan.scripts) {
        tribe.mind = doctrine(script).map(Mind::new);
        sides.push(Side {
            clan: tribe.clan,
            script: (*script).into(),
            won: false,
            end: None,
            people: Vec::new(),
            born: 0,
            joined: 0,
            dead: 0,
            left: 0,
            kills: 0,
            built: 0,
            own_built: 0,
            made: 0,
            own_made: 0,
            camps: 1,
            without: [0; 4],
        });
    }
    let second = u64::from(TICKS_PER_SECOND);
    while !world.is_over() && world.seconds() < LONGEST {
        if world.tick.is_multiple_of(second) {
            let minute = (world.tick / second) as u32;
            for (i, side) in sides.iter_mut().enumerate() {
                let id = world.tribes[i].id;
                if COUNTED.iter().any(|m| m * 60 == minute) {
                    side.people.push(world.folk(id).count());
                }
                if world.tribes[i].defeat.is_none() {
                    for (good, without) in Resource::ALL.into_iter().zip(&mut side.without) {
                        let stock: f32 = world.bases_of(id).map(|b| b.stock[good]).sum();
                        *without += u32::from(stock < 1.0);
                    }
                }
            }
        }
        world.tick();
        for event in world.take_events() {
            match event {
                Event::Placed(id) => {
                    let building = &world.buildings[id.index()];
                    let side = &mut sides[building.tribe.index()];
                    if building.kind == BuildingKind::Camp {
                        side.camps += 1;
                    } else {
                        side.built += 1;
                        side.own_built += u32::from(building.kind.owner().is_some());
                    }
                }
                Event::Made(id) => {
                    let vehicle = &world.vehicles[id.index()];
                    let side = &mut sides[vehicle.tribe.index()];
                    side.made += 1;
                    side.own_made += u32::from(vehicle.kind.owner().is_some());
                }
                Event::Joined(id) => {
                    sides[world.people[id.index()].tribe.index()].joined += 1;
                }
                Event::Defeated { tribe, .. } => {
                    let how = world.tribes[tribe.index()].defeat;
                    let how = how.map_or(String::new(), |how| format!("{how:?}"));
                    sides[tribe.index()].end = Some((how, world.seconds()));
                }
                _ => {}
            }
        }
    }
    for (side, tribe) in sides.iter_mut().zip(&world.tribes) {
        side.won = world.winner == Some(tribe.id);
        side.camps = world.bases.iter().filter(|b| b.tribe == tribe.id).count() as u32;
        side.born = tribe.born;
        (side.dead, side.left, side.kills) = (tribe.dead, tribe.left, tribe.kills);
    }
    Played {
        kind: plan.kind.into(),
        land: plan.setup.land.name().into(),
        seed: plan.setup.seed,
        seconds: world.seconds(),
        sides,
    }
}

fn rival(clan: Option<Clan>, skill: Difficulty) -> Rival {
    Rival { clan, skill }
}

fn plans(kind: &str, land: LandSize, script: &'static str, seeds: &[u64]) -> Vec<Plan> {
    let mut plans = Vec::new();
    let mut add = |kind, seed, land, clan, rivals: Vec<Rival>, scripts| {
        plans.push(Plan {
            kind,
            setup: Setup {
                seed,
                land,
                clan,
                rivals,
                fog: FogOfWar::Unknown,
                outposts: true,
            },
            scripts,
        });
    };
    for seed in seeds.iter().copied() {
        match kind {
            "levels" => {
                let player = if script == "learning" {
                    script
                } else {
                    "steady"
                };
                for (i, clan) in Clan::ALL.into_iter().enumerate() {
                    // Every other clan in turn.
                    let other = Clan::ALL[(i + 1 + seed as usize % 4) % Clan::ALL.len()];
                    for skill in Difficulty::ALL {
                        let level = match skill {
                            Difficulty::Easy => "easy",
                            Difficulty::Normal => "normal",
                            Difficulty::Hard => "hard",
                        };
                        let rivals = vec![rival(Some(other), skill)];
                        add("levels", seed, land, clan, rivals, vec![player, level]);
                    }
                }
            }
            "crowd" => {
                for first in 0..Clan::ALL.len() {
                    let at = |i: usize| Clan::ALL[(first + i) % Clan::ALL.len()];
                    let others =
                        (1..Clan::ALL.len()).map(|i| rival(Some(at(i)), Difficulty::Normal));
                    let scripts = vec![script; Clan::ALL.len()];
                    add(
                        "crowd",
                        seed,
                        LandSize::Large,
                        at(0),
                        others.collect(),
                        scripts,
                    );
                }
            }
            _ => {
                for clan in Clan::ALL {
                    for other in Clan::ALL.into_iter().filter(|other| *other != clan) {
                        let rivals = vec![rival(Some(other), Difficulty::Normal)];
                        add("pairs", seed, land, clan, rivals, vec![script; 2]);
                    }
                }
            }
        }
    }
    plans
}

fn percent(part: f32, all: f32) -> String {
    if all == 0.0 {
        "–".into()
    } else {
        format!("{:.0}", 100.0 * part / all)
    }
}

/// The share of `clan`'s matches against `other` (or anybody) that it won, in percent.
fn against(played: &[&Played], clan: Clan, other: Option<Clan>) -> String {
    let (mut won, mut all) = (0.0, 0.0);
    for game in played {
        let Some(side) = game.sides.iter().find(|s| s.clan == clan) else {
            continue;
        };
        let met = |other| game.sides.iter().any(|s| s.clan == other);
        if other.is_none_or(met) {
            all += 1.0;
            won += f32::from(u8::from(side.won));
        }
    }
    percent(won, all)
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
    let mut groups: Vec<(String, String, String)> = Vec::new();
    let group = |game: &Played| {
        let script = game.sides[0].script.clone();
        (game.kind.clone(), game.land.clone(), script)
    };
    for game in &all {
        if !groups.contains(&group(game)) {
            groups.push(group(game));
        }
    }
    for key in groups {
        let games: Vec<&Played> = all.iter().filter(|game| group(game) == key).collect();
        let (kind, land, script) = &key;
        println!(
            "\n### {kind}, {land} land, led by {script}: {} matches\n",
            games.len()
        );
        if kind == "pairs" {
            let names: Vec<&str> = Clan::ALL.iter().map(|clan| clan.name()).collect();
            println!("| won % against | {} | all |", names.join(" | "));
            println!("|---|{}", "---:|".repeat(6));
            for clan in Clan::ALL {
                let cells = Clan::ALL.map(|other| match other == clan {
                    true => String::new(),
                    false => against(&games, clan, Some(other)),
                });
                let sum = against(&games, clan, None);
                println!("| {} | {} | **{sum}** |", clan.name(), cells.join(" | "));
            }
        } else if kind == "levels" {
            println!("| won % as | easy | normal | hard |\n|---|---:|---:|---:|");
            for clan in Clan::ALL {
                let cells = ["easy", "normal", "hard"].map(|level| {
                    let of = |g: &&&Played| g.sides[0].clan == clan && g.sides[1].script == level;
                    let games: Vec<&&Played> = games.iter().filter(of).collect();
                    let won = games.iter().filter(|g| g.sides[0].won).count();
                    percent(won as f32, games.len() as f32)
                });
                println!("| {} | {} |", clan.name(), cells.join(" | "));
            }
        } else {
            println!("| | won % |\n|---|---:|");
            for clan in Clan::ALL {
                println!("| {} | {} |", clan.name(), against(&games, clan, None));
            }
        }
        let undecided = games
            .iter()
            .filter(|g| !g.sides.iter().any(|s| s.won))
            .count();
        let mut lengths: Vec<f32> = games.iter().map(|g| g.seconds / 60.0).collect();
        lengths.sort_by(f32::total_cmp);
        println!(
            "\nMinutes: {:.0} in the middle, {:.0} at most; {undecided} undecided.\n",
            lengths[lengths.len() / 2],
            lengths[lengths.len() - 1],
        );
        println!(
            "| each match, on average | minutes | people at 0/5/10/15/20/30/45/60 | born | wanderers | dead | left | kills | buildings (own) | vehicles (own) | camps | minutes without water/food/fuel/scrap | how it lost |"
        );
        println!("|---|{}", "---|".repeat(12));
        for clan in Clan::ALL {
            let sides: Vec<(&Side, f32)> = games
                .iter()
                .flat_map(|g| {
                    // Whoever plays the levels is the player; the others are led otherwise.
                    let sides = if kind == "levels" {
                        &g.sides[..1]
                    } else {
                        &g.sides[..]
                    };
                    sides.iter().map(|s| (s, g.seconds))
                })
                .filter(|(side, _)| side.clan == clan)
                .collect();
            let n = sides.len().max(1) as f32;
            let mean =
                |value: &dyn Fn(&Side) -> f32| sides.iter().map(|(s, _)| value(s)).sum::<f32>() / n;
            let people: Vec<String> = (0..COUNTED.len())
                .map(|i| {
                    let there = sides.iter().filter_map(|(s, _)| s.people.get(i));
                    let there: Vec<usize> = there.copied().filter(|p| *p > 0).collect();
                    let sum = there.iter().sum::<usize>() as f32;
                    format!("{:.0}", sum / there.len().max(1) as f32)
                })
                .collect();
            let without: Vec<String> = (0..4)
                .map(|i| format!("{:.1}", mean(&|s| s.without[i] as f32 / 60.0)))
                .collect();
            let mut ends: Vec<(usize, &str)> = Vec::new();
            for (how, _) in sides.iter().filter_map(|(s, _)| s.end.as_ref()) {
                match ends.iter_mut().find(|(_, name)| name == how) {
                    Some((count, _)) => *count += 1,
                    None => ends.push((1, how)),
                }
            }
            ends.sort_by(|a, b| b.cmp(a));
            let ends: Vec<String> = ends.iter().map(|(n, how)| format!("{how} {n}")).collect();
            println!(
                "| {} | {:.0} | {} | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} ({:.1}) | {:.1} ({:.1}) | {:.1} | {} | {} |",
                clan.name(),
                sides.iter().map(|(_, seconds)| seconds / 60.0).sum::<f32>() / n,
                people.join("/"),
                mean(&|s| s.born as f32),
                mean(&|s| s.joined as f32),
                mean(&|s| s.dead as f32),
                mean(&|s| s.left as f32),
                mean(&|s| s.kills as f32),
                mean(&|s| s.built as f32),
                mean(&|s| s.own_built as f32),
                mean(&|s| s.made as f32),
                mean(&|s| s.own_made as f32),
                mean(&|s| s.camps as f32),
                without.join("/"),
                ends.join(", "),
            );
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|arg| arg == "table") {
        return tables(&args[1..]);
    }
    let (mut kind, mut land, mut script) = ("pairs", LandSize::Small, "normal");
    let mut range = Vec::new();
    for arg in &args {
        if let Ok(seed) = arg.parse::<u64>() {
            range.push(seed);
        } else if let Some(size) = LandSize::ALL
            .into_iter()
            .find(|size| size.name().eq_ignore_ascii_case(arg))
        {
            land = size;
        } else if let Some(name) = ["pairs", "levels", "crowd"].into_iter().find(|n| n == arg) {
            kind = name;
        } else {
            let scripts = ["easy", "normal", "hard", "steady", "learning"];
            script = scripts
                .into_iter()
                .find(|name| name == arg)
                .unwrap_or_else(|| panic!("what is {arg}?"));
        }
    }
    let first = range.first().copied().unwrap_or(1);
    let seeds: Vec<u64> = (first..=range.get(1).copied().unwrap_or(first)).collect();
    let mut plans = plans(kind, land, script, &seeds);
    if let Ok(only) = std::env::var("CLAN") {
        plans.retain(|plan| plan.setup.clan.name().eq_ignore_ascii_case(&only));
    }
    let jobs = std::env::var("JOBS")
        .ok()
        .and_then(|jobs| jobs.parse().ok());
    let jobs = jobs.unwrap_or_else(|| std::thread::available_parallelism().map_or(4, Into::into));
    let next = AtomicUsize::new(0);
    let print = Mutex::new(());
    std::thread::scope(|scope| {
        for _ in 0..jobs {
            scope.spawn(|| {
                while let Some(plan) = plans.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let line = serde_json::to_string(&play(plan)).expect("a line");
                    let _one = print.lock().expect("nobody panicked");
                    println!("{line}");
                }
            });
        }
    });
}
