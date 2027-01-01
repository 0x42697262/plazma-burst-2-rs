import { captureWindows, scanWindows } from "#oracle/windows";
import { beginCoverage,finishCoverage,resetCoverage } from "#oracle/coverage";
import { watchLoad } from "#oracle/boundary";
import { watchLoadMap } from "#oracle/load-map";
import { authored, verifyParsed } from "#oracle/authored";
import { scenarios } from "#oracle/input";
import { projection, record } from "#oracle/trace";
import { observe, advance, checkBootAnchor, BootAnchorMismatch } from "#oracle/sample";
import { launch, serve, version, captureSeed } from "#oracle/browser";
import { checkNames, identifier } from "#oracle/names";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { build } from "#oracle/source";
import { setTimeout } from "node:timers/promises";
import { readSaveOrder } from "#oracle/quicksave-order";
import { readScript, sendEvents, takeInputs, watchInputs, type PageInput, type PointerState } from "#oracle/screenshot-input";

import type { Request } from "playwright-core";

const map = process.argv[7] && (await authored(process.argv[7]));
const campaign = map && map.boxes.length === 0;
/**
 * PB2_CAMPAIGN_PLAY=1 plays a campaign level and records its trace instead
 * of the static inventory. Its ticks go through the authored-map clock
 * (`record` with a map): whole dispatch budgets, each followed by a
 * compositor frame. Without the map, `record` used the 1 to 6 ms budgets
 * of the old real-time c0a capture and never called beginFrame; Chrome,
 * started with --enable-begin-frame-control for every map, then draws no
 * frame and runs no animation callback. The game loop runs from
 * requestAnimationFrame (main.js:1278–1292) and from a timer when it is
 * 75 ms late (1262–1275), which the last animation callback put off to
 * 1000 ms (1288): virtual time passed the logic deadline by more than
 * 100 ms and no dispatch ran (target/campaign-clock-probe).
 */
const campaignPlay = Boolean(campaign) && process.env.PB2_CAMPAIGN_PLAY === "1";
let served = false;
let parsed;
let repeatability;
let anchor;
const BOOT_RETRY_STATUS = 75;
/**
 * The longest campaign trace: 30 minutes at 20 FPS. Traces of the test
 * maps keep their 180 ticks; campaign play counts past the 210 ticks of
 * the game's performance counter (see `Math.random.dispatches` in
 * sample.ts).
 */
const CAMPAIGN_TICK_LIMIT = 36000;
const scene = process.argv[6] ?? "entry";
if (!scenarios.includes(scene)) throw Error("Unknown scene");
const output = process.argv[2];
const rates = [20, 30, 60];
const rate = rates.indexOf(Number(process.argv[3] ?? 60)) + 1;
const lite = process.argv[4] === "lite";
const count = Number(process.argv[5] ?? 24);
if (
  !["lite", "full"].includes(process.argv[4] ?? "full") ||
  !rate ||
  !Number.isInteger(count) ||
  count < 1 ||
  count > (campaignPlay ? CAMPAIGN_TICK_LIMIT : 180)
)
  throw Error("Invalid settings");
let complete = false;
const actions = ["370,280", "name", "300,320", "102,339"];
const violenceOff = process.env.PB2_VIOLENCE === "0";
/** Local files served for `mimage_cache.php?image_id=<id>` (`id=path,...`). */
const customImages = new Map<string, string>(
  (process.env.PB2_CUSTOM_IMAGES ?? "")
    .split(",")
    .filter(Boolean)
    .map((entry) => {
      const equal = entry.indexOf("=");
      if (equal <= 0) throw Error("Invalid PB2_CUSTOM_IMAGES entry: " + entry);
      return [entry.slice(0, equal), entry.slice(equal + 1)];
    }),
);
if (lite) actions.push("506,214");
actions.push(String(505 + (rate - 1) * 53) + ",235");
if (violenceOff) actions.push("360,160", "226,260");
actions.push(
  "104,475",
  "94,290",
  "42,188",
  "400,320",
);
if (map) actions.splice(-2, 1, "500,475", "400,295", "map", "300,335");
if (!output) throw Error("Supply new output directory");
await checkNames();
await mkdir(output);
const browser = await launch(Boolean(map));
const { server, origin } = await serve();
const blocked: string[] = [];
const errors: string[] = [];
/**
 * Exceptions the game threw out of a task, such as a dispatch of the game
 * loop that throws at a tracked property (libs/tools.js:331–355). A
 * capture fails on one unless `PB2_PAGE_ERRORS=record`, for a scene made
 * to reach such a throw; the manifest lists them either way.
 */
const pageErrors: string[] = [];
const recordsPageErrors = process.env.PB2_PAGE_ERRORS === "record";
try {
  const context = await browser.newContext({
    ignoreHTTPSErrors: true,
    viewport: { width: 800, height: 600 },
    serviceWorkers: "block",
  });
  function isMapRequest(request: Request) {
    if (!map || request.method() !== "POST") return false;
    if (new URL(request.url()).pathname !== "/pb2/server.php") return false;
    return [...new URLSearchParams(request.postData() ?? "").values()].includes(
      map.requestId,
    );
  }
  await context.route("**/*", async (route) => {
    const url = new URL(route.request().url());
    if (map && !served && isMapRequest(route.request())) {
      served = true;
      return route.fulfill({ body: map.body, contentType: "text/plain" });
    }
    if (
      customImages.size > 0 &&
      url.origin === "https://www.plazmaburst2.com" &&
      url.pathname === "/mimage_cache.php"
    ) {
      const imageId = url.searchParams.get("image_id") ?? "";
      const filePath = customImages.get(imageId);
      if (filePath) {
        if (url.searchParams.get("approved_status_only") === "1") {
          return route.fulfill({
            status: 200,
            headers: { "access-control-allow-origin": "*" },
            contentType: "text/plain",
            body: "yes",
          });
        }
        const body = await readFile(filePath);
        const lower = filePath.toLowerCase();
        const contentType =
          lower.endsWith(".jpg") || lower.endsWith(".jpeg")
            ? "image/jpeg"
            : "image/png";
        return route.fulfill({
          status: 200,
          headers: { "access-control-allow-origin": "*" },
          contentType,
          body,
        });
      }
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
  page.on("pageerror", (error) =>
    pageErrors.push(error.name + " " + error.message.slice(0, 100)),
  );
  page.on("response", (response) => {
    if (!response.ok())
      errors.push(
        String(response.status()) + " " + new URL(response.url()).pathname,
      );
  });
  const session = await context.newCDPSession(page);
  await observe(page);
  await beginCoverage(session);
  let policy: "pauseIfNetworkFetchesPending" | "advance" =
    "pauseIfNetworkFetchesPending";
  const delay = async (budget: number) => {
    if (map) return advance(session, budget, policy, true, process.env.PB2_LOAD_MAP === "1");
    await setTimeout(budget);
  };
  if (map) {
    await session.send("Emulation.setVirtualTimePolicy", {
      policy: "pause",
      initialVirtualTime: 1800000000,
    });
    await page.goto(origin, { timeout: 30000, waitUntil: "commit" });
    await delay(5000);
    for (let attempt = 0; attempt < 100; attempt++) {
      if (await page.evaluate(() => globalThis.currentLabel === "name_prompt"))
        break;
      await delay(250);
    }
    await delay(1000);
    for (let frame = 0; frame < 10; frame++) await delay(40);
    anchor = await checkBootAnchor(page);
  } else {
    await page.goto(origin, { timeout: 30000, waitUntil: "domcontentloaded" });
    await delay(5000);
  }
  let readLoad;
  // PB2_LOAD_MAP samples LoadMap itself (load-map.ts) and records no trace.
  const loadMap = map && process.env.PB2_LOAD_MAP === "1" ? await watchLoadMap(session, output) : null;
  if (map && !loadMap) {
    let reader: "test" | "inventory" | "play" = "test";
    if (campaign) reader = campaignPlay ? "play" : "inventory";
    readLoad = await watchLoad(session, reader);
  }
  await resetCoverage(session);
  for (const item of actions) {
    const [horizontal, vertical] = item.split(",").map(Number);
    if (vertical) {
      const position = { x: horizontal, y: vertical };
      if (item === "400,320") policy = "advance";
      if (item === "400,320" && map && process.env.PB2_SCREENSHOT) await page.evaluate(() => Math.random.drain());
      const mouse = async (params: {
        type: "mouseMoved" | "mousePressed" | "mouseReleased";
        x: number;
        y: number;
        button?: "left";
        clickCount?: number;
      }) => {
        const sent = session.send("Input.dispatchMouseEvent", params);
        if (map) await delay(1);
        await sent;
      };
      const click = async () => {
        await mouse({
          type: "mouseMoved",
          ...position,
        });
        await delay(130);
        await mouse({
          type: "mousePressed",
          button: "left",
          clickCount: 1,
          ...position,
        });
        if (map) await delay(17);
        else await delay(90);
        await mouse({
          type: "mouseReleased",
          button: "left",
          clickCount: 1,
          ...position,
        });
      };
      if (map && item === "400,320") {
        /** Keep the first dispatch budget paused until the authored POST finishes. */
        await Promise.all([
          page.waitForEvent("requestfinished", {
            predicate: isMapRequest,
            // Sampling LoadMap pauses the page for minutes on large maps.
            timeout: process.env.PB2_LOAD_MAP === "1" ? 0 : 15000,
          }),
          click(),
        ]);
      } else await click();
    } else if (item === "name")
      await session.send("Input.insertText", { text: "Observer" });
    if (item === "map" && map) {
      await page.keyboard.press("Control+a");
      await page.keyboard.type(map.requestId);
    }
    if (item === "400,320") continue;
    if (map) {
      for (let frame = 0; frame < 4; frame++) await delay(100);
    } else await delay(800);
  }
  /** Restore network-aware scheduling after the authored map POST has completed. */
  if (map && !campaign) policy = "pauseIfNetworkFetchesPending";
  const ready = ({ players, local, vehicle, standing, scene }) => {
    const player = globalThis[players]?.[globalThis[local]];
    if (currentLabel !== "gaming" || !player || !Math.random.dispatches()) return false;
    if (scene === "entry") return true;
    return player[vehicle] === -1 && (scene === "fall" || player[standing]);
  };
  const fields = {
    players: identifier("mens"),
    local: identifier("MP_myid"),
    vehicle: identifier("incar"),
    standing: identifier("stand"),
    scene: map ? "entry" : scene,
  };
  if (map) {
    for (let attempt = 0; attempt < 240; attempt++) {
      if (await page.evaluate(ready, fields)) break;
      await delay(Math.ceil(1000 / rates[rate - 1]));
    }
    if (!(await page.evaluate(ready, fields)))
      throw Error("Scene did not start");
  } else await page.waitForFunction(ready, fields, { timeout: 15000 });
  if (map) {
    if (!served) throw Error("No test map request");
    if (!campaign) parsed = await verifyParsed(page, map);
    if (campaignPlay) parsed = { name: map.name, hash: map.hash, campaign: true };
  }
  /**
   * `PB2_EXCEPTIONS=1`: from the scene's first tick on, pause at every
   * exception the page throws, caught or not, and list it with the tick
   * counter and the innermost call frames in `exceptions.json`: where a
   * dispatch throws into the catch of onEnterFrame (frame2.js:42075–42079),
   * which the trace does not show.
   */
  const exceptions: unknown[] = [];
  if (process.env.PB2_EXCEPTIONS === "1") {
    await session.send("Debugger.enable");
    session.on("Debugger.paused", async (event) => {
      if (event.reason !== "exception") return;
      try {
        const counted = await session.send("Debugger.evaluateOnCallFrame", {
          callFrameId: event.callFrames[0].callFrameId, throwOnSideEffect: true, returnByValue: true,
          expression: `Math.random.dispatches()`,
        });
        exceptions.push({
          counter: counted.exceptionDetails ? null : counted.result.value,
          description: String(event.data?.description ?? "").split("\n")[0].slice(0, 200),
          frames: event.callFrames.slice(0, 12).map((frame) =>
            frame.functionName + " " + frame.url.replace(/^.*\/scripts\//, "") + ":" +
            (frame.location.lineNumber + 1) + ":" + (frame.location.columnNumber + 1)),
        });
      } finally {
        await session.send("Debugger.resume");
      }
    });
    await session.send("Debugger.setPauseOnExceptions", { state: "all" });
  }
  if (map && process.env.PB2_SCREENSHOT) {
    if (violenceOff && (await page.evaluate(() => Boolean(globalThis.VIOLENCE))))
      throw Error("PB2_VIOLENCE=0 did not turn VIOLENCE off");
    // PB2_SCREENSHOT_DISPATCHES: the dispatch whose end the screenshot
    // shows, 61 by default.
    const dispatches = Number(process.env.PB2_SCREENSHOT_DISPATCHES ?? 61);
    if (!Number.isInteger(dispatches) || dispatches < 1) throw Error("PB2_SCREENSHOT_DISPATCHES is not a positive whole number");
    const elapsed = [];
    // The Math.random values the page drew from the click that plays the
    // map to each dispatch's end, each with the line that drew it: the
    // first entry holds the level's load and the first dispatch.
    const drawn: { value: number; site: string }[][] = [];
    const drain = () => page.evaluate(() => Math.random.drain().map(({ value, stack }) => ({
      value, site: stack.match(/\/(scripts\/[^():]+\.js):(\d+):(\d+)/)?.slice(1).join(":") ?? stack,
    })));
    // PB2_SCREENSHOT_INPUT: the input script (screenshot-input.ts) sent
    // before the dispatches it names; the page's input events are written
    // to inputs.json, each with the time since the end of the dispatch
    // before it.
    const script = process.env.PB2_SCREENSHOT_INPUT ? await readScript(process.env.PB2_SCREENSHOT_INPUT, dispatches) : null;
    const pointer: PointerState = { place: [400, 320], held: new Set() };
    const inputs: (PageInput & { after: number })[] = [];
    const ends: number[] = [];
    if (script) await watchInputs(page);
    for (let index = 1; index <= dispatches; index++) {
      if (index > 1) {
        const step = script?.find(({ before }) => before === index);
        const pending = step ? await sendEvents(session, pointer, step.events) : [];
        await delay(Math.ceil(1000 / rates[rate - 1]));
        await Promise.all(pending);
      }
      drawn.push(await drain());
      const current = await page.evaluate(
        (delta) => ({ tick: Math.random.dispatches(), elapsed: globalThis[delta], now: Date.now() }),
        identifier("fps_delta"),
      );
      if (current.tick !== index || !Number.isInteger(current.elapsed))
        throw Error("Missed screenshot dispatch " + JSON.stringify(current));
      elapsed.push(current.elapsed);
      if (script) {
        for (const input of await takeInputs(page)) {
          if (input.dispatch !== index - 1) throw Error("An input event outside its step: " + JSON.stringify(input));
          inputs.push({ ...input, after: input.now - ends[index - 2] });
        }
      }
      ends.push(current.now);
    }
    const frame = await session.send("HeadlessExperimental.beginFrame", {
      screenshot: { format: "png" },
    });
    if (await page.evaluate(() => Math.random.dispatches()) !== dispatches)
      throw Error("Screenshot advanced logic");
    await writeFile(output + "/elapsed.txt", elapsed.join("\n"), { flag: "wx" });
    if (script) await writeFile(output + "/inputs.json", JSON.stringify(inputs, null, 1) + "\n", { flag: "wx" });
    drawn.push(await drain());
    await writeFile(output + "/draws.json", JSON.stringify(drawn) + "\n", { flag: "wx" });
    await writeFile(output + "/original.png", Buffer.from(frame.screenshotData, "base64"), { flag: "wx" });
    // The game layer's place after the frame (the three layers share it) and
    // its interpolation samples, read without running game code.
    const layer = await page.evaluate(() => {
      const clip = (globalThis as unknown as Record<string, {
        x: number; y: number; scaleX: number;
        interpolation_data: { t: number; x: number; y: number }[] | null;
      }>).game;
      return {
        x: clip.x, y: clip.y, scale: clip.scaleX,
        samples: (clip.interpolation_data ?? []).map((sample) => [sample.t, sample.x, sample.y]),
      };
    });
    await writeFile(output + "/layer.json", JSON.stringify(layer) + "\n", { flag: "wx" });
    // The light map shadowbmp shows (frame2.js:14201, 10189), as its
    // canvas's PNG, read without running game code; none where the map
    // made none (low graphics).
    const rows = (await readFile("names/map.jsonl", "utf8")).trim().split("\n").map((line) => JSON.parse(line));
    const shadowbmp = rows.find((row) => row.rust === "shadowbmp")?.obfuscated;
    if (!shadowbmp) throw Error("No identifier for shadowbmp");
    const lightMap = await page.evaluate((name) => {
      const bitmap = (globalThis as unknown as Record<string, { bitmap_data?: { canvas?: HTMLCanvasElement } }>)[name];
      return bitmap?.bitmap_data?.canvas?.toDataURL("image/png") ?? null;
    }, shadowbmp);
    if (lightMap)
      await writeFile(output + "/lightmap.png", Buffer.from(lightMap.split(",")[1], "base64"), { flag: "wx" });
    // The values the screenshot's drawing took its moment from
    // (main.js:379, min(lastTickEnd+64, Date.now())+renderLead), read
    // without running game code, and the clock after it.
    const moment = await page.evaluate(
      "[" + identifier("lastTickEnd") + "," + identifier("renderLead") + ",Date.now()]",
    );
    await writeFile(output + "/render.json", JSON.stringify(moment) + "\n", { flag: "wx" });
    // The game canvas the screenshot shows (1600 by 800 at the render
    // resolution 2, main.js:859-874), as its PNG, read from the document.
    const canvas = await page.evaluate(() =>
      (document.getElementById("game_canvas") as HTMLCanvasElement).toDataURL("image/png"));
    await writeFile(output + "/canvas.png", Buffer.from(canvas.split(",")[1], "base64"), { flag: "wx" });
  } else if (loadMap) {
    await loadMap.finish();
  } else if (campaign && map && readLoad && !campaignPlay) {
    await writeFile(output + "/static.json", JSON.stringify({
      name: map.name, hash: map.hash, ...readLoad(),
    }), {flag: "wx"});
  } else {
    let snapshots;
    if (process.env.PB2_SNAPSHOTS === "1" && map)
      snapshots = await captureWindows(session, output);
    else if (process.env.PB2_SNAPSHOTS === "scan" && map)
      snapshots = await scanWindows(session, output);
    const trace = await record(
      page,
      session,
      count,
      rate,
      lite,
      scene,
      parsed,
      readLoad?.(),
      snapshots,
    );
    await snapshots?.finish();
    if (process.env.PB2_TIMER_RUNS === "1" && readLoad)
      Object.assign(trace, { timerRuns: readLoad.timerRuns() });
    if (process.env.PB2_QUICKSAVE_ORDER === "1")
      await writeFile(output + "/quicksave-order.json", JSON.stringify(await readSaveOrder(page), null, 1) + "\n", { flag: "wx" });
    if (map) {
      const hashes = projection(trace);
      const reference = process.argv[8];
      repeatability = {
        ...hashes,
        virtualTimeFromNavigation: true,
        captureSeed,
        compared: false,
      };
      if (reference) {
        const previous = projection(
          JSON.parse(await readFile(reference, "utf8")),
        );
        repeatability = {
          ...repeatability,
          compared: true,
          initialMatches: previous.initial === hashes.initial,
          projectionMatches: previous.projectedTrace === hashes.projectedTrace,
        };
        if (!repeatability.initialMatches || !repeatability.projectionMatches)
          throw Error("Repeat projection differs");
      }
    }
    console.log(
      "ticks",
      trace.initial.counter,
      trace.ticks.at(-1)?.expected.counter,
      "vehicle",
      trace.initial.vehicle,
      trace.ticks.at(-1)?.expected.vehicle,
    );
    if (
      errors.some(
        (error) =>
          !error.startsWith("404 /cdn-cgi/") &&
          !error.startsWith("404 /h5/index.php"),
      ) ||
      (pageErrors.length && !recordsPageErrors) ||
      blocked.length
    )
      throw Error("Review blocked requests");
    await writeFile(
      output + "/" + scene + ".pb2trace",
      JSON.stringify(trace) + "\n",
      { flag: "wx" },
    );
  }
  if (process.env.PB2_EXCEPTIONS === "1") {
    await session.send("Debugger.setPauseOnExceptions", { state: "none" });
    await writeFile(output + "/exceptions.json", JSON.stringify(exceptions, null, 1), { flag: "wx" });
  }
  await finishCoverage(session, origin, output, process.env.PB2_SNAPSHOTS === "scan");
  complete = true;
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
        version,
        blocked,
        errors,
        pageErrors,
        actions,
        parsed,
        repeatability,
        anchor,
        complete,
      },
      null,
      2,
    ),
  );
}
