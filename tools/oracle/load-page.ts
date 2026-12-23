import type { Page } from "playwright-core";
import type { InputSpec, characterNames } from "#oracle/replay-page";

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

/** One stream entry the page holds: kind (0 date, 1 performance, 2 random, 3 recorder's random, 4 input) and value. */
export type LoadEntry = [number, number];

/** The obfuscated names the page reads at the listener (replay-page.ts `characterNames`). */
export type LoadNames = ReturnType<typeof characterNames>;

export type LoadSetup = {
  origin: string;
  poolSize: number;
  levelLabel: string;
  loadingLabel: string;
  names: LoadNames;
  traceLength: number;
  /** Serve nothing: note every page read with its site (for finding which code made a recorded read). */
  free?: boolean;
};

function loadRuntime(setup: LoadSetup) {
  const nativeDate = Date.now.bind(Date);
  const nativePerformance = performance.now.bind(performance);
  const nativeRandom = Math.random;
  const domEvents = { KeyboardEvent, PointerEvent, MouseEvent, WheelEvent, FocusEvent };
  const pageSite = setup.origin + "/";
  const global = globalThis as unknown as Record<string, unknown>;
  const LOAD_ENTRY = 3;
  const kindNames = ["Date.now", "performance.now", "Math.random", "the recorder's Math.random", "an input event"];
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
      return pool[at] ?? nativeRandom();
    }
    const value = values[cursor] as number;
    cursor++;
    last[kind] = value;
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
  let nextTimerId = 1_000_000;
  let firstDate = 0;
  const clockNow = () => {
    if (last[0] !== 0) return last[0];
    return firstDate;
  };
  const isPageCaller = () => stackOf().includes(pageSite);
  const addTimer = (repeat: boolean, callback: unknown, delay: unknown, args: unknown[]) => {
    nextTimerId++;
    const wait = Math.max(0, Number(delay) || 0);
    timers.set(nextTimerId, { id: nextTimerId, due: clockNow() + wait, delay: wait, repeat, callback, args, order: timerOrder++ });
    return nextTimerId;
  };
  /**
   * The wrappers are set as non-enumerable properties: the game's
   * integrity scan lists every enumerable function of the global object
   * whose source is not native (main.js:1061–1085) and walks that list a
   * clock tick at a time (964–1008), so an enumerable wrapper would
   * lengthen the list and change how many clock reads each scan makes.
   */
  const wrapTimers = () => {
    const place = (name: string, value: unknown) =>
      Object.defineProperty(globalThis, name, { value, writable: true, configurable: true, enumerable: false });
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
      nextTimerId++;
      frameCallbacks.set(nextTimerId, callback);
      return nextTimerId;
    });
    place("cancelAnimationFrame", function cancelAnimationFrame(id: number) {
      if (frameCallbacks.delete(id)) return;
      nativeTimers.cancelAnimationFrame(id);
    });
  };
  if (!setup.free) wrapTimers();
  /** The window's `load` event: the recorder noted it (a view entry) before the game's handlers ran. */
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
  const invoke = (callback: unknown, args: unknown[]) => {
    if (typeof callback === "function") callback(...args);
    else if (typeof callback === "string") (0, eval)(callback);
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
  const hook = () => {
    inHook = true;
    try {
      hooks++;
      const label = (global.stage as { currentFrameLabel?: string } | undefined)?.currentFrameLabel;
      if (label !== setup.levelLabel) return;
      passOver();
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
  Date.now = Object.assign(
    function now() {
      return serve(0) as number;
    },
    {
      load: {
        feed,
        feedInputs,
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
  await page.addInitScript({ content: "(" + loadRuntime.toString() + ")(" + JSON.stringify(setup) + ");" });
}
