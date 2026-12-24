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

### Applied from elsewhere

Not decisions about Dustline: words of the owner about other games, applied here by whoever ordered
this milestone and open to correction.

- **A1** (2026-12-24): the models are built with Blender. The owner said "start the generated castles
  for Siege, use Blender of course" and "start the next Railhead milestone, use Blender"; Dustline's
  kit follows from that.
- **A2** (2026-12-24): that kit lives in moritzbrantner/asset-tooling (#1366) and Dustline only pins a
  release of it, like the other games. The home was the requester's reading, not the owner's word.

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
- **Q4** Which professions are there? *Interim:* soldier, farmer, driver, mechanic (who also builds)
  and medic; people without one gather, carry and help to build. *Recommendation:* keep the five; a
  scout is the next candidate, once there is something to discover.
- **Q5** What does a change of profession cost? *Interim:* a first training takes 24 to 44 seconds and
  no scrap. A second one takes four times as long, costs 10 scrap, the whole skill is lost and the
  person's morale suffers for days. *Recommendation:* keep it. It hurts but can save a tribe that lost
  its last farmer.
- **Q6** Which buildings are there, and at what price? *Interim:* camp, shelter, greenhouse,
  condenser, workshop, storehouse, barracks, infirmary and guard post; the numbers are in
  `building.rs` and are tuned by scripted matches, not by people playing. *Recommendation:* let the
  owner play a few matches and tune what feels slow or pointless.
- **Q7** How is a second base founded? *Interim:* a truck loads 60 scrap, 30 water and 30 food at the
  camp, drives there and unpacks; people are then told to move. A camp stands at least 80 m from any
  other. *Recommendation:* keep it: it costs a trip that can be raided.
- **Q8** How do the other tribes behave, and what makes one difficult? *Interim:* every enemy tribe
  has its own difficulty, and none gets anything for free: the levels are doctrines (`rival.rs`) that
  differ in how quickly they decide, how many they arm, whether they look at the odds, whether they
  guard their haulers and how early they strike. *Easy* loses to a careful player, *hard* beats one
  who is still learning and is an even match for a careful one. They go for whoever holds what they
  need, the player or not. *Recommendation:* keep three levels and tune them once the owner has
  played against each, not before.
- **Q9** Does the player see the whole map? *Interim:* yes, there is no fog of war; the standing panel
  tells how many people each tribe has, roughly, and which sites it holds. *Recommendation:* add sight
  with scouts and guard posts in a later milestone; the panel would then show what was last seen.
- **Q10** How does a tribe grow? *Interim:* a newcomer joins every 42 seconds while there are free
  beds, supplies and good morale. *Recommendation:* keep it; it rewards looking after people.
- **Q11** What happens to vehicles without fuel? *Interim:* they limp home at a fifth of their speed.
  *Recommendation:* keep it until there is a way to bring fuel to a stranded vehicle.
- **Q12** Which look does the game have? *Interim:* the wasteland kit of
  moritzbrantner/asset-tooling#1366: people told by head, hands and silhouette, vehicles and buildings of containers, sheet metal and tarpaulin, clean light only where
  something still works. A tribe is told by the colour of its roofs, shoulders and bonnets.
  *Recommendation:* look at the kit's review pictures and say what is wrong with the direction
  before more of it is made.
- **Q1.i12** Which tribes are there? *Interim:* five that differ in name and colour only:
  Lanternfolk (the player), Rustmarch, Saltwalkers, Thornwell and Kestrels. *Recommendation:* keep them equal until the
  match itself is good; then give each a strength and a weakness.
- **Q2.i12** What happens to the player's match when the player's tribe is defeated and others are
  left? *Interim:* it is lost; the player may keep watching while the others go on.
  *Recommendation:* keep it.
- **Q3.i12** How are matches kept? *Interim:* one match, saved when the player leaves it, every
  30 seconds, and when the page is hidden: in the browser's storage or a file. A save from another version
  of the rules is refused with a message, not converted. *Recommendation:* keep one; add named saves
  when somebody misses them.
- **Q4.i12** What may stop a match that nobody wins? *Interim:* nothing; the longer it lasts, the more
  the tribes dare. *Recommendation:* let sites run dry for good before adding a time limit.
- **Q1.m3** Which attributes do people have, and how do men and women differ in them? *Interim:* the
  table below; 100 is usual. Everybody is drawn around the average of their sex, so the sexes overlap
  in all of them, and no profession is closed to anybody. *Recommendation:* keep attributes that each
  change something one can see, and keep the individual worth looking at.

  | Attribute | What it changes | Women | Men | Spread |
  | --- | --- | --- | --- | --- |
  | Strength | load on foot, loading trucks, building, damage taken, blows at arm's length; the strong eat more | 88 | 114 | 12 |
  | Stamina | how soon they tire, pace, healing | 106 | 97 | 10 |
  | Steadiness | shooting, making vehicles | 103 | 98 | 12 |
  | Care | treating the hurt, growing food | 107 | 95 | 12 |
- **Q2.m3** How does the player put people where they count? *Interim:* the + beside a profession lists
  who could learn it, the most suited first, with the attributes that count; the player picks.
  *Recommendation:* keep it; a button that picks for the player would take the decision away.
