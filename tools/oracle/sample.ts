import type { Page, CDPSession } from "playwright-core";
import { identifier } from "#oracle/names";

const atoms = [
  "b_toe",
  "b_leg1",
  "b_leg2",
  "b_arm1",
  "b_arm2",
  "b_body",
  "b_head_start",
  "b_head_end",
];
const properties = [
  "incar",
  "positionHorizontal",
  "positionVertical",
  "velocityHorizontal",
  "velocityVertical",
  "mens",
  "MP_myid",
  "ax",
  "ay",
  "atox",
  "atoy",
  "fps_delta",
  "GSPEED",
  "GSPEED2",
  "WSPEED",
  "stand",
  "sit",
  "lite",
  "rate",
  ...atoms,
];
const keys = Object.fromEntries(
  properties.map((name) => [name, identifier(name)]),
);

export async function observe(page: Page) {
  await page.addInitScript(() => {
    const original = Math.random;
    const records: { value: number; stack: string }[] = [];
    const limit = 200000;
    let drawCounter = 0;
    let tally: { counter: number; last: number; seen: number; base?: number; paused?: number } | undefined;
    Math.random = Object.assign(
      function random() {
        const value = original();
        drawCounter++;
        if (records.length <= limit)
          records.push({
            value,
            stack: new Error().stack?.split("\n")[2] ?? "",
          });
        return value;
      },
      {
        count() {
          return drawCounter;
        },
        recent(length: number) {
          if (records.length > limit)
            throw Error("Random observation overflow");
          return records.slice(records.length - length).map(({ value, stack }) => ({
            value, site: stack.match(/\/(scripts\/[^():]+\.js):(\d+):(\d+)/)?.slice(1).join(":") ?? stack,
          }));
        },
        drain() {
          if (records.length > limit)
            throw Error("Random observation overflow");
          return records.splice(0);
        },
        /**
         * The logic dispatches of the level so far. The game's counter
         * `$e1lOco[2]` (main.js:114–131) counts them for a performance
         * report and is set to null once 210 logic and 210 render frames
         * are counted (main.js:122–135); nothing else reads it. While it
         * exists it is the count. After, every dispatch still logs
         * `[t2, dt]` in `$оОOрpp` and sets `$срlАop` to t2 (main.js:105–110),
         * keeping one second, and the entries newer than the last read
         * continue the count. A read must come within that second. The
         * counter counts only dispatches while the game runs
         * (`system_non_stop`): the dispatches of a pause (Escape's menu,
         * P) are the log's entries since the last read that it did not
         * count, added to the count.
         */
        dispatches() {
          const log: [number, number][] = $оОOрpp;
          const last: number = $срlАop;
          const atLast = log.filter(([time]) => time === last).length;
          if ($e1lOco) {
            let paused = tally?.paused ?? 0;
            if (tally?.base !== undefined) {
              const previous = tally.last;
              const kept = log.filter(([time]) => time === previous).length;
              const added = log.filter(([time]) => time > previous).length + Math.max(0, kept - tally.seen);
              paused += Math.max(0, added - ($e1lOco[2] - tally.base));
            }
            tally = { counter: $e1lOco[2] + paused, last, seen: atLast, base: $e1lOco[2], paused };
            return tally.counter;
          }
          if (!tally) return undefined;
          if (currentLabel !== "gaming" || !system_non_stop)
            throw Error("Dispatch count outside play");
          const previous = tally.last;
          const kept = log.filter(([time]) => time === previous).length;
          if (log.length === 0 || log[0][0] > previous)
            throw Error("Dispatch log lost");
          const added =
            log.filter(([time]) => time > previous).length +
            Math.max(0, kept - tally.seen);
          tally = { counter: tally.counter + added, last, seen: atLast };
          return tally.counter;
        },
      },
    );
  });
}

export async function readState(page: Page) {
  return page.evaluate(
    ({ keys, atoms }) => {
      const get = (name: string) => globalThis[keys[name]];
      const player = get("mens")[get("MP_myid")];
      const counter = Math.random.dispatches();
      if (currentLabel !== "gaming" || !player || !Number.isInteger(counter))
        throw Error(
          "No game tick counter " +
            JSON.stringify({
              label: currentLabel,
              player: Boolean(player),
              counter,
            }),
        );
      const points = atoms.map((name) => {
        const index = player[keys[name]];
        return ["ax", "ay", "atox", "atoy"].map((field) => get(field)[index]);
      });
      const state = [
        get("GSPEED"),
        get("GSPEED2"),
        get("WSPEED"),
        player[get("positionHorizontal")],
        player[get("positionVertical")],
        player[get("velocityHorizontal")],
        player[get("velocityVertical")],
        player[keys.sit],
        ...points.flat(),
      ];
      const bits = (value: number) => {
        if (typeof value !== "number") throw Error("Incomplete state");
        const view = new DataView(new ArrayBuffer(8));
        view.setFloat64(0, value);
        return view.getBigUint64(0).toString(16).padStart(16, "0");
      };
      const draws = Math.random.drain().map(({ value, stack }) => {
        const match = stack.match(/\/(scripts\/[^():]+\.js):(\d+):(\d+)/);
        if (!match) throw Error("Unknown draw origin " + stack);
        return { bits: bits(value), site: match.slice(1).join(":") };
      });
      return {
        counter,
        vehicle: player[keys.incar],
        elapsed: get("fps_delta"),
        rate: get("rate"),
        lite: get("lite"),
        grounded: player[keys.stand],
        values: state.map(bits),
        draws,
      };
    },
    { keys, atoms },
  );
}
const BOOT_CLOCK = 1800000006400;
const BOOT_DEADLINE_BITS = "427a3185c690906a";

/** A boot whose logic schedule differs from the pinned anchor. */
export class BootAnchorMismatch extends Error {}

function bits(value: number) {
  const view = new DataView(new ArrayBuffer(8));
  view.setFloat64(0, value);
  return view.getBigUint64(0).toString(16).padStart(16, "0");
}

/**
 * Read the logic schedule after start-up and refuse a boot whose anchor
 * differs. The game anchors its deadline grid at its first loop call and then
 * adds the rate interval to an epoch-sized double (main.js:62, 145–149), so the
 * exact deadline carries both the anchor and the rounding of every step. Host
 * load during page start can move the first call; such a boot would shift every
 * later dispatch against the oracle clock. Nothing has been recorded yet, so
 * the caller may start a fresh browser. A boot that opens a played save
 * runs at the save's frame rate and has its own anchor: the caller gives
 * its deadline bits.
 */
export async function checkBootAnchor(page: Page, deadlineBits = BOOT_DEADLINE_BITS) {
  const [clock, deadline] = await page.evaluate<[number, number]>(
    "[Date.now(), " + identifier("logicDeadline") + "]",
  );
  const anchor = { clock, deadline: bits(deadline) };
  if (clock !== BOOT_CLOCK || anchor.deadline !== deadlineBits)
    throw new BootAnchorMismatch("Boot anchor " + JSON.stringify(anchor));
  return anchor;
}

/**
 * Called after each grant of virtual time with its budget, policy and
 * frame control, before the frame `advance` begins: lobby.ts moves the
 * local private lobby server's clock to the page's (lobby-clock.ts) and
 * gives a second client the same grant.
 */
export const afterAdvance: Array<
  (budget: number, policy: "advance" | "pauseIfNetworkFetchesPending", controlFrames: boolean) => Promise<void>
> = [];

/**
 * Give virtual time a budget, then begin one frame when `controlFrames`.
 * `displayUpdates` draws that frame: with `noDisplayUpdates` the
 * compositor stops starting main frames once a page draws new content
 * (the main menu a played save opens: 10 animation frames asked for, 8
 * run, then none; target/pb2ml-v6), so the game loop, which runs in
 * animation frames (main.js:1278–1295), stops.
 */
export async function advance(
  session: CDPSession,
  budget: number,
  policy: "advance" | "pauseIfNetworkFetchesPending" = "advance",
  controlFrames = false,
  snapshots = false,
  displayUpdates = false,
) {
  let timeout = 60000;
  if (policy === "pauseIfNetworkFetchesPending" && budget === 5000)
    timeout = 120000;
  if (snapshots) timeout = 600000;
  const finished = new Promise<void>((resolve, reject) => {
    const timer = setTimeout(
      () =>
        reject(
          Error("Virtual time stalled in " + policy + " for " + budget + " ms"),
        ),
      timeout,
    );
    session.once("Emulation.virtualTimeBudgetExpired", () => {
      clearTimeout(timer);
      resolve();
    });
  });
  await session.send("Emulation.setVirtualTimePolicy", {
    policy,
    budget,
  });
  await finished;
  for (const hook of afterAdvance) await hook(budget, policy, controlFrames);
  if (controlFrames)
    await session.send("HeadlessExperimental.beginFrame", {
      noDisplayUpdates: !displayUpdates,
    });
}
