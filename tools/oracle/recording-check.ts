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
  KEY,
  NO_GUN,
  PREAMBLE_FRAME,
  PRESENT,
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

/** What the caller states about the recording that the file does not say. */
export type ReplayAllowances = {
  /**
   * The console settings are inert: every feature that reads them was
   * off. The recorder app applies a console setting only through the frame
   * hooks, overrides, ticks and start of its feature, and registers those
   * only for features that are on when the page loads; its kernel reads
   * settings only to print them, for its own hotkeys and for its pager. A
   * setting changed by a command would leave the command in the stream.
   */
  settingsInert?: boolean;
  /**
   * Replay from the last level restart instead of the first frame: a
   * restart starts the level again, as the oracle's own menu path does.
   */
  fromRestart?: boolean;
};

/** The frame a replay starts at: the first frame, or with `fromRestart` the last restart. */
export function startFrameOf(recording: Recording, allowances: ReplayAllowances = {}) {
  const first = recording.frames[0]?.frame ?? 0;
  if (!allowances.fromRestart) return first;
  const restarts = recording.events.filter((event) => event.tag === EVENT_TAG.roundRestart);
  return restarts.at(-1)?.frame ?? first;
}

/** The console settings a recording lists, by key. */
export const settingKeysOf = (recording: Recording) =>
  (recording.replay?.settings ?? "")
    .split("; ")
    .map((pair) => pair.split("=")[0] ?? "")
    .filter((key) => key !== "");

/**
 * Why the oracle cannot replay this recording; empty when it can. `build`
 * is the game build the oracle serves. A gap is accepted: the recorder
 * counts every dispatch and writes its stream chunk whether the level runs
 * or not, and writes no FRAME while the game is paused (`system_non_stop`
 * false), so a gap with no restart chunk is a pause whose stream is whole.
 */
export function rejectionsOf(recording: Recording, build: string, allowances: ReplayAllowances = {}): string[] {
  const reasons: string[] = [];
  const header = recording.header;
  const replay = recording.replay;
  if (!header) return ["No HEADER chunk"];
  if (!replay) return ["Not a replay recording: no REPLAY chunk"];
  if (header.gameBuild !== build)
    reasons.push("Recorded on game build " + header.gameBuild + "; the oracle serves " + build);
  if (hasBit(replay.stock, STOCK.hooks)) reasons.push("Hooks were on: a hook may change the game's scripts");
  if (hasBit(replay.stock, STOCK.mods)) reasons.push("Mods were on: a mod may replace the game's files");
  if (hasBit(replay.stock, STOCK.settings) && !allowances.settingsInert)
    reasons.push(
      "Console settings differ from their defaults: " +
        (settingKeysOf(recording).join(", ") || "(not listed)") +
        ". They change the game only through features that were on; pass --settings-inert if every feature that reads them was off",
    );
  for (const { frame, line } of commandsOf(recording))
    if (!READ_ONLY_COMMANDS.includes(commandName(line)))
      reasons.push("Command at frame " + frame + " may change the game: " + line);
  if (!replay.complete || replay.randomCallsBefore !== 0)
    reasons.push("The stream does not start at page load (its start was dropped)");
  if (recording.streams.some((stream) => stream.restart)) reasons.push("The stream lost entries (a restart chunk)");
  if (header.role !== ROLE.singleplayer)
    reasons.push("Role " + header.role + ": replaying received messages (multiplayer) is not supported yet");
  if (header.localSlot < 0) reasons.push("No local character");
  const start = startFrameOf(recording, allowances);
  const frames = recording.frames.filter((frame) => frame.frame >= start);
  if (frames.length === 0) reasons.push("No FRAME chunk");
  if (allowances.fromRestart && !recording.events.some((event) => event.tag === EVENT_TAG.roundRestart))
    reasons.push("--from-restart: the level never restarted");
  const restarted = recording.events.some((event) => event.tag === EVENT_TAG.roundRestart && event.frame === start);
  const startReads = recording.streams
    .filter((stream) => stream.frame === start && !stream.afterSample)
    .flatMap((stream) => stream.entries)
    .filter(isPageRead).length;
  if (frames.length && !restarted && startReads > 0)
    reasons.push(
      "The recording started in the middle of a level: its first frame's stream holds " + startReads +
        " reads, so it was opened between dispatches by a command, not by an armed recorder at the level's first frame." +
        " Arm it before entering the level (movelog start --replay --keep)",
    );
  for (let index = 1; index < frames.length; index++) {
    const previous = frames[index - 1];
    const current = frames[index];
    if (current.fps !== previous.fps || current.flags !== previous.flags)
      reasons.push("FPS or physics quality changed at frame " + current.frame);
  }
  const first = frames[0];
  if (first && !FRAME_RATES.includes(first.fps)) reasons.push("Unknown FPS " + first.fps);
  const laterRestart = recording.events.find((event) => event.tag === EVENT_TAG.roundRestart && event.frame > start);
  if (laterRestart)
    reasons.push("The level restarted at frame " + laterRestart.frame + " (--from-restart replays from the last restart)");
  const end = recording.events.some((event) => event.tag === EVENT_TAG.end);
  if (!end || recording.truncated) reasons.push("The recording was cut short (no end event)");
  return reasons;
}

/** One recorded frame as the replay drives it. */
export type PlannedFrame = {
  frame: number;
  /**
   * The stream entries since the previous frame's sample, in order: the
   * rest of the previous dispatch (its tick), the reads between dispatches,
   * then this dispatch up to the recorder's ENTER_FRAME listener.
   */
  entries: StreamEntry[];
  /** The game's own random calls in `entries`. */
  gameRandoms: number;
  /** The recorder's random calls in `entries`, which move the sequence on. */
  toolRandoms: number;
  /** Random calls from page load to the end of `entries`, game and recorder. */
  randomsAtEnd: number;
  /** The recorder's random calls after the last page read of `entries`. */
  trailingToolRandoms: number;
  /** The last `Date.now` value of the stream up to the end of `entries`. */
  lastDate: number;
  /** The last `performance.now` value up to the end of `entries`, or null before the first. */
  lastPerformance: number | null;
  /** The local bodies' physics step × 1000 (`GSPEED2`). */
  step: number;
  /** False for a frame of a pause: its stream is there, its FRAME is not. */
  written: boolean;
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
  /** The recording's gun model names, by STRING index. */
  strings: string[];
  /** Entries from page load to the start of the recording. */
  preamble: StreamEntry[];
  /** Random calls from page load to the first frame's sample, game and recorder. */
  randomsBeforeFirstFrame: number;
  /** The last `Date.now` value before the first frame's sample. */
  dateBeforeFirstFrame: number;
  frames: PlannedFrame[];
};

const randomsIn = (entries: StreamEntry[], kind: "random" | "toolRandom") =>
  entries.reduce((total, entry) => (entry.kind === kind ? total + entry.count : total), 0);

const isPageRead = (entry: StreamEntry) =>
  entry.kind === "date" || entry.kind === "performance" || entry.kind === "random";

function trailingToolRandomsOf(entries: StreamEntry[]) {
  let total = 0;
  for (let index = entries.length - 1; index >= 0; index--) {
    const entry = entries[index];
    if (!entry || isPageRead(entry)) break;
    if (entry.kind === "toolRandom") total += entry.count;
  }
  return total;
}

/** The plan of a recording `rejectionsOf` accepts. */
export function replayPlan(recording: Recording, allowances: ReplayAllowances = {}): ReplayPlan {
  const header = recording.header;
  const replay = recording.replay;
  const start = startFrameOf(recording, allowances);
  const first: Frame | undefined = recording.frames.find((frame) => frame.frame >= start);
  if (!header || !replay || !first) throw Error("Not a replayable recording");
  const preamble: StreamEntry[] = [];
  const byFrame = new Map<number, StreamEntry[]>();
  for (const stream of recording.streams) {
    if (stream.afterSample) continue;
    if (stream.frame === PREAMBLE_FRAME || stream.frame < first.frame) {
      for (const entry of stream.entries) preamble.push(entry);
      continue;
    }
    const entries = byFrame.get(stream.frame) ?? [];
    for (const entry of stream.entries) entries.push(entry);
    byFrame.set(stream.frame, entries);
  }
  let randoms = replay.randomCallsBefore + randomsIn(preamble, "random") + randomsIn(preamble, "toolRandom");
  let lastDate = 0;
  let lastPerformance: number | null = null;
  const follow = (entries: StreamEntry[]) => {
    for (const entry of entries) {
      if (entry.kind === "date") lastDate = entry.value;
      else if (entry.kind === "performance") lastPerformance = entry.value;
    }
  };
  follow(preamble);
  const last = recording.frames.at(-1) ?? first;
  const written = new Map(recording.frames.filter((frame) => frame.frame >= first.frame).map((frame) => [frame.frame, frame]));
  const numbers = Array.from({ length: last.frame - first.frame + 1 }, (_, offset) => first.frame + offset);
  const frames = numbers.map((number) => {
    const frame = written.get(number);
    const entries = byFrame.get(number) ?? [];
    const gameRandoms = randomsIn(entries, "random");
    const toolRandoms = randomsIn(entries, "toolRandom");
    randoms += gameRandoms + toolRandoms;
    follow(entries);
    return {
      frame: number,
      entries,
      gameRandoms,
      toolRandoms,
      randomsAtEnd: randoms,
      trailingToolRandoms: trailingToolRandomsOf(entries),
      lastDate,
      lastPerformance,
      step: frame?.step ?? 0,
      written: frame !== undefined,
      slots: frame?.slots ?? new Map<number, Sample>(),
    };
  });
  const firstPlanned = frames[0];
  return {
    seed: replay.seed,
    firstRandoms: replay.firstRandoms,
    build: header.gameBuild,
    mapId: header.mapId,
    localSlot: header.localSlot,
    fps: first.fps,
    lowPhysics: hasBit(first.flags, FRAME_FLAG.lowPhysics),
    strings: recording.strings,
    preamble,
    randomsBeforeFirstFrame: firstPlanned?.randomsAtEnd ?? 0,
    dateBeforeFirstFrame: firstPlanned?.lastDate ?? 0,
    frames,
  };
}

/** A character as the page reads it at the recorder's listener, in game units. */
export type CharacterReading = {
  slot: number;
  horizontal: number;
  vertical: number;
  velocityHorizontal: number;
  velocityVertical: number;
  aimHorizontal: number;
  aimVertical: number;
  /** `act_movex`: −1 left, 1 right. */
  moveHorizontal: number;
  /** `act_movey`: −1 up, 1 down. */
  moveVertical: number;
  /** `act_fire`. */
  firing: boolean;
  /** The character's `key_fall`. */
  limp: boolean;
  dead: boolean;
  dying: boolean;
  onGround: boolean;
  crouch: number;
  vehicle: number;
  hp: number;
  maxHp: number;
  stability: number;
  /** The model of the gun in hand, or null for none. */
  gunModel: string | null;
};

const clamp = (value: number, [low, high]: number[]) => {
  if (!Number.isFinite(value)) return 0;
  return Math.min(high, Math.max(low, Math.round(value)));
};
const flag = (isOn: boolean, bit: number) => {
  if (isOn) return 1 << bit;
  return 0;
};

/** A reading in the recording's units, as the recorder writes it. The gun is a model name. */
export function sampleOf(reading: CharacterReading): Omit<Sample, "gun"> & { gun: string | null } {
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
      flag(reading.moveHorizontal < 0, KEY.left) |
      flag(reading.moveHorizontal > 0, KEY.right) |
      flag(reading.moveVertical < 0, KEY.up) |
      flag(reading.moveVertical > 0, KEY.down) |
      flag(reading.firing, KEY.fire) |
      flag(reading.limp, KEY.limp),
    state:
      flag(isDead, 0) |
      flag(reading.dying, 1) |
      flag(reading.onGround, 2) |
      flag(reading.crouch > CROUCHING_FROM, 3) |
      flag(reading.vehicle !== -1, 4),
    hp,
    gun: reading.gunModel,
    control: clamp(reading.stability * CONTROL_SCALE, I16),
    crouch: clamp(reading.crouch * CROUCH_SCALE, U8),
  };
}

/** The numeric fields compared, positions first; each needs its present-field bit. */
const COMPARED: { field: Exclude<keyof Sample, "gun">; bit: number }[] = [
  { field: "horizontal", bit: FIELD.position },
  { field: "vertical", bit: FIELD.position },
  { field: "velocityHorizontal", bit: FIELD.velocity },
  { field: "velocityVertical", bit: FIELD.velocity },
  { field: "state", bit: FIELD.state },
  { field: "hp", bit: FIELD.hp },
  { field: "control", bit: FIELD.control },
  { field: "crouch", bit: FIELD.crouch },
  { field: "aimHorizontal", bit: FIELD.aim },
  { field: "aimVertical", bit: FIELD.aim },
  { field: "keys", bit: FIELD.keys },
];

export type Divergence = {
  frame: number;
  slot: number;
  field: string;
  expected: number | string | null;
  actual: number | string | null;
};

/** The key bits a recording can hold: fire and limp need their present bits. */
export function keyMaskOf(presentFields: number) {
  let mask = (1 << KEY.left) | (1 << KEY.right) | (1 << KEY.up) | (1 << KEY.down);
  if (hasBit(presentFields, PRESENT.fireKey)) mask |= 1 << KEY.fire;
  if (hasBit(presentFields, PRESENT.limpKey)) mask |= 1 << KEY.limp;
  return mask;
}

/** The model name of a recorded gun field. */
export function gunModelOf(strings: string[], gun: number) {
  if (gun === NO_GUN) return null;
  return strings[gun] ?? "string " + gun;
}

/**
 * The first field of a recorded slot that differs from the oracle's
 * reading at `frame`, or `null`. Fields the recording never wrote, or
 * whose present-field bit is 0, are skipped. A recorded slot the oracle
 * has no character for diverges on the field `slot`. Keys are compared
 * only for the local slot: for the others the recording holds what their
 * state messages carried.
 */
export function divergenceAt(
  planned: PlannedFrame,
  readings: CharacterReading[],
  presentFields: number,
  strings: string[],
  localSlot = -1,
): Divergence | null {
  const keyMask = keyMaskOf(presentFields);
  for (const [slot, expected] of [...planned.slots].sort(([left], [right]) => left - right)) {
    const reading = readings.find((candidate) => candidate.slot === slot);
    if (!reading) return { frame: planned.frame, slot, field: "slot", expected: slot, actual: null };
    const actual = sampleOf(reading);
    for (const { field, bit } of COMPARED) {
      if (!hasBit(presentFields, bit)) continue;
      if (field === "keys" && slot !== localSlot) continue;
      let recorded = expected[field];
      if (recorded === null) continue;
      let found = actual[field];
      if (field === "keys" && found !== null) {
        recorded &= keyMask;
        found &= keyMask;
      }
      if (recorded !== found) return { frame: planned.frame, slot, field, expected: recorded, actual: found };
    }
    if (hasBit(presentFields, FIELD.gun) && expected.gun !== null) {
      const model = gunModelOf(strings, expected.gun);
      if (model !== actual.gun) return { frame: planned.frame, slot, field: "gun", expected: model, actual: actual.gun };
    }
  }
  return null;
}

/** The input a recorded local sample asks the replay to hold, as the observer's key names. */
export function inputsOf(sample: Sample) {
  const keys = sample.keys ?? 0;
  const held: string[] = [];
  if (hasBit(keys, KEY.left)) held.push("A");
  if (hasBit(keys, KEY.right)) held.push("D");
  if (hasBit(keys, KEY.up)) held.push("W");
  if (hasBit(keys, KEY.down)) held.push("S");
  if (hasBit(keys, KEY.limp)) held.push("X");
  return { keys: held, firing: hasBit(keys, KEY.fire) };
}

/** The difficulty buttons of the difficulty screen (Difficulty.js:36–39), by name. */
export const DIFFICULTIES = ["impossible", "hard", "normal", "easy"];

/**
 * What the menus write that the level reads, which a format 2 recording
 * does not hold: the difficulty (Difficulty.js:76–160 sets `LOW_HPS` and
 * two more switches), and the game save (`localStorage` `plazma_burst2`,
 * read through frame2.js:2859–2905: `CAMPAIGN_ABILITY`, `armorA`,
 * `curA`, `curB`, the skins and the campaign progress `lvls_passed` that
 * decides which level buttons work). The map, FPS and physics quality are
 * in the recording.
 */
export type PageState = { difficulty: string | null; save: "fresh" | Record<string, unknown> | null };

/** Why the replay cannot set up the page the recording started in; empty when it can. */
export function missingPageState(state: PageState): string[] {
  const missing: string[] = [];
  if (state.difficulty === null)
    missing.push(
      "the difficulty: pass --difficulty " + DIFFICULTIES.join("|") + " (the recording does not store it)",
    );
  else if (!DIFFICULTIES.includes(state.difficulty)) missing.push("an unknown difficulty " + state.difficulty);
  if (state.save === null)
    missing.push(
      "the game save (equipment, campaign ability, skins, progress): pass --save fresh, or --save <file.json> " +
        "holding the recording browser's localStorage item plazma_burst2 (the recording does not store it)",
    );
  return missing;
}

/** What the recorder would have to add for a replay to need no flags. */
export const RECORDER_ADDITIONS = [
  "the difficulty chosen for the level (LOW_HPS and its two companion switches)",
  "the game save at the level's start (localStorage plazma_burst2)",
  "the keys the recording cannot infer: Z, PageUp and PageDown (slow motion), C (kinetic), E (pick up), V (drop), Q, Alt, Ctrl and the right button",
  "the mouse position (it stores the aim rounded to whole pixels, so the replay places the cursor to within half a pixel)",
];
