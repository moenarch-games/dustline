# Dustline

A real-time strategy game about a tribe of survivors, for desktop and browser. The README has the pitch and the commands.

## Boundaries

- `dustline-sim` owns the game. It draws nothing and reads no input.
- A `World` changes only through `World::apply(tribe, &Command)` and `World::tick`. The player and the tribes led by a `rival::Mind` use the same commands; a mind gets nothing for free.
- `world.rs` has the state, commands and queries, `work.rs` what people decide and do, `drive.rs` vehicles' errands, `combat.rs` fighting, `body.rs` what somebody is born with, `family.rs` couples, births, children and the end of a tribe, `sight.rs` what each tribe sees, remembers and believes, `people.rs`, `building.rs` and `vehicle.rs` the kinds and their numbers. `clan.rs` is what each people is: its rules (`Ways`) and what is told of it (`Lore`). `setup.rs` is what is chosen before a match, `rival.rs` how a tribe is led (`rival/economy.rs`, `rival/war.rs`, and `rival/bent.rs` for what a leader makes of each people), `save.rs` a match written down.
- `dustline-client` shows a match and turns input into commands; it never changes the `World` otherwise. `game.rs` is the match being played (`game/pointing.rs` the pointer on the land, `game/reports.rs` the news), `app.rs` the window, `menu.rs` the choices before it, `store.rs` where settings and the match left are kept, `hud.rs` the panels, `stage.rs` what stands on the land, `stage/library.rs` the models by name (`stage/kit.rs` reads the wasteland kit, `stage/models.rs` makes the plain shapes that stand in without it), `kit.rs` where the kit comes from, `offscreen.rs` runs without a window.
- `gpu.rs` draws with WebGPU or Vulkan through render-engine; `gpu/webgl.rs` and `web/webgl.js` are the WebGL 2 fallback.
- What a tribe knows of the others comes only from `sight.rs`: a mind and the panels read them through `World::sees`, `World::view` and `Knowledge`, never from the lists of people and buildings. `tests/sight.rs` checks that a mind cannot tell apart two matches that differ only in what its tribe has not seen.
- Difficulty is a `rival::Doctrine`: how a tribe is led. It never changes a rule, a stock or a speed. What a tribe *is* is its `Clan`: rules read `World::ways(tribe)`, alike for the player and a mind, and never ask for a clan by name except for what only it has (`BuildingKind::owner`, `VehicleKind::owner`). Another people is another entry of `Clan::ALL` with its ways, lore, bent, colour (`stage/models.rs`) and pieces in the kit (`camp.*`, `banner.*`, `garb.*`).
- Which people a neighbour is, is known only once it was seen: `View::clan`.
- `replay::VERSION` goes up whenever the same commands no longer give the same match, or a save is written differently. A test pins a state hash to it.
- `land::Land` is the only thing the rest of the game knows about the terrain and the scenery on it. rust-kernels' noise makes it; nothing outside `land.rs` names the generator.
- The simulation is deterministic: no clock, no ambient randomness (`hash::Chance` is the only source), `libm` for transcendental functions (`crates/dustline-sim/clippy.toml` refuses the standard library's). `scripts/cross-build-hashes.sh` checks that native and `wasm32` agree bit for bit.
- Reusable physics, rendering, audio, input and settings belong in their own repositories, pinned by commit in `Cargo.toml`. Report what they lack there; keep a workaround here small and name its issue.
- Models are made in asset-tooling (`docs/wasteland-kit.md` there) and only pinned here: `assets/wasteland-kit.pin.json`, fetched by `scripts/fetch-kit.sh`. No art is made or kept in this repository. `DUSTLINE_KIT=DIR` shows an unreleased build of the kit.
- `docs/decisions/atlas.md` separates the owner's decisions from open questions. Do not record your own choice as decided.

## Checks

- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`, `cargo test --workspace --locked`
- `scripts/cross-build-hashes.sh` after a change to the simulation
- `cargo run --release -p dustline-sim --example play -- [PLAYER] [LAND] [SKILL…] SEED…` plays whole matches (`QUIET=1` for a line each): `steady` should win against `easy` and `normal`, `learning` lose to `hard`, `idle` lose. Run it after changing numbers, with a dozen seeds: single matches turn on little. `FOG=off` and `FOG=mapped` play with less fog.
- After changing what a people is or how it is led, measure who beats whom: push a branch `balance/…` or start the *Balance* workflow, and read the table in its summary. The band is in Q7.m4 of the Atlas.
- After a change to what is seen, look at it: `dustline-client --frames … --screenshot` (README) draws with a software Vulkan driver too (`WGPU_FORCE_FALLBACK_ADAPTER=1`).
- After a change to the page or the input, `scripts/build-web.sh && node scripts/check-web.mjs OUT` (needs Playwright). `window.dustline` has the state and the buttons' places as JSON.
