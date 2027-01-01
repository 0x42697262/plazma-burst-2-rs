import { boundary } from "#oracle/boundary";
import type { CDPSession, Page } from "playwright-core";
import { campaignHash } from "#oracle/cache";
import { held, transition } from "#oracle/input";
import { advance, readState } from "#oracle/sample";
import { build, digest } from "#oracle/source";
import { version } from "#oracle/browser";

type Snapshot = Awaited<ReturnType<typeof readState>>;
function expected(snapshot: Snapshot) {
  const { elapsed, draws, ...state } = snapshot;
  return {
    ...state,
    drawCount: draws.length,
    origins: draws.map((draw) => draw.site),
  };
}
export function checkStep(previous: number, current: number) {
  if (!Number.isInteger(current) || current !== previous + 1)
    throw Error("Tick discontinuity " + previous + " -> " + current);
}

/**
 * The tick of the jump_nan scene from which the left button stays held
 * at (540,275), the blade scenes' point: an unarmed player swings its
 * blade (frame2.js:35739–35901) after its NaN jump (maps/test/README.md).
 */
const JUMP_NAN_PRESS = 18;

export async function record(
  page: Page,
  session: CDPSession,
  count: number,
  rate: number,
  lite: boolean,
  scene: string,
  map?: { name: string; hash: string; campaign?: boolean; advanceDuringFetches?: boolean; allowLaterStart?: boolean },
  loaded?: Awaited<ReturnType<typeof boundary>>,
  snapshots?: { beforeTick?(index: number): Promise<void>; afterTick?(): Promise<void> },
) {
  await session.send("Emulation.setVirtualTimePolicy", { policy: "pause" });
  const first = await readState(page);
  if (first.rate !== rate || first.lite !== lite)
    throw Error("Wrong rate or quality");
  const mapHash = map?.hash ?? (await campaignHash(page));
  const initial = expected({ ...first, draws: [] });
  let start;
  if (map) {
    const world = await boundary(page, map.campaign);
    if (first.counter !== 1 && !map.allowLaterStart) throw Error("Missed first dispatch");
    if (world.counter !== first.counter) throw Error("Initial counter changed");
    start = {
      loaded,
      firstInput: {
        pointer: world.pointer.slice(0, 2),
        elapsed: first.elapsed,
      },
      world,
      drawCounter: first.draws.length,
      startup: first.draws,
    };
  }
  let active: string[] = [];
  const ticks = [];
  /** The clock when keys go down or up, before the tick `tick` runs. */
  const keyClocks: { tick: number; clock: number }[] = [];
  let previous = initial.counter;
  let pending: Snapshot["draws"] = [];
  let budget = 0;
  let settling = Boolean(
    map &&
    map.name !== "rebound" &&
    !["entry", "fall", "blade", "blade_quicksave", "drive_quicksave", "throw", "lobby_walk"].includes(scene) &&
    !initial.grounded,
  );
  let neutralTicks = 0;
  // PB2_END_AT_LEAVE=1 ends the scene at the tick after which the stage
  // has left the level (a trigger that loads the next map restarts the
  // level within its tick, frame2.js:20079 and 42163): that tick's samples
  // are kept, its state is not read (the tick counter lives only in play).
  const endsAtLeave = process.env.PB2_END_AT_LEAVE === "1";
  let leftPlay = false;
  // blade_quicksave is blade's button with F5 and F9 (input.ts).
  const isBlade = scene === "blade" || scene === "blade_quicksave";
  const policy = map && !map.advanceDuringFetches ? "pauseIfNetworkFetchesPending" : "advance";
  for (let poll = 0; ticks.length - neutralTicks < count; poll++) {
    if (poll > count * 100) throw Error("Clock stalled at tick " + ticks.length + " of the scene " + (ticks.length - neutralTicks));
    if (budget === 0) await snapshots?.beforeTick?.(ticks.length);
    let keys: string[] = [];
    if (!settling) keys = held(scene, ticks.length - neutralTicks, count);
    const changes = keys.length !== active.length || keys.some((key) => !active.includes(key));
    if (budget === 0 && changes) keyClocks.push({ tick: ticks.length, clock: await page.evaluate(() => Date.now()) });
    if (budget === 0) await transition(session, active, keys);
    active = keys;
    const tap = scene === "tap" && keys.includes("W");
    if (tap && budget === 0) {
      active = keys.filter((key) => key !== "W");
      await transition(session, keys, active);
    }
    let interval = [0, 6, 3, 1][rate];
    if (map) interval = Math.ceil(1000 / [0, 20, 30, 60][rate]);
    if (scene === "clock") {
      const index = ticks.length - neutralTicks;
      if (index === 4) interval = 250;
      if (index >= 10 && index < 37) interval = 1;
    }
    const pressing =
      (isBlade && ticks.length >= 5 && ticks.length < 24) ||
      (scene === "jump_nan" && ticks.length >= JUMP_NAN_PRESS);
    const toggles =
      (isBlade && (ticks.length === 5 || ticks.length === 24)) ||
      (scene === "jump_nan" && ticks.length === JUMP_NAN_PRESS);
    let button;
    if (budget === 0 && toggles) {
      let type: "mousePressed" | "mouseReleased" = "mouseReleased";
      if (pressing) type = "mousePressed";
      button = session.send("Input.dispatchMouseEvent", {
        type,
        x: 540,
        y: 275,
        button: "left",
        clickCount: 1,
      });
    }
    const corner = map?.name === "pointer" && ticks.length >= 2;
    const move =
      corner &&
      session.send("Input.dispatchMouseEvent", {
        type: "mouseMoved",
        x: 0,
        y: 0,
      });
    await advance(session, interval, policy, Boolean(map), Boolean(snapshots));
    if (endsAtLeave && (await page.evaluate(() => currentLabel)) !== "gaming") {
      await snapshots?.afterTick?.();
      leftPlay = true;
      break;
    }
    if (move) await move;
    if (button) await button;
    budget += interval;
    const next = await readState(page);
    pending.push(...next.draws);
    if (next.counter === previous) continue;
    checkStep(previous, next.counter);
    await snapshots?.afterTick?.();
    const input = {
      budget,
      elapsed: next.elapsed,
      keys,
      draws: pending.map((draw) => draw.bits),
    };
    if (isBlade || scene === "jump_nan")
      Object.assign(input, { primary: pressing });
    if (tap) Object.assign(input, { released: ["W"] });
    const state = expected({ ...next, draws: pending });
    let world;
    if (map) {
      world = await boundary(page, map.campaign);
      if (scene === "slow" || scene === "clock")
        Object.assign(world, {
          shift: await page.evaluate(() => ({
            active: $1НeOO,
            energy: $еO1Оl,
            ability: CAMPAIGN_ABILITY,
            latch: $eO1Мс,
          })),
        });
      if (world.counter !== next.counter)
        throw Error("Boundary counter changed");
    }
    ticks.push({
      input: {
        ...input,
        pointer: corner
          ? await page.evaluate(() =>
              [mouseX, mouseY].map((value) => {
                const view = new DataView(new ArrayBuffer(8));
                view.setFloat64(0, value);
                return view.getBigUint64(0).toString(16).padStart(16, "0");
              }),
            )
          : world?.pointer.slice(0, 2),
      },
      expected: { ...state, world },
    });
    if (settling) {
      neutralTicks++;
      if (neutralTicks > 180) throw Error("Player never landed");
      settling = !next.grounded;
    }
    previous = next.counter;
    pending = [];
    budget = 0;
  }
  return {
    schema: start ? 2 : 1,
    start,
    build,
    browser: version,
    scene: (map?.name ?? "c0a") + "-" + scene,
    mapHash,
    initial,
    count: ticks.length,
    neutralTicks: map && neutralTicks,
    ...(leftPlay ? { leftPlay } : {}),
    keyClocks,
    ticks,
  };
}

/** Keep draw order, counts, input timing and state. Ignore only returned random bits. */
export function projection(trace: Awaited<ReturnType<typeof record>>) {
  const normalized = structuredClone(trace);
  let counter = normalized.initial.counter;
  let draws = 0;
  if (normalized.schema === 2) {
    if (
      !normalized.start ||
      normalized.start.drawCounter !== normalized.start.startup.length
    )
      throw Error("Invalid starting draw count");
    const { loaded, world, drawCounter } = normalized.start;
    if (
      loaded?.counter !== 0 ||
      !Number.isSafeInteger(loaded.drawCounter) ||
      loaded.drawCounter < 0 ||
      loaded.drawCounter > drawCounter ||
      world.counter !== counter ||
      world.drawCounter !== drawCounter
    )
      throw Error("Inconsistent load boundary");
    draws = drawCounter;
    for (const draw of normalized.start.startup) draw.bits = "";
  } else if (normalized.schema !== 1) throw Error("Unsupported trace schema");
  for (const tick of normalized.ticks) {
    if (normalized.schema === 2 && !tick.expected.world)
      throw Error("Missing boundary");
    if (
      tick.input.draws.length !== tick.expected.drawCount ||
      tick.expected.origins.length !== tick.expected.drawCount
    )
      throw Error("Inconsistent draw count");
    if (normalized.schema === 2) {
      const world = tick.expected.world;
      checkStep(counter, world.counter);
      counter = world.counter;
      draws += tick.expected.drawCount;
      if (draws !== world.drawCounter || tick.expected.counter !== counter)
        throw Error("Inconsistent dispatch boundary");
    }
    tick.input.draws = [];
  }
  return {
    initial: digest(
      Buffer.from(JSON.stringify([normalized.initial, normalized.start])),
    ),
    projectedTrace: digest(Buffer.from(JSON.stringify(normalized))),
  };
}
