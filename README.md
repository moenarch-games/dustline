# Dustline

A real-time strategy game for desktop and browser, seen from above. You lead a tribe of
survivors in a post-apocalyptic wasteland. Water, fuel, food and scrap are scarce and other
tribes want them too, so you fight over them. You win by defeating the enemy tribes.

- **Your people are the resource that matters.** You decide who becomes a soldier, a farmer,
  a driver, a mechanic or a medic, and you keep them fed, rested, healthy and willing to
  follow. A profession is close to permanent: changing it is possible but costs a great deal.
- **You build a base.** When the resources around it run out, you either build transport to
  bring distant resources home, or you build a new base where the resources are.
- **You command the fighting yourself**: squads on foot and armed vehicles.

Play the first milestone, one match against one enemy tribe, in the browser:
**<https://moenarch-games.github.io/dustline/>** (WebGPU, or WebGL 2 without it).

## How to play

You start with thirty people without a profession, a camp, a truck, a buggy and a small store.
The enemy starts with the same and plays by the same rules. Destroy their camp and their fighters
before they destroy yours, or before your people have had enough and leave.

- **Teach** people with the + beside a profession. Farmers first, then a mechanic, a driver, a
  medic and soldiers. A second profession costs about four times the time, and scrap.
- **Build** from the panel at the bottom left; R turns the building. People without a profession
  gather, carry and build by themselves.
- **Haul or move**: the site beside the camp runs dry after some minutes. Select the truck and let
  it haul from the far site, with an escort, or found a second base there. The truck needs a driver.
- **Fight**: raiders come after about five minutes. Medics save the badly wounded.
- **Look after them**: the bars on the left show what the tribe lacks, *People* (P) lists
  everybody with their needs, what they do and what troubles them.

| Input | |
| --- | --- |
| Left click, drag | select (Shift adds, a double click takes everybody alike) |
| Right click | go, attack, board a vehicle, haul from a site, settle in a base |
| Ctrl + right click | go without stopping to fight |
| F, I | all soldiers, the next idle person |
| G, T, X | stay there, escort, back to work |
| Shift + 1–9, 1–9 | make a squad, select it |
| W A S D or the edges, right drag | move the camera |
| Q E, middle drag, wheel | turn and zoom |
| Space, comma, period | pause, slower, faster |
| C, P, H, Esc | home, people, help and options, cancel |

On a touch screen a tap selects and orders, one finger moves the camera, two turn and zoom.

## Running it

It is built on the owner's stack: render-engine, physics-engine, rust-kernels, game-audio,
input-bindings and settings.

- `cargo run --release -p dustline-client -- [--seed N] [--autoplay]` opens the game. Linux needs
  `libasound2-dev`. With `--autoplay` a script leads your tribe.
- `cargo run --release -p dustline-client -- --frames 8000 --seed 5 --autoplay --look base --screenshot base.png`
  plays without a window and writes a picture
- `scripts/build-web.sh` builds the page into `web/dist`; `node scripts/check-web.mjs OUT` plays a
  little of it in headless Chromium. The page takes `?seed=N`, `?autoplay` and `?renderer=webgl2`.
- `cargo run --release -p dustline-sim --example play -- steady 1` plays a match without pictures
- `cargo run --release -p dustline-sim --example crowd` measures a tick with crowds of people
- `cargo run -p dustline-sim --example map -- SEED…` draws the generated wasteland as text
