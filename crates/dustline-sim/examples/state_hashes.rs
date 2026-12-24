//! Prints hashes that a native and a `wasm32` build must agree on (`scripts/cross-build-hashes.sh`).
use dustline_sim::hash::Hasher;
use dustline_sim::land::Land;

fn main() {
    for seed in 0..16 {
        let mut hasher = Hasher::default();
        Land::generate(seed).hash_into(&mut hasher);
        println!("land {seed}: {:016x}", hasher.finish());
    }
}
