/**
 * Replay a version 3 to 5 `.pb2ml` recording from page load.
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
 * Version 5: the recorded page ran in a fresh session with only its save,
 * as the replay's new browser context does. The document's
 * `DOMContentLoaded`, `load` and `hashchange` are held until their place
 * (load-page.ts `fireHeld`); an IndexedDB transaction's `complete` waits
 * for its marker as a request's `success` does, a version change passes
 * its marker once it ran; a digest and a `Blob` read wait for their marker
 * by size, an image `load` by path and natural size. The wrappers the
 * recorder put on the window are enumerable here too, and sockets are
 * blocked through the protocol, so the integrity scan lists what it
 * listed in the recorded page. The report the game posts to its site
 * (`/h5/index.php`) is answered with the recorded length. Listener calls
 * on the level label before the recording's first frame (levels played
 * before the recorder was armed) are not compared, and the reads after
 * the last sample are served. `level_end_force` is read at every listener
 * call; `levelComplete` names the first frame that found it "complete".
 * Exit status 0 means every frame matched.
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
import { watchFunctions } from "#oracle/function-samples";
import { sampleRange } from "#oracle/windows";
import { scopeName } from "#oracle/physics-scope";

const SAVE_ITEM = "plazma_burst2";
/** The global `level_end_force` (frame2.js:2391) and the value a finished level gives it (actions.js case 7; input-script.ts `LEVEL_END`). */
const LEVEL_END = { global: "$AAсAр", complete: "complete" };
/** The global holding the running level's map text (frame2.js:20072; pb2ml-play.ts `MAP_TEXT_GLOBAL`). */
const MAP_TEXT_GLOBAL = "$НМcрТр";
/** The folder the game's own site serves it from; the recorder's page held it in its address (see browser.ts `serve`). */
const GAME_FOLDER = "/h5/";
/**
 * The origin of the game's site, which the official client's page (PAGE
 * `path` `/h5/versions/<build>/`) is served from: a request the page makes
 * to its own origin outside the game's folder (the performance and error
 * report, libs/errors.js:120–126, to `/h5/index.php`, game/_strings.js
 * `$МНрОH`) is recorded under this origin (a resource marker's path is
 * origin and path outside the page's folder).
 */
const SITE_ORIGIN = "https://www.plazmaburst2.com";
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

/** Frames between two takes of the ticks' reads out of the page. */
const DRAIN_FRAMES = 100;
/**
 * `PB2_SCOPE=whole PB2_SNAPSHOTS=1`: sample the whole frame (the scope's
 * roots, physics-scope.ts) on every tick of the replay, or of
 * `PB2_SAMPLE_RANGE=<first>-<end>`, into `<dir>/samples/<first>-<end>`,
 * `PB2_SEGMENT` ticks (100) a directory, each with the replay's trace and
 * a manifest, for `replay_input_scripts` (replay-values.ts reads them as
 * the input-script captures). Tick `t` is the game loop the dispatch of
 * recorded frame `t` runs after the frame's listener call.
 */
const isSampling = process.env.PB2_SNAPSHOTS === "1" && scopeName() === "whole";
const SEGMENT_TICKS = Number(process.env.PB2_SEGMENT ?? 100);

/** A trace tick as input-script.ts writes it, with the tick's clock reads besides its draws. */
function traceTickOf(reads: [number, string, string][]) {
  const draws = reads.filter(([kind]) => kind === 2);
  const clocks = reads.filter(([kind]) => kind === 0);
  const performances = reads.filter(([kind]) => kind === 1);
  return {
    input: { draws: draws.map(([, bits]) => bits) },
    expected: {
      origins: draws.map(([, , site]) => site),
      clocks: clocks.map(([, bits]) => bits),
      clockSites: clocks.map(([, , site]) => site),
      performance: performances.map(([, bits]) => bits),
      performanceSites: performances.map(([, , site]) => site),
    },
  };
}

/** What the sampler asks the driver when it finishes a segment. */
type SamplingHooks = {
  /** The replay's trace so far, with the reads of every finished tick. */
  trace: () => Promise<string>;
  /** Recorded frames matched so far. */
  matched: () => number;
};

/**
 * The sampler of a replay from page load: one `watchFunctions` per
 * segment of ticks, started before the driver's step that can run the
 * segment's first tick and finished when the driver passes its end; each
 * pause reads its tick from the page (load-page.ts `currentTick`). A
 * finished segment gets the replay's trace and a manifest at once, which
 * says it is complete when the replay matched every frame of it, so a
 * run that stops later keeps the segments before.
 */
async function startSampling(page: import("playwright-core").Page, root: string, hooks: SamplingHooks) {
  const session = await page.context().newCDPSession(page);
  await session.send("Debugger.enable");
  await session.send("Debugger.setBreakpointsActive", { active: true });
  const range = sampleRange() ?? { first: 0, end: Infinity };
  await mkdir(root + "/samples");
  let current: { first: number; end: number; directory: string; watch: Awaited<ReturnType<typeof watchFunctions>> } | null = null;
  const finished: { first: number; end: number; directory: string }[] = [];
  const tickOf = async (callFrameId: string) => {
    const found = await session.send("Debugger.evaluateOnCallFrame", {
      callFrameId,
      expression: "Date.now.load.currentTick()",
      returnByValue: true,
    });
    const tick = found.result.value as number;
    if (!current || tick < current.first || tick >= current.end) return null;
    return tick;
  };
  const finishCurrent = async () => {
    if (!current) return;
    const segment = current;
    current = null;
    await segment.watch.finish();
    await session.send("Debugger.resume").catch(() => undefined);
    const framesMatched = hooks.matched();
    const complete = framesMatched >= segment.end || framesMatched === plan.frames.length;
    await writeFile(segment.directory + "/replay.pb2trace", await hooks.trace(), { flag: "wx" });
    const manifest = { recording: file, first: segment.first, end: segment.end, framesMatched, complete };
    await writeFile(segment.directory + "/manifest.json", JSON.stringify(manifest, null, 2) + "\n", { flag: "wx" });
    finished.push({ first: segment.first, end: segment.end, directory: segment.directory });
  };
  return {
    async before(frameIndex: number) {
      if (current && frameIndex < current.end) return;
      await finishCurrent();
      if (frameIndex < range.first || frameIndex >= range.end) return;
      const first = frameIndex - ((frameIndex - range.first) % SEGMENT_TICKS);
      const end = Math.min(first + SEGMENT_TICKS, range.end);
      const directory = root + "/samples/" + first + "-" + end;
      await mkdir(directory);
      current = { first, end, directory, watch: await watchFunctions(session, directory, { tickOf }) };
      console.error("sampling ticks " + first + "-" + end + " at " + Math.round(performance.now() / 1000) + " s");
    },
    finish: finishCurrent,
    segments: () => finished.map(({ first, end }) => first + "-" + end),
  };
}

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
/**
 * The reads after the last frame's sample, up to where the recorder
 * stopped (the STREAM chunk written after the last FRAME): served after
 * the last frame, so the replay goes on through them, the level's end
 * included.
 */
const tail = recording.streams.filter((chunk) => chunk.afterSample).flatMap((chunk) => chunk.entries);
stream.push(...tail);
/** Version 4: the stream's task markers are served too, and the driver runs the task each one names. */
const hasMarkers = recording.version >= 4;
const partOptions = { markers: hasMarkers };
const parts = pageParts(stream, partOptions);
/** Where the stream from page load ends: the recording's first frame starts after it. */
const preambleServed = pageParts(plan.preamble, partOptions).served.length;
{
  let served = preambleServed;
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
/**
 * Answers from the site outside the game's folder whose body the page
 * never read (a fetch answer marker and no body read marker of the path):
 * the error and performance report's (libs/errors.js:120–131 awaits the
 * answer and drops it). The route answers them with as many bytes as the
 * recorded `Content-Length`; the recording does not hold the body, and no
 * game code reads it.
 */
const unreadAnswers = new Map<string, number>();
{
  const readPaths = new Set(parts.markers.flatMap(({ entry }) => (entry.resource?.what === 2 ? [entry.resource.path] : [])));
  for (const { entry } of parts.markers) {
    const resource = entry.resource;
    if (!resource || resource.what !== 1 || !resource.path.startsWith(SITE_ORIGIN + "/") || readPaths.has(resource.path)) continue;
    unreadAnswers.set(resource.path, Math.max(0, resource.size));
  }
}
const siteAnswers: { path: string; cursor: number }[] = [];
/** The page's folder as the recorder's page had it (version 4 PAGE `path`), else the game site's `/h5/`. */
const pageFolder = recording.page?.path ?? GAME_FOLDER;
/** A resource marker's `what`: headers of a fetch, a body read, an image, a decoded sound. */
const RESOURCE = Object.freeze({
  fetchAnswered: 1, bodyRead: 2, failed: 3, imageLoaded: 4, imageFailed: 5, media: 6, requestLoaded: 7, requestFailed: 8, decoded: 9, decodeFailed: 10,
  digested: 11, digestFailed: 12, clipboardRead: 13, clipboardWritten: 14, clipboardFailed: 15, blobRead: 16, blobReadFailed: 17, peerStep: 18, peerStepFailed: 19,
});
/** An event marker's target kind of a sound (an audio context or node). */
const AUDIO_TARGET = 15;
/** An event marker's target kind of an IndexedDB request. */
const DATABASE_TARGET = 9;
/** An event marker's target kind of an IndexedDB transaction. */
const TRANSACTION_TARGET = 10;
/** An event marker's target kind of the window. */
const WINDOW_TARGET = 0;
/** The document's own events, which load-page.ts holds until their marker. */
const HELD_EVENTS = ["DOMContentLoaded", "hashchange"];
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
    if (url.origin === origin) return SITE_ORIGIN + url.pathname;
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
      const path = recordedPath(url);
      const answer = unreadAnswers.get(path);
      if (answer !== undefined) {
        siteAnswers.push({ path, cursor: lastCursor });
        return route.fulfill({ status: 200, contentType: "text/plain", body: " ".repeat(answer) });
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
  /**
   * Sockets are refused. Before version 4 by Playwright's socket route;
   * from version 4 on through the protocol's blocked URLs, because the
   * route adds two enumerable functions to the page's global object
   * (`__pwWebSocketBinding`, `__pwWebSocketDispatch`), which the game's
   * integrity scan would list (load-page.ts `isListedByRecorder`).
   */
  if (!hasMarkers) await context.routeWebSocket("**/*", (socket) => void socket.close());

  const page = await context.newPage();
  if (hasMarkers) {
    const session = await context.newCDPSession(page);
    await session.send("Network.enable");
    await session.send("Network.setBlockedURLs", { urls: ["ws://*", "wss://*"] });
  }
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
    levelEnd: LEVEL_END.global,
    loadingLabel: "loading",
    names: characterNames(),
    traceLength: TRACE_LENGTH,
    markers: hasMarkers,
    folder: pageFolder,
    siteOrigin: SITE_ORIGIN,
    markedPaths: [...markedPaths],
    observed: recording.page?.observed ?? 0,
    preambleServed,
    tickReads: true,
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
    fireEnded(): { fired: boolean }; held(): unknown; fireDeferred(at: number, type: string): boolean; fireNatural(at: number, type: string): boolean; deferred(): number; fireMessage(at: number): boolean;
    hasFetch(path: string): boolean; hasImage(path: string, width?: number, height?: number): boolean; releaseFetch(path: string): boolean;
    releaseImage(path: string, width?: number, height?: number): boolean; hasDigest(size: number): boolean; releaseDigest(size: number): boolean;
    hasBlobRead(size: number): boolean; releaseBlobRead(size: number): boolean;
    fireHeld(at: number, type: string): boolean;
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
  /** The reads of each tick's game loop (load-page.ts `takeTickReads`), by recorded frame. */
  const tickTrace = new Map<number, [number, string, string][]>();
  let drainedAt = 0;
  const drainTickReads = async (all: boolean) => {
    const taken = await page.evaluate(
      (all) => (Date.now as unknown as { load: { takeTickReads(all: boolean): [number, [number, string, string][]][] } }).load.takeTickReads(all),
      all,
    );
    for (const [tick, list] of taken) tickTrace.set(tick, [...(tickTrace.get(tick) ?? []), ...list]);
  };
  const traceText = () => {
    const ticks = plan.frames.map((_, tick) => traceTickOf(tickTrace.get(tick) ?? []));
    return JSON.stringify({ schema: 1, scene: plan.mapId + "-replay-load", ticks }) + "\n";
  };
  const sampling = isSampling
    ? await startSampling(page, output, {
        trace: async () => {
          await drainTickReads(true);
          return traceText();
        },
        matched: () => frameIndex,
      })
    : null;
  /**
   * Listener calls on the level label before the recording's first frame:
   * levels the page played before the recorder was armed (the stream from
   * page load holds them; the recording's frames start after it).
   */
  let levelCallsBefore = 0;
  /** The first listener call that found the level finished (`level_end_force` "complete"). */
  let levelComplete: { frame: number; cursor: number } | null = null;
  let steps = 0;
  const counts = { inputs: 0, frames: 0, timers: 0, releases: 0, resizes: 0 };
  let stopReason: unknown = null;
  const waitForDocument = async () => {
    for (let attempt = 0; attempt < 3000; attempt++) {
      const state = await next();
      if (state.reads > 0) return;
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
      const { what, path, width, height } = marker.resource;
      if (what === RESOURCE.digested || what === RESOURCE.blobRead) {
        const isDigest = what === RESOURCE.digested;
        const size = marker.resource.size;
        for (let round = 0; round < NATURAL_WAIT_ROUNDS; round++) {
          const isReleased = await page.evaluate(
            ({ at, size, isDigest }) => {
              const load = (Date.now as unknown as { load: Load }).load;
              const isWaiting = isDigest ? load.hasDigest(size) : load.hasBlobRead(size);
              if (!isWaiting) return false;
              load.passMarker(at);
              return isDigest ? load.releaseDigest(size) : load.releaseBlobRead(size);
            },
            { at, size, isDigest },
          );
          if (isReleased) {
            await settle();
            return null;
          }
          await new Promise((resolve) => setTimeout(resolve, SETTLE_MS));
        }
        return "no " + (isDigest ? "digest" : "Blob read") + " of " + size + " bytes was waiting";
      }
      if (what === RESOURCE.fetchAnswered || what === RESOURCE.imageLoaded) {
        const isFetch = what === RESOURCE.fetchAnswered;
        let isReleased = false;
        for (let round = 0; round < NATURAL_WAIT_ROUNDS && !isReleased; round++) {
          isReleased = await page.evaluate(
            ({ at, path, isFetch, width, height }) => {
              const load = (Date.now as unknown as { load: Load }).load;
              const isWaiting = isFetch ? load.hasFetch(path) : load.hasImage(path, width, height);
              if (!isWaiting) return false;
              load.passMarker(at);
              return isFetch ? load.releaseFetch(path) : load.releaseImage(path, width, height);
            },
            { at, path, isFetch, width, height },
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
      if (HELD_EVENTS.includes(marker.event.type)) {
        const problem = await fireHeld(at, marker.event.type);
        return problem;
      }
      const { type, target } = marker.event;
      const isDatabase = (target === DATABASE_TARGET && type === "success") || (target === TRANSACTION_TARGET && type === "complete");
      const isUpgrade = target === DATABASE_TARGET && type === "upgradeneeded";
      const isMessage = target === WINDOW_TARGET && type === "message";
      if (isDatabase || isMessage || isUpgrade) {
        for (let round = 0; round < NATURAL_WAIT_ROUNDS; round++) {
          const fired = await page.evaluate(
            ({ at, type, isDatabase, isUpgrade }) => {
              const load = (Date.now as unknown as { load: Load }).load;
              if (isUpgrade) return load.fireNatural(at, type);
              return isDatabase ? load.fireDeferred(at, type) : load.fireMessage(at);
            },
            { at, type, isDatabase, isUpgrade },
          );
          if (fired) {
            await settle();
            return null;
          }
          await new Promise((resolve) => setTimeout(resolve, SETTLE_MS));
        }
        if (isUpgrade) return "no IndexedDB version change ran";
        return isDatabase ? "no IndexedDB " + type + " was waiting" : "no message came";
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
  /**
   * Give the page the held `DOMContentLoaded`, `load` or `hashchange`
   * (load-page.ts `fireHeld`) at its place in the stream, once the browser
   * has fired it.
   */
  const fireHeld = async (at: number, type: string): Promise<string | null> => {
    for (let round = 0; round < NATURAL_WAIT_ROUNDS; round++) {
      const fired = await page.evaluate(({ at, type }) => (Date.now as unknown as { load: Load }).load.fireHeld(at, type), { at, type });
      if (fired) {
        await settle();
        return null;
      }
      await new Promise((resolve) => setTimeout(resolve, SETTLE_MS));
    }
    return "the browser did not fire " + type;
  };
  debug("document ready");
  for (; steps < maxSteps; steps++) {
    await waitForSounds();
    if (sampling && (frameIndex > 0 || levelCallsBefore > 0)) await sampling.before(frameIndex);
    const state = await next();
    debug("step", steps, "cursor", state.cursor, "kind", state.kind, "value", state.value, "reads", state.reads);
    lastCursor = state.cursor;
    if (!state.stopped && state.cursor + FEED_AHEAD > fed) await feedTo(fed + FEED_SIZE);
    if (!listening) listening = await page.evaluate(() => (Date.now as unknown as { load: Load }).load.listen());
    const snapshots = await page.evaluate(() => (Date.now as unknown as { load: Load }).load.take());
    let diverged = false;
    for (const snapshot of snapshots as { cursor: number; readings: CharacterReading[]; step: number; pointer: number[]; levelEnd: unknown }[]) {
      if (snapshot.levelEnd === LEVEL_END.complete && levelComplete === null) levelComplete = { frame: frameIndex, cursor: snapshot.cursor };
      const planned = plan.frames[frameIndex];
      if (!planned) break;
      if (frameIndex === 0 && snapshot.cursor <= preambleServed) {
        levelCallsBefore++;
        continue;
      }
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
    if (frameIndex - drainedAt >= DRAIN_FRAMES) {
      await drainTickReads(false);
      drainedAt = frameIndex;
    }
    if (diverged) break;
    const isAllMatched = frameIndex >= plan.frames.length;
    if (state.stopped) {
      const mismatch = (await page.evaluate(() => (Date.now as unknown as { load: Load }).load.mismatch())) as { cursor?: number } | null;
      if (isAllMatched && mismatch?.cursor === served.length) result.readAfterEnd = mismatch;
      else stopReason = { mismatch };
      break;
    }
    if (isAllMatched && state.cursor >= served.length) break;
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
      if (hasMarkers) {
        const problem = await fireHeld(state.cursor, "load");
        if (problem) {
          stopReason = { entry: state.cursor, problem };
          break;
        }
        continue;
      }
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
  await drainTickReads(true);
  if (sampling) {
    await sampling.finish();
    result.segments = sampling.segments();
  }
  await writeFile(output + "/replay.pb2trace", traceText(), { flag: "wx" });
  result.ticksWithReads = tickTrace.size;
  const final = await next();
  if (process.env.PB2_LOAD_LIST === "1")
    result.scanList = await page.evaluate(() => {
      const names: string[] = [];
      for (const prop in globalThis) {
        let value: unknown;
        try {
          value = (globalThis as unknown as Record<string, unknown>)[prop];
        } catch {
          continue;
        }
        if (value instanceof Function && String(value).indexOf("[native code]") === -1) names.push(prop);
      }
      return { count: names.length, names };
    });
  const mapText = await page.evaluate((name) => String((globalThis as unknown as Record<string, unknown>)[name] ?? ""), MAP_TEXT_GLOBAL);
  result.mapAtStop = { bytes: Buffer.byteLength(mapText), sha256: createHash("sha256").update(mapText, "utf8").digest("hex") };
  Object.assign(result, {
    framesMatched: frameIndex,
    tailEntries: pageParts(tail, partOptions).served.length,
    levelComplete,
    levelEndAtStop: await page.evaluate((name) => (globalThis as unknown as Record<string, unknown>)[name] ?? null, LEVEL_END.global),
    complete: frameIndex === plan.frames.length && stopReason === null,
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
    siteAnswers,
    problems: await page.evaluate(() => (Date.now as unknown as { load: Load }).load.problems()),
    preambleEntries: preambleServed,
    levelCallsBefore,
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
  process.exitCode = result.complete === true ? 0 : 1;
}
