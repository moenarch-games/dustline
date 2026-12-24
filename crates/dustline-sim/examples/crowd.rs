//! Measures a tick with crowds that all walk through each other:
//! `cargo run --release -p dustline-sim --example crowd -- [PEOPLE…]`.
use dustline_sim::land::heading;
use dustline_sim::{BaseId, Command, Order, PersonId, Setup, TribeId, Unit, World};

fn main() {
    let sizes: Vec<usize> = std::env::args()
        .skip(1)
        .filter_map(|n| n.parse().ok())
        .collect();
    for size in if sizes.is_empty() {
        vec![60, 120, 240]
    } else {
        sizes
    } {
        let mut world = World::new(&Setup::duel(1));
        world.tribes[1].mind = None;
        let here = world.bases[0].at;
        let homes = [here, world.bases[1].at];
        for i in world.people.len()..size {
            let around = heading(i as f32 * 2.4) * (12.0 + (i as f32).sqrt() * 1.4);
            world.recruit(
                TribeId(i as u32 % 2),
                BaseId(i as u32 % 2),
                homes[i % 2] + around,
            );
        }
        let mut took = Vec::new();
        for tick in 0..600 {
            if tick % 200 == 0 {
                // Both tribes cross at the far site, again and again.
                let far = world
                    .sites
                    .iter()
                    .find(|site| site.is_contested())
                    .unwrap()
                    .at;
                let to = if tick % 400 == 0 { far } else { here };
                for tribe in [TribeId(0), TribeId(1)] {
                    let units = world
                        .folk(tribe)
                        .map(|p| Unit::Person(PersonId(p.id.0)))
                        .collect();
                    let order = Order::Go { to, engage: false };
                    world
                        .apply(tribe, &Command::Order { units, order })
                        .unwrap();
                }
            }
            let one = std::time::Instant::now();
            world.tick();
            took.push(one.elapsed().as_secs_f64() * 1000.0);
        }
        took.sort_by(f64::total_cmp);
        println!(
            "{size} people: {:.2} ms a tick (median), {:.2} ms (99th of 100); a tick is 50 ms",
            took[300], took[594]
        );
    }
}
