/**
 * Replay a `.pb2ml` recording in the original game and compare its frames.
 *
 * Usage: `node tools/oracle/replay-recording.ts <file.pb2ml> <new absolute
 * directory> [--samples]`
 *
 * Prints why a recording is refused (another game build than the oracle's
 * pinned one, hooks, mods, changed settings, a command that is not
 * read-only, a stream that does not start at page load, multiplayer, gaps,
 * FPS changes, restarts, a cut file), then runs tools/oracle/whole.ts with
 * the recording's map, FPS and physics quality under `PB2_REPLAY`. The
 * result is `<directory>/replay/replay.json`: whether the first 20 random
 * values matched the seed, the frames that matched, and the first
 * divergent frame and field, stream read or dispatch. `--samples` then
 * replays twice more with the whole-frame sampler (`PB2_SCOPE=whole`): a
 * scan, then the samples in `<directory>/samples`, which
 * `replay_on_enter_frame` reads like the scene captures.
 */
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync } from "node:fs";
import { isAbsolute } from "node:path";
import { readRecording } from "#oracle/recording";
import { rejectionsOf, replayPlan } from "#oracle/recording-check";
import { build } from "#oracle/source";

const [file, directory, flag] = process.argv.slice(2);
if (!file || !directory || !isAbsolute(directory) || (flag !== undefined && flag !== "--samples")) {
  console.error("Usage: node tools/oracle/replay-recording.ts <file.pb2ml> <new absolute directory> [--samples]");
  process.exit(2);
}
if (existsSync(directory)) {
  console.error("Output exists: " + directory);
  process.exit(2);
}
const versionFile = "game/pb2-version.json";
let served = build;
if (existsSync(versionFile)) {
  const pinned = JSON.parse(readFileSync(versionFile, "utf8")) as { build?: string; version?: string };
  served = pinned.build ?? pinned.version ?? build;
  if (served !== build) {
    console.error(versionFile + " says " + served + "; tools/oracle/build.json pins " + build);
    process.exit(2);
  }
}
const recording = readRecording(new Uint8Array(readFileSync(file)));
const reasons = rejectionsOf(recording, served);
if (reasons.length) {
  console.error("Refused " + file + ":\n- " + reasons.join("\n- "));
  process.exit(2);
}
const plan = replayPlan(recording);
const campaign = /^c\d+a$/u.test(plan.mapId);
const quality = plan.lowPhysics ? "lite" : "full";
mkdirSync(directory);
const run = (name: string, environment: Record<string, string>) => {
  const output = directory + "/" + name;
  const status = spawnSync(
    "timeout",
    ["3600", "node", "tools/oracle/whole.ts", output, String(plan.fps), quality, String(plan.frames.length - 1), "entry", plan.mapId],
    {
      stdio: "inherit",
      env: {
        ...process.env,
        PB2_REPLAY: file,
        PB2_MAPS: process.cwd() + "/maps/test",
        ...(campaign ? { PB2_CAMPAIGN_PLAY: "1" } : {}),
        ...environment,
      },
    },
  ).status;
  return status ?? 1;
};
console.log(
  "Replaying " + plan.frames.length + " frames of " + plan.mapId + " at " + plan.fps + " FPS, " + quality + " physics, seed " + plan.seed,
);
let status = run("replay", {});
if (status === 0 && flag === "--samples") {
  status = run("scan", { PB2_SCOPE: "whole", PB2_SNAPSHOTS: "scan" });
  if (status === 0)
    status = run("samples", { PB2_SCOPE: "whole", PB2_SNAPSHOTS: "1", PB2_WINDOW_PLAN: directory + "/scan/windows.json" });
}
process.exit(status);
