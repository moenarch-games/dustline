//! Prints hashes that a native and a `wasm32` build must agree on (`scripts/cross-build-hashes.sh`):
//! the lands of some seeds, then a match between two led tribes, twice a second.
use dustline_sim::hash::Hasher;
use dustline_sim::land::Land;
use dustline_sim::rival::{Doctrine, Mind};
use dustline_sim::{TribeId, World};

fn main() {
    let ticks = std::env::args()
        .nth(1)
        .map_or(6000, |ticks| ticks.parse().expect("the number of ticks"));
    for seed in 0..16 {
        let mut hasher = Hasher::default();
        Land::generate(seed).hash_into(&mut hasher);
        println!("land {seed}: {:016x}", hasher.finish());
    }
    let mut world = World::new(5);
    world.tribes[0].mind = Some(Mind::new(Doctrine {
        expands: Some(150.0),
        ..Doctrine::STEADY
    }));
    while world.tick < ticks && !world.is_over() {
        world.tick();
        if world.tick.is_multiple_of(10) {
            let people = world.folk(TribeId(0)).count();
            println!("tick {} ({people}): {:016x}", world.tick, world.hash());
        }
    }
}
