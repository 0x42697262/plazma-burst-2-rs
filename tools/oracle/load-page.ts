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
  /** The first entries, input events and markers, held before any page script runs. */
  initial?: { entries: LoadEntry[]; inputs: InputSpec[]; markers: MarkerSpec[] };
  /** The paths whose arrival a resource marker names: only their fetches and image loads wait for the driver. */
  markedPaths?: string[];
};

function loadRuntime(setup: LoadSetup) {
  const nativeDate = Date.now.bind(Date);
  const nativePerformance = performance.now.bind(performance);
  const nativeRandom = Math.random;
  const domEvents = { KeyboardEvent, PointerEvent, MouseEvent, WheelEvent, FocusEvent };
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
  /**
   * Call a timer's or animation frame's callback. A string callback (code
   * the browser would compile) is not run: the replay never evaluates code,
   * so it is noted and the page goes on without it.
   */
  const invoke = (callback: unknown, args: unknown[]) => {
    if (typeof callback === "function") callback(...args);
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

  /** The path of a URL as the recorder writes it: relative to the page's folder when under it, else origin and path. */
  const folderUrl = new URL(setup.folder ?? "/", setup.origin).href;
  const pathOf = (url: string) => {
    const parsed = new URL(url, location.href);
    const bare = parsed.origin + parsed.pathname;
    if (bare.startsWith(folderUrl)) return bare.slice(folderUrl.length);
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
   * An event the browser delivers itself (`DOMContentLoaded`, `message`,
   * `hashchange`, an IndexedDB request's `success`): the replay's listener
   * runs first and passes its marker when it is the next entry.
   */
  const naturalEvents: [number, string, boolean][] = [];
  const passEventMarker = (type: string) => {
    passOver();
    const marker = markersAt.get(cursor);
    const isNext = kinds[cursor] === TASK_ENTRY && marker?.tag === 24 && marker.eventType === type;
    if (naturalEvents.length < 200) naturalEvents.push([cursor, type, isNext]);
    if (isNext) cursor++;
  };
  /**
   * An IndexedDB request's `success` handler, deferred: the browser's
   * storage answers at once here, so each handler waits in arrival order
   * until the driver reaches a `success` marker (`fireDeferred`).
   */
  const deferredSuccess: (() => void)[] = [];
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
      dispatchEvent(new MessageEvent("message", { data: event.data, origin: event.origin, lastEventId: event.lastEventId, source: event.source, ports: [...event.ports] }));
    } finally {
      isRedispatching = false;
    }
    return true;
  };
  const fireDeferred = (at: number) => {
    const call = deferredSuccess.shift();
    if (!call) return false;
    passOver();
    if (cursor === at && kinds[cursor] === TASK_ENTRY) cursor++;
    call();
    return true;
  };
  if (setup.markers) {
    document.addEventListener("DOMContentLoaded", () => passEventMarker("DOMContentLoaded"), { capture: true });
    addEventListener(
      "message",
      (event) => {
        if (isRedispatching) return;
        event.stopImmediatePropagation();
        queuedMessages.push(event);
      },
      { capture: true },
    );
    addEventListener("hashchange", () => passEventMarker("hashchange"), { capture: true });
    const successSetter = Object.getOwnPropertyDescriptor(IDBRequest.prototype, "onsuccess");
    if (successSetter?.set && successSetter.get) {
      const nativeSet = successSetter.set;
      const handlers = new WeakMap<object, unknown>();
      Object.defineProperty(IDBRequest.prototype, "onsuccess", {
        configurable: true,
        enumerable: successSetter.enumerable,
        get() {
          return handlers.get(this) ?? null;
        },
        set(handler: unknown) {
          handlers.set(this, handler);
          if (typeof handler !== "function") return nativeSet.call(this, handler);
          nativeSet.call(this, function (this: unknown, event: Event) {
            deferredSuccess.push(() => (handler as (event: Event) => unknown).call(this, event));
          });
        },
      });
    }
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
      enumerable: false,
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
  const imageLoads: { path: string; call: () => void }[] = [];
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
        imageLoads.push({ path, call: () => runImageHandlers(image, event) });
      });
    };
    const runImageHandlers = (image: HTMLImageElement, event: Event) => {
      const handler = loadHandlers.get(image);
      if (typeof handler === "function") handler.call(image, event);
      for (const listener of [...(loadListeners.get(image) ?? [])]) {
        if (typeof listener === "function") listener.call(image, event);
        else listener.handleEvent(event);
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
  const releaseImage = (path: string) => {
    const index = imageLoads.findIndex((entry) => entry.path === path);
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
    const event = new Event("ended");
    for (const listener of [...source.listeners]) {
      if (typeof listener === "function") listener.call(node, event);
      else listener.handleEvent(event);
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
        hasImage: (path: string) => imageLoads.some((entry) => entry.path === path),
        releaseImage,
        releaseDecode: (path: string) => release(decodeGates, path),
        fireEnded,
        fireDeferred,
        fireMessage,
        deferred: () => deferredSuccess.length,
        held: () => ({
          fetches: fetchGates.map((gate) => gate.path).slice(0, 40),
          bodies: bodyGates.map((gate) => gate.path).slice(0, 40),
          decodes: decodeGates.map((gate) => gate.path).slice(0, 40),
          images: imageLoads.map((entry) => entry.path).slice(0, 40),
          deferredSuccess: deferredSuccess.length,
          naturalEvents: naturalEvents.slice(-20),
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
