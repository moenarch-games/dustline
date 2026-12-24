//! Draws maps as text: `cargo run -p dustline-sim --example map -- [small|medium|large] TRIBES SEED…`.
use dustline_sim::land::{CELL, Land, LandSize};

fn main() {
    let mut args = std::env::args().skip(1).peekable();
    let size = LandSize::ALL
        .into_iter()
        .find(|size| {
            args.next_if(|arg| *arg == size.name().to_lowercase())
                .is_some()
        })
        .unwrap_or(LandSize::Small);
    let mut numbers = args.filter_map(|n| n.parse::<u64>().ok());
    let tribes = (numbers.next().unwrap_or(2) as usize).clamp(2, size.tribes());
    let seeds: Vec<u64> = numbers.collect();
    for seed in if seeds.is_empty() { vec![1] } else { seeds } {
        let land = Land::generate(seed, size, tribes);
        println!("seed {seed}: {} obstacles", land.obstacles.len());
        for (at, kind) in &land.places.contested {
            println!("  {} at {at:.0}", kind.name());
        }
        for row in (0..land.side()).step_by(4) {
            let line = (0..land.side()).step_by(2).map(|column| {
                let at = land.sample_position(column, row);
                let near = |place: glam::Vec2, reach: f32| place.distance(at) < reach;
                let places = &land.places;
                if places.starts.iter().any(|(base, _)| near(*base, 6.0)) {
                    'B'
                } else if places.starts.iter().any(|(_, site)| near(*site, 6.0)) {
                    's'
                } else if places.contested.iter().any(|(site, _)| near(*site, 8.0)) {
                    'S'
                } else if land
                    .obstacles
                    .iter()
                    .any(|obstacle| near(obstacle.at, obstacle.reach().max(CELL)))
                {
                    'o'
                } else if land.slope(at, 2.0) > 0.7 {
                    '#'
                } else if land.height(at) > 6.0 {
                    '^'
                } else {
                    '.'
                }
            });
            println!("{}", line.collect::<String>());
        }
    }
}
