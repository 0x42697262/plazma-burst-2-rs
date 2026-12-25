import type { Page } from "playwright-core";
import type { InputSpec, characterNames } from "#oracle/replay-page";
import { place } from "#mapping/places";

/**
 * The page side of replaying a `.pb2ml` stream from page load.
 *
 * `Date.now`, `performance.now` and `Math.random` are wrapped before any
 * page script runs. Every read the page makes (a read whose stack holds a
 * frame of the served origin, as replay-page.ts decides) is served from
 * the recording's stream in order, from its first entry: a clock read gets
 * the next recorded value, a random call the value of the seed's sequence
 * at the recorded count. A read of another kind than the next entry, a
 * read when the next entry is an input event the replay gives the page,
 * or a read past the fed entries stops the replay and keeps where it
 * stopped. The recorder's own random calls move the count on; input
 * events the page does not get (the app kept them, the page made them,
 * the game pointer check) are passed over.
 *
 * Nothing of the game is replaced: the page computes every value itself
 * from the served reads and the given input events. The driver
 * (replay-load.ts) gives the page each input event when the stream's next
 * entry is that event, and otherwise lets the browser run its next task
 * (an animation frame, a timer, a load) until the page reads again.
 *
 * The recorder's stage ENTER_FRAME listener is added by `listen()` once
 * the stage exists; at each call on the `gaming` label it notes where the
 * stream is and reads the characters, as the recorder does.
 */

/** One stream entry the page holds: kind (0 date, 1 performance, 2 random, 3 recorder's random, 4 input, 5 task marker) and value. */
export type LoadEntry = [number, number];

/**
 * What the page needs of a task marker (version 4) to match the task it
 * starts: an event's type and target kind, a resource's path and kind.
 */
export type MarkerSpec = { at: number; tag: number; eventType?: string; eventTarget?: number; path?: string; what?: number };

/** The obfuscated names the page reads at the listener (replay-page.ts `characterNames`). */
export type LoadNames = ReturnType<typeof characterNames>;

export type LoadSetup = {
  origin: string;
  poolSize: number;
  levelLabel: string;
  /** Where the stream from page load ends: a listener call on the level label after it is a recorded frame. */
  preambleServed?: number;
  /** Note the reads of each tick's game loop (`takeTickReads`). */
  tickReads?: boolean;
  /** The global `level_end_force`, read at each listener call on the level label. */
  levelEnd?: string;
  loadingLabel: string;
  names: LoadNames;
  traceLength: number;
  /** Serve nothing: note every page read with its site (for finding which code made a recorded read). */
  free?: boolean;
  /**
   * Version 4: the stream holds task markers. Timer and animation frame
   * handles count from 1 as the browser's do, the drivers run the task each
   * marker names (`runTask`), and the page holds every response body and
   * decoded sound until the driver lets it through (`releaseBody`,
   * `releaseDecode`) and every sound's `ended` event until `fireEnded`.
   */
  markers?: boolean;
  /** The page's folder as the recorder's page had it (PAGE `path`): resource paths are relative to it. */
  folder?: string;
  /** The origin the recorder's page had: a URL of the served origin outside the folder is recorded under it. */
  siteOrigin?: string;
  /** The first entries, input events and markers, held before any page script runs. */
  initial?: { entries: LoadEntry[]; inputs: InputSpec[]; markers: MarkerSpec[] };
  /** The paths whose arrival a resource marker names: only their fetches and image loads wait for the driver. */
  markedPaths?: string[];
  /** Version 4 and 5: PAGE `observed`, the scheduling points the recorder wrapped. */
  observed?: number;
};

/** The first and last line of onEnterFrame, resolved in Node: the page has no `place`. */
type EnterFrameLines = { first: number; last: number };

function loadRuntime(setup: LoadSetup, enterFrame: EnterFrameLines) {
  const nativeDate = Date.now.bind(Date);
  const nativePerformance = performance.now.bind(performance);
  const nativeRandom = Math.random;
  /**
   * A callback the replay calls itself in place of the browser (a timer,
   * an animation frame, a deferred handler or listener) reports what it
   * throws as the browser does for a task's callback, to the window's
   * `error` handlers (the game's own report, libs/errors.js:138–142), and
   * the replay goes on. The call goes through this named function, never
   * an inline arrow: the game reloads the page when a stack it takes holds
   * an anonymous frame of code without a source (`at <anonymous>:`,
   * game/_strings.js `$сpcрo`, libs/tools.js:117–146), as this script's
   * frames are.
   */
  const nativeReportError = reportError.bind(globalThis);
  const reported = (callback: unknown, self: unknown, args: unknown[]) => {
    try {
      return Reflect.apply(callback as (...rest: unknown[]) => unknown, self, args);
    } catch (error) {
      nativeReportError(error);
      return undefined;
    }
  };
  const domEvents = { KeyboardEvent, PointerEvent, MouseEvent, WheelEvent, FocusEvent, Event, HashChangeEvent, MessageEvent };
  const pageSite = setup.origin + "/";
  const global = globalThis as unknown as Record<string, unknown>;
  const LOAD_ENTRY = 3;
  const kindNames = ["Date.now", "performance.now", "Math.random", "the recorder's Math.random", "an input event", "the next task's marker"];
  const TASK_ENTRY = 5;
  const CONTINUATION_TAG = 21;
  const SCRIPT_TAG = 22;
  const APP_TASK_OFFSET = 100;
  const taskNames: Record<number, string> = { 18: "animation frame", 19: "timeout", 20: "interval", 23: "resource", 24: "event" };
  const markersAt = new Map<number, MarkerSpec>();
  const pool = new Float64Array(setup.poolSize);
  for (let at = 0; at < pool.length; at++) pool[at] = nativeRandom();
  const kinds: number[] = [];
  const values: number[] = [];
  const randomBefore: number[] = [];
  let randomTotal = 0;
  let cursor = 0;
  let used = 0;
  let randomIndex = 0;
  let inHook = false;
  let stopped = false;
  let mismatch: Record<string, unknown> | null = null;
  const last = [0, 0];
  let reads = 0;
  const trace: [number, number, string][] = [];
  const snapshots: unknown[] = [];
  let hooks = 0;
  const freeLog: [number, number, string][] = [];
  const stackOf = () => {
    const saved = Error.stackTraceLimit;
    Error.stackTraceLimit = 400;
    const stack = new Error().stack ?? "";
    Error.stackTraceLimit = saved;
    return stack;
  };
  const sitesOf = (stack: string) =>
    stack
      .split("\n")
      .filter((line) => line.includes(pageSite))
      .slice(0, 3)
      .map((line) => line.slice(line.indexOf(pageSite) + pageSite.length).replace(/\)$/u, ""))
      .join(" < ");
  const free = (kind: number) => {
    if (kind === 0) return nativeDate();
    if (kind === 1) return nativePerformance();
    const value = pool[randomIndex] ?? nativeRandom();
    randomIndex++;
    return value;
  };
  const stop = (expected: string, read: string, stack: string) => {
    if (!mismatch) mismatch = { cursor, expected, read, site: sitesOf(stack), recent: trace.slice(-setup.traceLength) };
    stopped = true;
  };
  /** Pass over entries no page read takes: the recorder's random calls and input events the page does not get. */
  const passOver = () => {
    for (;;) {
      if (cursor >= kinds.length) return;
      const kind = kinds[cursor];
      if (kind === 3) {
        randomIndex = (randomBefore[cursor] ?? randomIndex) + (values[cursor] ?? 0);
        cursor++;
        used = 0;
        continue;
      }
      const isBeforeScripts = kind === 4 && reads === 0;
      if ((kind === 4 && values[cursor] === 0) || isBeforeScripts) {
        cursor++;
        continue;
      }
      const tag = values[cursor] ?? 0;
      const isPassed = tag === CONTINUATION_TAG || tag === SCRIPT_TAG || tag >= APP_TASK_OFFSET;
      if (kind === TASK_ENTRY && isPassed) {
        cursor++;
        continue;
      }
      return;
    }
  };
  const serve = (kind: number) => {
    if (inHook) {
      if (kind === 2) return nativeRandom();
      return last[kind] ?? 0;
    }
    const stack = stackOf();
    if (!stack.includes(pageSite)) {
      if (kind === 2) return nativeRandom();
      if (reads === 0) return free(kind);
      return last[kind] ?? 0;
    }
    if (setup.free) {
      const value = free(kind);
      if (freeLog.length < 200000) freeLog.push([kind, value, sitesOf(stack)]);
      return value;
    }
    if (stopped) {
      if (kind === 2) return free(kind);
      return last[kind] ?? 0;
    }
    passOver();
    if (cursor >= kinds.length) {
      stop("an entry not fed yet", kindNames[kind] ?? "", stack);
      return free(kind);
    }
    while (kinds[cursor] === 4 && values[cursor] === 1 && specsAt.has(cursor) && !stopped) {
      nestedInputs++;
      if (nestedLog.length < 2000) nestedLog.push([cursor, sitesOf(stack), trace.at(-1)?.[2] ?? ""]);
      give(specsAt.get(cursor) as InputSpec);
      passOver();
    }
    const entry = kinds[cursor] as number;
    if (entry === TASK_ENTRY) {
      stop("the next task's marker (" + (taskNames[values[cursor] ?? 0] ?? "") + "): the read belongs to another task", kindNames[kind] ?? "", stack);
      return free(kind);
    }
    if (entry !== kind) {
      stop(kindNames[entry] ?? "", kindNames[kind] ?? "", stack);
      return free(kind);
    }
    reads++;
    if (trace.length >= setup.traceLength * 4) trace.splice(0, trace.length - setup.traceLength);
    trace.push([cursor, kind, sitesOf(stack)]);
    if (kind === 2) {
      const at = (randomBefore[cursor] ?? 0) + used;
      used++;
      randomIndex = at + 1;
      if (used >= (values[cursor] ?? 0)) {
        cursor++;
        used = 0;
      }
      const drawn = pool[at] ?? nativeRandom();
      noteTickRead(kind, drawn, stack);
      return drawn;
    }
    const value = values[cursor] as number;
    cursor++;
    last[kind] = value;
    noteTickRead(kind, value, stack);
    return value;
  };
  /**
   * The page's timers and animation frames, kept here and run by the
   * driver on the recorded clock: a timer is due at the served clock when
   * it was set plus its delay; an animation frame runs every callback
   * asked for before it began. Callers outside the page get the browser's.
   */
  const nativeTimers = {
    setTimeout: setTimeout.bind(globalThis),
    setInterval: setInterval.bind(globalThis),
    clearTimeout: clearTimeout.bind(globalThis),
    clearInterval: clearInterval.bind(globalThis),
    requestAnimationFrame: requestAnimationFrame.bind(globalThis),
    cancelAnimationFrame: cancelAnimationFrame.bind(globalThis),
  };
  type Timer = { id: number; due: number; delay: number; repeat: boolean; callback: unknown; args: unknown[]; order: number };
  const timers = new Map<number, Timer>();
  let timerOrder = 0;
  const frameCallbacks = new Map<number, unknown>();
  let nextTimerId = setup.markers ? 0 : 1_000_000;
  let nextFrameId = setup.markers ? 0 : 1_000_000;
  let firstDate = 0;
  const clockNow = () => {
    if (last[0] !== 0) return last[0];
    return firstDate;
  };
  const isPageCaller = () => stackOf().includes(pageSite);
  const addTimer = (repeat: boolean, callback: unknown, delay: unknown, args: unknown[]) => {
    nextTimerId++;
    const wait = setup.markers ? Math.max(0, Number(delay) | 0) : Math.max(0, Number(delay) || 0);
    timers.set(nextTimerId, { id: nextTimerId, due: clockNow() + wait, delay: wait, repeat, callback, args, order: timerOrder++ });
    return nextTimerId;
  };
  /**
   * The game's integrity scan lists every enumerable function its `for in`
   * over the global object reaches whose source is not native
   * (main.js:1061–1085, the prototype chain included) and walks that list a
   * clock tick at a time (964–1008), so the length of the list sets how
   * many clock reads a scan that reaches its end makes. The wrappers are
   * therefore placed as the recorder's page had them: a version 4 or 5
   * recorder replaced `requestAnimationFrame`, `setTimeout`, `setInterval`
   * and `fetch` on the window and `addEventListener` and
   * `removeEventListener` on `EventTarget.prototype` by plain assignment
   * (PAGE `observed` bits 0, 1, 2, 5 and 3), which keeps them enumerable,
   * so the scan lists its wrappers; every other wrapper here is
   * non-enumerable, as is every wrapper of an earlier version's replay.
   */
  const observedBits = setup.markers ? (setup.observed ?? 0) : 0;
  const RECORDER_WRAPPED: Record<string, number> = { requestAnimationFrame: 0, setTimeout: 1, setInterval: 2, addEventListener: 3, removeEventListener: 3, fetch: 5 };
  const isListedByRecorder = (name: string) => {
    const bit = RECORDER_WRAPPED[name];
    return bit !== undefined && (observedBits & (1 << bit)) !== 0;
  };
  const wrapTimers = () => {
    const place = (name: string, value: unknown) =>
      Object.defineProperty(globalThis, name, { value, writable: true, configurable: true, enumerable: isListedByRecorder(name) });
    place("setTimeout", function setTimeout(callback: unknown, delay?: unknown, ...args: unknown[]) {
      if (!isPageCaller()) return nativeTimers.setTimeout(callback as () => void, delay as number, ...args);
      return addTimer(false, callback, delay, args);
    });
    place("setInterval", function setInterval(callback: unknown, delay?: unknown, ...args: unknown[]) {
      if (!isPageCaller()) return nativeTimers.setInterval(callback as () => void, delay as number, ...args);
      return addTimer(true, callback, delay, args);
    });
    place("clearTimeout", function clearTimeout(id?: number) {
      if (id !== undefined && timers.delete(id)) return;
      nativeTimers.clearTimeout(id);
    });
    place("clearInterval", function clearInterval(id?: number) {
      if (id !== undefined && timers.delete(id)) return;
      nativeTimers.clearInterval(id);
    });
    place("requestAnimationFrame", function requestAnimationFrame(callback: FrameRequestCallback) {
      if (!isPageCaller()) return nativeTimers.requestAnimationFrame(callback);
      if (!setup.markers) {
        nextTimerId++;
        frameCallbacks.set(nextTimerId, callback);
        return nextTimerId;
      }
      nextFrameId++;
      frameCallbacks.set(nextFrameId, callback);
      return nextFrameId;
    });
    place("cancelAnimationFrame", function cancelAnimationFrame(id: number) {
      if (frameCallbacks.delete(id)) return;
      nativeTimers.cancelAnimationFrame(id);
    });
  };
  if (!setup.free) wrapTimers();
  if (isListedByRecorder("addEventListener")) {
    const listenerTarget = EventTarget.prototype as unknown as Record<string, unknown>;
    const nativeListenerAdd = EventTarget.prototype.addEventListener;
    const nativeListenerRemove = EventTarget.prototype.removeEventListener;
    listenerTarget.addEventListener = function addEventListener(this: EventTarget, ...args: unknown[]) {
      return (nativeListenerAdd as (...rest: unknown[]) => void).apply(this, args);
    };
    listenerTarget.removeEventListener = function removeEventListener(this: EventTarget, ...args: unknown[]) {
      return (nativeListenerRemove as (...rest: unknown[]) => void).apply(this, args);
    };
  }
  /**
   * The window's `load` event: the recorder noted it (a view entry) before
   * the game's handlers ran. Version 4 and 5: it is held (below) until the
   * driver reaches that entry.
   */
  if (!setup.markers)
    addEventListener(
      "load",
      () => {
        passOver();
        if (kinds[cursor] === 4 && values[cursor] === LOAD_ENTRY) cursor++;
      },
      { capture: true },
    );
  const earliestTimer = () => {
    let found: Timer | null = null;
    for (const timer of timers.values())
      if (!found || timer.due < found.due || (timer.due === found.due && timer.order < found.order)) found = timer;
    return found;
  };
  /**
   * Call a timer's or animation frame's callback. A string callback (code
   * the browser would compile) is not run: the replay never evaluates code,
   * so it is noted and the page goes on without it.
   */
  const invoke = (callback: unknown, args: unknown[]) => {
    if (typeof callback === "function") reported(callback, undefined, args);
    else problems.push({ cursor, problem: "a timer callback that is not a function was not run" });
  };
  /** Run the earliest timer, as its own task. */
  const fireTimer = () => {
    const timer = earliestTimer();
    if (!timer) return null;
    if (!timer.repeat) timers.delete(timer.id);
    invoke(timer.callback, timer.args);
    if (timer.repeat && timers.has(timer.id)) {
      timer.due = clockNow() + timer.delay;
      timer.order = timerOrder++;
    }
    return timer.id;
  };
  /** The callbacks of the next animation frame: every one asked for so far. */
  const takeFrame = () => {
    const ids = [...frameCallbacks.keys()];
    return ids;
  };
  const runFrameCallback = (id: number, time: number) => {
    const callback = frameCallbacks.get(id);
    if (!frameCallbacks.delete(id)) return false;
    invoke(callback, [time]);
    return true;
  };
  /**
   * The input events the page gets, by stream entry. When a read finds one
   * next, the event was handled before this read in the recording, inside
   * the task that is reading now (the first pointer move after a pause came
   * between two clock reads of one render, main.js:381 and 830); it is given
   * there, nested, and counted.
   */
  const specsAt = new Map<number, InputSpec>();
  let nestedInputs = 0;
  const nestedLog: [number, string, string][] = [];
  const feedInputs = (list: InputSpec[]) => {
    for (const spec of list) specsAt.set(spec.at, spec);
  };
  const feed = (entries: [number, number][]) => {
    for (const [kind, value] of entries) {
      randomBefore.push(randomTotal);
      if (kind === 2 || kind === 3) randomTotal += value;
      kinds.push(kind);
      values.push(value);
      if (kind === 0 && firstDate === 0) firstDate = value;
    }
  };
  const keyOf = (token: string) => {
    const value = global[token];
    if (typeof value === "string") return value;
    return token;
  };
  const readCharacters = () => {
    const names = setup.names;
    const list = global[names.mens] as Record<string, unknown>[];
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
    return readings;
  };
  /**
   * The reads each tick's game loop made: every read served while
   * onEnterFrame (frame2.js:38276–42104) is on the stack, with the site
   * that read (the first frame of the page's scripts), filed under the
   * recorded frame whose listener call came before it in the same
   * dispatch (`currentTick`). The replay of the whole frame takes its draws
   * and clock reads from them.
   */
  const ENTER_FRAME_FIRST = enterFrame.first;
  const ENTER_FRAME_LAST = enterFrame.last;
  const ENTER_FRAME_SCRIPT = /\/scripts\/frame2\.js:(\d+):\d+/gu;
  let recordedFrames = 0;
  let currentTick = -1;
  const tickReads = new Map<number, [number, string, string][]>();
  const bitsView = new DataView(new ArrayBuffer(8));
  const bitsOf = (value: number) => {
    bitsView.setFloat64(0, value);
    return bitsView.getBigUint64(0).toString(16).padStart(16, "0");
  };
  const isInEnterFrame = (stack: string) => {
    for (const match of stack.matchAll(ENTER_FRAME_SCRIPT)) {
      const line = Number(match[1]);
      if (line >= ENTER_FRAME_FIRST && line <= ENTER_FRAME_LAST) return true;
    }
    return false;
  };
  const scriptPathOf = (line: string) => {
    const path = line.slice(line.indexOf(pageSite) + pageSite.length).replace(/\)$/u, "");
    const scripts = path.indexOf("scripts/");
    if (scripts < 0) return path;
    return path.slice(scripts);
  };
  /**
   * The site of a read: the first frame of the page's scripts; for a clock
   * read, which the game makes through `getTimer` (flash.js:3625) too, the
   * frame that called it after it, joined by " < ".
   */
  const siteOf = (stack: string, depth: number) =>
    stack
      .split("\n")
      .filter((candidate) => candidate.includes(pageSite))
      .slice(0, depth)
      .map(scriptPathOf)
      .join(" < ");
  function noteTickRead(kind: number, value: number, stack: string) {
    if (currentTick < 0 || !setup.tickReads || !isInEnterFrame(stack)) return;
    let list = tickReads.get(currentTick);
    if (!list) {
      list = [];
      tickReads.set(currentTick, list);
    }
    list.push([kind, bitsOf(value), siteOf(stack, kind === 2 ? 1 : 2)]);
  }
  /** The reads of every tick before the current one (all of them with `all`), taken out of the page. */
  const takeTickReads = (all: boolean) => {
    const taken: [number, [number, string, string][]][] = [];
    for (const [tick, list] of tickReads) {
      if (!all && tick >= currentTick) continue;
      taken.push([tick, list]);
      tickReads.delete(tick);
    }
    return taken;
  };
  const hook = () => {
    inHook = true;
    try {
      hooks++;
      const label = (global.stage as { currentFrameLabel?: string } | undefined)?.currentFrameLabel;
      if (label !== setup.levelLabel) return;
      passOver();
      if (cursor > (setup.preambleServed ?? Infinity)) {
        recordedFrames++;
        currentTick = recordedFrames - 1;
      }
      snapshots.push({
        hook: hooks,
        cursor,
        used,
        randomIndex,
        written: global.system_non_stop !== false,
        step: global[setup.names.step],
        rate: global[setup.names.rate],
        pointer: [global.mouseX, global.mouseY],
        local: global[setup.names.local],
        levelEnd: setup.levelEnd === undefined ? null : global[setup.levelEnd],
        readings: readCharacters(),
      });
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
    return hit;
  };
  /**
   * A trusted pointer move lists itself among its coalesced events, which
   * the main menu's panel reads (Menu.js:178–203, with `offsetX`, the
   * position in the panel's own transformed box). The copy given here
   * reads its offsets from the dispatched event, which the browser
   * computes against the target as it does for a trusted one.
   */
  const coalescedOf = (spec: InputSpec, init: Record<string, unknown>, outer: { event: MouseEvent | null }) => {
    const copy = new domEvents.PointerEvent(spec.type, init);
    Object.defineProperty(copy, "offsetX", { get: () => outer.event?.offsetX ?? Number(init.clientX) });
    Object.defineProperty(copy, "offsetY", { get: () => outer.event?.offsetY ?? Number(init.clientY) });
    return [copy];
  };
  const makeEvent = (spec: InputSpec) => {
    const init = { ...spec.init, view: window };
    if (spec.constructor === "KeyboardEvent") return new domEvents.KeyboardEvent(spec.type, init);
    if (spec.constructor === "PointerEvent") {
      const outer: { event: MouseEvent | null } = { event: null };
      outer.event = new domEvents.PointerEvent(spec.type, { ...init, coalescedEvents: coalescedOf(spec, init, outer) });
      return outer.event;
    }
    if (spec.constructor === "WheelEvent") return new domEvents.WheelEvent(spec.type, init);
    if (spec.constructor === "FocusEvent") return new domEvents.FocusEvent(spec.type, init);
    return new domEvents.MouseEvent(spec.type, init);
  };
  const problems: Record<string, unknown>[] = [];
  /** Give the page the input event at the cursor. */
  const give = (spec: InputSpec) => {
    passOver();
    if (stopped) return false;
    if (cursor !== spec.at || kinds[cursor] !== 4) {
      problems.push({ at: spec.at, cursor, problem: "not the next entry" });
      return false;
    }
    cursor++;
    used = 0;
    specsAt.delete(spec.at);
    const target = targetOf(spec);
    if (!target) {
      problems.push({ at: spec.at, tag: spec.tag, problem: "no element of target kind " + spec.target });
      return true;
    }
    const event = makeEvent(spec);
    for (const [name, value] of Object.entries(spec.define))
      if (!Object.is((event as unknown as Record<string, unknown>)[name], value)) Object.defineProperty(event, name, { value });
    target.dispatchEvent(event);
    return true;
  };

  /**
   * The path of a URL as the recorder writes it: relative to the page's
   * folder when under it, else origin and path; a `data:` URL as `data:`
   * and its media type, a `blob:` URL as `blob:` alone (version 5).
   */
  const folderUrl = new URL(setup.folder ?? "/", setup.origin).href;
  const pathOf = (url: string) => {
    const parsed = new URL(url, location.href);
    if (parsed.protocol === "blob:") return "blob:";
    if (parsed.protocol === "data:") return "data:" + (/^([^;,]*)/u.exec(parsed.pathname)?.[1] ?? "");
    const bare = parsed.origin + parsed.pathname;
    if (bare.startsWith(folderUrl)) return bare.slice(folderUrl.length);
    if (setup.siteOrigin && parsed.origin === setup.origin) return setup.siteOrigin + parsed.pathname;
    return bare;
  };
  /**
   * Run the task the marker at `spec.at` names: the animation frame
   * callback with the recorded handle (else the earliest asked for), or the
   * timer with the recorded handle and delay (else the earliest of that
   * delay). The marker is passed before the callback runs, so its reads
   * follow it.
   */
  const runTask = (spec: { at: number; kind: "frame" | "timer"; id: number; delay?: number; repeat?: boolean }) => {
    passOver();
    if (stopped) return { ran: false, problem: "stopped" };
    if (cursor !== spec.at || kinds[cursor] !== TASK_ENTRY) return { ran: false, problem: "not the next entry", cursor };
    if (spec.kind === "frame") {
      const id = frameCallbacks.has(spec.id) ? spec.id : frameCallbacks.keys().next().value;
      if (id === undefined) return { ran: false, problem: "no animation frame callback is waiting" };
      const callback = frameCallbacks.get(id);
      frameCallbacks.delete(id);
      cursor++;
      invoke(callback, [last[1]]);
      return { ran: true, id, byId: id === spec.id };
    }
    let timer = timers.get(spec.id);
    const isSame = timer !== undefined && timer.delay === spec.delay && timer.repeat === spec.repeat;
    if (!isSame) {
      timer = undefined;
      for (const candidate of timers.values())
        if (candidate.delay === spec.delay && candidate.repeat === spec.repeat && (!timer || candidate.order < timer.order)) timer = candidate;
    }
    if (!timer) return { ran: false, problem: "no timer of delay " + spec.delay + " is waiting" };
    if (!timer.repeat) timers.delete(timer.id);
    cursor++;
    invoke(timer.callback, timer.args);
    if (timer.repeat && timers.has(timer.id)) timer.order = timerOrder++;
    return { ran: true, id: timer.id, byId: isSame };
  };
  /** Pass the marker at `at` (a resource or event the driver lets through next). */
  const passMarker = (at: number) => {
    passOver();
    if (cursor !== at || kinds[cursor] !== TASK_ENTRY) return false;
    cursor++;
    return true;
  };
  /**
   * An IndexedDB request's `success` handler and a transaction's `complete`
   * handler, deferred: the browser's storage answers at once here, so each
   * handler waits in arrival order until the driver reaches a marker of its
   * type (`fireDeferred`). Both run after their request or transaction is
   * done, so waiting changes nothing in the database.
   */
  const deferredSuccess: { type: string; call: () => void }[] = [];
  /**
   * A version change (`upgradeneeded`) runs when the browser fires it: its
   * handler creates the stores inside the version change transaction, which
   * ends when the handler returns, so it cannot wait. The driver passes its
   * marker once it has run (`fireNatural`); a read it made before its place
   * stops the replay as any read of another task does.
   */
  const naturalFired = new Map<string, number>();
  const naturalPassed = new Map<string, number>();
  const fireNatural = (at: number, type: string) => {
    const passed = naturalPassed.get(type) ?? 0;
    if ((naturalFired.get(type) ?? 0) <= passed) return false;
    passOver();
    if (cursor !== at || kinds[cursor] !== TASK_ENTRY) return false;
    naturalPassed.set(type, passed + 1);
    cursor++;
    return true;
  };
  /**
   * A window `message` event, held at its first listener (the replay's,
   * added before any page script) and given again, with the same data,
   * origin, source and ports, when the driver reaches its marker.
   */
  const queuedMessages: MessageEvent[] = [];
  let isRedispatching = false;
  const fireMessage = (at: number) => {
    const event = queuedMessages.shift();
    if (!event) return false;
    passOver();
    if (cursor === at && kinds[cursor] === TASK_ENTRY) cursor++;
    isRedispatching = true;
    try {
      dispatchEvent(new domEvents.MessageEvent("message", { data: event.data, origin: event.origin, lastEventId: event.lastEventId, source: event.source, ports: [...event.ports] }));
    } finally {
      isRedispatching = false;
    }
    return true;
  };
  const fireDeferred = (at: number, type = "success") => {
    const index = deferredSuccess.findIndex((deferred) => deferred.type === type);
    if (index < 0) return false;
    const [deferred] = deferredSuccess.splice(index, 1);
    passOver();
    if (cursor === at && kinds[cursor] === TASK_ENTRY) cursor++;
    if (deferred) reported(deferred.call, undefined, []);
    return true;
  };
  /**
   * The document's own events (`DOMContentLoaded`, the window's `load`,
   * `hashchange`), held at the window's first capture listener, which runs
   * before every listener and handler of the page, and given again when the
   * driver reaches their place in the stream (`fireHeld`). The browser
   * fires them when its own loading allows: the window's `load` waits for
   * every image the document asked for, and the replay's page asks for its
   * images at the recorded times, as the held answers they come from
   * arrive, so the browser alone would fire it elsewhere.
   */
  const heldEvents: { type: string; event: Event }[] = [];
  const HELD_TYPES = ["DOMContentLoaded", "load", "hashchange"];
  const fireHeld = (at: number, type: string) => {
    const index = heldEvents.findIndex((held) => held.type === type);
    if (index < 0) return false;
    const [held] = heldEvents.splice(index, 1);
    passOver();
    if (cursor === at && (kinds[cursor] === TASK_ENTRY || kinds[cursor] === 4)) cursor++;
    const event = held?.event;
    isRedispatching = true;
    try {
      if (type === "DOMContentLoaded") document.dispatchEvent(new domEvents.Event(type, { bubbles: true }));
      else if (type === "hashchange" && event instanceof domEvents.HashChangeEvent) dispatchEvent(new domEvents.HashChangeEvent(type, { oldURL: event.oldURL, newURL: event.newURL }));
      else dispatchEvent(new domEvents.Event(type));
    } finally {
      isRedispatching = false;
    }
    return true;
  };
  if (setup.markers) {
    for (const type of HELD_TYPES)
      addEventListener(
        type,
        (event) => {
          if (isRedispatching) return;
          event.stopImmediatePropagation();
          heldEvents.push({ type, event });
        },
        { capture: true },
      );
    addEventListener(
      "message",
      (event) => {
        if (isRedispatching) return;
        event.stopImmediatePropagation();
        queuedMessages.push(event);
      },
      { capture: true },
    );
    const wrapHandler = (prototype: object, type: string, isDeferred: boolean) => {
      const property = "on" + type;
      const descriptor = Object.getOwnPropertyDescriptor(prototype, property);
      if (!descriptor?.set || !descriptor.get) return;
      const nativeSet = descriptor.set;
      const handlers = new WeakMap<object, unknown>();
      Object.defineProperty(prototype, property, {
        configurable: true,
        enumerable: descriptor.enumerable,
        get() {
          return handlers.get(this) ?? null;
        },
        set(handler: unknown) {
          handlers.set(this, handler);
          if (typeof handler !== "function") return nativeSet.call(this, handler);
          nativeSet.call(this, function (this: unknown, event: Event) {
            const call = () => (handler as (event: Event) => unknown).call(this, event);
            if (isDeferred) {
              deferredSuccess.push({ type, call });
              return;
            }
            naturalFired.set(type, (naturalFired.get(type) ?? 0) + 1);
            return call();
          });
        },
      });
    };
    wrapHandler(IDBRequest.prototype, "success", true);
    wrapHandler(IDBTransaction.prototype, "complete", true);
    wrapHandler(IDBOpenDBRequest.prototype, "upgradeneeded", false);
  }
  /**
   * Response bodies and decoded sounds, held until the driver passes the
   * marker of their arrival: each waits for the native read and for its
   * release, which comes in the recorded order by path.
   */
  type Gate = { path: string; open: () => void };
  const bodyGates: Gate[] = [];
  const decodeGates: Gate[] = [];
  const fetchGates: Gate[] = [];
  /**
   * Version 5: the other promises the recorder marks as they settle, held
   * the same way: a `crypto.subtle.digest` by the size of the data it
   * hashes, a `Blob` read by the blob's size (the marker's `size`).
   */
  const digestGates: Gate[] = [];
  const blobGates: Gate[] = [];
  const sizeOf = (data: unknown) => {
    if (data instanceof ArrayBuffer) return data.byteLength;
    if (ArrayBuffer.isView(data)) return data.byteLength;
    return -1;
  };
  const markedPaths = new Set(setup.markedPaths ?? []);
  const bufferPaths = new WeakMap<object, string>();
  const gated = <Value,>(list: Gate[], path: string, promise: Promise<Value>) => {
    let open = () => {};
    const gate = new Promise<void>((resolve) => (open = resolve));
    list.push({ path, open });
    return Promise.all([promise, gate]).then(([value]) => value);
  };
  const release = (list: Gate[], path: string) => {
    const index = list.findIndex((gate) => gate.path === path);
    if (index < 0) return false;
    const [gate] = list.splice(index, 1);
    gate?.open();
    return true;
  };
  if (setup.markers) {
    const nativeFetch = globalThis.fetch;
    Object.defineProperty(globalThis, "fetch", {
      configurable: true,
      writable: true,
      enumerable: isListedByRecorder("fetch"),
      value: function fetch(input: RequestInfo | URL, init?: RequestInit) {
        const promise = nativeFetch(input, init);
        if (!isPageCaller()) return promise;
        const url = input instanceof Request ? input.url : String(input);
        const path = pathOf(url);
        if (!markedPaths.has(path)) return promise;
        return gated(fetchGates, path, promise);
      },
    });
    for (const name of ["arrayBuffer", "text", "json", "blob", "bytes", "formData"] as const) {
      const native = (Response.prototype as unknown as Record<string, unknown>)[name];
      if (typeof native !== "function") continue;
      Object.defineProperty(Response.prototype, name, {
        configurable: true,
        writable: true,
        value: function (this: Response, ...args: unknown[]) {
          const promise = (native as (...rest: unknown[]) => Promise<unknown>).apply(this, args);
          if (!isPageCaller()) return promise;
          const path = pathOf(this.url);
          const remembered = promise.then((value) => {
            if (value instanceof ArrayBuffer) bufferPaths.set(value, path);
            return value;
          });
          return gated(bodyGates, path, remembered);
        },
      });
    }
    const nativeDigest = SubtleCrypto.prototype.digest;
    Object.defineProperty(SubtleCrypto.prototype, "digest", {
      configurable: true,
      writable: true,
      value: function digest(this: SubtleCrypto, algorithm: AlgorithmIdentifier, data: BufferSource) {
        const promise = nativeDigest.call(this, algorithm, data);
        if (!isPageCaller()) return promise;
        return gated(digestGates, String(sizeOf(data)), promise);
      },
    });
    for (const name of ["text", "arrayBuffer", "bytes"] as const) {
      const native = (Blob.prototype as unknown as Record<string, unknown>)[name];
      if (typeof native !== "function") continue;
      Object.defineProperty(Blob.prototype, name, {
        configurable: true,
        writable: true,
        value: function (this: Blob, ...args: unknown[]) {
          const promise = (native as (...rest: unknown[]) => Promise<unknown>).apply(this, args);
          if (!isPageCaller()) return promise;
          return gated(blobGates, String(this.size), promise);
        },
      });
    }
    const nativeDecode = BaseAudioContext.prototype.decodeAudioData;
    Object.defineProperty(BaseAudioContext.prototype, "decodeAudioData", {
      configurable: true,
      writable: true,
      value: function (this: BaseAudioContext, buffer: ArrayBuffer, ...rest: unknown[]) {
        const path = bufferPaths.get(buffer) ?? "";
        const promise = (nativeDecode as (...all: unknown[]) => Promise<AudioBuffer>).call(this, buffer, ...rest);
        if (!isPageCaller()) return promise;
        return gated(decodeGates, path, promise);
      },
    });
  }
  /**
   * The `ended` events of sounds: the page's listeners are kept here, not
   * given to the browser, whose audio runs on its own clock. Each source
   * ends at the clock it started (the last served `Date.now`) plus its
   * length, or when stopped; `fireEnded` calls the listeners of the source
   * that ends first, as the recorded event marker says one did.
   */
  type Source = { listeners: Set<EventListenerOrEventListenerObject>; start: number | null; length: number; stop: number | null; ended: boolean };
  const sources = new Map<AudioScheduledSourceNode, Source>();
  const sourceOf = (node: AudioScheduledSourceNode) => {
    let found = sources.get(node);
    if (!found) {
      found = { listeners: new Set(), start: null, length: Infinity, stop: null, ended: false };
      sources.set(node, found);
    }
    return found;
  };
  if (setup.markers) {
    const scheduled = AudioScheduledSourceNode.prototype as unknown as Record<string, unknown>;
    const nativeAdd = EventTarget.prototype.addEventListener;
    const nativeRemove = EventTarget.prototype.removeEventListener;
    Object.defineProperty(scheduled, "addEventListener", {
      configurable: true,
      writable: true,
      value: function (this: AudioScheduledSourceNode, type: string, listener: EventListenerOrEventListenerObject, ...rest: unknown[]) {
        if (type !== "ended" || !isPageCaller()) return nativeAdd.call(this, type, listener, ...(rest as []));
        sourceOf(this).listeners.add(listener);
      },
    });
    Object.defineProperty(scheduled, "removeEventListener", {
      configurable: true,
      writable: true,
      value: function (this: AudioScheduledSourceNode, type: string, listener: EventListenerOrEventListenerObject, ...rest: unknown[]) {
        if (type !== "ended") return nativeRemove.call(this, type, listener, ...(rest as []));
        sources.get(this)?.listeners.delete(listener);
      },
    });
    const bufferSource = AudioBufferSourceNode.prototype as unknown as Record<string, unknown>;
    const nativeStart = AudioBufferSourceNode.prototype.start;
    const nativeStop = AudioScheduledSourceNode.prototype.stop;
    Object.defineProperty(bufferSource, "start", {
      configurable: true,
      writable: true,
      value: function (this: AudioBufferSourceNode, when = 0, offset = 0, duration?: number) {
        const source = sourceOf(this);
        source.start = last[0];
        const rate = this.playbackRate.value || 1;
        const seconds = duration ?? Math.max(0, (this.buffer?.duration ?? 0) - offset) / rate;
        source.length = this.loop ? Infinity : seconds * 1000;
        return nativeStart.call(this, when, offset, ...(duration === undefined ? [] : [duration]));
      },
    });
    Object.defineProperty(bufferSource, "stop", {
      configurable: true,
      writable: true,
      value: function (this: AudioBufferSourceNode, ...args: number[]) {
        const source = sourceOf(this);
        if (source.stop === null) source.stop = last[0];
        return nativeStop.apply(this, args as [number?]);
      },
    });
  }
  /**
   * An image's `load` handlers, deferred: an image of a marked path loads
   * when the browser has it, and its handlers (`onload` and `load`
   * listeners the page set) wait in arrival order until the driver reaches
   * its resource marker (`releaseImage`).
   */
  const imageLoads: { path: string; width: number; height: number; call: () => void }[] = [];
  if (setup.markers) {
    const imageProto = HTMLImageElement.prototype as unknown as Record<string, unknown>;
    const loadHandlers = new WeakMap<object, unknown>();
    const loadListeners = new WeakMap<object, Set<EventListenerOrEventListenerObject>>();
    const nativeAdd = EventTarget.prototype.addEventListener;
    const nativeRemove = EventTarget.prototype.removeEventListener;
    const deferred = new WeakSet<object>();
    const deferLoad = (image: HTMLImageElement) => {
      if (deferred.has(image)) return;
      deferred.add(image);
      nativeAdd.call(image, "load", (event: Event) => {
        const path = pathOf(image.src);
        if (!markedPaths.has(path)) {
          runImageHandlers(image, event);
          return;
        }
        imageLoads.push({ path, width: image.naturalWidth, height: image.naturalHeight, call: () => runImageHandlers(image, event) });
      });
    };
    const runImageHandlers = (image: HTMLImageElement, event: Event) => {
      const handler = loadHandlers.get(image);
      if (typeof handler === "function") reported(handler, image, [event]);
      for (const listener of [...(loadListeners.get(image) ?? [])]) {
        if (!loadListeners.get(image)?.has(listener)) continue;
        if (typeof listener === "function") reported(listener, image, [event]);
        else reported(listener.handleEvent, listener, [event]);
      }
    };
    const onloadDescriptor = Object.getOwnPropertyDescriptor(HTMLElement.prototype, "onload");
    Object.defineProperty(imageProto, "onload", {
      configurable: true,
      enumerable: onloadDescriptor?.enumerable ?? true,
      get() {
        return loadHandlers.get(this) ?? null;
      },
      set(handler: unknown) {
        loadHandlers.set(this, handler);
        deferLoad(this as HTMLImageElement);
      },
    });
    Object.defineProperty(imageProto, "addEventListener", {
      configurable: true,
      writable: true,
      value: function (this: HTMLImageElement, type: string, listener: EventListenerOrEventListenerObject, ...rest: unknown[]) {
        if (type !== "load") return nativeAdd.call(this, type, listener, ...(rest as []));
        const listeners = loadListeners.get(this) ?? new Set();
        listeners.add(listener);
        loadListeners.set(this, listeners);
        deferLoad(this);
      },
    });
    Object.defineProperty(imageProto, "removeEventListener", {
      configurable: true,
      writable: true,
      value: function (this: HTMLImageElement, type: string, listener: EventListenerOrEventListenerObject, ...rest: unknown[]) {
        if (type !== "load") return nativeRemove.call(this, type, listener, ...(rest as []));
        loadListeners.get(this)?.delete(listener);
      },
    });
  }
  /**
   * Release the first image of `path` that loaded; of the size given, when
   * one is (the recorded natural size tells apart the `blob:` pictures,
   * whose paths are all `blob:`).
   */
  const imageIndex = (path: string, width?: number, height?: number) =>
    imageLoads.findIndex((entry) => entry.path === path && (width === undefined || (entry.width === width && entry.height === height)));
  const releaseImage = (path: string, width?: number, height?: number) => {
    const index = imageIndex(path, width, height);
    if (index < 0) return false;
    const [entry] = imageLoads.splice(index, 1);
    entry?.call();
    return true;
  };
  const fireEnded = () => {
    let chosen: [AudioScheduledSourceNode, Source, number] | null = null;
    for (const [node, source] of sources) {
      if (source.ended || source.start === null || source.listeners.size === 0) continue;
      const end = Math.min(source.stop ?? Infinity, source.start + source.length);
      if (!chosen || end < chosen[2]) chosen = [node, source, end];
    }
    if (!chosen) return { fired: false };
    const [node, source, end] = chosen;
    source.ended = true;
    const event = new domEvents.Event("ended");
    for (const listener of [...source.listeners]) {
      if (!source.listeners.has(listener)) continue;
      if (typeof listener === "function") reported(listener, node, [event]);
      else reported(listener.handleEvent, listener, [event]);
    }
    return { fired: true, end, listeners: source.listeners.size };
  };
  if (setup.initial) {
    feed(setup.initial.entries);
    feedInputs(setup.initial.inputs);
    for (const marker of setup.initial.markers) markersAt.set(marker.at, marker);
  }
  Date.now = Object.assign(
    function now() {
      return serve(0) as number;
    },
    {
      /** The sampler's clock (sample-values.ts): the last `Date.now` value served, read without moving the stream. */
      observerClock: () => last[0],
      load: {
        feed,
        feedInputs,
        feedMarkers: (list: MarkerSpec[]) => {
          for (const marker of list) markersAt.set(marker.at, marker);
        },
        runTask,
        passMarker,
        releaseBody: (path: string) => release(bodyGates, path),
        releaseFetch: (path: string) => release(fetchGates, path),
        hasFetch: (path: string) => fetchGates.some((gate) => gate.path === path),
        hasImage: (path: string, width?: number, height?: number) => imageIndex(path, width, height) >= 0,
        releaseImage,
        releaseDigest: (size: number) => release(digestGates, String(size)),
        releaseBlobRead: (size: number) => release(blobGates, String(size)),
        hasDigest: (size: number) => digestGates.some((gate) => gate.path === String(size)),
        hasBlobRead: (size: number) => blobGates.some((gate) => gate.path === String(size)),
        releaseDecode: (path: string) => release(decodeGates, path),
        fireEnded,
        fireDeferred,
        fireNatural,
        fireMessage,
        fireHeld,
        heldEvents: () => heldEvents.map((held) => held.type),
        deferred: () => deferredSuccess.length,
        held: () => ({
          fetches: fetchGates.map((gate) => gate.path).slice(0, 40),
          bodies: bodyGates.map((gate) => gate.path).slice(0, 40),
          decodes: decodeGates.map((gate) => gate.path).slice(0, 40),
          images: imageLoads.map((entry) => entry.path).slice(0, 40),
          deferredSuccess: deferredSuccess.length,
          heldEvents: heldEvents.map((held) => held.type),
        }),
        nestedInputs: () => ({ count: nestedInputs, log: nestedLog }),
        give,
        hook,
        listen: () => {
          const stage = global.stage as { addEventListener(id: unknown, listener: () => void): void } | undefined;
          const event = (global.Event as { ENTER_FRAME?: unknown } | undefined)?.ENTER_FRAME;
          if (!stage || event === undefined) return false;
          stage.addEventListener(event, hook);
          return true;
        },
        next: () => {
          passOver();
          let nextDate = -1;
          for (let at = cursor; at < kinds.length && at < cursor + 100000; at++)
            if (kinds[at] === 0) {
              nextDate = values[at] as number;
              break;
            }
          return {
            nextDate,
            timerDue: earliestTimer()?.due ?? null,
            lastDate: last[0],
            frameCallbacks: frameCallbacks.size,
            timers: timers.size,
            cursor,
            fed: kinds.length,
            kind: kinds[cursor] ?? -1,
            value: values[cursor] ?? 0,
            stopped,
            reads,
            hooks,
            label: (global.stage as { currentFrameLabel?: string } | undefined)?.currentFrameLabel ?? null,
            currentLabel: global.currentLabel ?? null,
          };
        },
        mismatch: () => mismatch,
        fireTimer,
        takeFrame,
        runFrameCallback,
        skipEntry: (at: number) => {
          passOver();
          if (cursor === at && kinds[cursor] === 4) cursor++;
        },
        freeLog: () => freeLog.splice(0),
        take: () => snapshots.splice(0),
        problems: () => problems.splice(0),
        firstRandoms: () => Array.from(pool.subarray(0, 20)),
        takeTickReads,
        currentTick: () => currentTick,
      },
    },
  );
  performance.now = function now() {
    return serve(1) as number;
  };
  Math.random = function random() {
    return serve(2) as number;
  };
}

export async function installLoadReplay(page: Page, setup: LoadSetup) {
  const enterFrame: EnterFrameLines = { first: place("on_enter_frame"), last: place("on_enter_frame.end") };
  await page.addInitScript({
    content: "(" + loadRuntime.toString() + ")(" + JSON.stringify(setup) + "," + JSON.stringify(enterFrame) + ");",
  });
}
