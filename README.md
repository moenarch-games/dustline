# Dustline

A real-time strategy game for desktop and browser, seen from above. You lead a tribe of
survivors in a post-apocalyptic wasteland. Water, fuel, food and scrap are scarce and other
tribes want them too, so you fight over them. You win by defeating the enemy tribes.

- **Your people are the resource that matters.** You decide who becomes a soldier, a farmer,
  a driver, a mechanic, a medic or a scout, and you keep them fed, rested, healthy and willing to
  follow. A profession is close to permanent: changing it is possible but costs a great deal.
- **It is a tribe of men and women.** They differ in what they are good at, and only their children
  let the tribe grow. Lose the one or the other and it ends.
- **You build a base.** When the resources around it run out, you either build transport to
  bring distant resources home, or you build a new base where the resources are.
- **You command the fighting yourself**: squads on foot and armed vehicles.

Play a skirmish against one to four enemy tribes in the browser:
**<https://moenarch-games.github.io/dustline/>** (WebGPU, or WebGL 2 without it).

![Women and men of the Lanternfolk meet a raid of Rustmarch before their camp](docs/skirmish.jpg)

| ![A base with women, men and children](docs/base.jpg) | ![Black land nobody saw, dim land somebody remembers, and what is seen now](docs/fog.jpg) |
| --- | --- |
| ![Everybody by name, with what they are born with, their needs and troubles](docs/people.jpg) | ![A scout on the way through a valley](docs/scout.jpg) |

## How to play

Choose the land, the enemy tribes, how well each of them plays, how much fog there is, and a seed; the same seed gives the
same land. A match that is left can be continued later.

You start with thirty people without a profession, a camp, a truck, a buggy and a small store.
Every enemy starts with the same and plays by the same rules; a hard one decides quicker and picks
its fights better, but gets nothing for free. They want the same few sites as you and as each other,
so they fight among themselves too. A tribe is out when its camps and its fighters are gone, when
its people have had enough and leave, or when no other generation can follow. The last one left wins.

- **Teach** people with the + beside a profession: it lists who suits it. Men and women differ in
  strength, stamina, steadiness and care, and individuals more than that. Farmers first, then a mechanic, a driver, a
  medic and soldiers. A second profession costs about four times the time, and scrap.
- **Think of the next generation**: the tribe grows by its own children. Couples have them while there
  is food, water, a free bed, peace and good morale. An expecting woman is spared heavy work in the end, a medic and an
  infirmary make the birth safer, and a child eats for six minutes before it can learn anything. Every
  woman at the front puts the tribe's future at risk, every man lost narrows it, and a tribe with only one of the
  two is about to end.
- **Look around**: you see only what your people, vehicles and buildings see. Land you never saw is
  black, land out of sight is dim and shows what was there when you last looked. A scout sees far, is
  hardly seen, explores by itself, measures what is left at a site and counts an enemy's camp. High
  ground and a manned guard post see farther; ruins and rocks hide what is behind them.
- **Build** from the panel at the bottom left; R turns the building. People without a profession
  gather, carry and build by themselves.
- **Haul or move**: the site beside the camp runs dry after some minutes. Select the truck and let
  it haul from the far site once you have found it, with an escort, or found a second base there. The truck needs a driver.
- **Fight**: raiders come after about five minutes. Medics save the badly wounded.
- **Watch the others**: the panel at the top right lists every tribe and what yours knows about it: how
  many people a scout counted there and how long ago, and which sites it holds. They know as little of
  you. Let two enemies wear each other down, or take the site they fight over.
- **Do not wait too long**: what a site holds is all there is, and the air dries up too. Whoever only
  sits behind walls runs out of water with everybody else.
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

- `cargo run --release -p dustline-client -- [--seed N] [--land small|medium|large] [--rivals easy,normal,hard] [--fog unknown|mapped|off] [--autoplay]` opens the game. Linux needs
  `libasound2-dev`. With `--autoplay` a script leads your tribe.
- `scripts/fetch-kit.sh` fetches the models: the `wasteland-kit` release of
  [asset-tooling](https://github.com/moritzbrantner/asset-tooling) that `assets/wasteland-kit.pin.json`
  names. Without it the game stands on plain shapes made in code.
- `cargo run --release -p dustline-client -- --frames 8000 --seed 5 --autoplay --look base --screenshot base.png`
  plays without a window and writes a picture
- `scripts/build-web.sh` builds the page into `web/dist`; `node scripts/check-web.mjs OUT` plays a
  little of it in headless Chromium. The page takes the same as `?seed=N&land=…&rivals=…&fog=…&autoplay`, which skips the setup, and `?renderer=webgl2`.
- `cargo run --release -p dustline-sim --example play -- steady medium normal hard 1` plays a match
  without pictures: a careful scripted player against an ordinary and a hard tribe
- `cargo run --release -p dustline-sim --example crowd` measures a tick with crowds of people
- `cargo run -p dustline-sim --example map -- SEED…` draws the generated wasteland as text
