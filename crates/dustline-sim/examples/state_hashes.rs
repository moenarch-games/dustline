//! Prints hashes that a native and a `wasm32` build must agree on (`scripts/cross-build-hashes.sh`):
//! lands of every size, then a match between two led tribes and one between five, twice a second.
use dustline_sim::hash::Hasher;
use dustline_sim::land::{Land, LandSize};
use dustline_sim::rival::{Doctrine, Mind};
use dustline_sim::{Clan, Difficulty, FogOfWar, Setup, TribeId, World};

fn main() {
    let ticks = std::env::args()
        .nth(1)
        .map_or(6000, |ticks| ticks.parse().expect("the number of ticks"));
    for seed in 0..16 {
        let mut hasher = Hasher::default();
        let size = LandSize::ALL[seed as usize % LandSize::ALL.len()];
        Land::generate(seed, size, 2 + seed as usize % (size.tribes() - 1)).hash_into(&mut hasher);
        println!("land {seed}: {:016x}", hasher.finish());
    }
    let mut duel = World::new(&Setup::duel(5));
    duel.tribes[0].mind = Some(Mind::new(Doctrine {
        expands: Some(150.0),
        ..Doctrine::STEADY
    }));
    play(duel, ticks);
    let mut crowd = World::new(&Setup {
        seed: 3,
        land: LandSize::Large,
        clan: Clan::Saltwalkers,
        rivals: vec![
            Difficulty::Hard.into(),
            Difficulty::Easy.into(),
            Difficulty::Normal.into(),
            Difficulty::Hard.into(),
        ],
        fog: FogOfWar::Unknown,
        outposts: true,
    });
    crowd.tribes[0].mind = Some(Mind::new(Doctrine::STEADY));
    play(crowd, ticks);
}

fn play(mut world: World, ticks: u64) {
    while world.tick < ticks && !world.is_over() {
        world.tick();
        if world.tick.is_multiple_of(10) {
            let people = world.folk(TribeId(0)).count();
            println!("tick {} ({people}): {:016x}", world.tick, world.hash());
        }
    }
}
