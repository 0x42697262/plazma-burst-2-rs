/**
 * Record or replay a `.pb2ml` recording (format version 2 or 3) in the
 * original game.
 *
 *     node tools/oracle/pb2ml-play.ts record <new dir> <map> <fps> <full|lite> <frames> <script> [--path standard|detour] [--difficulty <name>]
 *     node tools/oracle/pb2ml-play.ts replay <file.pb2ml> <new dir> [--difficulty <name>] [--save fresh|<file.json>] [--settings-inert] [--from-restart] [--pause-key P|Escape] [--probe] [--random-index <n>] [--time-shift <ms>]
 *
 * Both reach the level through the menus on virtual time: a campaign
 * level (`c<n>a`) through Campaign, its level button and the difficulty; a
 * test map through Campaign, Custom map, its id and the difficulty, the
 * map's POST answered with the file. `--path detour` visits the settings
 * twice and waits on the menus, so a recording reaches the level by
 * another path than the replay.
 *
 * `record` adds the recorder's listener (replay-page.ts) and drives a
 * scripted input (pb2ml-scripts.ts) with CDP events, then writes
 * `recording.pb2ml` in format version 3: every input event the page got,
 * noted first in the capture phase as the recorder does, the game pointer
 * every 60 frames, and the START state at the level's first frame.
 *
 * `replay` serves the recording from its first level frame
 * (replay-page.ts) and compares every recorded slot at the recorder's
 * listener. Version 3: the page opens at the recorded window size with the
 * recorded save in `localStorage` (or, with `--save fresh`, the oracle's
 * fresh profile and CDP menu path); the menus are clicked with page events
 * in stage units, mapped through the game's canvas placement; after the
 * last click the page gets the keys still held and the last pointer move
 * of the stream before the level; at the first level frame the START
 * state is checked (settings, window and canvas, game pointer, the map
 * text's SHA-256, the random count, the local physics step); then before
 * each dispatch the page gets that frame's recorded input events
 * (replay-drive.ts `pageInputs`), and every game pointer entry is checked.
 * A gap is a pause the recorded events make (Escape, the menu's clicks),
 * and an FPS change is made by the recorded clicks on the settings; the
 * clock follows the game's frame rate. Version 2: each frame's input is
 * inferred from the samples (keys, button, aim) and sent with CDP, and a
 * gap is replayed by pressing `--pause-key` (P by default,
 * frame2.js:27360–27380) before the dispatch of its first frame and again
 * before the first frame after it. `--from-restart` starts at the
 * recording's last level restart instead of its first frame. `--probe`
 * stops at the first level frame and writes `probe.json`: the random
 * count at the last menu click and at the level's first frame, and the
 * oracle's clock there. replay-recording.ts runs probes first, then the
 * replay with `--random-index` (the recording's count at the last click:
 * its count at frame 0 minus what the level start drew) and
 * `--time-shift` (the recording's clock minus the oracle's at frame 0).
 */
import { mkdir, readFile, writeFile } from "node:fs/promises";
import type { Page, Request } from "playwright-core";
import { authored } from "#oracle/authored";
import { launch, serve, captureSeed } from "#oracle/browser";
import { observe, advance } from "#oracle/sample";
import { build } from "#oracle/source";
import { checkNames } from "#oracle/names";
import { createHash } from "node:crypto";
import { INPUT_TAG, TARGET, readRecording, writeRecording, type InputEntry, type StartView } from "#oracle/recording";
import {
  DIFFICULTIES,
  RECORDER_ADDITIONS,
  difficultyOf,
  inputAtStart,
  saveTextOf,
  settingOwnershipOf,
  divergenceAt,
  missingPageState,
  rejectionsOf,
  replayPlan,
  settingKeysOf,
  type CharacterReading,
  type PageState,
  type ReplayPlan,
} from "#oracle/recording-check";
import { addStageHook, installReplay, installTap, type TapFrame } from "#oracle/replay-page";
import { type TapStart, applyInput, stageToPage, inputSpecOf, pageChunks, pageInputs, recordingOf, replayInput, startInput, type FrameInput } from "#oracle/replay-drive";
import type { InputSpec } from "#oracle/replay-page";
import { identifier } from "#oracle/names";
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
/** The stage's top in the 800 × 600 page the menu clicks are given in (main.js:871–877). */
const MENU_STAGE_TOP = 100;
/** Frames of 100 ms a played save's main menu gets to settle before the first click (it opens with no name prompt). */
const MENU_SETTLE_FRAMES = 30;
/** How long the menus may take to send the test map's request, in real ms. */
const MAP_WAIT_MS = 120000;

/** The obfuscated name of a global from names/map.jsonl. */
async function globalNamed(rust: string) {
  const rows = (await readFile("names/map.jsonl", "utf8"))
    .trim()
    .split("\n")
    .map((line) => JSON.parse(line) as { kind: string; obfuscated: string; rust: string });
  const row = rows.find((candidate) => candidate.kind === "global" && candidate.rust === rust);
  if (!row) throw Error("No global " + rust + " in names/map.jsonl");
  return row.obfuscated;
}

/**
 * The START keys of the game's settings by the global the page holds them
 * in: the recorder's find-names keys through names/map.jsonl, every other
 * key under its own name. `customMap` and `mapId` have no row there and are
 * not checked.
 */
async function settingGlobals() {
  return {
    fpsChoice: identifier("rate"),
    lowPhysics: identifier("lite"),
    zoom: await globalNamed("game_scale"),
    mp: await globalNamed("mp_mode"),
    difficultyEasy: await globalNamed("easy_mode"),
    difficultyHard: await globalNamed("pro_bots"),
  } as Record<string, string>;
}
const UNCHECKED_SETTINGS = ["customMap", "mapId"];
/**
 * The global holding the running level's map text: `root.$НМcрТр` is set
 * to the loaded map data in use_loaded_map_data (frame2.js:20072); the
 * START map hash of the players' c1a and c7a recordings matched it. It has
 * no row in names/map.jsonl.
 */
const MAP_TEXT_GLOBAL = "$НМcрТр";
/** The settings globals the version 3 recorder keeps under their own names (its START `game settings`). */
const START_SETTING_GLOBALS = [
  "UNLIMITED_SCREEN_REFRESH_RATE",
  "FRAME_INTERPOLATION",
  "CUSTOM_FPS_LIMIT",
  "RENDER_RESOLUTION",
  "SPRITE_DETAILS",
  "LOCK_CURSOR",
  "CURSOR_SENSITIVITY",
  "MOUSE_WHEEL",
  "OVERSCROLL",
  "VIOLENCE",
  "QUICK_SAVE_ENABLED",
  "CAMPAIGN_ABILITY",
  "LOW_HPS",
  "LEVEL_POINTER",
  "SCREEN_FADE_EFFECTS",
  "gravity",
  "system_non_stop",
];
/** The FRAME step field's scale: the physics step × 1000. */
const STEP_SCALE = 1000;

type StartCheck = { name: string; expected: unknown; actual: unknown };

/**
 * Compare the page at the first level frame with the START chunk: the
 * game's settings, the window and canvas, the game pointer and the map
 * text's SHA-256. Returns the differences.
 */
async function startDifferences(
  page: Page,
  start: NonNullable<ReplayPlan["start"]>,
  randoms: { recorded: number; planned: number; firstStep: number },
) {
  const differences: StartCheck[] = [];
  const recorded = JSON.parse(start.gameSettings || "{}") as Record<string, unknown>;
  const globals = await settingGlobals();
  const names = Object.keys(recorded).filter((key) => !UNCHECKED_SETTINGS.includes(key));
  const facts = await page.evaluate(
    ({ names, globals, mapBytes, stepName }) => {
      const global = globalThis as unknown as Record<string, unknown>;
      const settings: Record<string, unknown> = {};
      for (const name of names) settings[name] = global[globals[name] ?? name];
      const canvas = global.game_canvas as HTMLCanvasElement;
      const scale = /scale\(([^,)]+)/u.exec(canvas.style.transform)?.[1];
      const texts: [string, string][] = [];
      for (const name of Object.getOwnPropertyNames(globalThis)) {
        let value: unknown;
        try {
          value = global[name];
        } catch {
          continue;
        }
        if (typeof value === "string" && new TextEncoder().encode(value).length === mapBytes) texts.push([name, value]);
      }
      return {
        settings,
        step: global[stepName],
        view: {
          innerWidth: innerWidth,
          innerHeight: innerHeight,
          pixelRatio: devicePixelRatio,
          canvasWidth: canvas.width,
          canvasHeight: canvas.height,
          canvasLeft: parseFloat(canvas.style.left) || 0,
          canvasTop: parseFloat(canvas.style.top) || 0,
          canvasScale: Number(scale ?? 0),
        },
        pointer: [global.mouseX, global.mouseY],
        texts,
      };
    },
    { names, globals, mapBytes: start.mapBytes, stepName: identifier("GSPEED2") },
  );
  if (Math.round(Number(facts.step) * STEP_SCALE) !== randoms.firstStep)
    differences.push({ name: "local physics step × 1000 (playerDt, smoothed over every earlier level tick in the page)", expected: randoms.firstStep, actual: Number(facts.step) * STEP_SCALE });
  for (const name of names)
    if (JSON.stringify(facts.settings[name]) !== JSON.stringify(recorded[name]))
      differences.push({ name: "setting " + name, expected: recorded[name], actual: facts.settings[name] });
  for (const [name, value] of Object.entries(start.view))
    if (!Object.is(facts.view[name as keyof StartView], value)) differences.push({ name: "view " + name, expected: value, actual: facts.view[name as keyof StartView] });
  if (!Object.is(facts.pointer[0], start.gamePointerX) || !Object.is(facts.pointer[1], start.gamePointerY))
    differences.push({ name: "game pointer", expected: [start.gamePointerX, start.gamePointerY], actual: facts.pointer });
  const wanted = Buffer.from(start.mapHash).toString("hex");
  const matching = facts.texts.filter(([, text]) => createHash("sha256").update(text, "utf8").digest("hex") === wanted);
  if (!matching.length)
    differences.push({ name: "map hash", expected: wanted + " (" + start.mapBytes + " bytes)", actual: facts.texts.map(([name]) => name) });
  if (randoms.recorded !== randoms.planned)
    differences.push({ name: "random calls before frame 0", expected: randoms.recorded, actual: randoms.planned });
  return { differences, mapText: matching.map(([name]) => name) };
}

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
      "> [--path standard|detour] [--difficulty <name>] [--save-json <json>]\n" +
      "       node tools/oracle/pb2ml-play.ts replay <file.pb2ml> <dir> [--difficulty <name>] [--save fresh|<file.json>] [--settings-inert] [--from-restart] [--pause-key P|Escape] [--probe] [--random-index <n>] [--time-shift <ms>]",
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
  /** Version 3: the recorded save text, written to `localStorage` as it was. */
  saveText: string | null;
  /** Version 3: the recorded window; the page gets the same size and pixel ratio. */
  view: StartView | null;
  /** Version 3: the menus leave the FPS and physics settings as the save has them. */
  keepSettings: boolean;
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
  const state: PageState = { difficulty: null, save: null };
  let saveText: string | null = null;
  if (plan.start) {
    const ownership = settingOwnershipOf(recording);
    if (ownership.inert.length)
      console.log("Console settings whose feature was off (inert): " + ownership.inert.join(", "));
    if (ownership.recorder.length)
      console.log("Console settings of the recorder itself: " + ownership.recorder.join(", "));
    const difficulty = difficultyOf(plan.start);
    if (difficulty) {
      state.difficulty = difficulty.name;
      console.log("Difficulty " + difficulty.name + ", from " + difficulty.from);
    }
    if (options.save === "fresh") state.save = "fresh";
    else {
      saveText = saveTextOf(plan.start);
      state.save = {};
    }
  } else {
    const ignored = settingKeysOf(recording);
    if (ignored.length)
      console.log("Ignored console settings, stated inert (--settings-inert): " + ignored.join(", "));
    if (typeof options.difficulty === "string") state.difficulty = options.difficulty;
    if (options.save === "fresh") state.save = "fresh";
    else if (typeof options.save === "string") state.save = JSON.parse(await readFile(options.save, "utf8"));
  }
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
    saveText,
    view: plan.start?.view ?? null,
    keepSettings: saveText !== null,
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
    // --save-json adds to the save a campaign level's recording starts
    // with (every level passed, for the chat's commands).
    save: typeof options["save-json"] === "string" ? JSON.parse(options["save-json"]) : {},
    saveText: null,
    view: null,
    keepSettings: false,
    path: typeof options.path === "string" ? options.path : "standard",
    seed: captureSeed,
    timeShift: 0,
  };
}
if (!setup.rate || !DIFFICULTIES.includes(setup.difficulty)) usage();
const campaignLevel = /^c(\d+)a$/u.exec(setup.mapId);
const level = campaignLevel ? Number(campaignLevel[1]) : -1;
if (level >= 0 && setup.saveText === null) setup.save = { plays: 1, lvls_passed: level, LEVEL_POINTER: level, ...setup.save };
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
  const viewport = { width: setup.view?.innerWidth ?? 800, height: setup.view?.innerHeight ?? 600 };
  const context = await browser.newContext({
    ignoreHTTPSErrors: true,
    viewport,
    ...(setup.view && setup.view.pixelRatio !== 1 ? { deviceScaleFactor: setup.view.pixelRatio } : {}),
    serviceWorkers: "block",
  });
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
  if (setup.saveText !== null)
    await page.addInitScript(
      ({ item, text }) => {
        if (localStorage.getItem(item) === null) localStorage.setItem(item, text);
      },
      { item: SAVE_ITEM, text: setup.saveText },
    );
  else if (Object.keys(setup.save).length)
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
  } else
    await installTap(page, origin, {
      settingGlobals: { ...Object.fromEntries(START_SETTING_GLOBALS.map((name) => [name, name])), ...(await settingGlobals()) },
      mapTextGlobal: MAP_TEXT_GLOBAL,
      saveItem: SAVE_ITEM,
      difficultyGlobals: { easy: await globalNamed("easy_mode"), hard: await globalNamed("pro_bots") },
    });
  await observe(page);
  const sampling = process.env.PB2_SNAPSHOTS;
  if (sampling) await beginCoverage(session);
  let policy: "pauseIfNetworkFetchesPending" | "advance" = "pauseIfNetworkFetchesPending";
  const delay = (budget: number) => advance(session, budget, policy, true, Boolean(sampling), setup.keepSettings);
  await session.send("Emulation.setVirtualTimePolicy", {
    policy: "pause",
    initialVirtualTime: (VIRTUAL_START + setup.timeShift) / 1000,
  });
  await page.goto(origin, { timeout: 30000, waitUntil: "commit" });
  await delay(5000);
  for (let attempt = 0; attempt < 100; attempt++) {
    if (await page.evaluate((keep) => globalThis.currentLabel === "name_prompt" || (keep && globalThis.currentLabel === "menu"), setup.keepSettings)) break;
    await delay(250);
  }
  await delay(1000);
  for (let frame = 0; frame < 10; frame++) await delay(40);
  if (setup.keepSettings) for (let frame = 0; frame < MENU_SETTLE_FRAMES; frame++) await delay(100);
  const control = plan ? "replay" : "tap";
  await addStageHook(page, control);
  if (sampling) {
    await session.send("Debugger.enable");
    await resetCoverage(session);
  }

  const dispatchSpecs = (specs: InputSpec[]) =>
    page.evaluate((specs) => (Date.now as unknown as { replay: { dispatch(specs: unknown): void } }).replay.dispatch(specs), specs);
  const promptsName = await page.evaluate(() => (globalThis as unknown as { currentLabel: string }).currentLabel === "name_prompt");
  const actions: string[] = [];
  if (promptsName || !setup.keepSettings) actions.push("370,280", "name", "300,320");
  if (setup.path === "detour") actions.push("wait", "102,339", "104,475", "wait", "wait");
  if (!setup.keepSettings) {
    actions.push("102,339");
    if (setup.lite) actions.push("506,214");
    actions.push(String(505 + (setup.rate - 1) * 53) + ",235", "104,475");
  }
  actions.push("94,290");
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
  const mapLoaded = map ? page.waitForEvent("requestfinished", { predicate: isMapRequest, timeout: MAP_WAIT_MS }) : null;
  mapLoaded?.catch(() => undefined);
  for (const [position, item] of actions.entries()) {
    const isFinal = position === actions.length - 1;
    if (item === "wait") {
      for (let frame = 0; frame < 20; frame++) await delay(100);
      continue;
    }
    const [horizontal, vertical] = item.split(",").map(Number);
    if (vertical) {
      if (isFinal) {
        if (!setup.keepSettings) policy = "advance";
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
      let position = { x: horizontal as number, y: vertical };
      if (setup.view) {
        const [x, y] = await stageToPage(page, [horizontal as number, vertical - MENU_STAGE_TOP]);
        position = { x, y };
      }
      const syntheticClick = async () => {
        const at = { flags: 0, target: TARGET.element, clientX: position.x, clientY: position.y, pageX: position.x, pageY: position.y, movementX: 0, movementY: 0 };
        const send = async (tag: number, button: number, buttons: number) => {
          const spec = inputSpecOf(-1, { ...at, tag, button, buttons });
          if (spec) await dispatchSpecs([spec]);
        };
        await send(INPUT_TAG.pointerMove, -1, 0);
        await delay(130);
        await send(INPUT_TAG.mouseDown, 0, 1);
        await delay(17);
        await send(INPUT_TAG.mouseUp, 0, 0);
        await send(INPUT_TAG.click, 0, 0);
      };
      const click = async () => {
        if (setup.keepSettings) return syntheticClick();
        await mouse({ type: "mouseMoved", ...position });
        await delay(130);
        await mouse({ type: "mousePressed", button: "left", clickCount: 1, ...position });
        await delay(17);
        await mouse({ type: "mouseReleased", button: "left", clickCount: 1, ...position });
      };
      await click();
      if (isFinal && mapLoaded) await mapLoaded;
    } else if (item === "name") await session.send("Input.insertText", { text: "Observer" });
    else if (item === "map" && map) {
      if (setup.keepSettings) {
        await page.evaluate(() => {
          const field = [...document.querySelectorAll("input")].find((input) => input.offsetParent !== null);
          field?.focus();
          field?.select();
        });
        await session.send("Input.insertText", { text: map.requestId });
      } else {
        await page.keyboard.press("Control+a");
        await page.keyboard.type(map.requestId);
      }
    }
    if (!isFinal) for (let frame = 0; frame < 4; frame++) await delay(100);
  }
  if (map) policy = "pauseIfNetworkFetchesPending";

  const input = startInput();
  const isV3 = Boolean(plan?.start);
  let inputBeforeLevel: Record<string, unknown> | null = null;
  if (plan && isV3) {
    const atStart = inputAtStart([...plan.preamble, ...(plan.frames[0]?.entries ?? [])]);
    const pointer = atStart.pointer;
    const specs = [pointer, ...atStart.keys]
      .map((entry) => (entry ? inputSpecOf(-1, entry) : null))
      .filter((spec): spec is InputSpec => spec !== null);
    await dispatchSpecs(specs);
    inputBeforeLevel = {
      pointer: pointer ? [pointer.pageX, pointer.pageY] : null,
      keys: atStart.keys.map((key) => key.code),
      buttons: atStart.buttons,
    };
    console.log("Input before the level: " + JSON.stringify(inputBeforeLevel));
  }
  const levelLabel = () => page.evaluate(() => (globalThis as unknown as { stage: { currentFrameLabel: string } }).stage.currentFrameLabel);
  let firstInput: FrameInput | null = null;
  let anchorWait = 0;
  for (; anchorWait < ANCHOR_WAIT; anchorWait++) {
    if ((await status()).anchored) break;
    if (!firstInput && !isV3 && (await levelLabel()) === "gaming") {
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
    const pointerChecks = plan.frames.map((frame) => {
      const checks = frame.entries.filter((entry) => entry.kind === "input" && entry.input.tag === INPUT_TAG.gamePointer);
      const lastCheck = checks.at(-1);
      if (lastCheck?.kind !== "input") return null;
      return [lastCheck.input.x, lastCheck.input.y];
    });
    let pointersChecked = 0;
    const compare = (snapshot: { frame: number; readings: CharacterReading[]; pointer?: unknown[] } | undefined, index: number) => {
      const planned = plan.frames[index];
      if (!snapshot || !planned || snapshot.frame !== index) {
        outcome.dispatchError = "Expected the listener of frame " + index + ", got " + JSON.stringify(snapshot?.frame ?? null);
        return false;
      }
      const pointer = pointerChecks[index];
      if (pointer) {
        pointersChecked++;
        const same = Object.is(pointer[0], snapshot.pointer?.[0]) && Object.is(pointer[1], snapshot.pointer?.[1]);
        if (!same) {
          outcome.divergence = { frame: planned.frame, slot: -1, field: "gamePointer", expected: pointer, actual: snapshot.pointer ?? null };
          return false;
        }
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
    if (plan.start && !options.probe) {
      const checked = await startDifferences(page, plan.start, {
        recorded: plan.start.randomCalls,
        planned: plan.randomsBeforeFirstFrame,
        firstStep: plan.frames[0]?.step ?? 0,
      });
      outcome.startDifferences = checked.differences;
      outcome.mapTextGlobal = checked.mapText;
      outcome.inputBeforeLevel = inputBeforeLevel;
      if (checked.differences.length) console.log("START differs: " + JSON.stringify(checked.differences));
    }
    const inputs = isV3 ? pageInputs(plan) : [];
    let frameInterval = interval;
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
        let pending: Promise<unknown>[] = [];
        if (isV3) {
          for (const entry of plan.frames[index]?.entries ?? []) {
            if (entry.kind !== "input" || entry.input.tag !== INPUT_TAG.view) continue;
            const size = { width: entry.input.innerWidth ?? viewport.width, height: entry.input.innerHeight ?? viewport.height };
            if (size.width === viewport.width && size.height === viewport.height) continue;
            await session.send("Emulation.setDeviceMetricsOverride", { ...size, deviceScaleFactor: entry.input.pixelRatio ?? 1, mobile: false });
            Object.assign(viewport, size);
          }
          const specs = inputs[index] ?? [];
          if (specs.length) await dispatchSpecs(specs);
        } else {
          const wanted = await replayInput(page, plan, index, heldModel(latest));
          if (plan.frames[index]?.written !== plan.frames[index - 1]?.written)
            wanted.press.push(typeof options["pause-key"] === "string" ? options["pause-key"] : "P");
          pending = await applyInput(session, page, input, wanted);
        }
        await snapshots?.beforeTick?.(index - 1);
        await page.evaluate(() => (Date.now as unknown as { replay: { arm(): void } }).replay.arm());
        await advance(session, frameInterval, "advance", true, Boolean(sampling), setup.keepSettings);
        await Promise.all(pending);
        await snapshots?.afterTick?.();
        const now = await status();
        if (typeof now.interval === "number") frameInterval = now.interval;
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
      if (isV3) {
        outcome.inputsGiven = inputs.slice(1, Number(outcome.frames) + 2).reduce((total, list) => total + list.length, 0);
        outcome.gamePointersChecked = pointersChecked;
        outcome.browserEvents = finalStatus.browserEvents;
        outcome.dispatchProblems = await page.evaluate(() => (Date.now as unknown as { replay: { problems(): unknown[] } }).replay.problems());
      }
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
    const tapped = await page.evaluate(() => {
      const tap = (Date.now as unknown as { tap: { inputs(): InputEntry[]; start(): TapStart | null; rest(): [number, number][] } }).tap;
      return { inputs: tap.inputs(), start: tap.start() };
    });
    const parts = recordingOf(
      { build, mapId: setup.mapId, seed: setup.seed, firstRandoms },
      preamble,
      frames.slice(0, frameCount),
      [],
      tapped.inputs,
      tapped.start,
    );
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
    JSON.stringify({ build, mode, setup: { ...setup, save: Object.keys(setup.save), saveText: setup.saveText === null ? null : setup.saveText.length + " characters" }, blocked, errors, result }, null, 2) + "\n",
  );
}
