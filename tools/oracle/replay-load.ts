/**
 * Replay a version 3 or 4 `.pb2ml` recording from page load.
 *
 *     node tools/oracle/replay-load.ts <file.pb2ml> <new absolute dir> [--max-steps <n>] [--past-outside]
 *
 * The page gets the recording's whole stream from its first entry
 * (load-page.ts): every clock read and random call in order, and every
 * input event at its place, so the menus, the level's loading and its
 * first ticks compute their state from the recorded reads, as they did
 * for the player. Nothing of the game is set from outside.
 *
 * Version 3: the page's timers and animation frames run on the recorded
 * clock (load-page.ts keeps them): before each step the driver looks at
 * the stream's next entry. An input event the page got is given to it
 * now; a view entry sets the window size (or, for the `load` event, waits
 * for it); otherwise the earliest timer runs when it was due by the next
 * recorded `Date.now` value (by the last one when the next read is not a
 * clock read), else one animation frame runs (the game loop of
 * main.js:1278–1295), else the held network answers are let through.
 * Fetches and the images asked for after `load` are held until then, so
 * the library (graphics.js:26) arrives where the stream has its 380
 * sound delays and not before the interval ticks recorded ahead of it;
 * sounds load at once. The page is served under `/h5/` as the game's own
 * site is: frame2.js:27723 adds 30 stage listeners, one random value
 * each, only there.
 *
 * Version 4: the stream's task markers say which task runs, and the
 * driver runs exactly that one: the animation frame callback or timer
 * with the recorded handle (else, for a timer, the earliest waiting one
 * of the recorded delay), the fetch answer, body read, decoded sound or
 * image `load` of the recorded path (load-page.ts holds each until then),
 * the next IndexedDB `success` or window `message` (held at arrival), or
 * the sound that ends first by the served clock. `DOMContentLoaded`,
 * `load` and `hashchange` come from the browser and pass their markers as
 * they fire. A read while the next entry is another task's marker stops
 * the replay: the read belongs to another task. The page is served under
 * the PAGE chunk's path, with PAGE's save in `localStorage`. With
 * `--past-outside` (a diagnostic, not a replay) a marker of an answer from
 * outside the game's folder that the page never asked for is passed.
 *
 * Results: see tools/oracle/README.md, "Replaying from page load".
 *
 * At each call of the recorder's listener on the `gaming` label the
 * stream must stand at the recorded frame's chunk end, and the recorded
 * characters are compared (recording-check.ts `divergenceAt`).
 */
import { createHash } from "node:crypto";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { launch, serve } from "#oracle/browser";
import { readRecording, INPUT_TAG, TARGET, TASK_TAG, type StreamEntry, type TaskEntry } from "#oracle/recording";
import { divergenceAt, rejectionsOf, replayPlan, saveTextOf, type CharacterReading } from "#oracle/recording-check";
import { characterNames, pageParts, type InputSpec } from "#oracle/replay-page";
import { inputSpecOf } from "#oracle/replay-drive";
import { installLoadReplay, type MarkerSpec } from "#oracle/load-page";
import { build } from "#oracle/source";

const SAVE_ITEM = "plazma_burst2";
/** The global holding the running level's map text (frame2.js:20072; pb2ml-play.ts `MAP_TEXT_GLOBAL`). */
const MAP_TEXT_GLOBAL = "$НМcрТр";
/** The folder the game's own site serves it from; the recorder's page held it in its address (see browser.ts `serve`). */
const GAME_FOLDER = "/h5/";
const FEED_SIZE = 200_000;
const FEED_AHEAD = 50_000;
const POOL_MARGIN = 100_000;
/** Polls with no page read before the driver lets the network answer. */
const SETTLE_ROUNDS = 4;
const SETTLE_MS = 10;
const TRACE_LENGTH = Number(process.env.PB2_LOAD_TRACE ?? 40);
/** `PB2_LOAD_DEBUG=1` prints each step of the driver to stderr. */
const isDebug = process.env.PB2_LOAD_DEBUG === "1";
const debug = (...parts: unknown[]) => {
  if (isDebug) console.error(...parts);
};

const [file, output, ...flags] = process.argv.slice(2);
if (!file || !output) {
  console.error("Usage: node tools/oracle/replay-load.ts <file.pb2ml> <new absolute dir> [--max-steps <n>] [--past-outside]");
  process.exit(2);
}
const maxStepsAt = flags.indexOf("--max-steps");
/**
 * `--past-outside`: a diagnostic, not a replay. A resource marker of an
 * address outside the game's folder that the page never asked for (the
 * login answer of a page with the `login` cookie, frame1.js:226–289) is
 * passed and counted, so the run goes on to the next divergence on a page
 * that took the logged-out branch.
 */
const isPastOutside = flags.includes("--past-outside");
const maxSteps = maxStepsAt >= 0 ? Number(flags[maxStepsAt + 1]) : Infinity;
const recording = readRecording(new Uint8Array(await readFile(file)));
const reasons = rejectionsOf(recording, build, {});
if (reasons.length) {
  console.error("Refused " + file + ":\n- " + reasons.join("\n- "));
  process.exit(2);
}
const plan = replayPlan(recording, {});
if (!plan.start) {
  console.error("Not a version 3 recording");
  process.exit(2);
}
const stream: StreamEntry[] = [...plan.preamble];
const ends: number[] = [];
for (const frame of plan.frames) {
  stream.push(...frame.entries);
  ends.push(-1);
}
/** Version 4: the stream's task markers are served too, and the driver runs the task each one names. */
const hasMarkers = recording.version >= 4;
const partOptions = { markers: hasMarkers };
const parts = pageParts(stream, partOptions);
{
  let served = pageParts(plan.preamble, partOptions).served.length;
  for (const [position, frame] of plan.frames.entries()) {
    served += pageParts(frame.entries, partOptions).served.length;
    ends[position] = served;
  }
}
const markers = new Map<number, TaskEntry>(parts.markers.map(({ at, entry }) => [at, entry]));
const markerSpecs: MarkerSpec[] = parts.markers.map(({ at, entry }) => ({
  at,
  tag: entry.tag,
  ...(entry.event ? { eventType: entry.event.type, eventTarget: entry.event.target } : {}),
  ...(entry.resource ? { path: entry.resource.path, what: entry.resource.what } : {}),
}));
/**
 * The paths whose arrival the recording marks: only these are held, as
 * the recorder saw no task in the others.
 */
const markedPaths = new Set(parts.markers.flatMap(({ entry }) => (entry.resource ? [entry.resource.path] : [])));
/** The page's folder as the recorder's page had it (version 4 PAGE `path`), else the game site's `/h5/`. */
const pageFolder = recording.page?.path ?? GAME_FOLDER;
/** A resource marker's `what`: headers of a fetch, a body read, an image, a decoded sound. */
const RESOURCE = Object.freeze({ fetchAnswered: 1, bodyRead: 2, failed: 3, imageLoaded: 4, imageFailed: 5, media: 6, requestLoaded: 7, requestFailed: 8, decoded: 9, decodeFailed: 10 });
/** An event marker's target kind of a sound (an audio context or node). */
const AUDIO_TARGET = 15;
/** An event marker's target kind of an IndexedDB request. */
const DATABASE_TARGET = 9;
/** An event marker's target kind of the window. */
const WINDOW_TARGET = 0;
/** Polls with no page read before the driver decides that a natural task did not come. */
const NATURAL_WAIT_ROUNDS = 200;
/** An input entry the driver handles itself: a view (the window's size). */
const DRIVER_INPUT = 2;
/** The window's `load` event, which the page passes itself when it fires (load-page.ts). */
const LOAD_INPUT = 3;
const served = parts.served.map((entry) => [...entry] as [number, number]);
const PAGE_TASK = 5;
const views = new Map<number, { width: number; height: number; isLoad: boolean }>();
{
  let at = 0;
  for (const entry of stream) {
    if (entry.kind === "message" || entry.kind === "command" || (entry.kind === "task" && !hasMarkers)) continue;
    if (entry.kind === "input" && entry.input.tag === INPUT_TAG.view) {
      served[at] = [4, entry.input.target === TARGET.document ? LOAD_INPUT : DRIVER_INPUT];
      views.set(at, { ...viewOf(entry), isLoad: entry.input.target === TARGET.document });
    }
    at++;
  }
}
function viewOf(entry: StreamEntry | undefined) {
  if (entry?.kind !== "input") return { width: 800, height: 600 };
  return { width: entry.input.innerWidth ?? 800, height: entry.input.innerHeight ?? 600 };
}
const specs = new Map<number, InputSpec>();
for (const { at, input } of parts.inputs) {
  const spec = inputSpecOf(at, input);
  if (spec) specs.set(at, spec);
}

await mkdir(output);
const browser = await launch(false, plan.seed, true);
const { server, origin } = await serve(pageFolder);
const result: Record<string, unknown> = { file, frames: 0, totalFrames: plan.frames.length };
const errors: string[] = [];
/** Let every held request go, so the browser can close. */
let releaseHeld = () => {};
try {
  const firstRead = stream.findIndex((entry) => entry.kind === "date" || entry.kind === "performance" || entry.kind === "random");
  const firstView = viewOf(stream.slice(0, firstRead).findLast((entry) => entry.kind === "input" && entry.input.tag === INPUT_TAG.view));
  const context = await browser.newContext({
    ignoreHTTPSErrors: true,
    viewport: firstView,
    serviceWorkers: "block",
  });
  let loaded = false;
  const held: (() => void)[] = [];
  const heldLog: { url: string; type: string; cursorAtRequest: number; body: string }[] = [];
  let lastCursor = 0;
  /**
   * Sounds are fetched when their load timer fires (audio.js:153–175,
   * graphics.js:122 gives each a random delay of 2 to 4 s), and nothing
   * reads the clock when one arrives; the driver lets them load at once
   * and waits for them before the next step, as the player's page had
   * them some milliseconds after their timer.
   */
  const soundsInFlight = new Set<unknown>();
  /**
   * Version 4: the page holds what arrives (load-page.ts: a fetch's
   * answer, a body, a decoded sound, an image's `load` handlers) until the
   * driver reaches its marker, so the network is let through. A request
   * outside the served origin is refused, as the oracle allows no outside
   * request, and noted.
   */
  releaseHeld = () => {
    for (const release of held.splice(0)) release();
  };
  const outsideAsked: { path: string; cursor: number }[] = [];
  const folderUrl = new URL(pageFolder, origin).href;
  const recordedPath = (url: URL) => {
    const bare = url.origin + url.pathname;
    if (bare.startsWith(folderUrl)) return bare.slice(folderUrl.length);
    return bare;
  };
  await context.route("**/*", async (route) => {
    const request = route.request();
    const url = new URL(request.url());
    if (hasMarkers) {
      if (url.origin !== origin) {
        outsideAsked.push({ path: recordedPath(url), cursor: lastCursor });
        return route.abort();
      }
      return route.continue();
    }
    if (url.origin !== origin) return route.abort();
    const type = request.resourceType();
    const isSound = /\.(mp3|ogg)$/u.test(url.pathname);
    const isHeld = !isSound && (type === "fetch" || type === "xhr" || (loaded && (type === "image" || type === "media")));
    if (isHeld) {
      heldLog.push({ url: url.pathname + url.search, type, cursorAtRequest: lastCursor, body: (request.postData() ?? "").slice(0, 600) });
      await new Promise<void>((release) => held.push(release));
    }
    return route.continue();
  });
  await context.routeWebSocket("**/*", (socket) => void socket.close());

  const page = await context.newPage();
  const loadedPromise = new Promise<void>((resolve) =>
    page.on("load", () => {
      loaded = true;
      resolve();
    }),
  );
  page.on("request", (request) => {
    if (/\.(mp3|ogg)$/u.test(new URL(request.url()).pathname)) soundsInFlight.add(request);
  });
  page.on("requestfinished", (request) => soundsInFlight.delete(request));
  page.on("requestfailed", (request) => soundsInFlight.delete(request));
  page.on("pageerror", (error) => errors.push(error.name + " " + error.message.slice(0, 160)));
  page.on("response", (response) => {
    if (response.status() === 404) errors.push("not served: " + new URL(response.url()).pathname);
  });
  page.on("console", (message) => {
    if (message.type() === "error" || message.type() === "warning") errors.push("console " + message.text().slice(0, 300));
  });
  const pageSave = recording.page?.storage.find((item) => item.name === SAVE_ITEM && item.text.length > 0)?.text;
  const saveText = pageSave ?? saveTextOf(plan.start);
  result.save = pageSave === undefined ? "START" : "PAGE";
  await page.addInitScript(({ item, text }) => {
    if (localStorage.getItem(item) === null) localStorage.setItem(item, text);
  }, { item: SAVE_ITEM, text: saveText });
  const firstSlice = served.slice(0, FEED_SIZE);
  await installLoadReplay(page, {
    origin,
    poolSize: (plan.frames.at(-1)?.randomsAtEnd ?? 0) + POOL_MARGIN,
    levelLabel: "gaming",
    loadingLabel: "loading",
    names: characterNames(),
    traceLength: TRACE_LENGTH,
    markers: hasMarkers,
    folder: pageFolder,
    markedPaths: [...markedPaths],
    initial: {
      entries: firstSlice,
      inputs: [...specs.values()].filter((spec) => spec.at < firstSlice.length),
      markers: markerSpecs.filter((marker) => marker.at < firstSlice.length),
    },
  });
  let fed = firstSlice.length;
  const feedTo = async (until: number) => {
    while (fed < Math.min(until, served.length)) {
      const slice = served.slice(fed, fed + FEED_SIZE);
      const inputs = [...specs.values()].filter((spec) => spec.at >= fed && spec.at < fed + slice.length);
      const sliceMarkers = markerSpecs.filter((marker) => marker.at >= fed && marker.at < fed + slice.length);
      await page.evaluate(
        ({ slice, inputs, sliceMarkers }) => {
          const load = (Date.now as unknown as { load: { feed(entries: unknown): void; feedInputs(list: unknown): void; feedMarkers(list: unknown): void } }).load;
          load.feed(slice);
          load.feedInputs(inputs);
          load.feedMarkers(sliceMarkers);
        },
        { slice, inputs, sliceMarkers },
      );
      fed += slice.length;
    }
  };
  debug("goto", origin + pageFolder);
  await page.goto(origin + pageFolder, { timeout: 30000, waitUntil: "commit" });
  debug("committed");
  type Next = {
    cursor: number; fed: number; kind: number; value: number; stopped: boolean; reads: number; hooks: number;
    label: string | null; currentLabel: string | null; nextDate: number; lastDate: number; timerDue: number | null; frameCallbacks: number; timers: number;
  };
  type TaskResult = { ran: boolean; id?: number; byId?: boolean; problem?: string };
  type Load = {
    next(): Next; give(spec: unknown): boolean; skipEntry(at: number): void; fireTimer(): number | null; takeFrame(): number[];
    runFrameCallback(id: number, time: number): boolean; listen(): boolean; take(): unknown[]; mismatch(): unknown; problems(): unknown[];
    runTask(spec: unknown): TaskResult; passMarker(at: number): boolean; releaseBody(path: string): boolean; releaseDecode(path: string): boolean;
    fireEnded(): { fired: boolean }; held(): unknown; fireDeferred(at: number): boolean; deferred(): number; fireMessage(at: number): boolean;
    hasFetch(path: string): boolean; hasImage(path: string): boolean; releaseFetch(path: string): boolean; releaseImage(path: string): boolean;
  };
  const next = () => page.evaluate(() => (Date.now as unknown as { load: Load }).load.next());
  /** Wait until the page has read nothing for a while: what the browser does on its own (loading, decoding) has run. */
  const settle = async () => {
    let previous = -1;
    let quiet = 0;
    for (let round = 0; round < 400 && quiet < SETTLE_ROUNDS; round++) {
      await new Promise((resolve) => setTimeout(resolve, SETTLE_MS));
      const now = await next();
      if (now.cursor === previous && now.reads === previousReads) quiet++;
      else quiet = 0;
      previous = now.cursor;
      previousReads = now.reads;
    }
  };
  let previousReads = -1;
  const settledWithoutChange = async (before: Next) => {
    await settle();
    const after = await next();
    return after.cursor === before.cursor && after.reads === before.reads;
  };
  let listening = false;
  let frameIndex = 0;
  let steps = 0;
  const counts = { inputs: 0, frames: 0, timers: 0, releases: 0, resizes: 0 };
  let stopReason: unknown = null;
  const waitForDocument = async () => {
    for (let attempt = 0; attempt < 600; attempt++) {
      const state = await next();
      if (state.reads > 0 || state.cursor > 0) return;
      await new Promise((resolve) => setTimeout(resolve, 10));
    }
  };
  await waitForDocument();
  const waitForSounds = async () => {
    if (!soundsInFlight.size) return;
    for (let round = 0; round < 500 && soundsInFlight.size; round++) await new Promise((resolve) => setTimeout(resolve, 5));
    await settle();
  };
  const markerCounts: Record<string, number> = {};
  const passedOutside: { at: number; path: string; what: number }[] = [];
  result.passedOutside = passedOutside;
  const remapped: unknown[] = [];
  /**
   * Start the task a version 4 marker names, or say why it cannot be. The
   * page passes the marker as the task starts; the task's reads follow.
   */
  const runMarker = async (at: number, marker: TaskEntry): Promise<string | null> => {
    const name = String(marker.tag);
    markerCounts[name] = (markerCounts[name] ?? 0) + 1;
    if (marker.tag === TASK_TAG.animationFrame || marker.tag === TASK_TAG.timeout || marker.tag === TASK_TAG.interval) {
      const spec = {
        at,
        kind: marker.tag === TASK_TAG.animationFrame ? "frame" : "timer",
        id: marker.id ?? -1,
        delay: marker.delay,
        repeat: marker.tag === TASK_TAG.interval,
      };
      const ran = await page.evaluate((spec) => (Date.now as unknown as { load: Load }).load.runTask(spec), spec);
      if (!ran.ran) return "the " + spec.kind + " task " + spec.id + " did not run: " + ran.problem;
      if (!ran.byId && remapped.length < 50) remapped.push({ at, recorded: spec.id, ran: ran.id });
      return null;
    }
    if (marker.tag === TASK_TAG.resource && marker.resource) {
      const { what, path } = marker.resource;
      if (what === RESOURCE.fetchAnswered || what === RESOURCE.imageLoaded) {
        const isFetch = what === RESOURCE.fetchAnswered;
        let isReleased = false;
        for (let round = 0; round < NATURAL_WAIT_ROUNDS && !isReleased; round++) {
          isReleased = await page.evaluate(
            ({ at, path, isFetch }) => {
              const load = (Date.now as unknown as { load: Load }).load;
              const isWaiting = isFetch ? load.hasFetch(path) : load.hasImage(path);
              if (!isWaiting) return false;
              load.passMarker(at);
              return isFetch ? load.releaseFetch(path) : load.releaseImage(path);
            },
            { at, path, isFetch },
          );
          if (!isReleased) await new Promise((resolve) => setTimeout(resolve, SETTLE_MS));
        }
        if (!isReleased) {
          const asked = outsideAsked.some((entry) => entry.path === path);
          if (asked) return "the page asked " + path + " outside the served game; the recording holds no answer to it";
          const isOutside = !new URL(path, folderUrl).href.startsWith(origin);
          if (isPastOutside && isOutside) {
            passedOutside.push({ at, path, what });
            await page.evaluate((at) => (Date.now as unknown as { load: Load }).load.passMarker(at), at);
            return null;
          }
          return "the page made no request for " + path + ", or it did not arrive";
        }
        await settle();
        return null;
      }
      const isPassedOutside = passedOutside.some((entry) => entry.path === path);
      if (isPastOutside && isPassedOutside) {
        passedOutside.push({ at, path, what });
        await page.evaluate((at) => (Date.now as unknown as { load: Load }).load.passMarker(at), at);
        return null;
      }
      if (what === RESOURCE.bodyRead || what === RESOURCE.decoded) {
        const released = await page.evaluate(
          ({ at, path, isBody }) => {
            const load = (Date.now as unknown as { load: Load }).load;
            load.passMarker(at);
            return isBody ? load.releaseBody(path) : load.releaseDecode(path);
          },
          { at, path, isBody: what === RESOURCE.bodyRead },
        );
        if (!released) return "no " + (what === RESOURCE.bodyRead ? "body read" : "sound decoding") + " of " + path + " was waiting";
        await settle();
        return null;
      }
      return "a failed resource (" + what + ", " + path + ") cannot be replayed";
    }
    if (marker.tag === TASK_TAG.event && marker.event) {
      if (marker.event.target === AUDIO_TARGET && marker.event.type === "ended") {
        const fired = await page.evaluate((at) => {
          const load = (Date.now as unknown as { load: Load }).load;
          load.passMarker(at);
          return load.fireEnded();
        }, at);
        if (!fired.fired) return "no sound with an ended listener was playing";
        return null;
      }
      const isDatabase = marker.event.target === DATABASE_TARGET && marker.event.type === "success";
      const isMessage = marker.event.target === WINDOW_TARGET && marker.event.type === "message";
      if (isDatabase || isMessage) {
        for (let round = 0; round < NATURAL_WAIT_ROUNDS; round++) {
          const fired = await page.evaluate(
            ({ at, isDatabase }) => {
              const load = (Date.now as unknown as { load: Load }).load;
              return isDatabase ? load.fireDeferred(at) : load.fireMessage(at);
            },
            { at, isDatabase },
          );
          if (fired) {
            await settle();
            return null;
          }
          await new Promise((resolve) => setTimeout(resolve, SETTLE_MS));
        }
        return isDatabase ? "no IndexedDB request succeeded" : "no message came";
      }
      for (let round = 0; round < NATURAL_WAIT_ROUNDS; round++) {
        const now = await next();
        if (now.cursor !== at || now.stopped) return null;
        await new Promise((resolve) => setTimeout(resolve, SETTLE_MS));
      }
      return "the event " + marker.event.type + " did not come";
    }
    return "an unknown task marker " + marker.tag;
  };
  debug("document ready");
  for (; steps < maxSteps; steps++) {
    await waitForSounds();
    const state = await next();
    debug("step", steps, "cursor", state.cursor, "kind", state.kind, "value", state.value, "reads", state.reads);
    lastCursor = state.cursor;
    if (state.stopped) {
      stopReason = { mismatch: await page.evaluate(() => (Date.now as unknown as { load: Load }).load.mismatch()) };
      break;
    }
    if (state.cursor + FEED_AHEAD > fed) await feedTo(fed + FEED_SIZE);
    if (!listening) listening = await page.evaluate(() => (Date.now as unknown as { load: Load }).load.listen());
    const snapshots = await page.evaluate(() => (Date.now as unknown as { load: Load }).load.take());
    let diverged = false;
    for (const snapshot of snapshots as { cursor: number; readings: CharacterReading[]; step: number; pointer: number[] }[]) {
      const planned = plan.frames[frameIndex];
      if (!planned) break;
      const end = ends[frameIndex];
      if (snapshot.cursor !== end) {
        stopReason = { frame: frameIndex, problem: "the listener came at stream entry " + snapshot.cursor + ", the recorded frame ends at " + end };
        diverged = true;
        break;
      }
      if (frameIndex === 0) result.stepAtFrame0 = { recorded: planned.step, replayed: snapshot.step * 1000 };
      if (planned.written) {
        const divergence = divergenceAt(planned, snapshot.readings, recording.header?.presentFields ?? 0, plan.strings, plan.localSlot);
        if (divergence) {
          stopReason = { divergence, step: { recorded: planned.step, replayed: snapshot.step * 1000 } };
          diverged = true;
          break;
        }
      }
      result.frames = frameIndex;
      frameIndex++;
    }
    if (diverged) break;
    if (frameIndex >= plan.frames.length) break;
    if (state.cursor >= served.length) {
      stopReason = { problem: "the stream ended before the last frame" };
      break;
    }
    if (hasMarkers && state.kind === PAGE_TASK) {
      const marker = markers.get(state.cursor);
      const problem = marker ? await runMarker(state.cursor, marker) : "no marker at " + state.cursor;
      if (problem) {
        stopReason = { entry: state.cursor, marker, problem, held: await page.evaluate(() => (Date.now as unknown as { load: Load }).load.held()), outsideAsked };
        break;
      }
      continue;
    }
    if (state.kind === 4 && state.value === LOAD_INPUT) {
      debug("waiting for load");
      await loadedPromise;
      await settle();
      continue;
    }
    if (state.kind === 4 && state.value === DRIVER_INPUT) {
      const view = views.get(state.cursor);
      if (view?.isLoad) await loadedPromise;
      if (view && !view.isLoad && (view.width !== page.viewportSize()?.width || view.height !== page.viewportSize()?.height)) {
        await page.setViewportSize({ width: view.width, height: view.height });
        counts.resizes++;
      }
      await page.evaluate((at) => (Date.now as unknown as { load: Load }).load.skipEntry(at), state.cursor);
      continue;
    }
    if (state.kind === 4) {
      const spec = specs.get(state.cursor);
      if (!spec) {
        stopReason = { problem: "no input spec at " + state.cursor };
        break;
      }
      await page.evaluate((spec) => (Date.now as unknown as { load: Load }).load.give(spec), spec);
      counts.inputs++;
      continue;
    }
    const bound = state.kind === 0 ? state.value : state.lastDate;
    const isTimerDue = state.timerDue !== null && state.timerDue <= bound;
    if (isTimerDue) {
      await page.evaluate(() => (Date.now as unknown as { load: Load }).load.fireTimer());
      counts.timers++;
      continue;
    }
    if (state.frameCallbacks > 0) {
      const ids = await page.evaluate(() => (Date.now as unknown as { load: Load }).load.takeFrame());
      for (const id of ids)
        await page.evaluate(({ id, time }) => (Date.now as unknown as { load: Load }).load.runFrameCallback(id, time), { id, time: state.nextDate });
      counts.frames++;
      continue;
    }
    if (!(await settledWithoutChange(state))) continue;
    if (held.length) {
      held.splice(0).forEach((release) => release());
      counts.releases++;
      await settle();
      continue;
    }
    const after = await next();
    if (!held.length && after.frameCallbacks === 0 && after.timerDue === state.timerDue) {
      stopReason = { problem: "the page stopped reading", state: after };
      break;
    }
  }
  const final = await next();
  const mapText = await page.evaluate((name) => String((globalThis as unknown as Record<string, unknown>)[name] ?? ""), MAP_TEXT_GLOBAL);
  result.mapAtStop = { bytes: Buffer.byteLength(mapText), sha256: createHash("sha256").update(mapText, "utf8").digest("hex") };
  Object.assign(result, {
    steps,
    counts,
    final,
    stopReason,
    heldRequests: heldLog.length,
    stillHeld: held.length,
    heldLog: heldLog.slice(-20),
    nestedInputs: await page.evaluate(() => (Date.now as unknown as { load: { nestedInputs(): number } }).load.nestedInputs()),
    markerCounts,
    remapped,
    outsideAsked: outsideAsked.slice(0, 20),
    problems: await page.evaluate(() => (Date.now as unknown as { load: Load }).load.problems()),
    preambleEntries: pageParts(plan.preamble).served.length,
    firstFrameEnds: ends.slice(0, 3),
  });
} finally {
  debug("closing");
  releaseHeld();
  await browser.close();
  server.close();
  result.errors = errors;
  await writeFile(output + "/replay.json", JSON.stringify(result, null, 2) + "\n");
  console.log(JSON.stringify(result, null, 1).slice(0, 6000));
}
