//! Draws maps as text: `cargo run -p dustline-sim --example map -- SEED…`.
use dustline_sim::land::{CELL, Land, SIDE, sample_position};

fn main() {
    let seeds: Vec<u64> = std::env::args()
        .skip(1)
        .filter_map(|seed| seed.parse().ok())
        .collect();
    for seed in if seeds.is_empty() { vec![1] } else { seeds } {
        let land = Land::generate(seed);
        println!("seed {seed}: {} obstacles", land.obstacles.len());
        for row in (0..SIDE).step_by(2) {
            let line = (0..SIDE).map(|column| {
                let at = sample_position(column, row);
                let near = |place: glam::Vec2, reach: f32| place.distance(at) < reach;
                if land.places.starts.iter().any(|(base, _)| near(*base, 6.0)) {
                    'B'
                } else if land.places.starts.iter().any(|(_, site)| near(*site, 6.0)) {
                    's'
                } else if near(land.places.far_site, 8.0) {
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
