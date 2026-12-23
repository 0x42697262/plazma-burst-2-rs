/**
 * Record or replay a `.pb2ml` recording (format version 2) in the
 * original game.
 *
 *     node tools/oracle/pb2ml-play.ts record <new dir> <map> <fps> <full|lite> <frames> <script> [--path standard|detour] [--difficulty <name>]
 *     node tools/oracle/pb2ml-play.ts replay <file.pb2ml> <new dir> --difficulty <name> --save fresh|<file.json> [--settings-inert] [--from-restart] [--pause-key P|Escape] [--probe] [--random-index <n>] [--time-shift <ms>]
 *
 * Both reach the level through the menus with CDP clicks on virtual time:
 * a campaign level (`c<n>a`) through Campaign, its level button and the
 * difficulty; a test map through Campaign, Custom map, its id and the
 * difficulty, the map's POST answered with the file. `--path detour`
 * visits the settings twice and waits on the menus, so a recording reaches
 * the level by another path than the replay.
 *
 * `record` adds the recorder's listener (replay-page.ts) and drives a
 * scripted input (pb2ml-scripts.ts), then writes `recording.pb2ml`.
 *
 * `replay` serves the recording from its first level frame
 * (replay-page.ts), drives each frame's recorded input (replay-drive.ts)
 * and compares every recorded slot at the recorder's listener. A pause (a
 * gap in the frames) is replayed by pressing `--pause-key` (P by default,
 * frame2.js:27360–27380; Escape opens the menu, 26230–26250) before the
 * dispatch of its first frame and again before the first frame after it;
 * its stream is served and checked like any other. `--from-restart`
 * starts at the recording's last level restart instead of its first frame.
 * `--probe`
 * stops at the first level frame and writes `probe.json`: the random
 * count at the last menu click and at the level's first frame, and the
 * oracle's clock there. replay-recording.ts runs the probe first, then
 * the replay with `--random-index` (the recording's count at the last
 * click: its count at frame 0 minus what the level start drew) and
 * `--time-shift` (the recording's clock minus the oracle's at frame 0).
 */
import { mkdir, readFile, writeFile } from "node:fs/promises";
import type { CDPSession, Page, Request } from "playwright-core";
import { authored } from "#oracle/authored";
import { launch, serve, captureSeed } from "#oracle/browser";
import { observe, advance } from "#oracle/sample";
import { build } from "#oracle/source";
import { checkNames } from "#oracle/names";
import { readRecording, writeRecording } from "#oracle/recording";
import {
  DIFFICULTIES,
  RECORDER_ADDITIONS,
  divergenceAt,
  missingPageState,
  rejectionsOf,
  replayPlan,
  settingKeysOf,
  type CharacterReading,
  type PageState,
} from "#oracle/recording-check";
import { addStageHook, installReplay, installTap, type TapFrame } from "#oracle/replay-page";
import { applyInput, pageChunks, recordingOf, replayInput, startInput, type FrameInput } from "#oracle/replay-drive";
import { scriptInput, scripts } from "#oracle/pb2ml-scripts";
import { captureWindows, scanWindows } from "#oracle/windows";
import { beginCoverage, finishCoverage, resetCoverage } from "#oracle/coverage";

const RATES = [20, 30, 60];
const VIRTUAL_START = 1800000000000;
const ANCHOR_WAIT = 2400;
/** The difficulty buttons' page heights, Impossible to Easy (Difficulty.js:36–39, stage y + 10 + 100). */
const DIFFICULTY_HEIGHTS = [260, 290, 320, 350];
/** The campaign level buttons: 21 a row, 35 apart, from (42, 188) (Campaign.js:192–299). */
const LEVEL_BUTTON = { left: 42, top: 188, step: 35, perRow: 21 };
const SAVE_ITEM = "plazma_burst2";

type Options = Record<string, string | boolean>;
function optionsOf(list: string[]) {
  const positional: string[] = [];
  const options: Options = {};
  for (let index = 0; index < list.length; index++) {
    const item = list[index] as string;
    if (!item.startsWith("--")) {
      positional.push(item);
      continue;
    }
    const next = list[index + 1];
    if (next === undefined || next.startsWith("--")) options[item.slice(2)] = true;
    else {
      options[item.slice(2)] = next;
      index++;
    }
  }
  return { positional, options };
}

const [mode, ...rest] = process.argv.slice(2);
const { positional, options } = optionsOf(rest);
const usage = () => {
  console.error(
    "Usage: node tools/oracle/pb2ml-play.ts record <dir> <map> <fps> <full|lite> <frames> <" +
      Object.keys(scripts).join("|") +
      "> [--path standard|detour] [--difficulty <name>]\n" +
      "       node tools/oracle/pb2ml-play.ts replay <file.pb2ml> <dir> --difficulty <name> --save fresh|<file.json> [--settings-inert] [--from-restart] [--pause-key P|Escape] [--probe] [--random-index <n>] [--time-shift <ms>]",
  );
  process.exit(2);
};
if (mode !== "record" && mode !== "replay") usage();

type Setup = {
  output: string;
  mapId: string;
  rate: number;
  lite: boolean;
  difficulty: string;
  save: Record<string, unknown>;
  path: string;
  seed: number;
  timeShift: number;
};

let replay;
let setup: Setup;
let frameCount = 0;
let script = "";
if (mode === "replay") {
  const [file, output] = positional;
  if (!file || !output) usage();
  const recording = readRecording(new Uint8Array(await readFile(file as string)));
  const allowances = { settingsInert: options["settings-inert"] === true, fromRestart: options["from-restart"] === true };
  const reasons = rejectionsOf(recording, build, allowances);
  if (reasons.length) {
    console.error("Refused " + file + ":\n- " + reasons.join("\n- "));
    process.exit(2);
  }
  const plan = replayPlan(recording, allowances);
  const ignored = settingKeysOf(recording);
  if (ignored.length)
    console.log("Ignored console settings, stated inert (--settings-inert): " + ignored.join(", "));
  const state: PageState = { difficulty: null, save: null };
  if (typeof options.difficulty === "string") state.difficulty = options.difficulty;
  if (options.save === "fresh") state.save = "fresh";
  else if (typeof options.save === "string") state.save = JSON.parse(await readFile(options.save, "utf8"));
  const missing = missingPageState(state);
  if (missing.length) {
    console.error(
      "The recording does not say how its level was set up. Missing:\n- " +
        missing.join("\n- ") +
        "\nThe recorder would need to add:\n- " +
        RECORDER_ADDITIONS.join("\n- "),
    );
    process.exit(2);
  }
  replay = { file: file as string, recording, plan };
  setup = {
    output: output as string,
    mapId: plan.mapId,
    rate: RATES.indexOf(plan.fps) + 1,
    lite: plan.lowPhysics,
    difficulty: state.difficulty as string,
    save: state.save === "fresh" ? {} : (state.save as Record<string, unknown>),
    path: "standard",
    seed: plan.seed,
    timeShift: Number(options["time-shift"] ?? 0),
  };
} else {
  const [output, mapId, fps, quality, frames, scriptName] = positional;
  if (!output || !mapId || !fps || !quality || !frames || !scriptName || !(scriptName in scripts)) usage();
  frameCount = Number(frames);
  script = scriptName as string;
  setup = {
    output: output as string,
    mapId: mapId as string,
    rate: RATES.indexOf(Number(fps)) + 1,
    lite: quality === "lite",
    difficulty: typeof options.difficulty === "string" ? options.difficulty : "normal",
    save: {},
    path: typeof options.path === "string" ? options.path : "standard",
    seed: captureSeed,
    timeShift: 0,
  };
}
if (!setup.rate || !DIFFICULTIES.includes(setup.difficulty)) usage();
const campaignLevel = /^c(\d+)a$/u.exec(setup.mapId);
const level = campaignLevel ? Number(campaignLevel[1]) : -1;
if (level >= 0) setup.save = { plays: 1, lvls_passed: level, LEVEL_POINTER: level, ...setup.save };
const map = campaignLevel ? null : await authored(setup.mapId);
const interval = Math.ceil(1000 / (RATES[setup.rate - 1] ?? 60));

await checkNames();
await mkdir(setup.output);
const browser = await launch(true, setup.seed);
const { server, origin } = await serve();
const errors: string[] = [];
const blocked: string[] = [];
let served = false;
let result: Record<string, unknown> = {};
try {
  const context = await browser.newContext({ ignoreHTTPSErrors: true, viewport: { width: 800, height: 600 }, serviceWorkers: "block" });
  const isMapRequest = (request: Request) => {
    if (!map || request.method() !== "POST") return false;
    if (new URL(request.url()).pathname !== "/pb2/server.php") return false;
    return [...new URLSearchParams(request.postData() ?? "").values()].includes(map.requestId);
  };
  await context.route("**/*", async (route) => {
    const url = new URL(route.request().url());
    if (map && !served && isMapRequest(route.request())) {
      served = true;
      return route.fulfill({ body: map.body, contentType: "text/plain" });
    }
    if (url.origin === origin) return route.continue();
    blocked.push(url.origin + url.pathname);
    await route.abort();
  });
  await context.routeWebSocket("**/*", (socket) => {
    blocked.push(new URL(socket.url()).origin);
    void socket.close();
  });
  const page = await context.newPage();
  page.on("pageerror", (error) => errors.push(error.name + " " + error.message.slice(0, 100)));
  const session = await context.newCDPSession(page);
  if (Object.keys(setup.save).length)
    await page.addInitScript(
      ({ item, save }) => {
        if (localStorage.getItem(item) === null) localStorage.setItem(item, JSON.stringify(save));
      },
      { item: SAVE_ITEM, save: setup.save },
    );
  const plan = replay?.plan;
  if (plan) {
    const chunks = pageChunks(plan);
    await installReplay(page, origin, {
      randomsAtAnchor: plan.randomsBeforeFirstFrame,
      dateAtAnchor: plan.dateBeforeFirstFrame,
      totalRandoms: plan.frames.at(-1)?.randomsAtEnd ?? plan.randomsBeforeFirstFrame,
      fps: plan.fps,
      firstChunks: chunks.slice(0, 2),
      frameCount: plan.frames.length,
    });
    replay = { ...replay, chunks };
  } else await installTap(page, origin);
  await observe(page);
  const sampling = process.env.PB2_SNAPSHOTS;
  if (sampling) await beginCoverage(session);
  let policy: "pauseIfNetworkFetchesPending" | "advance" = "pauseIfNetworkFetchesPending";
  const delay = (budget: number) => advance(session, budget, policy, true, Boolean(sampling));
  await session.send("Emulation.setVirtualTimePolicy", {
    policy: "pause",
    initialVirtualTime: (VIRTUAL_START + setup.timeShift) / 1000,
  });
  await page.goto(origin, { timeout: 30000, waitUntil: "commit" });
  await delay(5000);
  for (let attempt = 0; attempt < 100; attempt++) {
    if (await page.evaluate(() => globalThis.currentLabel === "name_prompt")) break;
    await delay(250);
  }
  await delay(1000);
  for (let frame = 0; frame < 10; frame++) await delay(40);
  const control = plan ? "replay" : "tap";
  await addStageHook(page, control);
  if (sampling) {
    await session.send("Debugger.enable");
    await resetCoverage(session);
  }

  const actions = ["370,280", "name", "300,320"];
  if (setup.path === "detour") actions.push("wait", "102,339", "104,475", "wait", "wait");
  actions.push("102,339");
  if (setup.lite) actions.push("506,214");
  actions.push(String(505 + (setup.rate - 1) * 53) + ",235", "104,475", "94,290");
  if (setup.path === "detour") actions.push("wait");
  if (level >= 0)
    actions.push(
      String(LEVEL_BUTTON.left + LEVEL_BUTTON.step * (level % LEVEL_BUTTON.perRow)) +
        "," +
        String(LEVEL_BUTTON.top + LEVEL_BUTTON.step * Math.floor(level / LEVEL_BUTTON.perRow)),
    );
  else actions.push("500,475", "400,295", "map", "300,335");
  const finalClick = "400," + DIFFICULTY_HEIGHTS[DIFFICULTIES.indexOf(setup.difficulty)];
  actions.push(finalClick);
  const status = () => page.evaluate((control) => {
    const controls = Date.now as unknown as Record<string, { status?(): Record<string, unknown>; isOpen?(): boolean }>;
    const found = controls[control];
    if (control === "tap") return { anchored: found?.isOpen?.() ?? false } as Record<string, unknown>;
    return found?.status?.() ?? {};
  }, control);
  let indexAtFinalClick: number | null = null;
  for (const [position, item] of actions.entries()) {
    const isFinal = position === actions.length - 1;
    if (item === "wait") {
      for (let frame = 0; frame < 20; frame++) await delay(100);
      continue;
    }
    const [horizontal, vertical] = item.split(",").map(Number);
    if (vertical) {
      if (isFinal) {
        policy = "advance";
        if (plan) {
          indexAtFinalClick = (await status()).index as number;
          if (typeof options["random-index"] === "string") {
            const index = Number(options["random-index"]);
            await page.evaluate((index) => (Date.now as unknown as { replay: { setIndex(value: number): void } }).replay.setIndex(index), index);
          }
        }
      }
      const mouse = async (params: { type: "mouseMoved" | "mousePressed" | "mouseReleased"; x: number; y: number; button?: "left"; clickCount?: number }) => {
        const sent = session.send("Input.dispatchMouseEvent", params);
        await delay(1);
        await sent;
      };
      const position = { x: horizontal as number, y: vertical };
      const click = async () => {
        await mouse({ type: "mouseMoved", ...position });
        await delay(130);
        await mouse({ type: "mousePressed", button: "left", clickCount: 1, ...position });
        await delay(17);
        await mouse({ type: "mouseReleased", button: "left", clickCount: 1, ...position });
      };
      if (isFinal && map)
        await Promise.all([page.waitForEvent("requestfinished", { predicate: isMapRequest, timeout: 15000 }), click()]);
      else await click();
    } else if (item === "name") await session.send("Input.insertText", { text: "Observer" });
    else if (item === "map" && map) {
      await page.keyboard.press("Control+a");
      await page.keyboard.type(map.requestId);
    }
    if (!isFinal) for (let frame = 0; frame < 4; frame++) await delay(100);
  }
  if (map) policy = "pauseIfNetworkFetchesPending";

  const input = startInput();
  const levelLabel = () => page.evaluate(() => (globalThis as unknown as { stage: { currentFrameLabel: string } }).stage.currentFrameLabel);
  let firstInput: FrameInput | null = null;
  let anchorWait = 0;
  for (; anchorWait < ANCHOR_WAIT; anchorWait++) {
    if ((await status()).anchored) break;
    if (!firstInput && (await levelLabel()) === "gaming") {
      if (plan) firstInput = await replayInput(page, plan, 0, null);
      else firstInput = scriptInput(script, 0);
      const pending = await applyInput(session, page, input, firstInput);
      await delay(interval);
      await Promise.all(pending);
      continue;
    }
    await delay(interval);
  }
  if (!(await status()).anchored) throw Error("The level never started");
  if (map && !served) throw Error("No test map request");

  if (plan && replay) {
    const take = () =>
      page.evaluate(() => (Date.now as unknown as { replay: { take(): { frame: number; readings: CharacterReading[] }[] } }).replay.take());
    const presentFields = replay.recording.header?.presentFields ?? 0;
    const anchorStatus = await status();
    const outcome: Record<string, unknown> = {
      file: replay.file,
      indexAtFinalClick,
      anchor: anchorStatus.anchor,
      recordingRandomsAtAnchor: plan.randomsBeforeFirstFrame,
      recordingDateAtAnchor: plan.dateBeforeFirstFrame,
      frames: 0,
      totalFrames: plan.frames.length,
      firstRandomsMatch: false,
      divergence: null,
      streamMismatch: null,
      dispatchError: null,
    };
    const firstRandoms = await page.evaluate(() => (Date.now as unknown as { replay: { firstRandoms(): number[] } }).replay.firstRandoms());
    outcome.firstRandomsMatch = plan.firstRandoms.every((value, index) => Object.is(value, firstRandoms[index]));
    let snapshots;
    if (sampling === "1") snapshots = await captureWindows(session, setup.output);
    else if (sampling === "scan") snapshots = await scanWindows(session, setup.output);
    const compare = (snapshot: { frame: number; readings: CharacterReading[] } | undefined, index: number) => {
      const planned = plan.frames[index];
      if (!snapshot || !planned || snapshot.frame !== index) {
        outcome.dispatchError = "Expected the listener of frame " + index + ", got " + JSON.stringify(snapshot?.frame ?? null);
        return false;
      }
      if (!planned.written) return true;
      const divergence = divergenceAt(planned, snapshot.readings, presentFields, plan.strings, plan.localSlot);
      if (divergence) {
        outcome.divergence = divergence;
        return false;
      }
      return true;
    };
    const heldModel = (snapshot: { readings: CharacterReading[] } | undefined) =>
      snapshot?.readings.find((reading) => reading.slot === plan.localSlot)?.gunModel ?? null;
    let latest = (await take()).at(-1);
    if (options.probe) {
      await writeFile(
        setup.output + "/probe.json",
        JSON.stringify({ indexAtFinalClick, anchor: anchorStatus.anchor, recordingRandomsAtAnchor: plan.randomsBeforeFirstFrame, recordingDateAtAnchor: plan.dateBeforeFirstFrame }, null, 2) + "\n",
        { flag: "wx" },
      );
      result = outcome;
    } else if (outcome.firstRandomsMatch && compare(latest, 0)) {
      for (let index = 1; index < plan.frames.length; index++) {
        const chunk = replay.chunks[index + 1];
        if (chunk)
          await page.evaluate(
            ({ frame, chunk }) => (Date.now as unknown as { replay: { feed(frame: number, chunk: unknown): void } }).replay.feed(frame, chunk),
            { frame: index + 1, chunk },
          );
        const wanted = await replayInput(page, plan, index, heldModel(latest));
        if (plan.frames[index]?.written !== plan.frames[index - 1]?.written)
          wanted.press.push(typeof options["pause-key"] === "string" ? options["pause-key"] : "P");
        const pending = await applyInput(session, page, input, wanted);
        await snapshots?.beforeTick?.(index - 1);
        await page.evaluate(() => (Date.now as unknown as { replay: { arm(): void } }).replay.arm());
        await advance(session, interval, "advance", true, Boolean(sampling));
        await Promise.all(pending);
        await snapshots?.afterTick?.();
        const now = await status();
        if (now.mismatch) {
          outcome.streamMismatch = now.mismatch;
          break;
        }
        const taken = await take();
        if (taken.length !== 1) {
          outcome.dispatchError = "Frame " + index + ": " + taken.length + " dispatches in one interval";
          break;
        }
        latest = taken[0];
        if (!compare(latest, index)) break;
        outcome.frames = index;
      }
      const finalStatus = await status();
      outcome.approximatedClockReads = finalStatus.approximated;
      outcome.checkedClockReads = finalStatus.checkedClock;
    }
    await snapshots?.finish();
    result = outcome;
    await writeFile(setup.output + "/replay.json", JSON.stringify(result, null, 2) + "\n", { flag: "wx" });
    console.log(JSON.stringify(result));
    const finished =
      outcome.firstRandomsMatch && !outcome.divergence && !outcome.streamMismatch && !outcome.dispatchError && outcome.frames === plan.frames.length - 1;
    if (!options.probe && !finished) process.exitCode = 1;
  } else {
    const take = () => page.evaluate(() => (Date.now as unknown as { tap: { take(): TapFrame[] } }).tap.take());
    const frames: TapFrame[] = await take();
    for (let index = 1; frames.length < frameCount && index < frameCount * 4; index++) {
      const pending = await applyInput(session, page, input, scriptInput(script, frames.length));
      await delay(interval);
      await Promise.all(pending);
      frames.push(...(await take()));
    }
    const preamble = await page.evaluate(() => (Date.now as unknown as { tap: { preamble(): [number, number][] } }).tap.preamble());
    const firstRandoms = await page.evaluate(() => (Date.now as unknown as { tap: { firstRandoms(): number[] } }).tap.firstRandoms());
    const parts = recordingOf({ build, mapId: setup.mapId, seed: setup.seed, firstRandoms }, preamble, frames.slice(0, frameCount), []);
    await writeFile(setup.output + "/recording.pb2ml", writeRecording(parts), { flag: "wx" });
    result = { frames: Math.min(frames.length, frameCount), unwritten: frames.filter((frame) => !frame.written).length };
    console.log(JSON.stringify(result));
  }
  if (sampling) await finishCoverage(session, origin, setup.output, sampling === "scan");
} finally {
  await browser.close();
  server.close();
  await writeFile(
    setup.output + "/manifest.json",
    JSON.stringify({ build, mode, setup: { ...setup, save: Object.keys(setup.save) }, blocked, errors, result }, null, 2) + "\n",
  );
}
