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
