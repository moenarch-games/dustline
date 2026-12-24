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

## Questions

- **Q1** Is the game called Dustline? *Interim:* yes; it is a working title. *Recommendation:* keep
  it until the owner has a name they like better.
- **Q2** How large is the land? *Interim:* one 400 m square basin for two tribes, a new one for every
  seed, with a site of its own beside each start and one rich site as far from one tribe as from the
  other. *Recommendation:* keep it for the first milestone; larger maps with more tribes next.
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
- **Q8** How does the other tribe behave? *Interim:* it grows by the same rules and commands as the
  player, raids haulers and the near site from about the fifth minute, and attacks the camp when it
  has many more soldiers or the player has almost none. *Recommendation:* one opponent for now;
  difficulty levels as different doctrines (`rival.rs`) next.
- **Q9** Does the player see the whole map? *Interim:* yes, there is no fog of war. *Recommendation:*
  add sight with scouts and guard posts in a later milestone.
- **Q10** How does a tribe grow? *Interim:* a newcomer joins every 42 seconds while there are free
  beds, supplies and good morale. *Recommendation:* keep it; it rewards looking after people.
- **Q11** What happens to vehicles without fuel? *Interim:* they limp home at a fifth of their speed.
  *Recommendation:* keep it until there is a way to bring fuel to a stranded vehicle.
- **Q12** Which look does the game have until there are finished models? *Interim:* plain meshes made
  in code; a tribe is told by its colour, a profession by hat, tools and silhouette.
  *Recommendation:* replace them with the kit asked for in
  moritzbrantner/asset-tooling#1366, people and vehicles first.
