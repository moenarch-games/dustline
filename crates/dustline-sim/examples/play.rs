//! Plays whole matches and prints how they go:
//! `cargo run --release -p dustline-sim --example play -- [PLAYER] [CLAN…] [LAND] [SKILL…] SEED…`.
//!
//! PLAYER leads the first tribe: `steady` (a careful scripted player, the default), `learning` (one
//! who is new to it), `expand`, `idle` (nobody), or `led-easy`, `led-normal`, `led-hard` as the
//! simulation leads tribes. The first CLAN (`lanternfolk`, `rustmarch`, `saltwalkers`, `thornwell`,
//! `kestrels`) is the player's, the others those of the enemies in turn; who is not named is drawn.
//! LAND is `small`, `medium` or `large`, and each SKILL (`easy`, `normal`,
//! `hard`) is one enemy; by default it is one ordinary enemy on the small land. With `QUIET=1` only
//! a line for each match is printed. `FOG=off` and `FOG=mapped` play with less fog.
use dustline_sim::land::LandSize;
use dustline_sim::rival::{Doctrine, Mind};
use dustline_sim::{
    BuildingKind, Clan, Difficulty, Event, FogOfWar, Profession, Resource, Rival, Setup,
    TICKS_PER_SECOND, TribeId, World,
};

fn line(world: &World, tribe: TribeId) -> String {
    let count = |trade| world.folk(tribe).filter(|p| p.profession == trade).count();
    let trades: Vec<String> = Profession::ALL
        .iter()
        .map(|t| format!("{}{}", &t.name()[..2], count(*t)))
        .collect();
    let people = world.folk(tribe).count();
    let mean = |need: fn(&dustline_sim::Person) -> f32| {
        world.folk(tribe).map(need).sum::<f32>() / people.max(1) as f32
    };
    let mut stock = String::new();
    for base in world.bases_of(tribe) {
        for good in Resource::ALL {
            stock += &format!("{}{:.0} ", &good.name()[..2], base.stock[good]);
        }
    }
    let ready = world
        .bases_of(tribe)
        .flat_map(|b| world.buildings_of(b.id))
        .filter(|b| b.is_ready() && b.kind != BuildingKind::Camp)
        .count();
    let info = &world.tribes[tribe.index()];
    let census = world.census(tribe);
    format!(
        "{people:3}p {}w {}m {}c {}e born {} {} | mood {:.2} hun {:.2} thi {:.2} | {stock}| {ready}b {}v dead {} left {} kills {}",
        census.women,
        census.men,
        census.children(),
        census.expecting,
        info.born,
        trades.join(" "),
        mean(|p| p.morale),
        mean(|p| p.hunger),
        mean(|p| p.thirst),
        world.vehicles_of(tribe).count(),
        info.dead,
        info.left,
        info.kills
    )
}

fn main() {
    let mut player = Some(Doctrine::STEADY);
    let mut land = LandSize::Small;
    let mut skills = Vec::new();
    let mut clans = Vec::new();
    let mut seeds = Vec::new();
    for arg in std::env::args().skip(1) {
        let named = |name: &str| arg.eq_ignore_ascii_case(name);
        if let Ok(seed) = arg.parse::<u64>() {
            seeds.push(seed);
        } else if let Some(size) = LandSize::ALL.into_iter().find(|size| named(size.name())) {
            land = size;
        } else if let Some(skill) = Difficulty::ALL.into_iter().find(|s| named(s.name())) {
            skills.push(skill);
        } else if let Some(clan) = Clan::ALL.into_iter().find(|c| named(c.name())) {
            clans.push(clan);
        } else {
            player = match arg.as_str() {
                "steady" => Some(Doctrine::STEADY),
                "learning" => Some(Doctrine::LEARNING),
                "expand" => Some(Doctrine {
                    expands: Some(200.0),
                    ..Doctrine::STEADY
                }),
                "idle" => None,
                "led-easy" => Some(Doctrine::of(Difficulty::Easy)),
                "led-normal" => Some(Doctrine::of(Difficulty::Normal)),
                "led-hard" => Some(Doctrine::of(Difficulty::Hard)),
                other => panic!("what is {other}?"),
            };
        }
    }
    let quiet = std::env::var("QUIET").is_ok();
    let fog = match std::env::var("FOG").as_deref() {
        Ok("off") => FogOfWar::Off,
        Ok("mapped") => FogOfWar::Mapped,
        _ => FogOfWar::Unknown,
    };
    let enemies = skills.len().max(clans.len().saturating_sub(1)).max(1);
    let rivals: Vec<Rival> = (0..enemies)
        .map(|i| Rival {
            clan: clans.get(i + 1).copied(),
            skill: skills.get(i).copied().unwrap_or(Difficulty::Normal),
        })
        .collect();
    for seed in seeds {
        let setup = Setup {
            seed,
            land,
            clan: clans.first().copied().unwrap_or(Clan::Lanternfolk),
            rivals: rivals.clone(),
            fog,
            outposts: true,
        };
        let mut world = World::new(&setup.fitted());
        world.tribes[0].mind = player.map(Mind::new);
        let clans: Vec<Clan> = world.tribes.iter().map(|tribe| tribe.clan).collect();
        let name = |tribe: TribeId| clans[tribe.index()].name();
        let tribes = || (0..=rivals.len().max(1)).map(|i| TribeId(i as u32));
        let start = std::time::Instant::now();
        // Who shot at whom, how often.
        let mut shots = vec![vec![0_u32; world.tribes.len()]; world.tribes.len()];
        let mut ends = Vec::new();
        // When each tribe first saw an enemy's camp.
        let mut found = vec![None; world.tribes.len()];
        let mut most = 0;
        while !world.is_over() && world.tick < u64::from(TICKS_PER_SECOND) * 5400 {
            if world.tick.is_multiple_of(u64::from(TICKS_PER_SECOND) * 60) {
                most = most.max(world.people.iter().filter(|p| p.is_here()).count());
                if !quiet {
                    println!("{:4.0}s", world.seconds());
                    for tribe in tribes() {
                        println!("  {:12} {}", name(tribe), line(&world, tribe));
                    }
                }
            }
            world.tick();
            for tribe in tribes() {
                if found[tribe.index()].is_none() && world.view(tribe).camps().next().is_some() {
                    found[tribe.index()] = Some(world.seconds() as u32);
                }
            }
            for event in world.take_events() {
                match event {
                    Event::Shot { by, against, .. } => shots[by.index()][against.index()] += 1,
                    Event::Defeated { tribe, by } => ends.push(format!(
                        "{} at {:.0} s ({:?}{})",
                        name(tribe),
                        world.seconds(),
                        world.tribes[tribe.index()].defeat.unwrap(),
                        by.map_or(String::new(), |by| format!(" by {}", name(by)))
                    )),
                    _ => {}
                }
            }
        }
        let people: Vec<String> = tribes()
            .map(|tribe| {
                let (census, info) = (world.census(tribe), &world.tribes[tribe.index()]);
                format!(
                    "{} {}w {}m {}c, {} born, {} taken in, {} dead, {} left",
                    name(tribe),
                    census.women,
                    census.men,
                    census.children(),
                    info.born,
                    info.taken_in,
                    info.dead,
                    info.left
                )
            })
            .collect();
        println!(
            "seed {seed}: {} after {:.0} s, at most {most} people, {:.2} ms a tick; out: {}; people: {}; enemy found at {found:?}; {:.0} % humid; shots {shots:?}",
            world.winner.map_or("nobody won", name),
            world.seconds(),
            start.elapsed().as_secs_f64() * 1000.0 / world.tick as f64,
            ends.join(", "),
            people.join("; "),
            100.0 * world.humidity(),
        );
        if !quiet {
            for tribe in tribes() {
                println!("  {:12} {}", name(tribe), line(&world, tribe));
            }
        }
    }
}
