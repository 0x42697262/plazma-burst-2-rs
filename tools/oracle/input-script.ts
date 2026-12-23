/**
 * Play a `.pb2ml` recording as an input script in the original game.
 *
 *     node tools/oracle/input-script.ts <file.pb2ml> <new absolute dir> [--difficulty <name>] [--ticks <n>] [--reference <trace>]
 *
 * The recording's clock reads and random values are not served: the
 * oracle starts the recorded level its own deterministic way, as the scene
 * captures do (the pinned V8 seed `captureSeed`, virtual time from
 * navigation, the pinned boot anchor of sample.ts `checkBootAnchor`, which
 * ends a mismatching boot with status 75 before anything is recorded), and
 * reaches the level through the game's own menus: Campaign, the level
 * button, the difficulty. A version 3 recording gives the save, the
 * difficulty and the window of its START chunk; a version 2 recording a
 * fresh save with the level unlocked, `--difficulty` (normal by default)
 * and its FPS and physics quality.
 *
 * Then it gives the recording's input at the same level frame numbers.
 * Level frame 0 is the first dispatch that counts as a level tick
 * (`$e1lOco[2]` becomes 1, main.js:114–116); trace tick `t` is the
 * dispatch of level frame `t + 1`. Version 3: before the level, the keys
 * still held and the last pointer move of the stream up to frame 0
 * (recording-check.ts `inputAtStart`); before the dispatch of frame `n`,
 * the input events of frame `n`'s stream chunk, built as the page got them
 * (replay-drive.ts `pageInputs`), so a pause, the Esc menu and the FPS
 * settings are made by the recorded events. Version 2 holds no events: its
 * written frames (a pause is left out) give per frame the keys, the left
 * button, X, the gun in hand (a weapon key) and the aim, placed at the
 * recorded offset from the oracle's own character (replay-drive.ts
 * `replayInput`, with the oracle's position).
 *
 * The run follows its own course: it does not retrace the player's run.
 * It stops at the local character's death (`dead`), at the level's end
 * (`level_end_force` becomes "complete"), when the recording has no more
 * frames, after `--ticks` ticks (3000 by default), or at the end of the
 * sampled range. It writes `input.pb2trace`: per tick the draws of the
 * dispatch with their sites (the trace's `input.draws` and
 * `expected.origins`, as trace.ts does, which replay-values.ts reads for
 * the whole frame), the draws made by the input handlers before it
 * (`input.between`), the dispatch's clock, the label, the pause flag,
 * the level end and the local character's state as bits.
 * `--reference <trace>` compares every tick with the same tick of an
 * earlier run and stops at the first difference with status 1, so a
 * sampled run is the same run as the reference.
 *
 * `PB2_SCOPE=whole PB2_SNAPSHOTS=1 PB2_SAMPLE_RANGE=<first>-<end>` samples
 * the whole frame (windows.ts `captureWindows`) on every tick from `first`
 * to before `end` and stops there. Coverage is written for every run.
 */
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { basename } from "node:path";
import type { Page, Request } from "playwright-core";
import { launch, serve, captureSeed } from "#oracle/browser";
import { observe, advance, checkBootAnchor, BootAnchorMismatch } from "#oracle/sample";
import { build } from "#oracle/source";
import { checkNames, identifier } from "#oracle/names";
import { INPUT_TAG, TARGET, readRecording, NO_GUN, type InputEntry } from "#oracle/recording";
import {
  DIFFICULTIES,
  difficultyOf,
  inputAtStart,
  inputsOf,
  replayPlan,
  saveTextOf,
  type PlannedFrame,
} from "#oracle/recording-check";
import type { InputSpec } from "#oracle/replay-page";
import { applyInput, camera, idleInput, inputSpecOf, pageInputs, pointerForAim, stageToPage, startInput, weaponKey, type FrameInput } from "#oracle/replay-drive";
import { captureWindows, sampleRange } from "#oracle/windows";
import { beginCoverage, finishCoverage, resetCoverage } from "#oracle/coverage";

const RATES = [20, 30, 60];
const VIRTUAL_START = 1800000000000;
const BOOT_RETRY_STATUS = 75;
/** The longest run: 3000 ticks, 100 s at 30 FPS. */
const DEFAULT_TICKS = 3000;
/** Polls of one frame interval before a tick that never dispatches fails the run. */
const POLLS_PER_TICK = 40;
/** Polls of one frame interval the level may take to start after the last click. */
const START_POLLS = 2400;
/** The difficulty buttons' page heights, Impossible to Easy (Difficulty.js:36–39, stage y + 10 + 100). */
const DIFFICULTY_HEIGHTS = [260, 290, 320, 350];
/** The campaign level buttons: 21 a row, 35 apart, from (42, 188) (Campaign.js:192–299). */
const LEVEL_BUTTON = { left: 42, top: 188, step: 35, perRow: 21 };
const SAVE_ITEM = "plazma_burst2";
/** The stage's top in the 800 × 600 page the menu clicks are given in (main.js:871–877). */
const MENU_STAGE_TOP = 100;
/** Frames of 100 ms a played save's main menu gets to settle before the first click (it opens with no name prompt). */
const MENU_SETTLE_FRAMES = 30;
/** The global `level_end_force` (frame2.js:2391) and the value a finished level gives it (actions.js case 7). */
const LEVEL_END = { global: "$AAсAр", complete: "complete" };
/**
 * The pinned boot anchor's deadline bits of a page that opens a played
 * save, by the save's FPS: the grid then steps at that rate from the first
 * loop call. At 30 FPS 7 of 8 boots on an idle host anchored at these
 * bits, the eighth 10 ms earlier (target/input-script-runs/try).
 */
const SAVED_BOOT_DEADLINES: Record<number, string> = { 30: "427a3185c690efb7" };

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

const { positional, options } = optionsOf(process.argv.slice(2));
const [file, output] = positional;
if (!file || !output || !output.startsWith("/")) {
  console.error(
    "Usage: node tools/oracle/input-script.ts <file.pb2ml> <new absolute dir> [--difficulty <name>] [--ticks <n>] [--reference <trace>]",
  );
  process.exit(2);
}
const recording = readRecording(new Uint8Array(await readFile(file)));
if (recording.header?.gameBuild !== build) {
  console.error("Recorded on game build " + recording.header?.gameBuild + "; the oracle serves " + build);
  process.exit(2);
}
if (recording.start?.multiplayer || (recording.header?.localSlot ?? -1) < 0) {
  console.error("Not a singleplayer recording with a local character");
  process.exit(2);
}
const plan = replayPlan(recording);
const isV3 = Boolean(plan.start);
const campaignLevel = /^c(\d+)a$/u.exec(plan.mapId);
if (!campaignLevel) {
  console.error("Not a campaign level: " + plan.mapId);
  process.exit(2);
}
const level = Number(campaignLevel[1]);
let difficulty = typeof options.difficulty === "string" ? options.difficulty : "normal";
let saveText: string;
if (plan.start) {
  const recorded = difficultyOf(plan.start);
  if (recorded) difficulty = recorded.name;
  const text = saveTextOf(plan.start);
  if (text === null) {
    console.error("START holds no game save");
    process.exit(2);
  }
  saveText = text;
} else saveText = JSON.stringify({ plays: 1, lvls_passed: level, LEVEL_POINTER: level });
if (!DIFFICULTIES.includes(difficulty)) {
  console.error("Unknown difficulty " + difficulty);
  process.exit(2);
}
const tickLimit = Number(options.ticks ?? DEFAULT_TICKS);
const range = sampleRange();
const sampling = process.env.PB2_SNAPSHOTS === "1";
if (sampling && !range) {
  console.error("Sampling needs PB2_SAMPLE_RANGE=<first>-<end>");
  process.exit(2);
}
const reference =
  typeof options.reference === "string"
    ? (JSON.parse((await readFile(options.reference, "utf8")).split("\n")[0] as string) as { ticks: unknown[] })
    : null;
/** Version 3 keeps the FPS and physics settings of the save and opens the main menu with no name prompt. */
const keepSettings = isV3;
const rate = RATES.indexOf(plan.fps) + 1;
const view = plan.start?.view ?? null;

/**
 * The page side of the input script: the DOM event constructors, kept
 * before flash.js defines its own `MouseEvent`, `KeyboardEvent` and
 * `Event`, and `Math.random.inputs.dispatch`, which builds each recorded
 * event as replay-page.ts does and gives it to its target. It reads no
 * clock and draws no random value. Installed after observe's wrapper.
 */
function inputRuntime() {
  const domEvents = { KeyboardEvent, PointerEvent, MouseEvent, WheelEvent, FocusEvent };
  const problems: { at: number; tag: number; problem: string }[] = [];
  const global = globalThis as unknown as Record<string, unknown>;
  const targetOf = (spec: InputSpec) => {
    const body = document.body;
    const canvas = global.game_canvas as Element | undefined;
    const isMouse = spec.constructor !== "KeyboardEvent" && spec.constructor !== "FocusEvent";
    const hit = isMouse ? document.elementFromPoint(Number(spec.init.clientX), Number(spec.init.clientY)) : document.activeElement;
    if (spec.target === 0) return window;
    if (spec.target === 1) return document;
    if (spec.target === 2) return body;
    if (spec.target === 3) return hit?.tagName === "CANVAS" ? hit : (canvas ?? null);
    if (spec.target === 4) return hit && (hit.tagName === "INPUT" || hit.tagName === "TEXTAREA") ? hit : null;
    if (hit && (hit === body || hit.tagName === "CANVAS"))
      problems.push({ at: spec.at, tag: spec.tag, problem: "another element was recorded; " + hit.tagName + " is there" });
    return hit;
  };
  const coalescedOf = (spec: InputSpec, target: EventTarget, init: Record<string, unknown>) => {
    const copy = new domEvents.PointerEvent(spec.type, init);
    let offset = [Number(init.clientX), Number(init.clientY)];
    if (target instanceof HTMLElement) {
      const box = target.getBoundingClientRect();
      const scaleX = box.width / (target.offsetWidth || box.width || 1);
      const scaleY = box.height / (target.offsetHeight || box.height || 1);
      offset = [(Number(init.clientX) - box.left) / scaleX, (Number(init.clientY) - box.top) / scaleY];
    }
    Object.defineProperty(copy, "offsetX", { value: offset[0] });
    Object.defineProperty(copy, "offsetY", { value: offset[1] });
    return [copy];
  };
  const makeEvent = (spec: InputSpec, target: EventTarget) => {
    const init = { ...spec.init, view: window };
    if (spec.constructor === "KeyboardEvent") return new domEvents.KeyboardEvent(spec.type, init);
    if (spec.constructor === "PointerEvent")
      return new domEvents.PointerEvent(spec.type, { ...init, coalescedEvents: coalescedOf(spec, target, init) });
    if (spec.constructor === "WheelEvent") return new domEvents.WheelEvent(spec.type, init);
    if (spec.constructor === "FocusEvent") return new domEvents.FocusEvent(spec.type, init);
    return new domEvents.MouseEvent(spec.type, init);
  };
  const dispatch = (specs: InputSpec[]) => {
    for (const spec of specs) {
      const target = targetOf(spec);
      if (!target) {
        problems.push({ at: spec.at, tag: spec.tag, problem: "no element of target kind " + spec.target });
        continue;
      }
      const event = makeEvent(spec, target);
      for (const [name, value] of Object.entries(spec.define))
        if (!Object.is((event as unknown as Record<string, unknown>)[name], value)) Object.defineProperty(event, name, { value });
      target.dispatchEvent(event);
    }
  };
  Object.defineProperty(Math.random, "inputs", { value: { dispatch, problems: () => problems.splice(0) } });
}

type RandomInputs = { inputs: { dispatch(specs: InputSpec[]): void; problems(): unknown[] } };

/** The local character and the level's state after a dispatch, numbers as bits. */
type TickState = {
  label: string;
  running: boolean;
  levelEnd: unknown;
  clock: string;
  dead: boolean;
  hp: number;
  local: string[];
};

const characterKeys = {
  mens: identifier("mens"),
  local: identifier("MP_myid"),
  horizontal: identifier("positionHorizontal"),
  vertical: identifier("positionVertical"),
  velocityHorizontal: identifier("velocityHorizontal"),
  velocityVertical: identifier("velocityVertical"),
  dead: "$оeoТе",
  hea: "$МIIро",
  curwea: "$МАТОе",
  guns: "$ОpMрс",
  rate: identifier("rate"),
  levelEnd: LEVEL_END.global,
};

/** Read the draws since the last read with their sites, and the state after the dispatch. */
async function readTick(page: Page) {
  return page.evaluate((keys) => {
    const global = globalThis as unknown as Record<string, unknown>;
    const bits = (value: unknown) => {
      if (typeof value !== "number") return String(value);
      const view = new DataView(new ArrayBuffer(8));
      view.setFloat64(0, value);
      return view.getBigUint64(0).toString(16).padStart(16, "0");
    };
    const random = Math.random as unknown as { drain(): { value: number; stack: string }[] };
    const draws = random.drain().map(({ value, stack }) => ({
      bits: bits(value),
      site: stack.match(/\/(scripts\/[^():]+\.js):(\d+):(\d+)/u)?.slice(1).join(":") ?? stack,
    }));
    const keyOf = (token: string) => (typeof global[token] === "string" ? (global[token] as string) : token);
    const players = global[keys.mens] as Record<string, unknown>[] | undefined;
    const player = players?.[global[keys.local] as number];
    const state = {
      label: String(global.currentLabel),
      running: Boolean(global.system_non_stop),
      levelEnd: global[keys.levelEnd] ?? null,
      clock: bits(Date.now()),
      dead: Boolean(player?.[keyOf(keys.dead)]),
      hp: Number(player?.[keyOf(keys.hea)]),
      local: [keys.horizontal, keys.vertical, keys.velocityHorizontal, keys.velocityVertical, keys.hea].map((key) => bits(player?.[keyOf(key)])),
    };
    return { draws, state };
  }, characterKeys);
}

/** The dispatches since `after` (the dispatch time `$срlАop` of the last one counted), from the game's dispatch log (main.js:105–110). */
async function dispatchesSince(page: Page, after: number | null) {
  const expression =
    "(() => { const after = " + JSON.stringify(after) + "; const log = $оОOрpp; " +
    "return { added: after === null ? 0 : log.filter(([time]) => time > after).length, " +
    "last: $срlАop, counter: $e1lOco ? $e1lOco[2] : null, logLength: log.length }; })()";
  return page.evaluate<{ added: number; last: number; counter: number | null; logLength: number }>(expression);
}

/** The frame interval of the game's rate setting (main.js:136–140), rounded up to whole ms. */
async function intervalOf(page: Page) {
  const chosen = await page.evaluate((name) => (globalThis as unknown as Record<string, number>)[name], characterKeys.rate);
  return Math.ceil(1000 / (RATES[chosen - 1] ?? 60));
}

/** The model of the gun in the local character's hand, or null. */
async function heldModel(page: Page) {
  return page.evaluate((keys) => {
    const global = globalThis as unknown as Record<string, unknown>;
    const keyOf = (token: string) => (typeof global[token] === "string" ? (global[token] as string) : token);
    const player = (global[keys.mens] as Record<string, unknown>[])[global[keys.local] as number];
    const held = Number(player?.[keyOf(keys.curwea)] ?? -1);
    const gun = held >= 0 ? (global[keys.guns] as Record<string, unknown>[])[held] : undefined;
    return gun && typeof gun.model === "string" && gun.model ? gun.model : null;
  }, characterKeys);
}

/** The local character's position in the recording's unit (1/8 px), for the version 2 aim. */
async function ownPosition(page: Page): Promise<[number, number]> {
  return page.evaluate((keys) => {
    const global = globalThis as unknown as Record<string, unknown>;
    const keyOf = (token: string) => (typeof global[token] === "string" ? (global[token] as string) : token);
    const player = (global[keys.mens] as Record<string, unknown>[])[global[keys.local] as number];
    return [Number(player?.[keyOf(keys.horizontal)]) * 8, Number(player?.[keyOf(keys.vertical)]) * 8] as [number, number];
  }, characterKeys);
}

/**
 * The version 2 input given before the dispatch of written frame `index`:
 * the keys, button and aim of written frame `index + 1` (they show what
 * that dispatch's tick read), the aim at the recorded offset from the
 * oracle's own character, and the weapon key when frame `index`'s gun is
 * not the one in hand.
 */
async function scriptInput(page: Page, written: PlannedFrame[], index: number): Promise<FrameInput> {
  const input = idleInput();
  const next = written[index + 1]?.slots.get(plan.localSlot);
  if (next) {
    const wanted = inputsOf(next);
    input.keys = wanted.keys;
    input.button = wanted.firing;
    if (next.aimHorizontal !== null && next.aimVertical !== null)
      input.pointer = pointerForAim(await camera(page), await ownPosition(page), [next.aimHorizontal, next.aimVertical]);
  }
  const now = written[index]?.slots.get(plan.localSlot);
  if (now && now.gun !== null) {
    let model = null;
    if (now.gun !== NO_GUN) model = plan.strings[now.gun] ?? null;
    if (model !== (await heldModel(page))) {
      const key = await weaponKey(page, model);
      if (key) input.press.push(key);
    }
  }
  return input;
}

await checkNames();
await mkdir(output);
const browser = await launch(true, captureSeed);
const { server, origin } = await serve();
const errors: string[] = [];
const blocked: string[] = [];
let anchor: unknown = null;
let result: Record<string, unknown> = {};
let complete = false;
try {
  const viewport = { width: view?.innerWidth ?? 800, height: view?.innerHeight ?? 600 };
  const context = await browser.newContext({
    ignoreHTTPSErrors: true,
    viewport,
    ...(view && view.pixelRatio !== 1 ? { deviceScaleFactor: view.pixelRatio } : {}),
    serviceWorkers: "block",
  });
  await context.route("**/*", async (route) => {
    const url = new URL(route.request().url());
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
  await page.addInitScript(
    ({ item, text }) => {
      if (localStorage.getItem(item) === null) localStorage.setItem(item, text);
    },
    { item: SAVE_ITEM, text: saveText },
  );
  await observe(page);
  await page.addInitScript({ content: "(" + inputRuntime.toString() + ")();" });
  await beginCoverage(session);
  let policy: "pauseIfNetworkFetchesPending" | "advance" = "pauseIfNetworkFetchesPending";
  const delay = (budget: number) => advance(session, budget, policy, true, sampling, keepSettings);
  await session.send("Emulation.setVirtualTimePolicy", { policy: "pause", initialVirtualTime: VIRTUAL_START / 1000 });
  await page.goto(origin, { timeout: 30000, waitUntil: "commit" });
  await delay(5000);
  for (let attempt = 0; attempt < 100; attempt++) {
    if (await page.evaluate((keep) => globalThis.currentLabel === "name_prompt" || (keep && globalThis.currentLabel === "menu"), keepSettings)) break;
    await delay(250);
  }
  await delay(1000);
  for (let frame = 0; frame < 10; frame++) await delay(40);
  if (keepSettings) {
    const deadline = SAVED_BOOT_DEADLINES[plan.fps];
    if (!deadline) throw Error("No pinned boot anchor for a played save at " + plan.fps + " FPS");
    anchor = await checkBootAnchor(page, deadline);
  } else anchor = await checkBootAnchor(page);
  if (keepSettings) for (let frame = 0; frame < MENU_SETTLE_FRAMES; frame++) await delay(100);
  await resetCoverage(session);
  if (sampling) await session.send("Debugger.enable");

  const dispatchSpecs = (specs: InputSpec[]) =>
    page.evaluate((specs) => (Math.random as unknown as RandomInputs).inputs.dispatch(specs), specs);
  const promptsName = await page.evaluate(() => (globalThis as unknown as { currentLabel: string }).currentLabel === "name_prompt");
  const actions: string[] = [];
  if (promptsName || !keepSettings) actions.push("370,280", "name", "300,320");
  if (!keepSettings) {
    actions.push("102,339");
    if (plan.lowPhysics) actions.push("506,214");
    actions.push(String(505 + (rate - 1) * 53) + ",235", "104,475");
  }
  actions.push("94,290");
  actions.push(
    String(LEVEL_BUTTON.left + LEVEL_BUTTON.step * (level % LEVEL_BUTTON.perRow)) +
      "," +
      String(LEVEL_BUTTON.top + LEVEL_BUTTON.step * Math.floor(level / LEVEL_BUTTON.perRow)),
  );
  actions.push("400," + DIFFICULTY_HEIGHTS[DIFFICULTIES.indexOf(difficulty)]);
  for (const [position, item] of actions.entries()) {
    const isFinal = position === actions.length - 1;
    if (item === "name") {
      await session.send("Input.insertText", { text: "Observer" });
      for (let frame = 0; frame < 4; frame++) await delay(100);
      continue;
    }
    const [horizontal, vertical] = item.split(",").map(Number) as [number, number];
    if (isFinal && !keepSettings) policy = "advance";
    let at = { x: horizontal, y: vertical };
    if (view) {
      const [x, y] = await stageToPage(page, [horizontal, vertical - MENU_STAGE_TOP]);
      at = { x, y };
    }
    if (keepSettings) {
      const base = { flags: 0, target: TARGET.element, clientX: at.x, clientY: at.y, pageX: at.x, pageY: at.y, movementX: 0, movementY: 0 };
      const send = async (tag: number, button: number, buttons: number) => {
        const spec = inputSpecOf(-1, { ...base, tag, button, buttons } as InputEntry);
        if (spec) await dispatchSpecs([spec]);
      };
      await send(INPUT_TAG.pointerMove, -1, 0);
      await delay(130);
      await send(INPUT_TAG.mouseDown, 0, 1);
      await delay(17);
      await send(INPUT_TAG.mouseUp, 0, 0);
      await send(INPUT_TAG.click, 0, 0);
    } else {
      const mouse = async (params: { type: "mouseMoved" | "mousePressed" | "mouseReleased"; x: number; y: number; button?: "left"; clickCount?: number }) => {
        const sent = session.send("Input.dispatchMouseEvent", params);
        await delay(1);
        await sent;
      };
      await mouse({ type: "mouseMoved", ...at });
      await delay(130);
      await mouse({ type: "mousePressed", button: "left", clickCount: 1, ...at });
      await delay(17);
      await mouse({ type: "mouseReleased", button: "left", clickCount: 1, ...at });
    }
    if (!isFinal) for (let frame = 0; frame < 4; frame++) await delay(100);
  }

  const cdpInput = startInput();
  const written = plan.frames.filter((frame) => frame.written);
  const inputs = isV3 ? pageInputs(plan) : [];
  let inputsGiven = 0;
  if (isV3) {
    const atStart = inputAtStart([...plan.preamble, ...(plan.frames[0]?.entries ?? [])]);
    const specs = [atStart.pointer, ...atStart.keys]
      .map((entry) => (entry ? inputSpecOf(-1, entry) : null))
      .filter((spec): spec is InputSpec => spec !== null);
    await dispatchSpecs(specs);
    inputsGiven += specs.length;
  }
  let interval = Math.ceil(1000 / plan.fps);
  let firstGiven = isV3;
  let started = null;
  for (let poll = 0; poll < START_POLLS; poll++) {
    started = await dispatchesSince(page, null);
    if (started.counter !== null && started.counter > 0) break;
    if (!firstGiven && (await page.evaluate(() => globalThis.currentLabel)) === "gaming") {
      const pending = await applyInput(session, page, cdpInput, await scriptInput(page, written, 0));
      firstGiven = true;
      await delay(interval);
      await Promise.all(pending);
      continue;
    }
    await delay(interval);
  }
  if (started?.counter !== 1) throw Error("The level's first dispatch was not seen alone: " + JSON.stringify(started));
  await readTick(page);
  policy = "advance";
  let last = started.last;
  const snapshots = sampling ? await captureWindows(session, output) : null;
  const ticks: Record<string, unknown>[] = [];
  let end = "tick limit";
  let mismatch: unknown = null;
  for (let tick = 0; tick < tickLimit; tick++) {
    const frameIndex = tick + 1;
    if (isV3 && frameIndex >= plan.frames.length) {
      end = "recording end";
      break;
    }
    if (!isV3 && frameIndex + 1 >= written.length) {
      end = "recording end";
      break;
    }
    if (range && tick >= range.end) {
      end = "sampled range end";
      break;
    }
    let pending: Promise<unknown>[] = [];
    if (isV3) {
      for (const entry of plan.frames[frameIndex]?.entries ?? []) {
        if (entry.kind !== "input" || entry.input.tag !== INPUT_TAG.view) continue;
        const size = { width: entry.input.innerWidth ?? viewport.width, height: entry.input.innerHeight ?? viewport.height };
        if (size.width === viewport.width && size.height === viewport.height) continue;
        await session.send("Emulation.setDeviceMetricsOverride", { ...size, deviceScaleFactor: entry.input.pixelRatio ?? 1, mobile: false });
        Object.assign(viewport, size);
      }
      const specs = inputs[frameIndex] ?? [];
      if (specs.length) await dispatchSpecs(specs);
      inputsGiven += specs.length;
    } else pending = await applyInput(session, page, cdpInput, await scriptInput(page, written, frameIndex));
    const between = (await readTick(page)).draws;
    await snapshots?.beforeTick(tick);
    let added = 0;
    for (let poll = 0; poll < POLLS_PER_TICK && added === 0; poll++) {
      await advance(session, interval, "advance", true, sampling, keepSettings);
      if (poll === 0) await Promise.all(pending);
      const now = await dispatchesSince(page, last);
      added = now.added;
      last = now.last;
    }
    if (added !== 1) throw Error("Tick " + tick + ": " + added + " dispatches");
    if (range && tick >= range.first) console.error("sampled tick " + tick + " at " + Math.round(performance.now() / 1000) + " s");
    const { draws, state } = await readTick(page);
    const entry = {
      input: { draws: draws.map((draw) => draw.bits), between: between.map((draw) => draw.site + " " + draw.bits) },
      expected: { origins: draws.map((draw) => draw.site), ...state },
    };
    ticks.push(entry);
    const previous = reference?.ticks[tick];
    if (reference && JSON.stringify(previous) !== JSON.stringify(entry)) {
      mismatch = { tick, reference: previous ?? null };
      end = "differs from the reference";
      break;
    }
    interval = await intervalOf(page);
    if (state.dead) {
      end = "death";
      break;
    }
    if (state.levelEnd === LEVEL_END.complete) {
      end = "level end";
      break;
    }
  }
  if (snapshots) await snapshots.finish();
  const problems = await page.evaluate(() => (Math.random as unknown as RandomInputs).inputs.problems());
  result = {
    ticks: ticks.length,
    end,
    mismatch,
    inputsGiven,
    dispatchProblems: problems,
    betweenFrameDraws: ticks.reduce((total, tick) => total + ((tick.input as { between: string[] }).between.filter((draw) => draw.startsWith("scripts/frame2.js")).length), 0),
  };
  const final = ticks.at(-1)?.expected as TickState | undefined;
  console.log(basename(file) + ": " + ticks.length + " ticks, " + end + (final ? ", hp " + final.hp + ", label " + final.label : ""));
  await writeFile(output + "/input.pb2trace", JSON.stringify({ schema: 1, scene: plan.mapId + "-input-script", ticks }) + "\n", { flag: "wx" });
  await finishCoverage(session, origin, output, true);
  if (mismatch) process.exitCode = 1;
  else complete = true;
} catch (error) {
  if (!(error instanceof BootAnchorMismatch)) throw error;
  anchor = error.message;
  process.exitCode = BOOT_RETRY_STATUS;
} finally {
  await browser.close();
  server.close();
  await writeFile(
    output + "/manifest.json",
    JSON.stringify(
      {
        build,
        recording: basename(file),
        version: plan.version,
        mapId: plan.mapId,
        seed: captureSeed,
        anchor,
        difficulty,
        save: isV3 ? "START" : "fresh, level unlocked",
        fps: plan.fps,
        lowPhysics: plan.lowPhysics,
        sampleRange: range,
        blocked,
        errors,
        result,
        complete,
      },
      null,
      2,
    ) + "\n",
  );
}
