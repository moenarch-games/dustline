# Dustline

A real-time strategy game about a tribe of survivors, for desktop and browser. The README has the pitch and the commands.

## Boundaries

- `dustline-sim` owns the game. It draws nothing and reads no input.
- A `World` changes only through `World::apply(tribe, &Command)` and `World::tick`. The player and the tribes led by a `rival::Mind` use the same commands; a mind gets nothing for free.
- `world.rs` has the state, commands and queries, `work.rs` what people decide and do, `drive.rs` vehicles' errands, `combat.rs` fighting, `conquest.rs` quarter, camps that yield and what becomes of the beaten, `capture.rs` who is caught out on the land with what they carry, `custody.rs` who of those taken in may run away and from which work, and how fast they settle, `outpost.rs` the small camp every tribe starts with beside its first, `body.rs` what somebody is born with, `family.rs` couples, births, children and the end of a tribe, `sight.rs` what each tribe sees, remembers and believes, `people.rs`, `building.rs` and `vehicle.rs` the kinds and their numbers. `clan.rs` is what each people is: its rules (`Ways`) and what is told of it (`Lore`). `setup.rs` is what is chosen before a match, `rival.rs` how a tribe is led (`rival/economy.rs`, `rival/war.rs`, and `rival/bent.rs` for what a leader makes of each people), `save.rs` a match written down.
- `dustline-client` shows a match and turns input into commands; it never changes the `World` otherwise. `game.rs` is the match being played (`game/pointing.rs` the pointer on the land, `game/reports.rs` the news), `app.rs` the window, `menu.rs` the choices before it, `store.rs` where settings and the match left are kept, `hud.rs` the panels, `stage.rs` what is seen of a match: `stage/cast.rs` everything that stands on the land, `stage/folk.rs` which movement follows from what somebody does (`stage/moves.rs` its poses), `stage/ground.rs` and `stage/wear.rs` the ground and what it is worn to, `stage/growth.rs` and `stage/wildlife.rs` what is only looked at and in no simulation, `stage/library.rs` the models by name (`stage/kit.rs` and `stage/field.rs` read the two releases), `effects.rs` dust, smoke and fire, `kit.rs` where the releases come from, `offscreen.rs` runs without a window.
- `gpu.rs` draws with WebGPU or Vulkan through render-engine; `gpu/webgl.rs` and `web/webgl.js` are the WebGL 2 fallback.
- What a tribe knows of the others comes only from `sight.rs`: a mind and the panels read them through `World::sees`, `World::view` and `Knowledge`, never from the lists of people and buildings. `tests/sight.rs` checks that a mind cannot tell apart two matches that differ only in what its tribe has not seen.
- Difficulty is a `rival::Doctrine`: how a tribe is led. It never changes a rule, a stock or a speed. What a tribe *is* is its `Clan`: rules read `World::ways(tribe)`, alike for the player and a mind, and never ask for a clan by name except for what only it has (`BuildingKind::owner`, `VehicleKind::owner`). Another people is another entry of `Clan::ALL` with its ways, lore, bent, colour (`stage/marks.rs`) and pieces in the kit (`camp.*`, `banner.*`, `garb.*`).
- Which people a neighbour is, is known only once it was seen: `View::clan`.
- `replay::VERSION` goes up whenever the same commands no longer give the same match, or a save is written differently. A test pins a state hash to it.
- `land::Land` is the only thing the rest of the game knows about the terrain and the scenery on it. rust-kernels' noise makes it; nothing outside `land.rs` names the generator.
- The simulation is deterministic: no clock, no ambient randomness (`hash::Chance` is the only source), `libm` for transcendental functions (`crates/dustline-sim/clippy.toml` refuses the standard library's). `scripts/cross-build-hashes.sh` checks that native and `wasm32` agree bit for bit.
- Reusable physics, rendering, audio, input and settings belong in their own repositories, pinned by commit in `Cargo.toml`. Report what they lack there; keep a workaround here small and name its issue.
- Models, ground and movements are made in Blender by the recipes in `kits/` (`kits/README.md` says how to change one) and committed in `assets/kits/`; asset-tooling is the tool that runs the recipes. `DUSTLINE_KIT=DIR` and `DUSTLINE_FIELD=DIR` show another build of them. Without them there is nothing to show: a match waits until they have come.
- `docs/decisions/atlas.md` separates the owner's decisions from open questions. Do not record your own choice as decided.

## Checks

Before a push, run here:

- `cargo fmt --all -- --check`
- `cargo clippy` and `cargo test --locked` for what changed: `-p dustline-sim` or `-p dustline-client`, and a test's name where one covers it

CI (`Validate`) runs these on every pull request. Run one here only to reproduce a failure, with `heavy` in front:

- `rust`: `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`, `cargo test --workspace --all-features --locked`, and `scripts/cross-build-hashes.sh`, the same match on native and wasm32
- `wasm`: `cargo check --workspace --lib --target wasm32-unknown-unknown --locked`
- `page` and `browser`: `scripts/build-web.sh`, then `node scripts/check-web.mjs OUT` (needs Playwright; `--visit skirmish`, `people` or `tribe` for one part): a skirmish is set up, left and gone on with, people are trained and sent about, and Thornwell sinks its deep well, in headless Chromium on the WebGL 2 path. `window.dustline` has the state and the buttons' places as JSON. Its pictures are the run's artifacts `web-check-*`: `gh run download RUN -p 'web-check-*'`. Look at them after a change to the page

Tools for looking at a result, started with `heavy` here:

- `cargo run --release -p dustline-sim --example play -- [PLAYER] [LAND] [SKILL…] SEED…` plays whole matches (`QUIET=1` for a line each): `steady` should win against `easy` and hold its own against `normal`, `learning` lose to `hard`, `idle` lose. Run it after changing numbers, with a dozen seeds: single matches turn on little. `FOG=off` and `FOG=mapped` play with less fog.
- After changing what a people is or how it is led, measure who beats whom: push a branch `balance/…` or start the *Balance* workflow, and read the table in its summary. The band is in Q7.m4 of the Atlas. `tribes pairs` is one against one, `tribes trios` three at a time; `alike` has every people led by the very same plan: a people that is weak then too is weak by its rules, one that is not is led badly.
- To see whether a way of playing is worth it, or a rule is dead, compare plans: `… --example plans -- LAND LEVEL PLAN… FIRST LAST`, twenty seeds for each pairing once. `weighs` should do best, and miss what is taken from it (`weighs+no-medic`), if not on every land. `clear` plays without fog, `x3` against three. `fork=1` plays on from the first camp we take in each of the named ways, `early=600` from one handed to us in that second: far fewer matches show what a choice about a camp is worth. Judge the end result on seeds you did not tune on: the seeds that led to a change flatter it by ten and more of 100. The *Balance* workflow runs them too (`plays`).
- After a change to what is seen, look at it: `dustline-client --frames … --screenshot` (README) draws with a software Vulkan driver too (`WGPU_FORCE_FALLBACK_ADAPTER=1`).
