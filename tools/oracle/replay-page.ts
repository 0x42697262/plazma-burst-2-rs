import type { Page } from "playwright-core";
import { readFileSync } from "node:fs";
import { identifier } from "#oracle/names";
import { INPUT_EVENT_TYPE, INPUT_TAG, type InputEntry, type StreamEntry, type TaskEntry } from "#oracle/recording";
import { reachedGame, type CharacterReading } from "#oracle/recording-check";

/**
 * The page side of recording and replaying a `.pb2ml` stream.
 *
 * The recorder samples from a stage ENTER_FRAME listener that it adds once
 * the game has loaded. The game's tick, `onEnterFrame`, is added to the
 * stage only when a level starts (frame2.js:1022–1050, through the stage
 * `addEventListener` of flash.js:3571), so every dispatch
 * (main.js:96–100) runs the recorder's listener before the tick: a FRAME
 * holds the state after the previous dispatch's tick, and the STREAM chunk
 * of frame N holds the reads from the listener in dispatch N−1 to the
 * listener in dispatch N, in three parts: A, the rest of dispatch N−1
 * (its tick and the listeners after it); B, the reads between dispatches
 * (main.js:102–166, the animation callbacks, input handlers); C, dispatch
 * N up to the listener (the game timers of frame2.js:42106, the cursor of
 * 3876). `addStageHook` adds the same listener; `Date.now.<tap|replay>`
 * `.hook()` runs there.
 *
 * Both modes wrap `Date.now`, `performance.now` and `Math.random`, and are
 * installed before the observer (sample.ts `observe`), whose `Math.random`
 * wrapper then calls this one. They are browser built-ins; no game
 * function or global binding is replaced. A read counts as the page's when
 * its stack holds a frame of the served origin, and as part of a dispatch
 * when its stack holds the dispatch call, main.js:100. Reads of the
 * observer's own evaluations hold neither and are left out, as the
 * recorder leaves out its own reads; so are reads inside the listener.
 *
 * `installTap` records like the recorder: from page load, its listener
 * opens the recording at the first dispatch on the `gaming` frame label,
 * then keeps one stream chunk and one sample of every character per
 * dispatch (`Date.now.tap.take()`).
 *
 * `installReplay` serves a recording from its first level frame on.
 * Until then the page runs on the oracle's own clock and the menus may be
 * reached by any path; `Math.random` returns the seed's sequence from a
 * pool drawn at page load, from an index the caller may move
 * (`setIndex`). At the first listener call on `gaming` (the anchor) the
 * index jumps to the recording's count at frame 0. From then on part A of
 * every chunk is served read by read: each `Date.now` and
 * `performance.now` returns the next recorded value and each random call
 * the pool value at the recorded count, and a read of another kind than
 * the next entry stops the replay. Part B gets a clock that dispatches the
 * game exactly once per `arm()`: the first read after `arm()` returns the
 * later of the chunk's last recorded `Date.now` and one frame interval
 * past the previous dispatch, every other read the value before
 * (main.js:91 dispatches when the clock reaches the deadline, which
 * main.js:145–149 puts at most one interval past the dispatch time).
 * Part C gets the chunk's last recorded clock values. At each listener
 * call the C reads are checked against the end of the chunk, kind by kind,
 * and the random count against the recorded one; a different count stops
 * the replay, a different C clock value is counted.
 *
 * Version 3 input events. The tap notes every input event the page gets,
 * first, in the capture phase on the window, as the recorder does, and the
 * START state at the level's first frame. The replay's `dispatch` gives
 * the page a frame's recorded events between two dispatches, each as a DOM
 * event built with the native constructors kept at load (flash.js defines
 * its own `MouseEvent`, `KeyboardEvent` and `Event`), with the recorded
 * coordinates, buttons and key codes, on the element of the recorded kind
 * (the body, the canvas, the element under the pointer, the window); the
 * game's handlers of each event get the reads recorded after it, served
 * strictly. Events the app kept from the game, events the page made itself
 * (the game's own `click()` calls) and events on the app's UI are left to
 * the page or skipped.
 */

/**
 * A stream entry as the page holds it: `[kind, value]`. An input event
 * (version 3) is a marker `[4, 1]` when the replay gives it to the page and
 * `[4, 0]` when it does not (the game's own `click()` calls, events the app
 * kept, the game pointer check).
 */
type PageEntry = [number, number];
const PAGE_KIND = { date: 0, performance: 1, random: 2, toolRandom: 3, input: 4, task: 5 };
/** A task marker's served value past its tag when the app's own code registered the task. */
export const APP_TASK_OFFSET = 100;

/** The dispatch call `stage.runEvents(Event.ENTER_FRAME,{})`, main.js:100. */
const DISPATCH_LINE = 100;
/** The frame label of a running level (`stage.currentFrameLabel`, flash.js:3432). */
const LEVEL_LABEL = "gaming";
/** The frame label while a level loads. */
const LOADING_LABEL = "loading";
/** The FPS of the game's frame-rate choice `rate` 1, 2, 3 (main.js:139–143). */
const FRAME_RATES = [0, 20, 30, 60];
/** Random values drawn at page load beyond the recording's own, for the oracle's own menu path. */
const POOL_MARGIN = 1_000_000;

/**
 * The input events the replay gives the page. Not given: visibility (the
 * page's `visibilityState` cannot follow it), pointer lock (refused),
 * view sizes (set through the window size), text input (no text field in
 * a level) and the game pointer (a check).
 */
const DISPATCHED_TAGS: number[] = [
  INPUT_TAG.keyDown,
  INPUT_TAG.keyUp,
  INPUT_TAG.pointerMove,
  INPUT_TAG.mouseDown,
  INPUT_TAG.mouseUp,
  INPUT_TAG.click,
  INPUT_TAG.contextMenu,
  INPUT_TAG.wheel,
  INPUT_TAG.focus,
  INPUT_TAG.blur,
  INPUT_TAG.mouseOver,
  INPUT_TAG.mouseOut,
];

/** The stream entries the page serves. Messages and commands are not served. */
export function pageEntries(entries: StreamEntry[]): PageEntry[] {
  return pageParts(entries).served;
}

/**
 * The served entries and, for each input event the replay gives the page,
 * its position among them: the page serves the reads after that position
 * to the game's handlers of the event.
 */
export function pageParts(entries: StreamEntry[], options: { markers?: boolean } = {}) {
  const served: PageEntry[] = [];
  const inputs: { at: number; input: InputEntry }[] = [];
  const markers: { at: number; entry: TaskEntry }[] = [];
  for (const entry of entries) {
    if (entry.kind === "task") {
      if (!options.markers) continue;
      markers.push({ at: served.length, entry });
      served.push([PAGE_KIND.task, entry.tag + (entry.app ? APP_TASK_OFFSET : 0)]);
      continue;
    }
    if (entry.kind === "date") served.push([PAGE_KIND.date, entry.value]);
    else if (entry.kind === "performance") served.push([PAGE_KIND.performance, entry.value]);
    else if (entry.kind === "random") served.push([PAGE_KIND.random, entry.count]);
    else if (entry.kind === "toolRandom") served.push([PAGE_KIND.toolRandom, entry.count]);
    else if (entry.kind === "message") throw Error("Received messages cannot be replayed yet");
    else if (entry.kind === "input") {
      const given = reachedGame(entry.input) && DISPATCHED_TAGS.includes(entry.input.tag);
      if (given) inputs.push({ at: served.length, input: entry.input });
      served.push([PAGE_KIND.input, Number(given)]);
    }
  }
  return { served, inputs, markers };
}

/**
 * An input event as the page builds it: the DOM event's constructor, type
 * and init dictionary, and the recorded values of fields an init
 * dictionary cannot set (`keyCode`, `which`) or that the event could
 * compute otherwise (`pageX` …), defined on the event when they differ.
 */
export type InputSpec = {
  at: number;
  tag: number;
  target: number;
  constructor: "KeyboardEvent" | "PointerEvent" | "MouseEvent" | "WheelEvent" | "FocusEvent";
  type: string;
  init: Record<string, unknown>;
  define: Record<string, number>;
};

/** One chunk as the replay page serves it. */
export type PageChunk = {
  entries: PageEntry[];
  randomsAtEnd: number;
  trailingToolRandoms: number;
  lastDate: number;
  lastPerformance: number | null;
};

/** One listener call of the tap: the chunk since the last and the characters. */
export type TapFrame = {
  frame: number;
  entries: PageEntry[];
  written: boolean;
  readings: CharacterReading[];
  local: number;
  step: number;
  fps: number;
  lite: boolean;
};

/** The obfuscated names the page reads characters through (names/map.jsonl, names.json). */
export function characterNames() {
  const rows = readFileSync("names/map.jsonl", "utf8")
    .trim()
    .split("\n")
    .map((line) => JSON.parse(line) as { kind: string; obfuscated: string; rust: string });
  const property = (rust: string) => {
    const row = rows.find((candidate) => candidate.kind === "property" && candidate.rust === rust);
    if (!row) throw Error("No property " + rust + " in names/map.jsonl");
    return row.obfuscated;
  };
  const global = (rust: string) => {
    const row = rows.find((candidate) => candidate.kind === "global" && candidate.rust === rust);
    if (!row) throw Error("No global " + rust + " in names/map.jsonl");
    return row.obfuscated;
  };
  return {
    io: property("io"),
    hea: property("hea"),
    hmax: property("hmax"),
    dead: property("dead"),
    dying: property("dying"),
    stability: property("stability"),
    tarx: property("tarx"),
    tary: property("tary"),
    tox: property("tox"),
    toy: property("toy"),
    sit: property("sit"),
    stand: property("stand"),
    incar: property("incar"),
    moveHorizontal: property("act_movex"),
    moveVertical: property("act_movey"),
    fire: property("act_fire"),
    limp: property("key_fall"),
    held: property("curwea"),
    guns: global("guns"),
    mens: identifier("mens"),
    local: identifier("MP_myid"),
    total: identifier("playerstotal"),
    horizontal: identifier("positionHorizontal"),
    vertical: identifier("positionVertical"),
    step: identifier("GSPEED2"),
    rate: identifier("rate"),
    lite: identifier("lite"),
  };
}

type PageSetup = {
  origin: string;
  mode: "tap" | "replay";
  names: ReturnType<typeof characterNames>;
  dispatchLine: number;
  levelLabel: string;
  loadingLabel: string;
  frameRates: number[];
  poolSize: number;
  /** Replay: the recording's random count at frame 0. */
  randomsAtAnchor: number;
  /** Replay: the recording's last `Date.now` value before frame 0. */
  dateAtAnchor: number;
  /** Replay: one frame interval in ms, rounded up. */
  interval: number;
  /** Replay: the chunks of frames 0 and 1, served before the caller can feed more. */
  firstChunks: PageChunk[];
  /** Replay: the number of recorded frames; past the last the page runs on its own clock. */
  frameCount: number;
  /** Tap: the input tag of each DOM event type it notes, as the version 3 recorder does. */
  inputTags: Record<string, number>;
  /** Tap: the START keys of the game's settings by the global holding each. */
  settingGlobals: Record<string, string>;
  /** Tap: the global holding the level's map text, and the save's `localStorage` item. */
  mapTextGlobal: string;
  saveItem: string;
  /** Tap: the globals of the difficulty switches (Difficulty.js:84–160). */
  difficultyGlobals: { easy: string; hard: string };
};

/** One event `dispatch` could not give as recorded. */
type DispatchProblem = { frame: number; at: number; tag: number; problem: string };

/**
 * Everything the page runs, in one function so it serializes as one init
 * script. Its locals are page state; `Date.now.tap` and `Date.now.replay`
 * are its controls.
 */
function pageRuntime(setup: PageSetup) {
  const nativeDate = Date.now.bind(Date);
  const nativePerformance = performance.now.bind(performance);
  const nativeRandom = Math.random;
  /** The DOM event constructors, kept before flash.js defines its own `MouseEvent`, `KeyboardEvent` and `Event`. */
  const domEvents = { KeyboardEvent, PointerEvent, MouseEvent, WheelEvent, FocusEvent };
  const pageSite = setup.origin + "/";
  const dispatchSite = setup.origin + "/scripts/main.js:" + setup.dispatchLine + ":";
  const stackDepth = 400;
  const names = setup.names;
  const global = globalThis as unknown as Record<string, unknown>;
  let inHook = false;
  const where = () => {
    const saved = Error.stackTraceLimit;
    Error.stackTraceLimit = stackDepth;
    const stack = new Error().stack ?? "";
    Error.stackTraceLimit = saved;
    return { isPage: stack.includes(pageSite), inDispatch: stack.includes(dispatchSite) };
  };
  const keyOf = (token: string) => {
    const value = global[token];
    if (typeof value === "string") return value;
    return token;
  };
  const stageLabel = () => (global.stage as { currentFrameLabel?: string } | undefined)?.currentFrameLabel;
  const readCharacters = () => {
    const list = global[names.mens] as Record<string, unknown>[];
    const local = global[names.local] as number;
    const total = global[names.total] as number;
    const guns = global[names.guns] as ({ model?: unknown } | undefined)[];
    const readings = [];
    for (let slot = 0; slot < total; slot++) {
      const character = list[slot];
      if (!character || !character[keyOf(names.io)]) continue;
      const number = (token: string, fallback: number) => {
        const value = character[keyOf(token)];
        if (typeof value === "number" && Number.isFinite(value)) return value;
        return fallback;
      };
      const horizontal = number(names.horizontal, 0);
      const vertical = number(names.vertical, 0);
      const held = number(names.held, -1);
      let gunModel = null;
      const gun = held >= 0 ? guns[held] : undefined;
      if (gun && typeof gun.model === "string" && gun.model) gunModel = gun.model;
      readings.push({
        slot,
        horizontal,
        vertical,
        velocityHorizontal: number(names.tox, 0),
        velocityVertical: number(names.toy, 0),
        aimHorizontal: number(names.tarx, horizontal),
        aimVertical: number(names.tary, vertical),
        moveHorizontal: number(names.moveHorizontal, 0),
        moveVertical: number(names.moveVertical, 0),
        firing: character[keyOf(names.fire)] === true,
        limp: character[keyOf(names.limp)] === true,
        dead: character[keyOf(names.dead)] === true,
        dying: character[keyOf(names.dying)] === true,
        onGround: character[keyOf(names.stand)] === true,
        crouch: number(names.sit, 0),
        vehicle: number(names.incar, -1),
        hp: number(names.hea, 0),
        maxHp: number(names.hmax, 0),
        stability: number(names.stability, 1),
        gunModel,
      });
    }
    return { local, readings };
  };
  const frameFacts = () => ({
    step: Number(global[names.step]) || 0,
    fps: setup.frameRates[Number(global[names.rate])] ?? 0,
    lite: global[names.lite] === true,
  });

  if (setup.mode === "tap") {
    const firstRandoms: number[] = [];
    let entries: [number, number][] = [];
    const run = (kind: number) => {
      const last = entries.at(-1);
      if (last && last[0] === kind) last[1]++;
      else entries.push([kind, 1]);
    };
    const tapped = function now() {
      const value = nativeDate();
      if (!inHook && where().isPage) {
        entries.push([0, value]);
        counts.date++;
      }
      return value;
    };
    performance.now = function now() {
      const value = nativePerformance();
      if (!inHook && where().isPage) {
        entries.push([1, value]);
        counts.performance++;
      }
      return value;
    };
    Math.random = function random() {
      const value = nativeRandom();
      if (firstRandoms.length < 20) firstRandoms.push(value);
      counts.random++;
      if (!inHook && where().isPage) run(2);
      else run(3);
      return value;
    };
    const cut = () => {
      const taken = entries;
      entries = [];
      return taken;
    };
    const counts = { date: 0, performance: 0, random: 0 };
    const inputs: Record<string, unknown>[] = [];
    const noteInput = (input: Record<string, unknown>) => {
      entries.push([5, inputs.length]);
      inputs.push(input);
    };
    const targetKind = (target: unknown) => {
      if (target === null || target === undefined) return 7;
      if (target === window) return 0;
      if (target === document) return 1;
      if (target === document.body) return 2;
      const element = target as { tagName?: string; isContentEditable?: boolean };
      if (element.tagName === "CANVAS") return 3;
      if (element.isContentEditable || element.tagName === "INPUT" || element.tagName === "TEXTAREA") return 4;
      return 5;
    };
    const viewInput = (event: Event | null) => ({
      tag: setup.inputTags.resize,
      flags: event && !event.isTrusted ? 16 : 0,
      target: event ? targetKind(event.target) : 7,
      innerWidth,
      innerHeight,
      pixelRatio: devicePixelRatio,
      clientWidth: document.body?.clientWidth ?? 0,
      clientHeight: document.body?.clientHeight ?? 0,
      scrollX,
      scrollY,
    });
    /** Note an input event the way the version 3 recorder does: first, in the capture phase on the window. */
    const noted = (event: Event) => {
      const tag = setup.inputTags[event.type];
      if (tag === undefined) return;
      if (tag === setup.inputTags.resize) return noteInput(viewInput(event));
      const any = event as unknown as Record<string, unknown>;
      const flags =
        Number(any.shiftKey === true) | (Number(any.ctrlKey === true) << 1) | (Number(any.altKey === true) << 2) |
        (Number(any.metaKey === true) << 3) | (Number(!event.isTrusted) << 4);
      const base = { tag, flags, target: targetKind(event.target) };
      if (event.type === "keydown" || event.type === "keyup") {
        const key = event as KeyboardEvent;
        return noteInput({ ...base, code: key.code, key: key.key, keyCode: key.keyCode, which: key.which, location: key.location, repeat: key.repeat, composing: key.isComposing });
      }
      if (event.type === "focus" || event.type === "blur") return noteInput(base);
      if (event.type === "visibilitychange") return noteInput({ ...base, state: document.visibilityState === "visible" ? 0 : 1 });
      if (event.type === "pointerlockchange") return noteInput({ ...base, lockTarget: targetKind(document.pointerLockElement) });
      if (event.type === "input") return noteInput({ ...base, value: String((event.target as { value?: unknown }).value ?? "") });
      const mouse = event as MouseEvent;
      const position = {
        ...base,
        button: mouse.button,
        buttons: mouse.buttons,
        clientX: mouse.clientX,
        clientY: mouse.clientY,
        pageX: mouse.pageX,
        pageY: mouse.pageY,
        movementX: mouse.movementX,
        movementY: mouse.movementY,
      };
      if (event.type === "wheel") {
        const wheel = event as WheelEvent;
        return noteInput({ ...position, deltaMode: wheel.deltaMode, deltaX: wheel.deltaX, deltaY: wheel.deltaY, deltaZ: wheel.deltaZ });
      }
      return noteInput(position);
    };
    for (const type of Object.keys(setup.inputTags)) {
      const source = type === "visibilitychange" || type === "pointerlockchange" ? document : window;
      source.addEventListener(type, noted, { capture: true, passive: true });
    }
    noteInput(viewInput(null));
    let lastPointer: [unknown, unknown] | null = null;
    const startOf = () => {
      const canvas = global.game_canvas as HTMLCanvasElement;
      const settings: Record<string, unknown> = {};
      for (const key of Object.keys(setup.settingGlobals).sort()) {
        const value = global[setup.settingGlobals[key] ?? key];
        if (value !== undefined && typeof value !== "function") settings[key] = value;
      }
      const easy = global[setup.difficultyGlobals.easy];
      const hard = global[setup.difficultyGlobals.hard];
      let difficulty = 0;
      if (global.LOW_HPS === true) difficulty = 4;
      else if (easy === true) difficulty = 1;
      else if (hard === true) difficulty = 3;
      else if (easy === false && hard === false) difficulty = 2;
      const transform = /scale\(([^,)]+)/u.exec(canvas.style.transform)?.[1];
      const save = localStorage.getItem(setup.saveItem);
      return {
        kind: 0,
        pageFrame: hooks,
        randomCalls: counts.random,
        dateReads: counts.date,
        performanceReads: counts.performance,
        streamBytes: 0,
        difficulty,
        multiplayer: global[setup.settingGlobals.mp ?? "mp"] === true,
        mapText: String(global[setup.mapTextGlobal] ?? ""),
        gameSettings: JSON.stringify(settings),
        view: {
          innerWidth,
          innerHeight,
          pixelRatio: devicePixelRatio,
          canvasWidth: canvas.width,
          canvasHeight: canvas.height,
          canvasLeft: parseFloat(canvas.style.left) || 0,
          canvasTop: parseFloat(canvas.style.top) || 0,
          canvasScale: Number(transform ?? 0),
        },
        pointerLock: targetKind(document.pointerLockElement),
        gamePointerX: Number(global.mouseX),
        gamePointerY: Number(global.mouseY),
        storage: save === null ? [] : [{ name: setup.saveItem, flags: 0, bytes: new TextEncoder().encode(save).length, text: save }],
      };
    };
    let hooks = 0;
    let start: unknown = null;
    const recorder = { open: false, closed: false, frame: -1, preamble: [] as [number, number][], frames: [] as unknown[] };
    const hook = () => {
      inHook = true;
      try {
        hooks++;
        const label = stageLabel();
        const inLevel = label === setup.levelLabel;
        if (recorder.open && !inLevel && label !== setup.loadingLabel) {
          recorder.open = false;
          recorder.closed = true;
        }
        if (!recorder.open && !recorder.closed && inLevel) {
          recorder.open = true;
          start = startOf();
          recorder.preamble = cut();
        }
        if (!recorder.open) return;
        recorder.frame++;
        const pointer: [unknown, unknown] = [global.mouseX, global.mouseY];
        const isCheckFrame = recorder.frame % 60 === 0;
        const changed = !lastPointer || !Object.is(lastPointer[0], pointer[0]) || !Object.is(lastPointer[1], pointer[1]);
        if (isCheckFrame && changed && typeof pointer[0] === "number" && typeof pointer[1] === "number") {
          lastPointer = pointer;
          noteInput({ tag: setup.inputTags.gamePointer, flags: 0, target: 7, x: pointer[0], y: pointer[1] });
        }
        const chunk = cut();
        const written = inLevel && global.system_non_stop !== false;
        const characters = written ? readCharacters() : { local: -1, readings: [] };
        recorder.frames.push({ frame: recorder.frame, entries: chunk, written, ...characters, ...frameFacts() });
      } finally {
        inHook = false;
      }
    };
    Date.now = Object.assign(tapped, {
      observerClock: nativeDate,
      tap: {
        hook,
        isOpen: () => recorder.open,
        preamble: () => recorder.preamble,
        take: () => recorder.frames.splice(0),
        rest: cut,
        firstRandoms: () => [...firstRandoms],
        inputs: () => inputs,
        start: () => start,
      },
    });
    return;
  }

  const pool = new Float64Array(setup.poolSize);
  for (let index = 0; index < pool.length; index++) pool[index] = nativeRandom();
  const names4 = ["Date.now", "performance.now", "Math.random", "the recorder's Math.random", "an input event"];
  const chunks = new Map<number, PageChunk & { randomBefore: number[] }>();
  const feed = (frame: number, chunk: PageChunk) => {
    const randomBefore: number[] = [];
    let total = chunk.randomsAtEnd;
    for (let index = chunk.entries.length - 1; index >= 0; index--) {
      const entry = chunk.entries[index] as PageEntry;
      if (entry[0] === 2 || entry[0] === 3) total -= entry[1];
      randomBefore[index] = total;
    }
    chunks.set(frame, { ...chunk, randomBefore });
  };
  setup.firstChunks.forEach((chunk, frame) => feed(frame, chunk));
  let index = 0;
  let anchored = false;
  let anchor: { index: number; nativeTime: number; hook: number } | null = null;
  let stopped = false;
  let mismatch: { frame: number; entry: number; expected: string; read: string; site: string } | null = null;
  const siteOf = () => {
    const saved = Error.stackTraceLimit;
    Error.stackTraceLimit = stackDepth;
    const lines = (new Error().stack ?? "").split("\n").filter((line) => line.includes(pageSite + "scripts/"));
    Error.stackTraceLimit = saved;
    return lines
      .slice(0, 3)
      .map((line) => line.slice(line.indexOf(pageSite + "scripts/") + pageSite.length).replace(/\)$/u, ""))
      .join(" < ");
  };
  let frame = 0;
  let cursor = 0;
  let used = 0;
  let part = "A";
  let partAEnd = 0;
  let armed = false;
  let dispatchClock = 0;
  let hooks = 0;
  let approximated = 0;
  let checkedClock = 0;
  let cReads: [number, number][] = [];
  let inputMode = false;
  let browserEvents = 0;
  const problems: DispatchProblem[] = [];
  const last = [0, 0];
  const snapshots: unknown[] = [];
  const intervalNow = () => {
    const fps = setup.frameRates[Number(global[names.rate])];
    if (fps) return Math.ceil(1000 / fps);
    return setup.interval;
  };
  const stop = (entry: number, expected: string, read: string) => {
    if (!mismatch) mismatch = { frame, entry, expected, read, site: siteOf() };
    stopped = true;
  };
  const free = (kind: number) => {
    if (kind === 0) return nativeDate();
    if (kind === 1) return nativePerformance();
    const value = pool[index] ?? nativeRandom();
    index++;
    return value;
  };
  const strict = (kind: number) => {
    if (frame >= setup.frameCount) return free(kind);
    const chunk = chunks.get(frame);
    if (!chunk) {
      stop(0, "the stream of frame " + frame + " (not fed)", names4[kind] ?? "");
      return free(kind);
    }
    for (;;) {
      const entry = chunk.entries[cursor];
      if (!entry) {
        stop(cursor, "the end of frame " + frame + "'s stream", names4[kind] ?? "");
        return free(kind);
      }
      if (entry[0] === 3) {
        index = (chunk.randomBefore[cursor] ?? index) + entry[1];
        cursor++;
        used = 0;
        continue;
      }
      if (entry[0] === 4) {
        if (inputMode && entry[1] === 1) {
          stop(cursor, "the next input event", names4[kind] ?? "");
          return free(kind);
        }
        cursor++;
        continue;
      }
      if (entry[0] !== kind) {
        stop(cursor, names4[entry[0]] ?? "", names4[kind] ?? "");
        return free(kind);
      }
      if (kind === 2) {
        const at = (chunk.randomBefore[cursor] ?? 0) + used;
        used++;
        index = at + 1;
        if (used >= entry[1]) {
          cursor++;
          used = 0;
        }
        return pool[at] ?? nativeRandom();
      }
      cursor++;
      last[kind] = entry[1];
      return entry[1];
    }
  };
  const approximate = (kind: number, inC: boolean) => {
    const chunk = chunks.get(frame);
    let value;
    if (kind === 2) {
      value = pool[index] ?? nativeRandom();
      index++;
    } else if (kind === 1) value = chunk?.lastPerformance ?? nativePerformance();
    else if (inC) value = chunk?.lastDate ?? dispatchClock;
    else {
      if (armed) {
        armed = false;
        dispatchClock = Math.max(chunk?.lastDate ?? 0, dispatchClock + intervalNow());
      }
      value = dispatchClock;
    }
    if (kind !== 2) last[kind] = value;
    if (inC) cReads.push([kind, value]);
    return value;
  };
  const serve = (kind: number) => {
    if (inHook) {
      if (kind === 2) return nativeRandom();
      return last[kind] ?? 0;
    }
    const { isPage, inDispatch } = where();
    if (!isPage) {
      if (kind === 2) return nativeRandom();
      if (!anchored) return free(kind);
      return last[kind] ?? 0;
    }
    if (!anchored || stopped) return free(kind);
    if (inputMode) return strict(kind);
    if (inDispatch) {
      if (part === "A") return strict(kind);
      if (part === "B") {
        part = "C";
        armed = false;
      }
      return approximate(kind, true);
    }
    if (part === "A") {
      part = "B";
      partAEnd = cursor;
    } else if (part === "C") {
      stop(cursor, "the recorder's listener before the dispatch ended", names4[kind] ?? "");
      return free(kind);
    }
    return approximate(kind, false);
  };
  /** Check part C of the finished chunk against its end, and the random count. */
  const finishChunk = () => {
    const chunk = chunks.get(frame);
    if (!chunk) return stop(0, "the stream of frame " + frame + " (not fed)", "the recorder's listener");
    if (part === "A") return stop(cursor, "a read between dispatches", "the recorder's listener");
    const expanded: [number, number][] = [];
    for (let at = chunk.entries.length - 1; at >= partAEnd && expanded.length < cReads.length; at--) {
      const entry = chunk.entries[at] as PageEntry;
      if (entry[0] === 3 || entry[0] === 4) continue;
      if (entry[0] === 2) for (let count = 0; count < entry[1]; count++) expanded.push([2, 0]);
      else expanded.push(entry);
    }
    expanded.reverse();
    const tail = expanded.slice(-cReads.length);
    for (let at = 0; at < cReads.length; at++) {
      const read = cReads[at] as [number, number];
      const recorded = tail[at];
      if (!recorded || recorded[0] !== read[0])
        return stop(chunk.entries.length - cReads.length + at, names4[recorded?.[0] ?? -1] ?? "fewer reads", names4[read[0]] ?? "");
      if (read[0] !== 2) {
        checkedClock++;
        if (recorded[1] !== read[1]) approximated++;
      }
    }
    if (index + chunk.trailingToolRandoms !== chunk.randomsAtEnd)
      stop(
        chunk.entries.length,
        chunk.randomsAtEnd - chunk.trailingToolRandoms + " random calls by the recorder's listener",
        index + " random calls",
      );
  };
  const hook = () => {
    inHook = true;
    try {
      hooks++;
      if (!anchored) {
        if (stageLabel() !== setup.levelLabel) return;
        anchored = true;
        anchor = { index, nativeTime: nativeDate(), hook: hooks };
        dispatchClock = anchor.nativeTime;
        last[0] = setup.dateAtAnchor;
        frame = 0;
      } else if (!stopped && frame < setup.frameCount) finishChunk();
      snapshots.push({ frame, label: stageLabel(), pointer: [global.mouseX, global.mouseY], ...readCharacters() });
      chunks.delete(frame - 1);
      index = chunks.get(frame)?.randomsAtEnd ?? setup.randomsAtAnchor;
      frame++;
      cursor = 0;
      used = 0;
      part = "A";
      partAEnd = 0;
      cReads = [];
    } finally {
      inHook = false;
    }
  };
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
      problems.push({ frame, at: spec.at, tag: spec.tag, problem: "another element was recorded; " + hit.tagName + " is there" });
    return hit;
  };
  /**
   * A trusted pointer move lists itself among its coalesced events, which
   * the main menu's panel reads (Menu.js:178–203, with `offsetX`); a
   * synthetic one lists none unless given them, so the replay gives one
   * copy whose offsets are measured from the target's box.
   */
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
  /**
   * Give the page the input events recorded between two dispatches, in
   * order. The game's handlers of each get the reads recorded after it.
   */
  const dispatch = (specs: InputSpec[]) => {
    if (stopped) return;
    const servesReads = anchored;
    if (servesReads && part === "A") {
      part = "B";
      partAEnd = cursor;
    }
    const savedCursor = cursor;
    const savedUsed = used;
    for (const spec of specs) {
      if (stopped) break;
      const target = targetOf(spec);
      if (!target) {
        problems.push({ frame, at: spec.at, tag: spec.tag, problem: "no element of target kind " + spec.target });
        continue;
      }
      const event = makeEvent(spec, target);
      for (const [name, value] of Object.entries(spec.define))
        if (!Object.is((event as unknown as Record<string, unknown>)[name], value)) Object.defineProperty(event, name, { value });
      cursor = spec.at + 1;
      used = 0;
      inputMode = servesReads;
      try {
        target.dispatchEvent(event);
      } finally {
        inputMode = false;
      }
    }
    cursor = savedCursor;
    used = savedUsed;
  };
  for (const type of ["pointermove", "mousemove", "mousedown", "mouseup", "click", "keydown", "keyup", "wheel"])
    window.addEventListener(
      type,
      (event) => {
        if (anchored && event.isTrusted) browserEvents++;
      },
      { capture: true },
    );
  const replayed = function now() {
    return serve(0) as number;
  };
  performance.now = function now() {
    return serve(1) as number;
  };
  Math.random = function random() {
    return serve(2) as number;
  };
  Date.now = Object.assign(replayed, {
    observerClock: () => last[0],
    replay: {
      hook,
      feed,
      arm: () => {
        armed = true;
      },
      setIndex: (value: number) => {
        index = value;
      },
      take: () => snapshots.splice(0),
      dispatch,
      problems: () => problems.splice(0),
      status: () => ({
        anchored,
        anchor,
        index,
        hooks,
        frame,
        stopped,
        mismatch,
        approximated,
        checkedClock,
        browserEvents,
        interval: intervalNow(),
      }),
      firstRandoms: () => Array.from(pool.subarray(0, 20)),
    },
  });
}

function setupOf(origin: string, mode: "tap" | "replay"): PageSetup {
  return {
    origin,
    mode,
    names: characterNames(),
    dispatchLine: DISPATCH_LINE,
    levelLabel: LEVEL_LABEL,
    loadingLabel: LOADING_LABEL,
    frameRates: FRAME_RATES,
    poolSize: 0,
    randomsAtAnchor: 0,
    dateAtAnchor: 0,
    interval: 0,
    firstChunks: [],
    frameCount: 0,
    inputTags: {},
    settingGlobals: {},
    mapTextGlobal: "",
    saveItem: "",
    difficultyGlobals: { easy: "", hard: "" },
  };
}

async function addRuntime(page: Page, setup: PageSetup) {
  await page.addInitScript({ content: "(" + pageRuntime.toString() + ")(" + JSON.stringify(setup) + ");" });
}

/** The DOM event types the version 3 recorder notes, by tag; `load` and `resize` both note the view. */
function inputTagsOf() {
  const tags: Record<string, number> = {};
  for (const [tag, type] of Object.entries(INPUT_EVENT_TYPE)) tags[type] = Number(tag);
  tags.load = INPUT_TAG.view;
  tags.gamePointer = INPUT_TAG.gamePointer;
  return tags;
}

/**
 * Record like the version 3 recorder: the stream with every input event
 * the page gets and, at the level's first frame, the START state.
 * `settingGlobals` names the global of each START settings key.
 */
export async function installTap(
  page: Page,
  origin: string,
  start: { settingGlobals: Record<string, string>; mapTextGlobal: string; saveItem: string; difficultyGlobals: { easy: string; hard: string } },
) {
  await addRuntime(page, { ...setupOf(origin, "tap"), inputTags: inputTagsOf(), ...start });
}

export async function installReplay(
  page: Page,
  origin: string,
  replay: { randomsAtAnchor: number; dateAtAnchor: number; totalRandoms: number; fps: number; firstChunks: PageChunk[]; frameCount: number },
) {
  await addRuntime(page, {
    ...setupOf(origin, "replay"),
    poolSize: replay.totalRandoms + POOL_MARGIN,
    randomsAtAnchor: replay.randomsAtAnchor,
    dateAtAnchor: replay.dateAtAnchor,
    interval: Math.ceil(1000 / replay.fps),
    firstChunks: replay.firstChunks,
    frameCount: replay.frameCount,
  });
}

/**
 * Add the recorder's stage ENTER_FRAME listener, as the recorder does once
 * the game has loaded: after the stage listeners frame2.js adds while it
 * loads, before the tick a level adds.
 */
export async function addStageHook(page: Page, mode: "tap" | "replay") {
  await page.evaluate((mode) => {
    const stage = (globalThis as unknown as { stage: { addEventListener(id: unknown, listener: () => void): void } }).stage;
    const event = (globalThis as unknown as { Event: { ENTER_FRAME: unknown } }).Event;
    const controls = Date.now as unknown as Record<string, { hook(): void }>;
    const control = controls[mode];
    if (!control) throw Error("No " + mode + " runtime");
    stage.addEventListener(event.ENTER_FRAME, () => control.hook());
  }, mode);
}
