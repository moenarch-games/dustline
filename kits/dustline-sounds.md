# Dustline's sounds

Recorded rifles, scrap-metal explosions and a siren.

`kits/dustline-sounds.ts` builds them as a [sound bundle](https://github.com/moritzbrantner/asset-tooling/blob/main/docs/sound-bundles.md) from recordings that are all CC0, into `assets/kits/dustline-sounds`:

```sh
bun kits/dustline-sounds.ts   # needs FFmpeg and an asset-tooling checkout beside this repository, with `bun install` and `git lfs pull` done there
bun test kits/test/dustline-sounds.test.ts
```

- **In the game.** The entry `dustline-sounds.sound-manifest` is what game-audio's `SoundManifest::from_json` reads; the addresses of its clips count from the kit's folder. The game still plays its generated tones: the kit has their voice limits, cooldowns, jitter and attenuation, so that its manifest can take their place. A cue's name needs a dot, so some differ from the game's.
- **Mix.** The gains put each cue's loudest 100 ms about 3 dB under the tone it is for, or at 0 dB where a clip is too quiet for that. They were set by measurement. **Nobody has listened to them in the game yet.**
- **Sources.** Packs and single files from OpenGameArt, previews from Freesound, and Kenney's packs. asset-tooling's `src/sound-library.ts` has their addresses and authors, and the kit's descriptor names them for every clip.

## Clips

| Clip | ms | Gain | Sounds like | Source |
| --- | --- | --- | --- | --- |
| `shot.rifle.1` | 380 | -14 | single rifle shot | Gunshot Sounds — mosin, 0.415–0.9 s |
| `shot.rifle.2` | 380 | -14 | single rifle shot | Gunshot Sounds — mosin, 3.545–4.03 s |
| `shot.rifle.3` | 380 | -14 | single rifle shot | Gunshot Sounds — mosin, 8.825–9.31 s |
| `shot.rifle.4` | 380 | -14 | single rifle shot | Gunshot Sounds — mosin, 12.155–12.64 s |
| `shot.gun.1` | 280 | -9 | heavier, shorter shot | Gunshot Sounds — sks, 2.265–2.6 s (at 0.85×) + Impact Sounds — impactPunch_heavy_000 (at 0.9×) |
| `shot.gun.2` | 280 | -9 | heavier, shorter shot | Gunshot Sounds — sks, 7.685–8.02 s (at 0.85×) + Impact Sounds — impactPunch_heavy_001 (at 0.9×) |
| `shot.gun.3` | 280 | -9 | heavier, shorter shot | Gunshot Sounds — sks, 11.435–11.77 s (at 0.85×) + Impact Sounds — impactPunch_heavy_002 (at 0.9×) |
| `person.fell.1` | 400 | -5 | body on dry ground | Impact Sounds — impactSoft_heavy_000 + Impact Sounds — impactSoft_medium_000 |
| `person.fell.2` | 400 | -5 | body on dry ground | Impact Sounds — impactSoft_heavy_001 + Impact Sounds — impactSoft_medium_001 |
| `person.fell.3` | 400 | -5 | body on dry ground | Impact Sounds — impactSoft_heavy_002 + Impact Sounds — impactSoft_medium_002 |
| `building.destroyed.1` | 1500 | 0 | explosion with sheet metal coming down | Sci-Fi Sounds — explosionCrunch_003 (at 0.85×) + Sci-Fi Sounds — lowFrequency_explosion_001 + 100 CC0 metal and wood SFX — metal_falling_01 (at 0.8×) |
| `building.destroyed.2` | 1500 | 0 | explosion with sheet metal coming down | Sci-Fi Sounds — explosionCrunch_001 (at 0.85×) + Sci-Fi Sounds — lowFrequency_explosion_000 + 100 CC0 metal and wood SFX — metal_falling_02 (at 0.8×) |
| `building.placed.1` | 247 | -4 | hammer on scrap metal | 100 CC0 metal and wood SFX — hammer_01 |
| `building.placed.2` | 189 | -4 | hammer on scrap metal | 100 CC0 metal and wood SFX — hammer_02 |
| `building.placed.3` | 195 | -4 | hammer on scrap metal | 100 CC0 metal and wood SFX — hammer_03 |
| `news.good.1` | 915 | -16 | two rising steel notes | 85 Short music jingles — jingles_STEEL00 |
| `news.alarm.1` | 1800 | -13 | siren winding up | Sirens and Alarm Noise, 0.14–2.1 s |
| `ui.click.1` | 47 | -9 | small click | Interface Sounds — click_001 |
| `ui.order.1` | 176 | -13 | soft tap | Interface Sounds — drop_002 |
| `ui.refused.1` | 139 | -6 | short low denial | Interface Sounds — error_008 |
| `match.won.1` | 3300 | -11 | war horn | Their Coming (generic horn sound) |
| `match.lost.1` | 3400 | -2 | war drums dying away | Horde War Drums loop, 0–3.6 s |
