# Decision Atlas

The canonical map of product intent for Dustline. **Decisions** are approved by the owner.
**Questions** are open: each says what is implemented meanwhile, which is an interim choice and not
a decision. Answered entries are never rewritten; a later Decision links to and supersedes them. New
entries take an issue-derived ID (`D2.i12`, `Q3.i12`) so parallel pull requests never collide.

What works today is described in the [README](../../README.md).

## Decisions

- **D1** (owner, 2026-12-24): Dustline is a real-time strategy game seen from above, set in a
  post-apocalyptic wasteland. The player leads a tribe of survivors. Water, fuel, food and scrap are
  scarce and other tribes want them too, so they fight over them. The player wins by defeating the
  enemy tribes.
- **D2** (owner, 2026-12-24): The player's people are what they manage: "you have to manage a group
  of humans and you have to maintain them in various ways", and "you have to make your population
  into soldiers, farmers, drivers and so on". People have needs, and a neglected population gets
  weaker, sick or leaves.
- **D3** (owner, 2026-12-24): Professions lock in: "people sort of lock in their profession I would
  say or it has high cost to change it."
- **D4** (owner, 2026-12-24): The player builds a base: "when resources deplete you can build means
  of transportation to get the resources to the base, or you build a new base where new resources
  are."
- **D5** (owner, 2026-12-24): The player commands squads and vehicles directly in fights, as in a
  classic real-time strategy game.
- **D6** (owner, 2026-12-24): The camera is a top-down free camera (pan, rotate, zoom). The look is
  futuristic and post-apocalyptic, not medieval.
- **D7** (owner, 2026-12-24): Dustline is built on the owner's foundations, pinned by git commit,
  without registry tokens, and never forked into the game.

- **D8** (owner, 2026-12-24, restating D1): "The destination is to defeat the enemy tribes", in the
  plural. Several enemy tribes in one match, who also fight each other, implement it since the second
  milestone.
- **D1.m3** (owner, 2026-12-24): Fog of war comes next, before balance tuning: "start the fog of war
  milestone for Dustline, play testing comes later." It answered this recommendation: "sites that run
  dry for good, so every match ends, together with sight, scouts, guard posts and fog of war. Balance
  tuning follows once you have played."
- **D2.m3** (owner, 2026-12-24): Men and women differ and are how a tribe goes on: "What is important
  to me is that we distinguish between men and women in Dust line, both are a resource for procreation
  and both have different attributes". Which attributes, and how procreation works, was not said.

- **D1.m4** (owner, 2026-12-25): The tribes are to differ in more than name and colour: "start the
  differing tribes milestone for Dustline". How they differ was not said; every choice below that
  carries it is a question. It supersedes the interim answer of Q1.i12.
- **D1.m5** (owner, 2026-12-26): A tribe can be conquered: "In Dustline the idea must be that you can not
  only destroy, but also conquer other tribes." How was not said, see Q1.m5. It supersedes what Q6.m3 said,
  that nobody can be taken over, and adds to the defeats of Q5.m3.
- **D2.m5** (owner, 2026-12-26): People take after their ancestors: "It should have a rudimentary genetic
  system, so that some stats of workers are influenced by their ancestors. a worker's stats makes him or
  her walk faster, gather faster, have more health and so on." Which attributes, and how they are handed
  down, was not said.
- **D3.m5** (owner, 2026-12-26): Women and men are made differently, evenly: "There are some inherent
  predispositions for men and women, as a matter of balance. Women are of course very valuable because
  they are the bottleneck of baby production, in the game."

The next six answer questions about D1.m5 to D3.m5 (owner, 2026-12-26).

- **D4.m5** Customs are deferred: "I would defer customs for now." Nothing new is built about them, those there
  are (Q3.m4) stay as they are, and the conquered live by the victor's rules. It answers Q2.m5.
- **D5.m5** The conquered may run away, and their work decides whether they can: "The conquered have to get jobs that deal
  with potential unwillingness.", and on the same day: "the conquered person has a risk to run away. That's why they
  need to be put into places of work where they can't run away, like a mine or a nursery or something". It answers
  Q8.m5.
- **D6.m5** What only one people builds comes with it: "The unique building comes with them". It answers Q4.m5.
- **D7.m5** A player who is conquered has lost: "when you get conquered you lose." It answers Q5.m5.
- **D8.m5** There are about ten professions, of several kinds: "Let's say we have 10 different professions, some
  for gathering resources, some for being soldier, some for being medics/nurses and so on." Which ten was not said.
- **D9.m5** There are about six values: "Let's get about 6 important values which are influences by gender and
  inheritance". Which six was not said, see Q1.m3.
- **D10.m5** The risk that a conquered person runs away gets smaller as time passes since they were taken: "the risk fades with
  time." (2026-12-26). It answers whether it fades in Q3.m5; how fast was not said.
- **D11.i24** (owner, 2026-12-30): The models live in this repository, with the recipes that build them. The owner had
  said of Household: "I think we shouldn't commit models to asset-tooling anymore, because it will bloat the repo. We
  should let the models be in household or create special kits and push them to moenarch-games, if we are dealing with
  shared assets." Asked whether the existing kits that only one game uses should move into that game, the owner
  answered "Yes". asset-tooling stays the tool.

### Applied from elsewhere

Not decisions about Dustline: words of the owner about other games, applied here by whoever ordered
this milestone and open to correction.

- **A1** (2026-12-24): the models are built with Blender. The owner said "start the generated castles
  for Siege, use Blender of course" and "start the next Railhead milestone, use Blender"; Dustline's
  kit follows from that.
- **A2** (2026-12-24): that kit lives in moritzbrantner/asset-tooling (#1366) and Dustline only pins a
  release of it, like the other games. The home was the requester's reading, not the owner's word.
  Superseded by D11.i24.

## Questions

- **Q1** Is the game called Dustline? *Interim:* yes; it is a working title. *Recommendation:* keep
  it until the owner has a name they like better.
- **Q2** How large is the land, and for how many tribes? *Interim:* the setup offers three: small
  (400 m square, up to 3 tribes), medium (520 m, up to 4) and large (640 m, up to 5). Every tribe
  starts beside a small site of its own; the rich ones lie between tribes, as far from one as from
  the next. *Recommendation:* keep the three. Five tribes on 640 m is what a browser simulates with
  room to spare; larger land needs longer hauls to be worth it, not only more room.
- **Q3** What do people need? *Interim:* food, water, sleep in a bed and care when wounded or sick;
  a day of needs lasts 170 seconds. Want lowers morale, dead companions and a change of profession do
  too; low morale slows people down and in the end they leave. Whoever goes hungry or thirsty for long
  dies. *Recommendation:* keep these; add warmth or storms only once this is fun to look after.
- **Q4** Which professions are there? *Answered by D8.m5:* about ten; which ones is Q13.m5. People without one
  gather, carry and help to build.
- **Q5** What does a change of profession cost? *Interim:* a first training takes 24 to 44 seconds and
  no scrap, but for the gear of those who bear arms (Q3.m7). A second one takes four times as long, costs 10 scrap, the whole skill is lost and the
  person's morale suffers for days. *Recommendation:* keep it. It hurts but can save a tribe that lost
  its last farmer.
- **Q6** Which buildings are there, and at what price? *Interim:* camp, shelter, greenhouse,
  condenser, workshop, storehouse, barracks, infirmary, guard post, mine and nursery; the numbers are in
  `building.rs` and are tuned by scripted matches, not by people playing. *Recommendation:* let the
  owner play a few matches and tune what feels slow or pointless.
- **Q7** How is a second base founded? *Interim:* a truck loads 60 scrap, 30 water and 30 food at the
  camp, drives there and unpacks; people are then told to move. A camp stands at least 80 m from any
  other. *Recommendation:* keep it: it costs a trip that can be raided.
- **Q8** How do the other tribes behave, and what makes one difficult? *Interim:* every enemy tribe
  has its own difficulty, and none gets anything for free: the levels are doctrines (`rival.rs`) that
  differ in how quickly they decide, how many they arm, whether they look at the odds, whether they
  guard their haulers and how early they strike. In scripted matches of all five peoples (small land, 500 each) a careful
  leader who never raids beats *easy* in 87 %, *normal* in 48 % and *hard* in 42 %; one who plays as *hard* does beats
  *normal* in about 55 %. *Easy* arms few, knows fewer trades and hardly dares to attack a camp; *normal* decides half as
  often as *hard* and arms half as many. They go for whoever holds what they
  need, the player or not. *Recommendation:* keep three levels and tune them once the owner has
  played against each, not before.
- **Q9** Does the player see the whole map? *Interim:* no. A tribe sees what its people, vehicles and
  buildings see and knows the rest as it last saw it; the setup offers less fog or none, see Q7.m3 and
  Q8.m3. The enemy tribes are led by the same knowledge as the player's. *Recommendation:* keep it.
- **Q10** How does a tribe grow? *Interim:* mainly by its own children, see Q3.m3. A wanderer still
  joins now and then, see Q4.m3. *Recommendation:* keep births the way to grow; it is what D2.m3 asks
  for.
- **Q11** What happens to vehicles without fuel? *Interim:* they limp home at a fifth of their speed.
  *Recommendation:* keep it until there is a way to bring fuel to a stranded vehicle.
- **Q12** Which look does the game have? *Interim:* the wasteland kit of
  moritzbrantner/asset-tooling#1366: people told by head, hands and silhouette, vehicles and buildings of containers, sheet metal and tarpaulin, clean light only where
  something still works. A tribe is told by the colour of its roofs, shoulders and bonnets. The ground, what grows on it
  and how everybody moves come from its `wasteland-field`.
  *Recommendation:* look at the kit's review pictures and say what is wrong with the direction
  before more of it is made.
- **Q1.i12** Which tribes are there? *Interim:* five, Lanternfolk, Rustmarch, Saltwalkers, Thornwell and
  Kestrels. They differed in name and colour only until D1.m4; what each is now is Q1.m4.
  *Recommendation:* see Q1.m4.
- **Q2.i12** What happens to the player's match when the player's tribe is defeated and others are
  left? *Interim:* it is lost; the player may keep watching while the others go on.
  *Recommendation:* keep it.
- **Q3.i12** How are matches kept? *Interim:* one match, saved when the player leaves it, every
  30 seconds, and when the page is hidden: in the browser's storage or a file. A save from another version
  of the rules is refused with a message, not converted. *Recommendation:* keep one; add named saves
  when somebody misses them.
- **Q4.i12** What may stop a match that nobody wins? *Interim:* the land itself. Every site runs dry for
  good, and the air does too: condensers draw on a store the whole land shares, 900 water for each
  tribe, and give less and less once half of it is gone. The drier it gets, the more tribes arm and
  dare. In the scripted matches every one now ends, two tribes on the largest land after 66 minutes in the
  middle and 102 at most, five after 76 and 106; before, five never settled it in 90. *Recommendation:* keep it instead of a time limit; tune
  the store of water once the owner has felt how long a match should last.
- **Q1.m3** Which attributes do people have, and how do men and women differ in them? *Interim*, after D9.m5: the
  six in the table; 100 is usual. Everybody who comes is drawn around the average of their sex, so the sexes
  overlap in all of them, and no profession is closed to anybody. Over all six the sexes come out even, and each
  is better made for some of the professions. *Recommendation:* keep attributes that each change something one
  can see, and keep the individual worth looking at.

  | Attribute | What it changes | Counts for | Women | Men | Spread |
  | --- | --- | --- | --- | --- | --- |
  | Strength | how fast somebody gathers and how much they carry, loading trucks, building, blows at arm's length; the strong eat more | hands, miners, scavengers, drivers, mechanics | 90 | 112 | 20 |
  | Toughness | how much they take before they fall, healing, falling ill, how soon they tire, how safely a mother gives birth | soldiers, farmers | 105 | 97 | 20 |
  | Swiftness | how fast they walk and run | hands, scavengers, medics, scouts | 97 | 103 | 15 |
  | Steadiness | shooting, making vehicles | soldiers, marksmen, mechanics | 102 | 98 | 20 |
  | Care | treating the hurt, growing food | nurses, farmers, medics | 107 | 94 | 20 |
  | Wits | how far they see, also at the wheel, and how fast they learn a trade and get better at it | scouts, drivers, marksmen, nurses | 102 | 99 | 20 |

  The spread was 10 to 12, then 12 to 16, and is wider so that it matters who is taught what, see Q1.m7.
- **Q2.m3** How does the player put people where they count? *Interim:* the + beside a profession lists
  who could learn it, the most suited first, with the attributes that count; the player picks.
  *Recommendation:* keep it; a button that picks for the player would take the decision away.
- **Q3.m3** How does procreation work, and how does it fit into a match of 15 to 90 minutes?
  *Interim:* childhood is compressed and the years of grown people are not counted.
  - *Couples:* a single woman and a single man of one base who are not close kin find each other
    after a while and stay together until one dies or leaves. The player can bring two together sooner, see
    Q12.m5. Six couples start the match, two of them expecting.
  - *Conception:* 110 s on average for a couple that is at home, fed and unhurt, while the base has
    food, water and a bed for every grown person, morale of at least half, and no shots near the camp for 25 s.
    After a shelter or a camp has fallen nobody dares for 170 s. The leader can ask everybody to wait.
  - *Pregnancy:* 150 s. In the second half she does no heavy work, does not fight and walks slower;
    a wound can cost the child (10%, later 25%), and so can a long march late on.
  - *Birth:* goes wrong in 10% of cases alone, about 5% with a nurse near and 1.5% with an infirmary
    too; hunger, wounds and being far from home raise it. The mother then bleeds and a medic can still
    save her; a third of such children do not live. She is spared for 60 s afterwards.
  - *Childhood:* a year lasts 22 s. Infants are kept indoors for three years; children eat and drink
    less and sleep beside their parents (Q5.m7), lend a hand with small loads from ten on and are grown at sixteen, after about six
    minutes, if they were fed. Then they learn a profession.
  - *Inheritance:* see Q12.m5.

  *Recommendation:* keep it and tune the 110 s once the owner has played; it decides how fast a tribe
  grows more than anything else.
- **Q4.m3** Do people from outside still join? *Interim:* rarely: one wanderer every 240 s, and only to
  a tribe that has children or expects some, free beds, supplies and high morale. *Recommendation:* keep
  it as a small reward; it cannot replace births.
- **Q5.m3** What is a defeat? *Interim:* one of four. *Conquered:* the last camp is another tribe's and
  nobody is left who fights, see Q1.m5. *Destroyed:* no camp and nobody who fights.
  *Deserted:* no grown people left. *Childless:* no woman and man, girl or boy, are left between them
  and nobody expects a child; the tribe then lasts another 340 s, which the player sees counted down,
  and people taken in meanwhile can still save it. *Recommendation:* keep all four; the last makes
  losing the last women or men a defeat one can see coming.
- **Q6.m3** What becomes of the people of a beaten tribe, and of children in a war? *Interim:* nobody can
  aim at, order an attack on or run over a child, and no child is shown being hurt. Children go
  indoors when enemies come near. When a shelter or camp falls, each child in it is lost off screen
  with a chance of one in four, and the news says so. What becomes of the grown is Q1.m5 since the owner's
  D1.m5. *Recommendation:* keep the rules about children.
- **Q7.m3** How does sight work, and what can a scout do? *Interim:*
  - *Range:* grown people see 42 m, children 26, vehicles 46, a camp 55, other buildings 24, a manned
    guard post 72 and a scout 68; a person's eyes add or take some. High ground adds up to a third,
    hollows take a little. Hills, ruins and rocks hide what is behind them, buildings do not. Whoever
    sleeps or is indoors sees nothing. A shot gives the shooter away for 3 s.
  - *Memory:* land once seen stays known, with the buildings and deposits as they were last seen. People
    and vehicles are remembered for 90 s, where they were.
  - *A scout* walks a fifth faster, carries food and water for two days, is seen only from less
    than half as far as others, and explores by itself: unknown land first, towards the others, then camps
    and sites nobody looked at for long. It measures what is left at a site and counts who lives in a camp;
    everybody else only estimates.
  - *Orders:* nobody can be attacked who was never seen; an order against somebody out of sight goes to
    where they were last. Trucks haul only from sites the tribe has found.

  *Recommendation:* keep it. A scout with a vehicle of its own is the next step if scouting on foot
  feels slow on the large land.
- **Q8.m3** How much fog is there by default? *Interim:* the land starts unknown. The setup also offers a
  known land, with its sites but not who is there, and no fog. *Recommendation:* keep the unknown land
  as the default; it is what makes scouts worth their food.
- **Q9.m3** What does the player learn about the others? *Interim:* what the tribe knows. The panel at the
  top right shows a number a scout counted, "n+" for what others saw, how old it is, and "?" for a tribe never
  seen; news comes only of what was seen or concerns the own people. Whoever has lost, and everybody once
  the match is over, sees everything. *Recommendation:* keep it.
- **Q10.m3** How does one see who is a woman, a man or a child? *Interim:* by outline first. Women are
  narrower and 1.70 m tall, with a skirt or a long coat and long hair; men are broader and 1.84 m, with
  trousers and a beard; children are smaller, in two sizes, and wear no sign of a profession. An
  expecting woman shows it from about a third of the time on, and has a gold mark from nearby. Skirts
  and beards are what still reads from 75 m up, not a claim about who wears what. *Recommendation:*
  look at the review pictures of the kit and say whether that is the look; the parts are exchangeable.
- **Q1.m4** What is each of the five? *Interim:* a way of surviving from which both its strength and its
  price follow, never a bonus by itself:
  - *Lanternfolk* keep a lamp burning: nobody is left out. The young learn early, wanderers come
    1.6 times as often and they share water, but every death weighs 1.4 times as much.
  - *Rustmarch* trust in engines: cheap, quick, armoured vehicles, but a third more fuel, which nobody can make, poor
    harvests and few children, born at a higher risk.
  - *Saltwalkers* own what they can carry: camps for next to nothing, quick feet, quick building, but walls of
    sailcloth and small stores.
  - *Thornwell* dug one well and never leave it: water from the ground, rich harvests, large families,
    thick walls, but never a second camp, a worse aim abroad, and only men bear arms.
  - *Kestrels* are few and waste nobody: they see and shoot farther and are well taught, but begin with
    24 people, learn slowly and raise few children.

  *Recommendation:* keep the five ideas; play one match with each and say which idea does not carry.
- **Q2.m4** What does only one tribe have? *Interim:* one thing each, and a start of its own. A lantern
  house (a school for children from ten on, a light that is seen from afar, comfort in grief); a ram (an armoured gun that
  breaks walls); a salt wain (a hauler for 90 that draws water from the air as it goes); a deep well (one,
  beside the only camp, on water nobody else can reach); an eyrie (a lookout for two that outranges a guard post). The
  Rustmarch begin with a workshop, the Saltwalkers with a wain instead of a buggy, the others with two
  who know a trade or a medic. *Recommendation:* keep it to one each until the owner misses something; a second
  should again be a thing to do, not a number.
- **Q3.m4** How do customs about women, men and children differ? *Interim:* the rules of Q1.m3, Q3.m3 and
  Q6.m3 hold for everybody, except:
  - *Lanternfolk:* women and men share every trade and every danger. Children from ten on learn in the
    lantern house instead of only lending a hand, and are what they learned on the day they are grown.
  - *Rustmarch:* a mother is spared 18 s instead of 60 after a birth, and childhood is a tenth shorter; births
    go wrong 1.6 times as often, and couples wait 1.3 times as long.
  - *Saltwalkers:* children are born on the road as safely as at home, and a march never costs a child.
  - *Thornwell:* the well passes from mother to daughter; women hold it, men stand guard. Women cannot
    become soldiers. This is the one place where a trade is closed to a sex, against Q1.m3, and it is told as
    the tribe's price: half of its people cannot fight. Couples wait 0.7 times as long.
  - *Kestrels:* daughters and sons are raised long, by both parents: childhood lasts a quarter longer and
    couples wait 1.5 times as long, but whoever learns a trade starts it better than others.

  *Recommendation:* keep them. Each costs something, none closes the game to women or men. Say so if Thornwell's
  should be the other way round, or go.
- **Q4.m4** How is a tribe recognised? *Interim:* by outline first, colour second. Each has a camp of its
  own (lights on lines, chimneys and a cog, sails, a hedge and a living roof, winged spires), a sign on a pole, something
  every one of its people wears, and its own building or vehicle. The shapes come from the wasteland kit; the
  game gives the colour. *Recommendation:* look at the five camps side by side (`docs/peoples.jpg`) and say
  which one does not read.
- **Q5.m4** What is the player told about a neighbour? *Interim:* nothing but "?" until somebody of theirs or a
  building was seen; then its name and, in the panel at the top right, what it is strong in, what it lacks and how it fights.
  The enemies' leaders are held to the same: they reckon with what a people is only after they have seen it.
  In the setup an enemy can be left "?" and is then drawn, unseen like everything else. *Recommendation:* keep it.
- **Q6.m4** Who leads which tribe in a match? *Interim:* the player picks any of the five; each enemy is one the player names, or
  drawn by the seed. No tribe is in a match twice. *Recommendation:* keep it. Two of one people would need a
  second set of signs.
- **Q7.m4** How even must the five be? *Interim:* over all lands each people wins between 40 and 60 of a
  hundred matches when an ordinary leader leads both sides, and no pairing is decided in the setup (none beyond
  90 to 10). The land may favour some: many neighbours close by suit the Rustmarch, wide land the Kestrels. Measured on
  2026-12-27, 320 matches on each land (16 seeds, each pairing from both places), won in %:

  | | Small | Medium | Large | all |
  | --- | ---: | ---: | ---: | ---: |
  | Lanternfolk | 73 | 60 | 46 | 60 |
  | Rustmarch | 43 | 48 | 46 | 46 |
  | Saltwalkers | 59 | 45 | 52 | 52 |
  | Thornwell | 48 | 32 | 48 | 42 |
  | Kestrels | 27 | 66 | 59 | 51 |

  | won in % against | Lanternfolk | Rustmarch | Saltwalkers | Thornwell | Kestrels |
  | --- | ---: | ---: | ---: | ---: | ---: |
  | Lanternfolk |  | 68 | 58 | 57 | 55 |
  | Rustmarch | 32 |  | 43 | 55 | 52 |
  | Saltwalkers | 42 | 57 |  | 59 | 49 |
  | Thornwell | 43 | 45 | 41 |  | 42 |
  | Kestrels | 45 | 48 | 51 | 58 |  |

  All lands together are within the band, the Lanternfolk at its upper edge. On small land they win too much and the Kestrels
  too little. Since a camp can be taken the Thornwell won up to 70 of a hundred. Their
  harvest, well, walls, families and aim were each tried and are not why: their leader raided less than half as often as
  the others and kept more guards, and whoever stays at home wins. It is led like the others now; they still shoot worse
  abroad than before (0.85 instead of 0.95 of usual), and others reckon their camp 1.1 instead of 1.4 times as hard to take. A person who plays
  them and never raids may still find them strong. Over all lands a figure is of 384 matches and may be off by five either
  way. *Recommendation:* keep the band over all lands and let the land favour some. Tune against
  people who play once the owner has; scripts do not use what is special as well as a person can.
- **Q8.m4** What keeps well matched tribes from outliving each other for ever? *Interim:* the drying air also
  takes heart: from the moment condensers draw less, couples have fewer children, down to a twentieth, and
  the news says so. Thornwell's couples trust in their well until the ground is empty too. Before, up to one in ten
  matches between two led tribes was undecided after 90 minutes; now none is after 120. *Recommendation:* keep it; it is
  what the settlers of such a land would do, and it is felt only late.
- **Q1.m5** How is a tribe conquered? *Interim:* a camp yields to three soldiers of one tribe (marksmen do not count, Q3.m7) who stand in it for
  15 seconds while nobody there can fight any more. It is theirs then, with its buildings, its store, the
  vehicles beside it and everybody near it who does not fight; with a tribe's last camp goes everybody of
  that tribe who does not. Fighters who are away fight on, and may win the camp back.
  - *Quarter* is what decides between taking and destroying: a tribe that gives it (the usual) spares who does
    not fight, and they do not shoot at it. One that gives none shoots everybody, is fought by everybody to
    the last, tears camps down, and only children come to it. It can change its mind at any time.
  - *Leaders* weigh the same: they spare whom they can hope to take, and bleed whom they cannot. With 130
    people they burn camps instead of feeding more.

  *Recommendation:* keep it. It makes a careful attack worth more than a massacre, and a tribe's women the
  most that can be won or lost.
- **Q2.m5** Whose ways do the conquered follow? *Answered by D4.m5:* the victor's in everything: who may bear arms
  from now on, how fast they learn, how many children they have. What they know and what they are stays with
  them, and the panel says which people they came from.
- **Q3.m5** How fast does the risk that the conquered run (D5.m5) fade, does it end, and does anything but time move it? *By
  D10.m5* it fades with time. *Interim:* whoever was just taken would run with a chance of 20 in 100 for each day of
  open work, and by more the more of their own were mourned when they were taken. It falls by 10 a day (a day is not quite three
  minutes) until it is nothing; then they may work anywhere, like everybody else. Nothing but time moves it, neither food nor a
  bed nor care. The panel says how high it is and when it will be over. They work as well as anybody meanwhile. Whoever is won back by their own tribe is
  willing at once. *Recommendation:* keep all of it; two to five days are long enough to need closed work and short enough that
  taking people pays.
- **Q4.m5** What comes with a people that only it has? *By D6.m5:* its building goes on working for the victor: a lantern
  house teaches, a deep well draws what its ground still holds, an eyrie can be manned. *Interim, beyond the
  words of D6.m5:* its vehicle likewise, and the right to build and make both, as long as one grown person of
  that people lives with the victor. Even the Thornwell keep a camp they took, though they never found one.
  *Recommendation:* keep it; it makes whom one takes first a choice, and those people worth keeping.
- **Q5.m5** When is a player conquered? *Interim:* when the last camp is taken and nobody fights any more: the match ends as a
  defeat (D7.m5), and the player may watch their people live on under others. The camp shows a warning
  with the seconds left while it is held. With fighters left the match goes on, and they can win the camp back.
  *Recommendation:* keep it; the last fighters rarely turn it, but it is the player who should see that.
- **Q6.m5** What does an order to go somewhere mean once they are there? *Interim:* to guard the place: they fight whoever comes
  near, and by turns, never more than half of them at once, they go home to eat, sleep and heal, whoever has the least left first. Only
  somebody who starves does not wait for a turn. It replaces "stay there", which let guards of a far place starve. *Recommendation:*
  keep it; a guard far away takes twice the people, which is its price.
- **Q7.m5** Does the game need trade and treaties? *Interim:* neither exists; every tribe is every other's enemy.
  *Recommendation:* not yet. Trade needs tribes that lack different things, and today all of them run short of the same
  two, scrap and water, so there would be little to exchange. What a war lacks is a way to end it short of
  conquest: if more is wanted, begin with a truce that either side can offer and break, bought with goods a truck
  has to bring. It uses the hauling, the raids and the guards that are there; a market would need rules of its own.
- **Q8.m5** From which work can the conquered not run (D5.m5)? *Interim:* from *closed* work: whatever is done in the camp and its
  buildings, in greenhouse, mine, workshop, infirmary and nursery, building and mending. *Open* is what is done out on the land: gathering,
  hauling, scouting, fighting away from home. Whoever is taken is kept in at first, and the player lets them out one by one or all
  together; the panels say which work is which and how likely each would run. *Recommendation:* keep that rule.
  The *mine* is new: up to four miners dig scrap or fuel, whatever the camp is shorter of, out of what lies under it, 500
  in all. So is the *nursery*: two nurses in it look after eight children each, who grow up 70 % faster.
- **Q9.m5** What becomes of somebody who runs? *Interim:* they are back with their own people if those still have a camp, and gone into
  the wasteland if not. They take nothing along. *Recommendation:* keep it; it gives a beaten neighbour
  a reason to hold out, and the victor one to finish what was begun.
- **Q10.m5** Do conquered children count as conquered? *Interim:* no child runs, and none is kept in; by the time they are grown they
  have settled. *Recommendation:* keep it; they grow up as the victor's own.
- **Q11.m5** How many people does a closed place hold? *Interim:* as many as have work there, and the camp everybody, though whoever has no
  work there stands about and eats. *Recommendation:* keep it; the price of too many captives is then food, not a rule of its own.
- **Q12.m5** How do people take after their ancestors (D2.m5, D9.m5)? *Interim:* a child has each attribute from its mother or
  from its father, two times in five each, and one time in five from neither. What is handed down is what sets the
  parent apart from their sex, give or take a little: the daughter of a father who is strong for a man is strong for a
  woman. The panel says what somebody has from whom. *Find a partner*, for whoever is single, lists who would have
  them and what their children would be like on average; left alone, singles find each other by chance. Nobody is
  brought together who mourns somebody close, is close kin or might still run away (D5.m5). Better leaders do the same.
  Where nurses look after the children they take more after the better parent (Q5.m7).
  Measured on 2026-12-29: in a match of about 40 minutes the average of a tribe's values moves by 11 in 100, before by 6, and those
  born to a tribe are now 1 to 4 in 100 better at what they are best at than its founders, before no better. Bringing people together on
  purpose is still worth nothing that can be measured (1 of 100, give or take 8, 160 matches).
  *Recommendation:* keep the rule as it is told here; it can be said in a sentence, and two people good at the same thing have children
  who are better at it than most. If descent is to decide more, let the player choose who has children first while beds
  are short; making children differ more from each other would only add chance.
- **Q13.m5** Which are the ten professions (D8.m5)? *Interim:* four bring something in, two make things go, two bear arms, two
  look after others; half of them do closed work, from which nobody runs (Q8.m5):

  | | Closed work | Open work |
  | --- | --- | --- |
  | Bring something in | farmer, *miner* | *scavenger*, driver |
  | Make things go | mechanic | scout |
  | Bear arms | | soldier, *marksman* |
  | Look after others | medic, *nurse* | |

  New are the four in italics. The miner digs in a mine; the scavenger gathers scrap and fuel twice as fast as a hand and
  twice as far away, between hands and trucks; the marksman outranges a soldier and is worth little on the move or up
  close; the nurse works in a nursery and helps at births, which was the medic's. They wear the garb of the six there are in
  other colours, and mine and nursery use two buildings there are, until the owner has settled which ten there are.
  What each is worth to a leader that weighs what is worth going out for, as matches lost in 100 without it, against *normal* on seeds
  nothing was tuned on (1001 to 1400; small: 400 matches, medium and large: 240; a figure may be off by 6 on small land, by 8 on the others):

  | Without | Small, before | now | Medium, before | now | Large, before | now | Where it pays |
  | --- | ---: | ---: | ---: | ---: | ---: | ---: | --- |
  | farmers | 33 | 32 | | | | | always; Kestrels, who are few, miss them half as much |
  | scouts | 21 | 19 | | | | | wherever there is fog; on a clear day nothing |
  | drivers | 26 | 10 | | | | | where the camp hauls; Lanternfolk and Kestrels hardly miss them on small land |
  | mechanics | 2 | 4 | 16 | 7 | 7 | 7 | Rustmarch above all, who lose 30 without; the others can do without |
  | soldiers | −15 | 22 | −6 | 12 | −15 | 8 | wherever camps are to be taken; before, marksmen did it better |
  | nurses | −7 | 12 | 2 | 10 | −9 | 0 | small and medium land |
  | medics | −1 | 6 | 10 | 3 | 3 | 0 | small land, where few fight and each counts |
  | marksmen | 0 | 1 | 10 | 6 | −6 | −1 | medium land, barely |
  | scavengers | −4 | −6 | −1 | −3 | −3 | −1 | without trucks: 16 on small land, 15 on medium; before 2 and 4. With trucks they rather cost |
  | miners | 0 | 1 | 0 | −1 | 0 | −5 | without trucks: 16 on small land, 8 on medium |

  Medic, marksman and scavenger were looked at again on seeds 1401 to 1800: 8 (give or take 4) for the medic on small land, 5 (give or
  take 5) for the marksman on medium land. A tribe without trucks wins less often than one that hauls, with miners and scavengers too: 28 instead of 45 of 100
  on small land. It is a way to play, or what is left when the trucks are lost; no leader chooses it by itself.
  *Recommendation:* keep the ten. The marksman is still the weakest: before raising a number, see whether a person who posts them behind walls or on
  high ground, as no leader does, gets more out of them. Let leaders that haul teach fewer scavengers.
- **Q1.m6** What does a raid bring home? *Interim:* people, vehicles and what they carry, not only shots. Whoever does not
  fight and is reached far from their camp (90 m) by an armed enemy who gives quarter gives up, unless one of their own who can
  fight is within 48 m. On foot one has to come within 6 m, 10 m to a slow vehicle, with a manned gun 15 m. The driver
  drives the truck to the captor's camp with its load. Those who are taken count as conquered (D5.m5): they are kept in at first and
  may run. Who gives no quarter shoots instead and takes nobody. *Recommendation:* keep it; it is one rule for
  hauling, gathering, scouting and raiding, and the answer to it, an escort, was there already.
- **Q2.m6** What is scrap for once the camp stands? *Interim:* plates. A soldier or marksman at a camp puts a set on for about 10 scrap (Q2.m7)
  while the tribe has a workshop somewhere; it stops two fifths of a hit for as long as they live, but nothing of a marksman's round
  or a gun on wheels. Before Q2.m7 and Q3.m7 a leader without plates won 5 of 100 fewer, which may be
  chance, and scrap piled up; after 30 minutes 96 (small land) to 236 (medium) lie in store now, before 131 to 383. *Recommendation:* keep it, and
  play with it; it gives marksmen and buggies somebody to be good against.
- **Q3.m6** Who may take the wounded? *Interim:* a medic saves the wounded of an enemy too where nobody of theirs can fight
  within 30 m, and those are the medic's tribe's then. Whoever falls bleeds for 80 seconds instead of 50. *Recommendation:* keep
  it; holding the field after a fight is now worth something.
- **Q4.m6** How does an army live on a long way? *Interim:* a truck told to escort people loads up to 20 food and 20 water at the
  camp and feeds who is within 26 m of it. *Recommendation:* keep it, and watch whether anybody uses it; leaders do beyond 220 m.
- **Q5.m6** How should a leader go out? *Interim:* a second camp gets four soldiers who stay there and guard posts first; trucks are
  replaced before guns and plates are bought; guns on wheels go with those on foot instead of ahead of them. Leaders no longer call everybody back when their camp is
  attacked: that cost a plan about 15 of 100 matches, and nobody plays that way any more.
  What going out is worth now, against *normal*, in % of matches won (small: 120 matches, medium and large: 200, guards only 80
  there; a figure may be off by seven to eleven):

  | | Small | Medium | Large |
  | --- | ---: | ---: | ---: |
  | stays at home | 4 | | |
  | only guards what it hauls, never attacks | 23 | 30 | 30 |
  | attacks camps, never raids | 37 | 52 | 45 |
  | raids too | 52 | 48 | 52 |
  | weighs both, escorts and plates | 52 | 46 | 61 |

  Before, raids were worth nothing on small land and cost 6 to 10 on the others. On medium land they still are not worth it.
  *Recommendation:* keep it, and play on medium land before tuning it.
- **Q1.m7** How much does it matter who does a job? *Interim:* a lot. What somebody gets done in a trade grows with the third
  power of how well they are made for it, so a tenth more of what counts gives a third more done; and people differ more
  (Q1.m3). The panel says it as a number (×1.3), beside what they would be better at and whom the choice takes away: whether she
  expects or nurses a child, or that he is a driver now. Before, a tribe that placed people without looking won as often as one that
  looked (1 of 100 fewer, give or take 4); now it wins 10 fewer, one that gives everybody the work they are worst at 18 fewer (3 before), and one that
  goes by sex alone 11 fewer on small land (880 matches each, 400 for the last, on seeds nothing was tuned on). *Recommendation:* keep it. If it should decide less, let it grow with the square; do not make people more alike.
- **Q2.m7** What does the mechanic's skill buy? *Interim:* cheaper plates. They are made in a workshop, a set for 10 scrap with ordinary
  hands, 5 with the best and 20 with the worst, and without a mechanic there are none. *Recommendation:* keep it.
- **Q3.m7** What sets a soldier and a marksman apart? *Interim:* three things. Only soldiers can take a camp, so a tribe of marksmen
  conquers nobody. A marksman hits the gunner of a gun on wheels, but less than half as often within 16 m. And the rifles cost scrap, 10 for a
  soldier and 25 for a marksman, where they were free. *Recommendation:* keep it; the price alone did not make a difference,
  who can take a camp did.
- **Q4.m7** What does a medic do for a fight? *Interim:* gives fighters back. Whom a good medic saves is well enough to fight on and does what they
  were told to; and who is wounded but still stands is patched up on the spot. Medics go along, one for every ten. The news says who saved
  whom, and of whoever bled to death whether no medic was near or there is none. *Recommendation:* keep it.
- **Q5.m7** What does a nurse change but how fast children grow? *Interim:* two things. Where nurses look after all children, mothers are
  up twice as soon and have the next child twice as soon. And a child takes more after the better of its parents in each value,
  the more of its childhood it was looked after. For that to count children need no bed of their own: beds kept couples from having children for
  more than half of a match, whatever else a tribe did, and the owner sees women as what limits births, not huts.
  *Recommendation:* keep it.
- **Q6.m7** What is there for scavengers once the wrecks nearby are gone? *Interim:* the battlefield. Whoever bore arms leaves 6 scrap where they
  fell, and a machine that was shot leaves 100, before 45. *Recommendation:* keep it; it is a reason to hold the field after a
  fight, as in Q3.m6.
- **Q7.m7** How does a leader choose what to teach? *Interim:* a hard one reads the match: medics for those under arms, nurses for the children,
  scavengers for the wrecks in reach, marksmen once it met guns on wheels and few where camps are near each other, miners
  where nobody hauls. It teaches who is best made for it compared with what else they could do. Easy and ordinary ones
  go by fixed numbers. *Recommendation:* keep it; it is how the numbers in Q13.m5 were measured, and a hard enemy plays better by it.
- **Q8.m7** What is a mine for? *Interim:* scrap without anybody going out. Miners dig twice as fast as they did, and a camp still has
  500 in the ground. Without trucks a tribe wins 16 of 100 more on small land with three miners than without any, 8 on medium;
  one that hauls does not miss them. *Recommendation:* keep it: a mine is what a tribe lives on that does not go out, and work for those who might run.
- **Q1.m8** What becomes of a camp once it is taken? It goes on from Q1.m5. *Interim:* the victor chooses. They *hold* it, with its store,
  its walls and what lies under it; they *burn* it, and all who live there walk to their next camp with as much as they can carry of what that
  lacks, while the rest lies there for anybody; or they *let the captives go*, then or later, who join their own people again if those
  have a camp and else are gone. Before, a taken camp could only be held, and most were lost again.
  Which is best could not be shown. The same match went on in each way from the first camp a hard leader took, on small land with two enemies. While the
  numbers were tuned, large camps looked worth taking home, small ones worth letting go, and holding looked worst while others were left. On 680 camps of seeds nothing was
  tuned on, nothing of that was left: it won 76 of 100 when it held them all, 77 when it burnt them, 77 when it let everybody go and 76 when it chose, each give or take 3, and
  no kind of camp stood out. So this is a choice of how to play and not yet one that decides a match. *Recommendation:* keep the three ways, and make them
  differ in what they are worth next.
- **Q2.m8** How likely do the conquered run, and for how long? It goes on from Q3.m5 (D5.m5, D10.m5). *Interim:* somebody who was just taken runs from a
  first day outside with a chance of about half, more if many of theirs were mourned, and is settled after four days, or up to six. Nothing but time moves
  it. Before, it was one in six and two to five days, and it made no difference whether anybody looked where they worked. *Recommendation:* keep it.
  Four days are eleven minutes: long enough that waiting has a price in food and water, short enough that it is worth paying.
- **Q3.m8** Where can they run? It goes on from Q8.m5. *Interim:* closed work is as it was. But whoever is let out can run whenever they are not at closed
  work, also while they stand about in the camp, and before only while they gathered, hauled or scouted, which was a sixteenth of
  their time. Whoever is kept in runs only on the walk from a burnt camp. It is what made the place of work matter: from the same 680 camps as in Q1.m8 a leader who
  put captives to closed work won 76 of 100, one who gave them any work 65, and one who sent them all out 61, each give or take 4. In 200 whole matches on unused seeds a hard leader
  against two ordinary ones wins 68 of 100, 22 fewer with everybody outside and 27 fewer without giving quarter, each give or take 8; before, it won 28, and where captives worked
  made no difference. *Recommendation:* keep it.
- **Q4.m8** What does somebody who runs do? It goes on from Q9.m5. *Interim:* they go to their own people or, if those have no camp, to the nearest others who
  give quarter, tell them where the camp is and who lives there, and take up arms, if the customs there let them. Before, they were gone if their
  people were, and nobody missed them. It is the only thing the unwilling do, and they do it by running. *Recommendation:* keep it. Whoever is
  let go bears no grudge and does neither.
- **Q5.m8** May captives bear arms? *Interim:* not until they have settled, and those who fought have to give up their rifle and their trade. Before, whoever
  let everybody out had them under arms at once, and that was the best use of them. *Recommendation:* keep it; settled captives are the soldiers one waits for.
- **Q6.m8** What is there to do for them where they cannot run? It goes on from Q11.m5 and Q8.m7. *Interim:* no new places, but the mine is worth more: miners
  dig water too, half as fast as scrap or fuel, whatever the camp is shortest of, out of the same 500. Water is what every match runs out of. A leader sinks up to two mines for
  captives. Whoever takes over a greenhouse or an infirmary sets one of the own people free for a rifle. But which closed work it is hardly matters: with everybody in the mine a leader won
  77 of 100, with each at what they are best at 76, and with nobody placed on purpose, only kept in, 74, each give or take 3. *Recommendation:* keep it; “everybody into the mine” is still as good as anything.
- **Q7.m8** Who drinks first, people or fields? *Interim:* people. Farmers stop as long as there is food for two and a half days and it lasts longer than the
  water does; their panel says so. Before, tribes died of thirst beside 450 food, and every captive was one mouth more. *Recommendation:* keep it; it holds for everybody
  alike and takes a chore from the player.
- **Q8.m8** What does a player know before taking a camp? *Interim:* once a scout has counted it, its panel says how many who do not fight and how many children it
  would bring, how much closed work there is and what is left to dig for; beside it stands for how many more there is closed work at home, and for how many days food and
  water. A camp that was taken shows its captives, how many of them have closed work, and when all have settled. The three ways of Q1.m8 are buttons there. *Recommendation:* keep it.
- **Q9.m8** How does a leader decide about a camp and its people? It goes on from Q7.m7. *Interim:* easy and ordinary ones hold every camp. A hard one holds it against the last enemy;
  while there are others it takes the people home if they are 45 or more and there is food and water for two and a half days, and lets them go otherwise. It
  gives captives the closed work each is best at and has the own people it frees learn to fight. Every leader now takes the camp where most of its own people live for its home, not one full of
  captives, and strikes with the soldiers of all its camps. On unused seeds its choice about the camp was worth nothing (Q1.m8), and what it does with the captives was (Q3.m8). *Recommendation:* keep it until
  the three ways differ.
- **Q10.m8** Why did people leave beside a full store? *Interim, and rather a fault than a choice:* crews waited in their vehicles without a meal, whoever stood against a
  parked vehicle could not get past it, besieged people did not dare to go to the store, and a vehicle whose errand ended far out stayed there with its crew. Now
  crews get off to eat, people climb over what is parked, whoever would die of thirst runs to the store under fire, and a vehicle without orders far
  from any camp drives home. In six matches on medium land 7 people left beside a full store, before 88. *Recommendation:* keep it.
- **Q11.m8** By how much should each difficulty beat the one below, and what makes the hard one hard? It goes on from Q8 and Q7.m7. *Interim:* as leaders of the same
  tribe on the same land, one against one, the better one wins at least 60 of 100, that is three matches for every two it loses, on every size of land. That is
  what somebody who plays a handful of matches can notice, and it leaves the lesser one a chance. A hard leader had fallen to 48, 37 and 41 of 100 against an
  ordinary one (small, medium and large land, 200 matches each on seeds nothing was tuned on). It kept a farmer for every six mouths, as the ordinary one does, but wants twice the
  share under arms: the hands were missing, and the food nobody ate cost the water. On wide land it marched as early and as weakly as on small land. Now it has a farmer for thirteen,
  and on medium and large land runs one more truck, scout and buggy and marches with three more soldiers and a greater advantage. On the same seeds it wins 82, 72 and 63;
  an ordinary one wins 97, 94 and 84 against an easy one, before 86, 92 and 76. A careful scripted player wins 36 of 40 against easy, 17 against ordinary and 8 against hard.
  Nobody gets anything for free. *Recommendation:* keep it. Large land is the weakest step; look there first if hard feels like ordinary.
- **Q12.m8** How do holding, burning and letting go come to differ in what they are worth? It goes on from Q1.m8. *Interim:* they do not yet. The likely reason is that the choice
  comes late: with two enemies on small land a hard leader takes the first camp after half an hour, when three quarters of the match are over, and 58 of 100 matches end before
  anybody taken could have settled. What a camp brings later, and what it costs, hardly comes to pass. Tried and dropped: that whoever is kept in without closed work runs as well,
  half as easily as from the open, so that the places in the camp and at home would count. On 175 camps large ones then looked better held; on 496 others they were not (1 of 100 fewer than
  let go, give or take 8). *Recommendation:* let the first camps fall earlier, in the first half of a match, for instance outposts that are weaker and worth taking, and measure
  the three ways again before their numbers are moved.
- **Q1.m9** What makes a camp fall early enough to matter? It answers part of Q12.m8. First the explanation there was tested under the old rules: a large camp handed over after
  ten minutes was best held (62 of 100 won, 36 when its people went free, 26 when it burnt, 117 camps, each give or take 11), one handed over after 25 minutes made no difference.
  *Interim:* every tribe has an *outpost* from the start, about a hundred metres aside: eight of its founders, two of them with rifles, a small store, a mine and a greenhouse. Thornwell, who
  never have a second camp, have the store and both works at home. The other way tried, leaders who found a second camp themselves early on, brought a first taking in the first half of
  35, 50 and 68 of 100 matches (small, medium, large land, two enemies); outposts brought 75, 90 and 80. On unused seeds it is 94, 88 and 88, before 15, 36 and 49. One against one it is 42, 39 and
  18, before 1, 5 and 11: there the match often ends soon after. *Recommendation:* keep outposts.
- **Q2.m9** When is which of the three ways best? It goes on from Q1.m8. *Interim:* it turns on how many grown captives there are for each grown person of one's own. On 540 camps of
  unused seeds, played on in every way: with 50 or more for a hundred, holding won 42 of 100 and letting go 31 (11 more, give or take 9); with fewer than 35, letting go won 46 and holding 40
  (6 more, give or take 6). On 427 camps of the seeds it was tuned on it was 15 and 18 more, give or take 9 and 7. In between all three were worth the same. Burning is a good second in both and clearly best in neither: a small camp
  that falls in the first minutes, while few people live at home, comes nearest (36 of 100, held 21, let go 25). Tried for it and dropped: that captives without work have to be
  watched, three by each soldier, and that whoever burns a camp takes its shelters along. Neither gave burning a place of its own. *Recommendation:* keep the three. Burning is
  what remains to whoever wants the people and cannot spare the soldiers; whether it needs more than that is best said after playing.
- **Q3.m9** How does a hard leader decide? It goes on from Q9.m8. *Interim:* it lets fewer than 35 captives for a hundred of its own go, brings up to 70 home if there is food and water
  for two days, and holds the camp if there are more. On those 540 camps it wins 50 of 100; if it always held 42, always burnt 43, always let go 43, each difference give or take 5. Before,
  the choice was worth nothing. Leaders go for camps of up to sixteen people from the fourth minute on, with five soldiers or more. *Recommendation:* keep it.
- **Q4.m9** How fast do the conquered settle? It goes on from Q2.m8 (D5.m5, D10.m5). *Interim:* the risk still fades with time, but faster among many who belong to the tribe and with closed work
  they are good at, in about two days at best; slower among their own people with nothing to do, more than a week. So it matters where they live and what they do.
  After ten minutes with a large camp a leader who gives each captive the work they are best at won 50 of 100, one who sends all into the mine 37 (13 more, give or take 8). With a small
  camp it made no difference: there are too few of them. *Recommendation:* keep it.
- **Q5.m9** What happens on the way home from a burnt camp? It goes on from Q3.m8. *Interim:* nobody runs who walks within thirty metres of a soldier of those who took them. Leaders have their soldiers
  walk along. *Recommendation:* keep it: it gives the soldiers something to do that one can see.
- **Q6.m9** Where do captives sleep? *Interim:* those with closed work sleep where they work and need no bed. Before, they took the beds that births need, and a tribe with many captives stopped
  growing. *Recommendation:* keep it.
- **Q7.m9** What becomes of captives who are let go when their people are no more? It goes on from Q1.m8. *Interim:* half of them stay of their own accord and are settled at once; the others leave. Before, all left.
  *Recommendation:* keep it.
- **Q8.m9** What does a player see to choose by? It goes on from Q8.m8. *Interim:* the panel of a taken camp says how many captives there are beside how many of one's own, for how many days food and water would last
  at home with them, how much closed work and how many beds are free there, and who would stay if they were let go; pointing at it tells the rule of thumb of Q2.m9. An enemy's camp shows the first two
  numbers before it is taken. *Recommendation:* keep it.
- **Q9.m9** What else was wrong? *Faults rather than choices, repaired:* children who were taken were not kept in once they came of age, ran and took up arms. A leader who had lost its last truck and had
  no fuel for another built nothing and trained nobody beside hundreds of scrap. A leader without room for one building did not go on to the next. *Recommendation:* keep the repairs.
- **Q10.m9** What did that do to the balance? It goes on from Q11.m8 and Q7.m4. *Interim, measured and left:* hard wins 75, 72 and 78 of 100 against ordinary (small, medium, large land), before 84, 72 and 64;
  ordinary wins 83, 92 and 85 against easy, before 96, 92 and 85; 120 matches each. Over all lands the peoples win 60 (Lanternfolk), 48 (Rustmarch), 57 (Saltwalkers), 38 (Thornwell) and 47 (Kestrels) of 100,
  before 55, 40, 61, 33 and 61. On small land alone Lanternfolk win 80 and Kestrels 22. *Recommendation:* leave it until somebody has played; Kestrels on small land are the first place to look.
