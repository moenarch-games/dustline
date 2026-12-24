# Dustline

A real-time strategy game about a tribe of survivors, for desktop and browser. The README has the pitch and the commands.

## Boundaries

- `dustline-sim` owns the game. It draws nothing and reads no input.
- A `World` changes only through `World::apply(tribe, &Command)` and `World::tick`. The player and the tribes led by a `rival::Mind` use the same commands; a mind gets nothing for free.
- `world.rs` has the state, commands and queries, `work.rs` what people decide and do, `drive.rs` vehicles' errands, `combat.rs` fighting, `people.rs`, `building.rs` and `vehicle.rs` the kinds and their numbers.
- `dustline-client` shows a match and turns input into commands; it never changes the `World` otherwise. `game.rs` is the match being played (`game/pointing.rs` the pointer on the land, `game/reports.rs` the news), `app.rs` the window, `hud.rs` the panels, `stage.rs` what stands on the land, `stage/models.rs` the generated meshes, `offscreen.rs` runs without a window.
- `gpu.rs` draws with WebGPU or Vulkan through render-engine; `gpu/webgl.rs` and `web/webgl.js` are the WebGL 2 fallback.
- `replay::VERSION` goes up whenever the same commands no longer give the same match.
- `land::Land` is the only thing the rest of the game knows about the terrain and the scenery on it. rust-kernels' noise makes it; nothing outside `land.rs` names the generator.
- The simulation is deterministic: no clock, no ambient randomness (`hash::Chance` is the only source), `libm` for transcendental functions (`crates/dustline-sim/clippy.toml` refuses the standard library's). `scripts/cross-build-hashes.sh` checks that native and `wasm32` agree bit for bit.
- Reusable physics, rendering, audio, input and settings belong in their own repositories, pinned by commit in `Cargo.toml`. Report what they lack there; keep a workaround here small and name its issue.
- `docs/decisions/atlas.md` separates the owner's decisions from open questions. Do not record your own choice as decided.

## Checks

- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`, `cargo test --workspace --locked`
- `scripts/cross-build-hashes.sh` after a change to the simulation
- `cargo run --release -p dustline-sim --example play -- [idle|steady|expand] SEED…` plays whole matches: a scripted steady player should win and an idle one lose. Run it after changing numbers.
- After a change to what is seen, look at it: `dustline-client --frames … --screenshot` (README) draws with a software Vulkan driver too (`WGPU_FORCE_FALLBACK_ADAPTER=1`).
- After a change to the page or the input, `scripts/build-web.sh && node scripts/check-web.mjs OUT` (needs Playwright). `window.dustline` has the state and the buttons' places as JSON.
