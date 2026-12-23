import type { Page } from "playwright-core";
import { readFileSync } from "node:fs";
import { identifier } from "#oracle/names";
import type { StreamEntry } from "#oracle/recording";
import type { CharacterReading } from "#oracle/recording-check";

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
 */

/** A stream entry as the page holds it: `[kind, value]`. */
type PageEntry = [number, number];
const PAGE_KIND = { date: 0, performance: 1, random: 2, toolRandom: 3 };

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

/** The stream entries the page serves. Messages and commands are not served. */
export function pageEntries(entries: StreamEntry[]): PageEntry[] {
  const served: PageEntry[] = [];
  for (const entry of entries) {
    if (entry.kind === "date") served.push([PAGE_KIND.date, entry.value]);
    else if (entry.kind === "performance") served.push([PAGE_KIND.performance, entry.value]);
    else if (entry.kind === "random") served.push([PAGE_KIND.random, entry.count]);
    else if (entry.kind === "toolRandom") served.push([PAGE_KIND.toolRandom, entry.count]);
    else if (entry.kind === "message") throw Error("Received messages cannot be replayed yet");
  }
  return served;
}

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
function characterNames() {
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
};

/**
 * Everything the page runs, in one function so it serializes as one init
 * script. Its locals are page state; `Date.now.tap` and `Date.now.replay`
 * are its controls.
 */
function pageRuntime(setup: PageSetup) {
  const nativeDate = Date.now.bind(Date);
  const nativePerformance = performance.now.bind(performance);
  const nativeRandom = Math.random;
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
      if (!inHook && where().isPage) entries.push([0, value]);
      return value;
    };
    performance.now = function now() {
      const value = nativePerformance();
      if (!inHook && where().isPage) entries.push([1, value]);
      return value;
    };
    Math.random = function random() {
      const value = nativeRandom();
      if (firstRandoms.length < 20) firstRandoms.push(value);
      if (!inHook && where().isPage) run(2);
      else run(3);
      return value;
    };
    const cut = () => {
      const taken = entries;
      entries = [];
      return taken;
    };
    const recorder = { open: false, closed: false, frame: -1, preamble: [] as [number, number][], frames: [] as unknown[] };
    const hook = () => {
      inHook = true;
      try {
        const label = stageLabel();
        const inLevel = label === setup.levelLabel;
        if (recorder.open && !inLevel && label !== setup.loadingLabel) {
          recorder.open = false;
          recorder.closed = true;
        }
        if (!recorder.open && !recorder.closed && inLevel) {
          recorder.open = true;
          recorder.preamble = cut();
        }
        if (!recorder.open) return;
        recorder.frame++;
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
      },
    });
    return;
  }

  const pool = new Float64Array(setup.poolSize);
  for (let index = 0; index < pool.length; index++) pool[index] = nativeRandom();
  const names4 = ["Date.now", "performance.now", "Math.random", "the recorder's Math.random"];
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
  const last = [0, 0];
  const snapshots: unknown[] = [];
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
        dispatchClock = Math.max(chunk?.lastDate ?? 0, dispatchClock + setup.interval);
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
      if (entry[0] === 3) continue;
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
      snapshots.push({ frame, label: stageLabel(), ...readCharacters() });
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
      status: () => ({ anchored, anchor, index, hooks, frame, stopped, mismatch, approximated, checkedClock }),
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
  };
}

async function addRuntime(page: Page, setup: PageSetup) {
  await page.addInitScript({ content: "(" + pageRuntime.toString() + ")(" + JSON.stringify(setup) + ");" });
}

export async function installTap(page: Page, origin: string) {
  await addRuntime(page, setupOf(origin, "tap"));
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
