# The models

What Dustline shows from Blender is made here, and only Dustline uses it.

| Kit | What it is | Built by |
| --- | --- | --- |
| [`wasteland-kit`](wasteland-kit.md) | people, vehicles, camps and resource sites | `wasteland-kit.ts` |
| [`wasteland-field`](wasteland-field.md) | the ground, what grows and lies on it, how everybody moves, a crow and a dog | `wasteland-field.ts` |
| [`dustline-sounds`](dustline-sounds.md) | shots, blows and signals: recordings, not from Blender | `dustline-sounds.ts` |

The recipes are in `recipes/`, the finished models in `../assets/kits/<name>`. Nobody needs Blender to build or play the game.

## Changing a model

[asset-tooling](https://github.com/moritzbrantner/asset-tooling) is the tool: a checkout beside this repository, with `bun install` done, Blender (`mise run setup:blender` there) and KTX-Software's `ktx`.

```sh
ASSET_TOOLING_BLENDER=<blender> bun kits/wasteland-kit.ts
```

That builds in `target/kits/wasteland-kit`, checks what the kit may cost, and writes `assets/kits/wasteland-kit`. Commit the recipe and the models together. Files there are named by their contents, so a changed piece adds only itself. Do not commit pictures of the models.

`ASSET_TOOLING_BLENDER=<blender> bun test kits/test/<name>.test.ts` builds a kit and checks it. CI does not run it.

`wasteland-field` takes the limbs of the people from `wasteland-kit`, movements and animals from asset-tooling's published animation kits, and the ground from CC0 scans in asset-tooling's catalogue (`git lfs install --local`, then `git lfs pull` there). `lineage.json` beside the models names what they were built from. Build it again after changing `wasteland-kit`'s people.
