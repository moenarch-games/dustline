// Dustline's sounds (kits/dustline-sounds.md): that each recording is pinned, and a real build with FFmpeg.
import test from "node:test";
import { DUSTLINE_SOUNDS } from "../dustline-sounds.ts";
import { assertBundleBuild, assertRecipeCatalog, buildSkipReason } from "../../../asset-tooling/test/sound-bundle-checks.ts";

test("each cue has its own name, and each recording is pinned", () => assertRecipeCatalog(DUSTLINE_SOUNDS));

test("the build packs a verified, repeatable bundle", { skip: await buildSkipReason(DUSTLINE_SOUNDS), timeout: 300_000 }, async () => {
  await assertBundleBuild(DUSTLINE_SOUNDS);
});
