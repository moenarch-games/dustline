# Dustline

A real-time strategy game about a tribe of survivors, for desktop and browser. The README has the pitch and the commands.

## Boundaries

- `dustline-sim` owns the game. It draws nothing and reads no input.
- `land::Land` is the only thing the rest of the game knows about the terrain and the scenery on it. rust-kernels' noise makes it; nothing outside `land.rs` names the generator.
- The simulation is deterministic: no clock, no ambient randomness (`hash::Chance` is the only source), `libm` for transcendental functions (`crates/dustline-sim/clippy.toml` refuses the standard library's). `scripts/cross-build-hashes.sh` checks that native and `wasm32` agree bit for bit.
- Reusable physics, rendering, audio, input and settings belong in their own repositories, pinned by commit in `Cargo.toml`. Report what they lack there; keep a workaround here small and name its issue.
- `docs/decisions/atlas.md` separates the owner's decisions from open questions. Do not record your own choice as decided.

## Checks

- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`, `cargo test --workspace --locked`
- `scripts/cross-build-hashes.sh` after a change to the simulation
