/**
 * What the oracle needs to replay a `.pb2ml` recording (recording.ts) and
 * how it compares the result: the checks that reject a recording, the
 * per-frame plan (clock reads, random calls, the local player's keys and
 * aim, every recorded slot's state), and the comparison of the oracle's
 * characters with the recorded ones, field by field in the recording's
 * own units.
 */
import {
  EVENT_TAG,
  FIELD,
  FRAME_FLAG,
  PREAMBLE_FRAME,
  ROLE,
  STOCK,
  hasBit,
  type Frame,
  type Recording,
  type Sample,
  type StreamEntry,
} from "#oracle/recording";

/** The FPS settings the game offers (the frame's `fps` field). */
export const FRAME_RATES = [20, 30, 60];
/** Console commands that only print, and the recorder's own: a recording may hold them. */
export const READ_ONLY_COMMANDS = ["movelog", "help", "pos"];
const POSITION_SCALE = 8;
const VELOCITY_SCALE = 100;
const CONTROL_SCALE = 100;
const CROUCH_SCALE = 100;
const HP_PERCENT = 100;
const I16 = [-0x8000, 0x7fff];
const I32 = [-0x80000000, 0x7fffffff];
const U8 = [0, 0xff];
const CROUCHING_FROM = 0.5;

const commandName = (line: string) => line.trim().split(/\s+/u)[0]?.toLowerCase() ?? "";

/** Every console command line of the recording, with its frame. */
export function commandsOf(recording: Recording) {
  const lines: { frame: number; line: string }[] = [];
  for (const event of recording.events)
    if (event.tag === EVENT_TAG.command) lines.push({ frame: event.frame, line: event.label ?? "" });
  for (const stream of recording.streams)
    for (const entry of stream.entries)
      if (entry.kind === "command") lines.push({ frame: stream.frame, line: entry.text });
  return lines;
}

/**
 * Why the oracle cannot replay this recording; empty when it can. `build`
 * is the game build the oracle serves.
 */
export function rejectionsOf(recording: Recording, build: string): string[] {
  const reasons: string[] = [];
  const header = recording.header;
  const replay = recording.replay;
  if (!header) return ["No HEADER chunk"];
  if (!replay) return ["Not a replay recording: no REPLAY chunk"];
  if (header.gameBuild !== build)
    reasons.push("Recorded on game build " + header.gameBuild + "; the oracle serves " + build);
  if (hasBit(replay.stock, STOCK.hooks)) reasons.push("Hooks were on: a hook may change the game's scripts");
  if (hasBit(replay.stock, STOCK.mods)) reasons.push("Mods were on: a mod may replace the game's files");
  if (hasBit(replay.stock, STOCK.settings))
    reasons.push("Console settings differ from their defaults: " + (replay.settings || "(not listed)"));
  for (const { frame, line } of commandsOf(recording))
    if (!READ_ONLY_COMMANDS.includes(commandName(line)))
      reasons.push("Command at frame " + frame + " may change the game: " + line);
  if (!replay.complete || replay.randomCallsBefore !== 0)
    reasons.push("The stream does not start at page load (its start was dropped)");
  if (recording.streams.some((stream) => stream.restart)) reasons.push("The stream lost entries (a restart chunk)");
  if (header.role !== ROLE.singleplayer)
    reasons.push("Role " + header.role + ": replaying received messages (multiplayer) is not supported yet");
  if (header.localSlot < 0) reasons.push("No local character");
  const frames = recording.frames;
  if (frames.length === 0) reasons.push("No FRAME chunk");
  for (let index = 1; index < frames.length; index++) {
    const previous = frames[index - 1];
    const current = frames[index];
    if (current.frame !== previous.frame + 1)
      reasons.push("Gap: frames " + (previous.frame + 1) + " to " + (current.frame - 1) + " are not in the file");
    if (current.fps !== previous.fps || current.flags !== previous.flags)
      reasons.push("FPS or physics quality changed at frame " + current.frame);
  }
  const first = frames[0];
  if (first && !FRAME_RATES.includes(first.fps)) reasons.push("Unknown FPS " + first.fps);
  if (recording.events.some((event) => event.tag === EVENT_TAG.roundRestart))
    reasons.push("The level restarted during the recording");
  const end = recording.events.some((event) => event.tag === EVENT_TAG.end);
  if (!end || recording.truncated) reasons.push("The recording was cut short (no end event)");
  return reasons;
}

/** One recorded frame as the replay drives it. */
export type PlannedFrame = {
  frame: number;
  /** The stream entries since the previous frame, in order. */
  entries: StreamEntry[];
  /** The game's own random calls in `entries`. */
  gameRandoms: number;
  /** The recorder's random calls in `entries`, which move the sequence on. */
  toolRandoms: number;
  /** Every recorded slot's state at the frame. */
  slots: Map<number, Sample>;
};

export type ReplayPlan = {
  seed: number;
  firstRandoms: number[];
  build: string;
  mapId: string;
  localSlot: number;
  fps: number;
  lowPhysics: boolean;
  /** Entries from page load to the start of the recording. */
  preamble: StreamEntry[];
  /** Random calls from page load to the first frame, game and recorder. */
  randomsBeforeFirstFrame: number;
  frames: PlannedFrame[];
};

const randomsIn = (entries: StreamEntry[], kind: "random" | "toolRandom") =>
  entries.reduce((total, entry) => (entry.kind === kind ? total + entry.count : total), 0);

/** The plan of a recording `rejectionsOf` accepts. */
export function replayPlan(recording: Recording): ReplayPlan {
  const header = recording.header;
  const replay = recording.replay;
  const first: Frame | undefined = recording.frames[0];
  if (!header || !replay || !first) throw Error("Not a replayable recording");
  const preamble: StreamEntry[] = [];
  const byFrame = new Map<number, StreamEntry[]>();
  for (const stream of recording.streams) {
    if (stream.frame === PREAMBLE_FRAME || stream.frame < first.frame) {
      preamble.push(...stream.entries);
      continue;
    }
    const entries = byFrame.get(stream.frame) ?? [];
    entries.push(...stream.entries);
    byFrame.set(stream.frame, entries);
  }
  const frames = recording.frames.map((frame) => {
    const entries = byFrame.get(frame.frame) ?? [];
    return {
      frame: frame.frame,
      entries,
      gameRandoms: randomsIn(entries, "random"),
      toolRandoms: randomsIn(entries, "toolRandom"),
      slots: frame.slots,
    };
  });
  const firstEntries = frames[0]?.entries ?? [];
  return {
    seed: replay.seed,
    firstRandoms: replay.firstRandoms,
    build: header.gameBuild,
    mapId: header.mapId,
    localSlot: header.localSlot,
    fps: first.fps,
    lowPhysics: hasBit(first.flags, FRAME_FLAG.lowPhysics),
    preamble,
    randomsBeforeFirstFrame:
      replay.randomCallsBefore +
      randomsIn(preamble, "random") +
      randomsIn(preamble, "toolRandom") +
      randomsIn(firstEntries, "random") +
      randomsIn(firstEntries, "toolRandom"),
    frames,
  };
}

/** A character as the oracle reads it from the page, in game units. */
export type CharacterReading = {
  slot: number;
  horizontal: number;
  vertical: number;
  velocityHorizontal: number;
  velocityVertical: number;
  aimHorizontal: number;
  aimVertical: number;
  moveHorizontal: number;
  moveVertical: number;
  firing: boolean;
  limp: boolean;
  dead: boolean;
  dying: boolean;
  onGround: boolean;
  crouch: number;
  vehicle: number;
  hp: number;
  maxHp: number;
  stability: number;
};

const clamp = (value: number, [low, high]: number[]) => {
  if (!Number.isFinite(value)) return 0;
  return Math.min(high, Math.max(low, Math.round(value)));
};
const flag = (isOn: boolean, bit: number) => {
  if (isOn) return 1 << bit;
  return 0;
};

/** A reading in the recording's units, as the recorder writes it. The gun is left out. */
export function sampleOf(reading: CharacterReading): Omit<Sample, "gun"> {
  const isDead = reading.dead || !(reading.hp > 0);
  let hp = 0;
  if (reading.maxHp > 0) hp = clamp((reading.hp / reading.maxHp) * HP_PERCENT, U8);
  return {
    horizontal: clamp(reading.horizontal * POSITION_SCALE, I32),
    vertical: clamp(reading.vertical * POSITION_SCALE, I32),
    velocityHorizontal: clamp(reading.velocityHorizontal * VELOCITY_SCALE, I16),
    velocityVertical: clamp(reading.velocityVertical * VELOCITY_SCALE, I16),
    aimHorizontal: clamp(reading.aimHorizontal - reading.horizontal, I16),
    aimVertical: clamp(reading.aimVertical - reading.vertical, I16),
    keys:
      flag(reading.moveHorizontal < 0, 0) |
      flag(reading.moveHorizontal > 0, 1) |
      flag(reading.moveVertical < 0, 2) |
      flag(reading.moveVertical > 0, 3) |
      flag(reading.firing, 4) |
      flag(reading.limp, 5),
    state:
      flag(isDead, 0) |
      flag(reading.dying, 1) |
      flag(reading.onGround, 2) |
      flag(reading.crouch > CROUCHING_FROM, 3) |
      flag(reading.vehicle !== -1, 4),
    hp,
    control: clamp(reading.stability * CONTROL_SCALE, I16),
    crouch: clamp(reading.crouch * CROUCH_SCALE, U8),
  };
}

/** The fields compared, positions first; each needs its present-field bit. */
const COMPARED: { field: keyof Omit<Sample, "gun">; bit: number }[] = [
  { field: "horizontal", bit: FIELD.position },
  { field: "vertical", bit: FIELD.position },
  { field: "velocityHorizontal", bit: FIELD.velocity },
  { field: "velocityVertical", bit: FIELD.velocity },
  { field: "state", bit: FIELD.state },
  { field: "hp", bit: FIELD.hp },
  { field: "control", bit: FIELD.control },
  { field: "crouch", bit: FIELD.crouch },
];

export type Divergence = {
  frame: number;
  slot: number;
  field: string;
  expected: number | null;
  actual: number | null;
};

/**
 * The first field of a recorded slot that differs from the oracle's
 * reading at `frame`, or `null`. Fields the recording never wrote, or
 * whose present-field bit is 0, are skipped. A recorded slot the oracle
 * has no character for diverges on the field `slot`.
 */
export function divergenceAt(
  planned: PlannedFrame,
  readings: CharacterReading[],
  presentFields: number,
): Divergence | null {
  for (const [slot, expected] of [...planned.slots].sort(([left], [right]) => left - right)) {
    const reading = readings.find((candidate) => candidate.slot === slot);
    if (!reading) return { frame: planned.frame, slot, field: "slot", expected: slot, actual: null };
    const actual = sampleOf(reading);
    for (const { field, bit } of COMPARED) {
      if (!hasBit(presentFields, bit)) continue;
      const recorded = expected[field];
      if (recorded === null) continue;
      if (recorded !== actual[field])
        return { frame: planned.frame, slot, field, expected: recorded, actual: actual[field] };
    }
  }
  return null;
}

/** The keys a recorded local sample holds, as the observer's key names. */
export function heldKeys(sample: Sample) {
  const keys = sample.keys ?? 0;
  const held: string[] = [];
  if (hasBit(keys, 0)) held.push("A");
  if (hasBit(keys, 1)) held.push("D");
  if (hasBit(keys, 2)) held.push("W");
  if (hasBit(keys, 3)) held.push("S");
  if (hasBit(keys, 5)) held.push("X");
  return { keys: held, firing: hasBit(keys, 4) };
}
