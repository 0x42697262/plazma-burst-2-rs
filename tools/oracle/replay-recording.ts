/**
 * Replay a `.pb2ml` recording in the original game and compare its frames.
 *
 * Usage: `node tools/oracle/replay-recording.ts <file.pb2ml> <new absolute
 * directory> [--difficulty <name>] [--save fresh|<file.json>]
 * [--settings-inert] [--from-restart] [--pause-key P|Escape] [--samples]`
 *
 * Prints why a recording is refused (another game build than the oracle's
 * pinned one, hooks, mods, a console setting of a feature that was on, a
 * command that is not read-only, a stream that does not start at page
 * load, multiplayer, a locked pointer, a cut file, a version 3 START taken
 * mid-level; for version 2 also gaps of unknown kind, FPS changes and a
 * difficulty or save not given), then runs tools/oracle/pb2ml-play.ts.
 *
 * A version 3 recording carries its start: the game save, the difficulty,
 * the game's settings and the window, and every input event the page got.
 * Its replay writes the recorded save to `localStorage`, opens the page at
 * the recorded window size and reaches the level through the game's own
 * menus (`--save fresh`: the oracle's fresh profile and menu path instead,
 * for recordings the oracle made itself). Version 2 recordings still need
 * `--difficulty` and `--save`.
 *
 * Probes (`<directory>/probe1` …) reach the level and stop at its first
 * frame: how many random values the level start drew after the last menu
 * click, and the clock there. Each probe after the first runs with the
 * previous one's alignment, because the values the level start draws can
 * change how long it takes, until the random count and the clock at the
 * first frame both match the recording. The replay (`<directory>/replay`)
 * then takes the same path with that alignment. The result is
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
/** Probes before giving up on lining up the level start. */
const PROBES = 4;
const usage = () => {
  console.error(
    "Usage: node tools/oracle/replay-recording.ts <file.pb2ml> <new absolute directory> [--difficulty <name>] [--save fresh|<file.json>] [--settings-inert] [--from-restart] [--pause-key P|Escape] [--samples]",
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
/**
 * Probe until the level starts as it did for the player: the level's
 * loading draws random values that change how long it takes (a probe with
 * the recorded values started 932 ms later than one without), so each
 * probe runs with the previous one's alignment until the random count and
 * the clock at the first frame both match the recording.
 */
type Probe = {
  indexAtFinalClick: number;
  anchor: { index: number; nativeTime: number };
  recordingRandomsAtAnchor: number;
  recordingDateAtAnchor: number;
};
let alignment: string[] = [];
let randomIndex: number | null = null;
let timeShift = 0;
let status = 1;
for (let attempt = 1; attempt <= PROBES; attempt++) {
  status = run("probe" + attempt, ["--probe", ...alignment]);
  if (status !== 0) continue;
  const probe = JSON.parse(readFileSync(directory + "/probe" + attempt + "/probe.json", "utf8")) as Probe;
  const drawnByLevelStart = probe.anchor.index - (randomIndex ?? probe.indexAtFinalClick);
  const isAligned = probe.anchor.index === probe.recordingRandomsAtAnchor && probe.anchor.nativeTime === probe.recordingDateAtAnchor;
  console.log(
    "Probe " + attempt + ": the level start drew " + drawnByLevelStart + " random values after the last click; its clock is " +
      (probe.recordingDateAtAnchor - probe.anchor.nativeTime) + " ms from the recording's" + (isAligned ? " (aligned)" : ""),
  );
  if (isAligned) break;
  randomIndex = probe.recordingRandomsAtAnchor - drawnByLevelStart;
  timeShift += probe.recordingDateAtAnchor - probe.anchor.nativeTime;
  alignment = ["--random-index", String(randomIndex), "--time-shift", String(timeShift)];
}
if (status !== 0) process.exit(status);
status = run("replay", alignment);
if (status === 0 && samples) {
  status = run("scan", alignment, { PB2_SCOPE: "whole", PB2_SNAPSHOTS: "scan" });
  if (status === 0)
    status = run("samples", alignment, { PB2_SCOPE: "whole", PB2_SNAPSHOTS: "1", PB2_WINDOW_PLAN: directory + "/scan/windows.json" });
}
process.exit(status);
