//! Plays whole matches and prints how they go:
//! `cargo run --release -p dustline-sim --example play -- [idle|steady|expand] SEED…`.
//! The first tribe does nothing, or is led by a careful scripted player.
use dustline_sim::rival::{Doctrine, Mind};
use dustline_sim::{BuildingKind, Profession, Resource, TICKS_PER_SECOND, TribeId, World};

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
    format!(
        "{people:3}p {} | mood {:.2} hun {:.2} thi {:.2} | {stock}| {ready}b {}v dead {} left {} kills {}",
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
    let mut args = std::env::args().skip(1).peekable();
    let doctrine = match args.peek().map(String::as_str) {
        Some("idle") => None,
        Some("expand") => Some(Doctrine {
            expands: Some(200.0),
            ..Doctrine::STEADY
        }),
        _ => Some(Doctrine::STEADY),
    };
    let quiet = std::env::var("QUIET").is_ok();
    for seed in args.filter_map(|seed| seed.parse::<u64>().ok()) {
        let mut world = World::new(seed);
        world.tribes[0].mind = doctrine.map(Mind::new);
        let start = std::time::Instant::now();
        while !world.is_over() && world.tick < u64::from(TICKS_PER_SECOND) * 3600 {
            if !quiet && world.tick.is_multiple_of(u64::from(TICKS_PER_SECOND) * 60) {
                println!("{:4.0}s A {}", world.seconds(), line(&world, TribeId(0)));
                println!("      B {}", line(&world, TribeId(1)));
            }
            world.tick();
        }
        println!(
            "seed {seed}: {:?} after {:.0} s, {:?} {:?}, {:.3} ms a tick",
            world.winner.map(|w| w.0),
            world.seconds(),
            world.tribes[0].defeat,
            world.tribes[1].defeat,
            start.elapsed().as_secs_f64() * 1000.0 / world.tick as f64
        );
        println!(
            "  A {}\n  B {}",
            line(&world, TribeId(0)),
            line(&world, TribeId(1))
        );
    }
}
