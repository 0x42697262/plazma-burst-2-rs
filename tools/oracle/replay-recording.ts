/**
 * Replay a `.pb2ml` recording in the original game and compare its frames.
 *
 * Usage: `node tools/oracle/replay-recording.ts <file.pb2ml> <new absolute
 * directory> --difficulty <name> --save fresh|<file.json> [--settings-inert]
 * [--from-restart] [--pause-key P|Escape] [--samples]`
 *
 * Prints why a recording is refused (another game build than the oracle's
 * pinned one, hooks, mods, changed settings, a command that is not
 * read-only, a stream that does not start at page load, multiplayer, gaps,
 * FPS changes, restarts, a cut file, a difficulty or save not given), then
 * runs tools/oracle/pb2ml-play.ts twice. The probe (`<directory>/probe`)
 * reaches the level by the oracle's menu path and stops at its first
 * frame: how many random values the level start drew after the last menu
 * click, and the oracle's clock there. The replay (`<directory>/replay`)
 * takes the same path, moves the random sequence at the last click to the
 * recording's count at its first frame minus that number, and shifts the
 * oracle's clock onto the recording's, so the level starts as it did for
 * the player whatever menus the player went through. The result is
 * `<directory>/replay/replay.json`. `--samples` then replays twice more
 * with the whole-frame sampler (`PB2_SCOPE=whole`): a scan, then the
 * samples in `<directory>/samples`, which `replay_on_enter_frame` reads
 * like the scene captures.
 */
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync } from "node:fs";
import { isAbsolute } from "node:path";
import { readRecording } from "#oracle/recording";
import { rejectionsOf, replayPlan } from "#oracle/recording-check";
import { build } from "#oracle/source";

const [file, directory, ...flags] = process.argv.slice(2);
const usage = () => {
  console.error(
    "Usage: node tools/oracle/replay-recording.ts <file.pb2ml> <new absolute directory> --difficulty <name> --save fresh|<file.json> [--settings-inert] [--from-restart] [--pause-key P|Escape] [--samples]",
  );
  process.exit(2);
};
if (!file || !directory || !isAbsolute(directory)) usage();
const samples = flags.includes("--samples");
const passed = flags.filter((flag) => flag !== "--samples");
if (existsSync(directory as string)) {
  console.error("Output exists: " + directory);
  process.exit(2);
}
const versionFile = "game/pb2-version.json";
if (existsSync(versionFile)) {
  const pinned = JSON.parse(readFileSync(versionFile, "utf8")) as { build?: string; version?: string };
  const served = pinned.build ?? pinned.version ?? build;
  if (served !== build) {
    console.error(versionFile + " says " + served + "; tools/oracle/build.json pins " + build);
    process.exit(2);
  }
}
const recording = readRecording(new Uint8Array(readFileSync(file as string)));
const allowances = { settingsInert: passed.includes("--settings-inert"), fromRestart: passed.includes("--from-restart") };
const reasons = rejectionsOf(recording, build, allowances);
if (reasons.length) {
  console.error("Refused " + file + ":\n- " + reasons.join("\n- "));
  process.exit(2);
}
const plan = replayPlan(recording, allowances);
mkdirSync(directory as string);
const run = (name: string, extra: string[], environment: Record<string, string> = {}) =>
  spawnSync("timeout", ["7200", "node", "tools/oracle/pb2ml-play.ts", "replay", file as string, directory + "/" + name, ...passed, ...extra], {
    stdio: "inherit",
    env: { ...process.env, ...environment },
  }).status ?? 1;
console.log(
  "Replaying " + plan.frames.length + " frames of " + plan.mapId + " at " + plan.fps + " FPS, " +
    (plan.lowPhysics ? "LOW" : "full") + " physics, seed " + plan.seed,
);
let status = run("probe", ["--probe"]);
if (status !== 0) process.exit(status);
const probe = JSON.parse(readFileSync(directory + "/probe/probe.json", "utf8")) as {
  indexAtFinalClick: number;
  anchor: { index: number; nativeTime: number };
  recordingRandomsAtAnchor: number;
  recordingDateAtAnchor: number;
};
const drawnByLevelStart = probe.anchor.index - probe.indexAtFinalClick;
const alignment = [
  "--random-index",
  String(probe.recordingRandomsAtAnchor - drawnByLevelStart),
  "--time-shift",
  String(probe.recordingDateAtAnchor - probe.anchor.nativeTime),
];
console.log(
  "Level start: " + drawnByLevelStart + " random values after the last click; clock shifted by " +
    (probe.recordingDateAtAnchor - probe.anchor.nativeTime) + " ms",
);
status = run("replay", alignment);
if (status === 0 && samples) {
  status = run("scan", alignment, { PB2_SCOPE: "whole", PB2_SNAPSHOTS: "scan" });
  if (status === 0)
    status = run("samples", alignment, { PB2_SCOPE: "whole", PB2_SNAPSHOTS: "1", PB2_WINDOW_PLAN: directory + "/scan/windows.json" });
}
process.exit(status);
