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

It is built on the owner's stack: render-engine, physics-engine, rust-kernels, game-audio,
input-bindings and settings. Nothing is playable yet; the first milestone is in progress.

`cargo run -p dustline-sim --example map -- SEED…` draws the generated wasteland as text.
