import type { CDPSession, Page } from "playwright-core";
import { readFileSync } from "node:fs";
import { identifier } from "#oracle/names";
import { transition } from "#oracle/input";
import {
  EVENT_TAG,
  FIELD,
  ROLE,
  emptySample,
  type RecordingParts,
  type StreamEntry,
  type WrittenFrame,
} from "#oracle/recording";
import {
  divergenceAt,
  heldKeys,
  sampleOf,
  type CharacterReading,
  type Divergence,
  type ReplayPlan,
} from "#oracle/recording-check";

/**
 * Recording the oracle's own run as a `.pb2ml` file (`recordingHooks`) and
 * driving a recording frame by frame (`replayFrames`). Both read the
 * characters through `readCharacters`, in the recording's units
 * (recording-check.ts `sampleOf`).
 */

/** The Rust names of the character properties read, from names/map.jsonl. */
const PROPERTIES = ["io", "hea", "hmax", "dead", "dying", "stability", "tarx", "tary", "tox", "toy", "sit", "stand", "incar"];

function propertyIdentifiers() {
  const rows = readFileSync("names/map.jsonl", "utf8")
    .trim()
    .split("\n")
    .map((line) => JSON.parse(line) as { kind: string; obfuscated: string; rust: string });
  const found: Record<string, string> = {};
  for (const name of PROPERTIES) {
    const row = rows.find((candidate) => candidate.kind === "property" && candidate.rust === name);
    if (!row) throw Error("No property " + name + " in names/map.jsonl");
    found[name] = row.obfuscated;
  }
  return found;
}

/** Every character with `io`, by slot, and the local slot. */
export async function readCharacters(page: Page): Promise<{ local: number; readings: CharacterReading[] }> {
  const names = {
    ...propertyIdentifiers(),
    mens: identifier("mens"),
    local: identifier("MP_myid"),
    total: identifier("playerstotal"),
    horizontal: identifier("positionHorizontal"),
    vertical: identifier("positionVertical"),
    keyLeft: identifier("key_left"),
    keyRight: identifier("key_right"),
    keyUp: identifier("key_up"),
    keyDown: identifier("key_down"),
  };
  return page.evaluate((names) => {
    const global = globalThis as unknown as Record<string, unknown>;
    const key = (name: string) => {
      const token = names[name as keyof typeof names];
      const value = global[token];
      if (typeof value === "string") return value;
      return token;
    };
    const list = global[names.mens] as Record<string, unknown>[];
    const local = global[names.local] as number;
    const total = global[names.total] as number;
    const readings = [];
    for (let slot = 0; slot < total; slot++) {
      const character = list[slot];
      if (!character || !character[key("io")]) continue;
      const number = (name: string) => character[key(name)] as number;
      const isLocal = slot === local;
      let moveHorizontal = 0;
      let moveVertical = 0;
      if (isLocal) {
        moveHorizontal = Number(Boolean(global[names.keyRight])) - Number(Boolean(global[names.keyLeft]));
        moveVertical = Number(Boolean(global[names.keyDown])) - Number(Boolean(global[names.keyUp]));
      }
      readings.push({
        slot,
        horizontal: number("horizontal"),
        vertical: number("vertical"),
        velocityHorizontal: number("tox"),
        velocityVertical: number("toy"),
        aimHorizontal: number("tarx"),
        aimVertical: number("tary"),
        moveHorizontal,
        moveVertical,
        firing: false,
        limp: false,
        dead: character[key("dead")] === true,
        dying: character[key("dying")] === true,
        onGround: character[key("stand")] === true,
        crouch: number("sit"),
        vehicle: number("incar"),
        hp: number("hea"),
        maxHp: number("hmax"),
        stability: number("stability"),
      });
    }
    return { local, readings };
  }, names);
}

/** The record fields the oracle writes: every field but the gun. */
export const ORACLE_PRESENT_FIELDS =
  (1 << FIELD.position) |
  (1 << FIELD.delta) |
  (1 << FIELD.velocity) |
  (1 << FIELD.aim) |
  (1 << FIELD.keys) |
  (1 << FIELD.state) |
  (1 << FIELD.hp) |
  (1 << FIELD.control) |
  (1 << FIELD.crouch);
const RECORDED_MASK = ORACLE_PRESENT_FIELDS & ~(1 << FIELD.delta);

function pageStream(cut: [number, number][]): StreamEntry[] {
  return cut.map(([kind, value]) => {
    if (kind === 0) return { kind: "date", value };
    if (kind === 1) return { kind: "performance", value };
    if (kind === 2) return { kind: "random", count: value };
    return { kind: "toolRandom", count: value };
  });
}

/**
 * Hooks for `record` (trace.ts) that write the run as a recording: the
 * stream from page load to the first frame, then one FRAME with every
 * character as a full record and the stream since the last one, after
 * each tick.
 */
export function recordingHooks(page: Page, options: { build: string; mapId: string; seed: number; rate: number; lowPhysics: boolean }) {
  const parts: RecordingParts = {
    header: {
      gameBuild: options.build,
      mapId: options.mapId,
      matchId: "",
      role: ROLE.singleplayer,
      ranked: false,
      startTime: 0,
      localSlot: -1,
      filter: "all",
      presentFields: ORACLE_PRESENT_FIELDS,
    },
    chunks: [],
  };
  let frame = 0;
  const cut = () => page.evaluate(() => (Date.now as unknown as { tap: { cut(): [number, number][] } }).tap.cut());
  const writeFrame = async (number: number) => {
    const { local, readings } = await readCharacters(page);
    parts.header.localSlot = local;
    const written: WrittenFrame = {
      frame: number,
      time: 0,
      step: 0,
      fps: options.rate,
      flags: Number(options.lowPhysics),
      records: readings.map((reading) => ({
        slot: reading.slot,
        mask: RECORDED_MASK,
        sample: { ...emptySample(), ...sampleOf(reading), gun: null },
      })),
    };
    if (number === 0)
      for (const reading of readings)
        parts.chunks.push({ kind: "player", slot: reading.slot, loginHash: new Uint8Array(8), team: 0, isLocal: reading.slot === local });
    parts.chunks.push({ kind: "frame", frame: written });
  };
  return {
    async beforeTick(index: number) {
      if (index !== 0 || frame !== 0) return;
      parts.chunks.push({ kind: "stream", frame: 0xffffffff, restart: false, entries: pageStream(await cut()) });
      await writeFrame(0);
    },
    async afterTick() {
      frame++;
      parts.chunks.push({ kind: "stream", frame, restart: false, entries: pageStream(await cut()) });
      await writeFrame(frame);
    },
    async finish() {
      const firstRandoms = await page.evaluate(() =>
        (Date.now as unknown as { tap: { firstRandoms(): number[] } }).tap.firstRandoms(),
      );
      parts.replay = { seed: options.seed, firstRandoms, randomCallsBefore: 0, complete: true, stock: 0, settings: "" };
      parts.chunks.push({ kind: "event", event: { frame, tag: EVENT_TAG.end } });
      return parts;
    },
  };
}

type ReplayStatus = {
  cursor: number;
  served: number;
  total: number;
  mismatch: { entry: number; expected: string; read: string } | null;
  firstRandoms: number[];
};

const replayStatus = (page: Page) =>
  page.evaluate(() => {
    const control = (Date.now as unknown as { replay: { status(): object; firstRandoms(): number[] } }).replay;
    return { ...control.status(), firstRandoms: control.firstRandoms() } as ReplayStatus;
  });

export type ReplayResult = {
  frames: number;
  firstRandomsMatch: boolean;
  divergence: Divergence | null;
  streamMismatch: (ReplayStatus["mismatch"] & { frame: number }) | null;
  dispatchError: string | null;
  /** Recorded stream entries the page never read. */
  unread: number;
};

/** Thrown by the replay hooks to end `record` at the first difference. */
export class ReplayStop extends Error {}

/**
 * Hooks for `record` (trace.ts) that drive a recording: `start` checks the
 * first 20 random values against the seed's and the first frame; before
 * each tick the local player's recorded keys of the next frame are held
 * (and the left button while it fired); after each tick the stream must
 * hold every read so far and every recorded slot must match. The first
 * difference throws [`ReplayStop`]; `result` then says where.
 */
export function replayHooks(
  page: Page,
  session: CDPSession,
  plan: ReplayPlan,
  presentFields: number,
  snapshots?: { beforeTick?(index: number): Promise<void>; afterTick?(): Promise<void> },
) {
  const result: ReplayResult = {
    frames: 0,
    firstRandomsMatch: false,
    divergence: null,
    streamMismatch: null,
    dispatchError: null,
    unread: 0,
  };
  let held: string[] = [];
  let firing = false;
  let tick = 0;
  const checkStream = async (frame: number) => {
    const status = await replayStatus(page);
    if (status.mismatch) {
      result.streamMismatch = { ...status.mismatch, frame };
      throw new ReplayStop("Stream");
    }
    result.unread = status.total - status.cursor;
  };
  const compare = async (index: number) => {
    const planned = plan.frames[index];
    if (!planned) throw new ReplayStop("No frame " + index);
    await checkStream(planned.frame);
    result.divergence = divergenceAt(planned, (await readCharacters(page)).readings, presentFields);
    if (result.divergence) throw new ReplayStop("Divergence");
  };
  return {
    result,
    async start() {
      const status = await replayStatus(page);
      const length = Math.min(status.firstRandoms.length, plan.firstRandoms.length);
      result.firstRandomsMatch =
        length > 0 && status.firstRandoms.slice(0, length).every((value, index) => Object.is(value, plan.firstRandoms[index]));
      if (!result.firstRandomsMatch) throw new ReplayStop("Seed");
      await compare(0);
    },
    async beforeTick(index: number) {
      await snapshots?.beforeTick?.(index);
      const next = heldKeys(plan.frames[index + 1]?.slots.get(plan.localSlot) ?? emptySample());
      await transition(session, held, next.keys);
      held = next.keys;
      if (next.firing !== firing) {
        let type: "mousePressed" | "mouseReleased" = "mouseReleased";
        if (next.firing) type = "mousePressed";
        await session.send("Input.dispatchMouseEvent", { type, x: 400, y: 300, button: "left", clickCount: 1 });
        firing = next.firing;
      }
    },
    async afterTick() {
      await snapshots?.afterTick?.();
      tick++;
      await compare(tick);
      result.frames++;
    },
  };
}
