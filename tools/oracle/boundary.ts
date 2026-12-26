import { identifier } from "#oracle/names";
import type { Page, CDPSession } from "playwright-core";
import { placeOf, place } from "#mapping/places";

const atoms = [
  "ax",
  "ay",
  "lax",
  "lay",
  "atox",
  "atoy",
  "aio",
  "aof",
  "arad",
  "around",
  "amat",
  "atim",
  "acollided",
  "ainwater",
  "ablood",
  "ainwater_shape",
];
const links = ["chtypa", "chP", "chC", "chdef", "chdamp", "chio", "chtsilp"];
const fields = Object.fromEntries(
  [...atoms, ...links, "atotal", "chtotal", "aactive", "mens", "MP_myid"].map(
    (name) => [name, identifier(name)],
  ),
);

/** Physical slots at a dispatch boundary. frame2.js:7012–7062,7146–7167,10339–10343,11446–11468. */
function inspect({ fields, atoms, links }: typeof parameters) {
  const get = (name: string) => globalThis[fields[name]];
  const view = new DataView(new ArrayBuffer(8));
  function scalar(value: unknown) {
    if (typeof value === "number") {
      view.setFloat64(0, value);
      return view.getBigUint64(0).toString(16).padStart(16, "0");
    }
    if (typeof value === "boolean" || value === null) return value;
    if (value === undefined) return "absent";
    throw Error("Unexpected slot type " + typeof value);
  }
  const player = get("mens")[get("MP_myid")];
  function scalars(entity: object) {
    const values = Object.entries(entity)
      .filter(
        ([key, value]) =>
          typeof value === "number" || typeof value === "boolean",
      )
      .sort(([left], [right]) => left.localeCompare(right));
    return Object.fromEntries(
      values.map(([key, value]) => [key, scalar(value)]),
    );
  }
  function slots(names: string[], length: number) {
    return Object.fromEntries(
      names.map((name) => [
        name,
        Array.from({ length }, (unused, index) => scalar(get(name)[index])),
      ]),
    );
  }
  return {
    counter: Math.random.dispatches(),
    pointer: [$еT0рTр, $оTО10T, game[$eТоM], game[$рHОМ], $оМMОО].map(scalar),
    drawCounter: Math.random.count(),
    player: scalars(player),
    ledges: Array.from({ length: $TТlАM }, (unused, index) => {
      const ledge = $сoopT[index];
      if (ledge.$eрlсe !== 6) throw Error("Unexpected vehicle on test map");
      return scalars(ledge);
    }),
    atoms: slots(atoms, get("atotal")),
    active: Object.fromEntries(
      Object.entries(get("aactive")).map(([owner, value]) => [
        owner,
        scalar(value),
      ]),
    ),
    vehicles: $TТlАM,
    atomCells: Array.from({ length: get("atotal") }, (unused, index) =>
      scalar($TOMTO[index]),
    ),
    constraints: slots(links, get("chtotal")),
    clock: [$lАТАH, $MсОТ0, $HсOМe, $ll1lА, $I00le, $cAATе, $MАTOc].map(scalar),
    grid: {
      origin: [$Hoс1M, $сlН1pe],
      size: $оАlTeН,
      cells: $АТHМрM.map((column) => column.map((cell) => Array.from(cell))),
    },
  };
}
/**
 * The dispatch boundary of a campaign level: the counter, the pointer and
 * the draw count that the trace projection checks. A campaign level holds
 * vehicles of every kind and hundreds of atoms, which `inspect` refuses or
 * copies at length; the whole-frame samples record the world instead.
 */
function inspectCampaign() {
  const view = new DataView(new ArrayBuffer(8));
  function scalar(value: unknown) {
    if (typeof value === "number") {
      view.setFloat64(0, value);
      return view.getBigUint64(0).toString(16).padStart(16, "0");
    }
    if (typeof value === "boolean" || value === null) return value;
    if (value === undefined) return "absent";
    throw Error("Unexpected slot type " + typeof value);
  }
  return {
    counter: Math.random.dispatches(),
    pointer: [$еT0рTр, $оTО10T, game[$eТоM], game[$рHОМ], $оМMОО].map(scalar),
    drawCounter: Math.random.count(),
    clock: [$lАТАH, $MсОТ0, $HсOМe, $ll1lА, $I00le, $cAATе, $MАTOc].map(scalar),
  };
}
const parameters = { fields, atoms, links };
export async function boundary(page: Page, campaign = false) {
  if (campaign) return page.evaluate(inspectCampaign);
  return page.evaluate(inspect, parameters);
}

/** Read the loaded map at the first statement of frame2.js:38276–38280.
 * Only the local observer and its static field table supply the expression.
 */
/**
 * Breakpoints another watcher handles and resumes (the timer runs of
 * `watchLoad`): the sampler leaves their pauses alone.
 */
export const foreignBreakpoints = new Set<string>();

export async function watchLoad(session: CDPSession, campaign: "test" | "inventory" | "play" = "test") {
  const reader = { test: inspect, inventory, play: inspectCampaign }[campaign];
  await session.send("Debugger.enable");
  const handlerLine = place("on_enter_frame.1");
  const point = await session.send("Debugger.setBreakpointByUrl", {
    urlRegex: "/scripts/frame2[.]js",
    lineNumber: handlerLine - 1,
  });
  if (point.locations.length !== 1)
    throw Error("Missing first dispatch location");
  // PB2_BADGE_TIMER=1 also notes the clock where the level start sets the
  // level badge's 2 s timer (frame2.js:10597, `level_badge_timer`): the
  // timer's due time is that clock plus 2000 under virtual time, which a
  // pause of the debugger does not move.
  const badgePoint = process.env.PB2_BADGE_TIMER === "1"
    ? await session.send("Debugger.setBreakpointByUrl", {
      urlRegex: "/scripts/frame2[.]js",
      lineNumber: place("level_badge_timer") - 1,
    })
    : null;
  let badgeTimerClock: number | undefined;
  // PB2_TIMER_RUNS=1 notes when the page runs the timers of the quick
  // save, the quick load and the level badge: the clock and the count of
  // dispatches when each body starts. Under virtual time a timer runs at
  // the first task the scheduler gives it, which input and frames can put
  // off past its due time (target/frame-whole-keys: the badge due at a
  // frame's clock ran after the next frame when a key came before).
  const timerRuns: { place: string; clock: number; counter: number; id?: number | null }[] = [];
  const timerPoints = new Map<string, string>();
  if (process.env.PB2_TIMER_RUNS === "1") {
    const timers: [string, number | string][] = [
      ["quick_save_timer", placeOf("quick_save_timer")],
      ["quick_load_timer", placeOf("quick_load_timer")],
      ["level_badge_timer_run", placeOf("level_badge_timer_run")],
      ["song_fade_run", placeOf("song_fade_run")],
    ];
    for (const [name, found] of timers) {
      const [script, line] = typeof found === "number" ? ["frame2.js", found] : found.split(":");
      const timerPoint = await session.send("Debugger.setBreakpointByUrl", {
        urlRegex: "/scripts/" + String(script).replace(".", "[.]") + "$",
        lineNumber: Number(line) - 1,
      });
      if (timerPoint.locations.length !== 1) throw Error("Missing timer location " + name);
      timerPoints.set(timerPoint.breakpointId, name);
      foreignBreakpoints.add(timerPoint.breakpointId);
    }
  }
  let loaded;
  let failure;
  const paused = async (event) => {
    const timer = event.hitBreakpoints?.map((id) => timerPoints.get(id)).find(Boolean);
    if (timer) {
      try {
        const noted = await session.send("Debugger.evaluateOnCallFrame", {
          callFrameId: event.callFrames[0].callFrameId,
          // The fade of custom_song_play (frame2.js:886) also notes its
          // closure's song number, which tells its intervals apart.
          expression: timer === "song_fade_run"
            ? "[Date.now(), Math.random.dispatches(), typeof id === 'number' ? id : null]"
            : "[Date.now(), Math.random.dispatches()]",
          returnByValue: true,
        });
        const [clock, counter, id] = noted.result.value;
        timerRuns.push({ place: timer, clock, counter, ...(timer === "song_fade_run" ? { id } : {}) });
      } catch (error) {
        failure = error;
      } finally {
        await session.send("Debugger.resume");
      }
      return;
    }
    if (badgePoint && event.hitBreakpoints?.includes(badgePoint.breakpointId)) {
      try {
        const clock = await session.send("Debugger.evaluateOnCallFrame", {
          callFrameId: event.callFrames[0].callFrameId,
          expression: "Date.now()",
          returnByValue: true,
        });
        badgeTimerClock = clock.result.value;
        await session.send("Debugger.removeBreakpoint", { breakpointId: badgePoint.breakpointId });
      } catch (error) {
        failure = error;
      } finally {
        await session.send("Debugger.resume");
      }
      return;
    }
    if (loaded !== undefined || failure !== undefined) return;
    if (!timerPoints.size) session.off("Debugger.paused", paused);
    try {
      if (!event.hitBreakpoints?.includes(point.breakpointId))
        throw Error("Unexpected pause");
      const result = await session.send("Debugger.evaluateOnCallFrame", {
        callFrameId: event.callFrames[0].callFrameId,
        expression:
          "(" + reader.toString() + ")(" + JSON.stringify(parameters) + ")",
        returnByValue: true,
      });
      if (result.exceptionDetails || result.result.value?.counter !== 0)
        throw Error("Missing load boundary");
      loaded = { ...result.result.value, ...(badgeTimerClock === undefined ? {} : { badgeTimerClock }) };
    } catch (error) {
      failure = error;
    } finally {
      await session.send("Debugger.removeBreakpoint", {
        breakpointId: point.breakpointId,
      });
      await session.send("Debugger.resume");
    }
  };
  session.on("Debugger.paused", paused);
  return Object.assign(() => {
    if (failure) throw failure;
    if (!loaded) throw Error("First dispatch not observed");
    return loaded;
  }, { timerRuns: () => timerRuns });
}

/** Static state only. frame2.js:10612–10634,11446–11534 and
 * MainTimeline.as:12389–12403,13015–13069. Use the original XML reader
 * on the text left by LoadMap at dispatch zero.
 */
function inventory({ fields }: typeof parameters) {
  const player = globalThis[fields.mens][globalThis[fields.MP_myid]];
  const parsed = new $сАеMО($MTep + root.$НМcрТр + $TOАТ);
  const kinds = parsed.children().map((element) => element.$1leНАo);
  return {
    counter: Math.random.dispatches(),
    kinds,
    spawn: [player.x, player.y, player.tox, player.toy],
    boxes: Array.from({ length: $T0МММ }, (unused, index) => [
      $сАоОo[index], $o1О00[index], $с0МAр[index], $MМрTТ[index], $I10Ор[index],
    ]),
    grid: {
      origin: [$Hoс1M, $сlН1pe],
      size: $оАlTeН,
      cells: $АТHМрM.map((column) => column.map((cell) => Array.from(cell))),
    },
  };
}
