# Dustline

A real-time strategy game for desktop and browser, seen from above. You lead a tribe of
survivors in a post-apocalyptic wasteland. Water, fuel, food and scrap are scarce and other
tribes want them too, so you fight over them. You win by conquering the enemy tribes, or by wiping them out.

- **Your people are the resource that matters.** You decide who learns which of ten
  professions, from miner to marksman and nurse, and you keep them fed, rested, healthy and willing to
  follow. A profession is close to permanent: changing it is possible but costs a great deal.
- **It is a tribe of men and women.** They differ in what they are good at, and only their children
  let the tribe grow. Lose the one or the other and it ends.
- **Five peoples, five ways to survive.** You choose whom you lead, and it changes the match from the
  first minute to the last. So does whom you meet, and you have to go and look.
- **You build a base.** When the resources around it run out, you either build transport to
  bring distant resources home, or you build a new base where the resources are.
- **You command the fighting yourself**: squads on foot and armed vehicles.
- **Going out is a risk worth weighing.** What you need lies beyond your camp. A truck without an escort is
  taken with its load and its driver, and so are theirs: raiders bring home what they catch.
- **People are the prize.** A camp whose fighters are beaten yields to whoever holds it: its women, men and
  children, its buildings and its stores. How you attack decides how much of it is left to win.

Play a skirmish against one to four enemy tribes in the browser:
**<https://moenarch-games.github.io/dustline/>** (WebGPU, or WebGL 2 without it).

![Women and men of the Lanternfolk meet a raid of Rustmarch before their camp](docs/skirmish.jpg)

| ![A base with women, men and children](docs/base.jpg) | ![Black land nobody saw, dim land somebody remembers, and what is seen now](docs/fog.jpg) |
| --- | --- |
| ![Everybody by name, with what they are born with, their needs and troubles](docs/people.jpg) | ![A scout on the way through a valley](docs/scout.jpg) |

## The five peoples

![The camps of the Lanternfolk, Kestrels, Rustmarch, Saltwalkers and Thornwell, from left to right, each with what only it has](docs/peoples.jpg)

| | How they survive | Strong in | The price | Only they have |
| --- | --- | --- | --- | --- |
| **Lanternfolk** | They keep a lamp burning, and nobody is left out in the dark | The young learn a trade from ten on; wanderers join more often, and each drinks less | Every death weighs far more on everybody | *Lantern house*: a school under a lamp |
| **Rustmarch** | What can be mended will outlive what is born | Cheap vehicles, soon made, and a workshop from the start | A third more fuel, poor harvests, few and risky births | *Ram*: an armoured gun that breaks walls |
| **Saltwalkers** | What they cannot carry they do not own | Camps for next to nothing, quick feet and hands; children born on the road | Walls of sailcloth, small stores | *Salt wain*: a hauler that draws water from the air |
| **Thornwell** | One well, dug deep and never left | Water, harvests, large families, thick walls | Never a second camp; women hold the well and do not bear arms; they shoot worse far from home | *Deep well*: water from the ground |
| **Kestrels** | Few, and none of them wasted | They see and shoot farther, learn well, and their scouts are armed | 24 people instead of 30, slow to learn, few children | *Eyrie*: a lookout for two that outranges everything |

Everybody plays by the same rules otherwise, whoever leads: how hard an enemy is and what people it is are two
choices. Nobody tells you whom you face. Once your people have seen one of theirs or a building, the panel at
the top right says what they are strong in, what they lack and how they fight.

| ![Choosing a people before a match](docs/setup.jpg) | ![A lantern house, where children learn](docs/lantern-house.jpg) |
| --- | --- |
| ![Rams of the Rustmarch before a camp](docs/ram.jpg) | ![Kestrels in their eyrie](docs/eyrie.jpg) |

## How to play

Choose your people, the land, the enemy tribes, who they are and how well each of them plays, how much fog there is, and a seed; the same seed gives the
same land. A match that is left can be continued later.

You start with about thirty people, a camp, two vehicles and a small store; what exactly depends on your people.
Eight of them, two with rifles, live in an *outpost* a hundred metres aside, with a mine and a greenhouse; Thornwell, who never have a second
camp, have both at home. Everybody has one, and it is the first camp that can be taken.
Every enemy starts as its people do and plays by the same rules; a hard one decides fast,
has nobody too many on its fields, guards what it hauls and puts those it conquered where they are worth the most, but gets nothing for free. They want the same few sites as you and as each other,
so they fight among themselves too. A tribe is out when it is conquered, when its camps and its fighters are gone, when
its people have had enough and leave, or when no other generation can follow. The last one left wins.

- **Teach** people with the + beside a profession: it lists who could learn it, how much each would get done
  (×1.3 is a third more than usual), what they would be better at, whom they take it from, and what the profession
  is good for here and now. Six values say what
  somebody is made for: strength (gathers, carries, builds), toughness (takes wounds, tires late), swiftness (walks), steadiness
  (shoots, makes vehicles), care (heals, farms) and wits (sees far, learns). Men and women differ in them, evenly, and
  individuals more than that. A little makes a lot: whoever has a tenth more of what counts gets a third more
  done. Nobody can do two things at once, so somebody who would do everything well is worth keeping for what few can do. Farmers first,
  then a mechanic, a driver and soldiers; whom else you need depends on the match: a tribe
  that does not haul lives on its miners and scavengers, one with trucks hardly misses them. A second profession costs about four times the time, and scrap.

  | | What only they do | What counts | Where |
  | --- | --- | --- | --- |
  | Farmer | grows food in a greenhouse, for about six | care, toughness | in the camp |
  | Miner | digs water, scrap or fuel in a mine, whatever is shortest, until nothing is left under the camp, without anybody going out | strength, toughness | in the camp |
  | Scavenger | gathers scrap and fuel twice as fast, brings three times as much, goes twice as far for it, and alone takes dead machines and what a battle left apart | strength, swiftness | out on the land |
  | Driver | drives | strength, wits | out on the land |
  | Mechanic | builds fast, makes and mends vehicles, makes plates: a good one from less scrap | steadiness, strength | in the camp |
  | Scout | explores, sees far, is hard to see, counts exactly | wits, swiftness | out on the land |
  | Soldier | fights on the move and at every distance, and alone can take a camp; 10 scrap for the rifle | steadiness, toughness | where they are sent |
  | Marksman | shoots farthest and hardest, through plates too, and hits who mans a gun on wheels, but shoots slowly, and badly on the move or up close; 25 scrap for the rifle | steadiness, wits | where they are sent |
  | Medic | saves who is badly wounded and puts fighters back on their feet, a good one so that they fight on; wins over the wounded an enemy left behind; heals in the infirmary | care, swiftness | in the camp |
  | Nurse | looks after eight children in a nursery, who grow up almost twice as fast and take after the better parent; mothers are up and have the next child sooner; helps at births | care, wits | in the camp |

- **Think of the next generation**: the tribe grows by its own children. Couples have them while there
  is food, water, a free bed, peace and good morale; children sleep beside them and need no bed of their own. An expecting woman is spared heavy work in the end, a nurse and an
  infirmary make the birth safer, and a child eats for six minutes before it can learn anything.
  Children take after their mother or their father in each value: *Find a partner*, for whoever is single, shows what
  the children of two would be made for. Every
  woman at the front puts the tribe's future at risk, every man lost narrows it, and a tribe with only one of the
  two is about to end.
- **Look around**: you see only what your people, vehicles and buildings see. Land you never saw is
  black, land out of sight is dim and shows what was there when you last looked. A scout sees far, is
  hardly seen, explores by itself, measures what is left at a site and counts an enemy's camp. High
  ground and a manned guard post see farther; ruins and rocks hide what is behind them.
- **Build** from the panel at the bottom left; R turns the building. People without a profession
  gather, carry and build by themselves.
- **Haul or move**: the site beside the camp runs dry after some minutes. Select the truck and let
  it haul from the far site once you have found it, or found a second base there. The truck needs a driver. A second
  base needs soldiers: one of workers alone is a gift to the first who comes.
- **Escort or lose it**: far from a camp, whoever does not fight gives up to the enemy who reaches them, unless one of
  their own who can fight is near. A truck goes over with its load and its driver. One soldier or a manned gun beside it
  (T) means that it has to be fought for; two trucks need two.
- **Raid**: the same holds for theirs. A few soldiers at a site they haul from take the truck, its load and whoever gathers
  there, and a buggy catches what runs. Those five are then missing at your own camp. Only a tribe that gives quarter takes
  anybody.
- **Bring a medic**: whoever falls bleeds for 80 seconds. Where the enemy has nobody left who can fight, your medic saves
  their wounded too, and those are yours.
- **Plates**: once you have a workshop and a mechanic, soldiers in a camp can put on plates (*Plates*), which stop two fifths of
  every hit, but not a marksman's round or a gun on wheels. A set costs 5 to 20 scrap, the less the better your best mechanic is. The
  same scrap makes rifles, trucks and walls. What the fallen carried stays on the field for scavengers.
- **March**: people carry a day's food and water. A truck told to escort them (T) loads both and feeds them on the way.
- **Fight**: raiders come after about five minutes, for your truck and whoever is out alone as much as for your
  camp; the news says whom they are at. Medics save the badly wounded. Whoever is sent somewhere guards the place (G), and
  by turns goes home to eat, sleep and heal. When a fight is lost, fall back (B).
- **Conquer or destroy**: three of your soldiers (marksmen do not count) who stand in a camp for 15 seconds while nobody there can fight
  take it, with its people, buildings and stores. A camp yields only while you give quarter, the switch under the list of tribes: your people then spare
  who does not fight, and are not shot at by them. Without quarter everybody fights you to the last, camps burn, and only children come to you.
  The others choose too: a leader who cannot hope to take you will bleed you.
- **Look before you take**: click an enemy's camp. Once a scout has counted it, the panel says how many who do not fight and how many children
  it would bring, how much closed work there is in it and what is left to dig for under it, and beside that for how many more you have closed
  work, and for how many days food and water, at home.
- **Hold it, burn it, or let them go**: a camp you hold has a store, a mine and walls of its own, but whoever comes next takes it with everybody in it.
  Or *burn* it from its panel: all who live there walk to your next camp and carry what that lacks, and the rest lies there for anybody. Nobody
  runs on the way who walks within thirty metres of one of your soldiers, so send some along (T). Or let
  the captives go when it burns, or at any time: they eat and drink nothing of yours, join their own people again if those have a camp, and bear you no
  grudge. If their people are no more, half of them stay gladly.
- **Which of the three** turns on numbers the panel of a taken camp shows. Few captives beside many of your own are not worth the trouble: let them go. Many
  are worth a camp, as long as you can spare a soldier for every three of them without closed work. If not, they are better off at home, where all of yours
  watch them, if there is food and water for them.
- **Work from which nobody runs**: about half of those you took would run away on a first day of *open* work, and more if many of theirs fell: out on
  the land, gathering, driving, scouting, and on the walk from a burnt camp. Nobody runs from *closed* work in the camp and its
  buildings: greenhouse, mine, workshop, infirmary, nursery. Whoever is taken is kept in until you let them out. Those without closed work have to be
  watched: a soldier who lives at that camp watches three, anybody else of yours one, and of the rest some get away. Who runs goes to their own people, or to
  the next enemy, tells them all about your camp and takes up arms against you.
  Closed places are few, and somebody made for the open is poor at them, but whoever tends your greenhouse sets one of your own free to bear arms. The
  risk fades with time, and the panel shows when it is over: in two days for somebody with closed work they are good at among many of your own, in more
  than a week for somebody who has nothing to do among theirs. Only then do they get a rifle. Until then they eat and drink, and take a bed unless they have
  closed work: then they sleep there. As long as one of them is with you, you can build what only their people can.
- **Watch the others**: the panel at the top right lists every tribe and what yours knows about it: how
  many people a scout counted there and how long ago, and which sites it holds. They know as little of
  you. Let two enemies wear each other down, or take the site they fight over.
- **Do not wait too long**: what a site holds is all there is, and the air dries up too. Whoever only
  sits behind walls runs out of water with everybody else, and as the air dries fewer dare to have children.
- **Look after them**: the bars on the left show what the tribe lacks, *People* (P) lists
  everybody with their needs, what they do and what troubles them.

| Input | |
| --- | --- |
| Left click, drag | select (Shift adds, a double click takes everybody alike) |
| Right click | go, attack, board a vehicle, haul from a site, settle in a base |
| Ctrl + right click | go without stopping to fight |
| F, I | all soldiers, the next idle person |
| G, B | guard this place, fall back to the nearest camp |
| T, X | escort, back to work |
| Shift + 1–9, 1–9 | make a squad, select it |
| W A S D or the edges, right drag | move the camera |
| Q E, middle drag, wheel | turn and zoom |
| Space, comma, period | pause, slower, faster |
| C, P, H, Esc | home, people, help and options, cancel |

On a touch screen a tap selects and orders, one finger moves the camera, two turn and zoom.

## Running it

It is built on the owner's stack: render-engine, physics-engine, rust-kernels, game-audio,
input-bindings and settings.

- `cargo run --release -p dustline-client -- [--seed N] [--land small|medium|large] [--clan kestrels] [--rivals easy,normal-thornwell,hard] [--fog unknown|mapped|off] [--autoplay]` opens the game. Linux needs
  `libasound2-dev`. With `--autoplay` a script leads your tribe.
- The models are in `assets/kits/`: people, vehicles and camps, the ground, what grows on it and how everybody
  moves. [`kits/`](kits/README.md) says how they are made in Blender and changed.
- `cargo run --release -p dustline-client -- --frames 8000 --seed 5 --autoplay --look base --screenshot base.png`
  plays without a window and writes a picture; `--bare` leaves the panels out, `--every N` writes every N-th
  frame, and `--look person:N` follows somebody
- `scripts/build-web.sh` builds the page into `web/dist`; `node scripts/check-web.mjs OUT` plays a
  little of it in headless Chromium. The page takes the same as `?seed=N&land=…&clan=…&rivals=…&fog=…&autoplay`, which skips the setup, and `?renderer=webgl2`.
- `cargo run --release -p dustline-sim --example play -- steady medium normal hard 1` plays a match
  without pictures: a careful scripted player against an ordinary and a hard tribe
- `cargo run --release -p dustline-sim --example tribes -- pairs small normal 1 2 >played.jsonl` plays every
  people against every other, and `… --example tribes -- table played.jsonl` sums it up. The *Balance*
  workflow does it with many seeds on every land
- `cargo run --release -p dustline-sim --example plans -- small normal steady 0 1 >played.jsonl` plays a careful leader who does one
  thing otherwise (few soldiers, no trucks, a second base …) and `… --example plans -- table played.jsonl` says what that is worth
- `cargo run --release -p dustline-sim --example crowd` measures a tick with crowds of people
- `cargo run -p dustline-sim --example map -- SEED…` draws the generated wasteland as text
