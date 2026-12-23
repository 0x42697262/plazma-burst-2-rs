/**
 * Reader and writer of a `.pb2ml` replay recording, format version 2: a
 * player's game recorded frame by frame with the random seed, every clock
 * read, random call, received message and console command of the page.
 *
 * The file is little-endian: the magic `PB2ML`, a version byte, then
 * chunks of `[type u8, length u32, payload]`. A chunk of an unknown type is
 * skipped by its length; a last chunk cut short ends the file. The chunk
 * types are HEADER 1, STRING 2, PLAYER 3, FRAME 4, EVENT 5, REPLAY 6 and
 * STREAM 7. Version 1 files have no REPLAY or STREAM chunk.
 *
 * The writer exists for tests and for recordings the oracle makes of its
 * own runs; it writes every record as a keyframe-free change list the
 * reader accepts.
 */

export const MAGIC = "PB2ML";
export const FORMAT_VERSION = 2;
const MAGIC_BYTES = 5;
const FILE_START_BYTES = MAGIC_BYTES + 1;
const CHUNK_HEAD_BYTES = 5;

export const CHUNK = Object.freeze({
  header: 1,
  string: 2,
  player: 3,
  frame: 4,
  event: 5,
  replay: 6,
  stream: 7,
});

/** Record field bits of the change mask. */
export const FIELD = Object.freeze({
  position: 0,
  delta: 1,
  velocity: 2,
  aim: 3,
  keys: 4,
  state: 5,
  hp: 6,
  gun: 7,
  control: 8,
  crouch: 9,
});

export const KEY = Object.freeze({ left: 0, right: 1, up: 2, down: 3, fire: 4, limp: 5 });
/** Header present-field bits past the record fields: which parts of a field could be read. */
export const PRESENT = Object.freeze({ fireKey: 10, limpKey: 11, onGround: 12 });
/** The gun field of a character holding no gun. */
export const NO_GUN = 0xffff;
export const EVENT_TAG = Object.freeze({
  roundRestart: 1,
  death: 2,
  respawn: 3,
  playerLeft: 4,
  mark: 5,
  teleport: 6,
  end: 7,
  command: 8,
});
export const ROLE = Object.freeze({ player: 0, spectator: 1, singleplayer: 2 });
export const STOCK = Object.freeze({ hooks: 0, mods: 1, settings: 2, taskGuard: 3 });
export const FRAME_FLAG = Object.freeze({ lowPhysics: 0 });
export const STREAM_KIND = Object.freeze({
  sameDate: 0,
  date: 1,
  performance: 2,
  random: 3,
  toolRandom: 4,
  message: 5,
  performanceMicros: 6,
  command: 7,
});
/** The frame number of the stream from page load to the recording's start. */
export const PREAMBLE_FRAME = 0xffffffff;
const STREAM_RESTART_BIT = 0;
const STREAM_KIND_BITS = 3;
const STREAM_KIND_MASK = 0b111;
const STREAM_SMALL_MAX = 30;
const STREAM_VALUE_FOLLOWS = 31;
const VARINT_BASE = 128;
const MICROSECONDS_PER_MS = 1000;
const LOGIN_HASH_BYTES = 8;
/** Record fields after the position, in bit order, with their number kinds. */
const CHANGE_FIELDS: readonly { bit: number; keys: (keyof Sample)[]; kind: NumberKind }[] = [
  { bit: FIELD.velocity, keys: ["velocityHorizontal", "velocityVertical"], kind: "i16" },
  { bit: FIELD.aim, keys: ["aimHorizontal", "aimVertical"], kind: "i16" },
  { bit: FIELD.keys, keys: ["keys"], kind: "u16" },
  { bit: FIELD.state, keys: ["state"], kind: "u8" },
  { bit: FIELD.hp, keys: ["hp"], kind: "u8" },
  { bit: FIELD.gun, keys: ["gun"], kind: "u16" },
  { bit: FIELD.control, keys: ["control"], kind: "i16" },
  { bit: FIELD.crouch, keys: ["crouch"], kind: "u8" },
];

type NumberKind = "u8" | "u16" | "i16" | "i32";

export type Header = {
  gameBuild: string;
  mapId: string;
  matchId: string;
  role: number;
  ranked: boolean;
  startTime: number;
  localSlot: number;
  filter: string;
  presentFields: number;
};

export type ReplayHeader = {
  seed: number;
  firstRandoms: number[];
  randomCallsBefore: number;
  complete: boolean;
  stock: number;
  settings: string;
};

/**
 * A slot's state after a record. Positions are in 1/8 px, velocities in
 * px per physics step × 100; a field no record of the slot has written
 * yet is `null`, because its value is unknown, not 0.
 */
export type Sample = {
  horizontal: number | null;
  vertical: number | null;
  velocityHorizontal: number | null;
  velocityVertical: number | null;
  aimHorizontal: number | null;
  aimVertical: number | null;
  keys: number | null;
  state: number | null;
  hp: number | null;
  gun: number | null;
  control: number | null;
  crouch: number | null;
};

export type FrameRecord = { slot: number; mask: number; sample: Sample };

export type Frame = {
  frame: number;
  time: number;
  step: number;
  fps: number;
  flags: number;
  records: FrameRecord[];
  /** Every slot's state at the end of this frame, including slots with no record in it. */
  slots: Map<number, Sample>;
};

export type RecordedEvent = { frame: number; tag: number; slot?: number; label?: string };

export type StreamEntry =
  | { kind: "date"; value: number }
  | { kind: "performance"; value: number }
  | { kind: "random"; count: number }
  | { kind: "toolRandom"; count: number }
  | { kind: "message"; connection: number; text: string }
  | { kind: "command"; text: string };

/**
 * A STREAM chunk. `afterSample` is true for a chunk that comes after its
 * frame's FRAME chunk: the reads after the last sample, written when the
 * recording stops.
 */
export type StreamChunk = { frame: number; restart: boolean; entries: StreamEntry[]; afterSample?: boolean };

export type PlayerChunk = {
  slot: number;
  loginHash: Uint8Array;
  team: number;
  isLocal: boolean;
  /** The last FRAME number before this chunk, -1 before the first. */
  afterFrame: number;
};

export type Recording = {
  version: number;
  header: Header | null;
  replay: ReplayHeader | null;
  strings: string[];
  players: PlayerChunk[];
  frames: Frame[];
  events: RecordedEvent[];
  streams: StreamChunk[];
  /** A last chunk was cut short and left out. */
  truncated: boolean;
};

const EMPTY_SAMPLE: Sample = Object.freeze({
  horizontal: null,
  vertical: null,
  velocityHorizontal: null,
  velocityVertical: null,
  aimHorizontal: null,
  aimVertical: null,
  keys: null,
  state: null,
  hp: null,
  gun: null,
  control: null,
  crouch: null,
});

export const hasBit = (mask: number, bit: number) => (mask & (1 << bit)) !== 0;

/** A cursor over a chunk payload; every read past the end throws. */
class Reader {
  readonly #bytes: Uint8Array;
  readonly #view: DataView;
  #offset = 0;
  constructor(bytes: Uint8Array) {
    this.#bytes = bytes;
    this.#view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  }
  get left() {
    return this.#bytes.length - this.#offset;
  }
  #take(count: number) {
    if (count > this.left)
      throw Error("Chunk ends early: " + count + " bytes wanted at " + this.#offset);
    const at = this.#offset;
    this.#offset += count;
    return at;
  }
  u8() {
    return this.#view.getUint8(this.#take(1));
  }
  i8() {
    return this.#view.getInt8(this.#take(1));
  }
  u16() {
    return this.#view.getUint16(this.#take(2), true);
  }
  i16() {
    return this.#view.getInt16(this.#take(2), true);
  }
  u32() {
    return this.#view.getUint32(this.#take(4), true);
  }
  i32() {
    return this.#view.getInt32(this.#take(4), true);
  }
  f64() {
    return this.#view.getFloat64(this.#take(8), true);
  }
  number(kind: NumberKind) {
    if (kind === "u8") return this.u8();
    if (kind === "u16") return this.u16();
    if (kind === "i16") return this.i16();
    return this.i32();
  }
  bytes(count: number) {
    const at = this.#take(count);
    return this.#bytes.slice(at, at + count);
  }
  string() {
    return new TextDecoder("utf-8", { fatal: true }).decode(this.bytes(this.u16()));
  }
  varint() {
    let value = 0;
    let scale = 1;
    for (;;) {
      const byte = this.u8();
      value += (byte % VARINT_BASE) * scale;
      if (byte < VARINT_BASE) return value;
      scale *= VARINT_BASE;
      if (scale > Number.MAX_SAFE_INTEGER) throw Error("Varint over 2^53");
    }
  }
}

export const unzigzag = (value: number) => {
  if (value % 2 === 0) return value / 2;
  return -(value + 1) / 2;
};
export const zigzag = (value: number) => {
  if (value >= 0) return value * 2;
  return -value * 2 - 1;
};

function readHeader(reader: Reader): Header {
  return {
    gameBuild: reader.string(),
    mapId: reader.string(),
    matchId: reader.string(),
    role: reader.u8(),
    ranked: reader.u8() === 1,
    startTime: reader.f64(),
    localSlot: reader.i8(),
    filter: reader.string(),
    presentFields: reader.u16(),
  };
}

function readReplay(reader: Reader): ReplayHeader {
  const seed = reader.u32();
  const count = reader.u8();
  const firstRandoms: number[] = [];
  for (let index = 0; index < count; index++) firstRandoms.push(reader.f64());
  return {
    seed,
    firstRandoms,
    randomCallsBefore: reader.f64(),
    complete: reader.u8() === 1,
    stock: reader.u8(),
    settings: reader.string(),
  };
}

/** The last `Date.now` and `performance.now` (in µs) values of the stream. */
type StreamState = { lastDate: number; lastMicros: number };

function readStreamEntries(reader: Reader, state: StreamState): StreamEntry[] {
  const entries: StreamEntry[] = [];
  while (reader.left > 0) {
    const head = reader.u8();
    const kind = head & STREAM_KIND_MASK;
    const small = head >> STREAM_KIND_BITS;
    let value = small;
    if (small === STREAM_VALUE_FOLLOWS) value = reader.varint();
    if (kind === STREAM_KIND.sameDate) {
      for (let index = 0; index < value; index++) entries.push({ kind: "date", value: state.lastDate });
    } else if (kind === STREAM_KIND.date) {
      state.lastDate += unzigzag(value);
      entries.push({ kind: "date", value: state.lastDate });
    } else if (kind === STREAM_KIND.performance) {
      entries.push({ kind: "performance", value: reader.f64() });
    } else if (kind === STREAM_KIND.performanceMicros) {
      state.lastMicros += unzigzag(value);
      entries.push({ kind: "performance", value: state.lastMicros / MICROSECONDS_PER_MS });
    } else if (kind === STREAM_KIND.random) {
      entries.push({ kind: "random", count: value });
    } else if (kind === STREAM_KIND.toolRandom) {
      entries.push({ kind: "toolRandom", count: value });
    } else if (kind === STREAM_KIND.message) {
      const text = new TextDecoder().decode(reader.bytes(reader.varint()));
      entries.push({ kind: "message", connection: value, text });
    } else {
      const text = new TextDecoder().decode(reader.bytes(reader.varint()));
      entries.push({ kind: "command", text });
    }
  }
  return entries;
}

function readRecord(reader: Reader, slots: Map<number, Sample>): FrameRecord {
  const slot = reader.u8();
  const mask = reader.u16();
  const sample: Sample = { ...(slots.get(slot) ?? EMPTY_SAMPLE) };
  if (hasBit(mask, FIELD.position) && hasBit(mask, FIELD.delta))
    throw Error("A record of slot " + slot + " has both a position and a change");
  if (hasBit(mask, FIELD.position)) {
    sample.horizontal = reader.i32();
    sample.vertical = reader.i32();
  }
  if (hasBit(mask, FIELD.delta)) {
    if (sample.horizontal === null || sample.vertical === null)
      throw Error("A position change of slot " + slot + " has no position before it");
    sample.horizontal += reader.i16();
    sample.vertical += reader.i16();
  }
  for (const field of CHANGE_FIELDS) {
    if (!hasBit(mask, field.bit)) continue;
    for (const key of field.keys) sample[key] = reader.number(field.kind);
  }
  slots.set(slot, sample);
  return { slot, mask, sample };
}

function readEvent(reader: Reader): RecordedEvent {
  const frame = reader.u32();
  const tag = reader.u8();
  const slotTags: number[] = [EVENT_TAG.death, EVENT_TAG.respawn, EVENT_TAG.playerLeft, EVENT_TAG.teleport];
  const labelTags: number[] = [EVENT_TAG.mark, EVENT_TAG.command];
  if (slotTags.includes(tag)) return { frame, tag, slot: reader.u8() };
  if (labelTags.includes(tag)) return { frame, tag, label: reader.string() };
  return { frame, tag };
}

/**
 * Read a recording. Throws on a file that is not one, a newer version,
 * or a whole chunk that does not parse; a last chunk cut short sets
 * `truncated` and ends the file.
 */
export function readRecording(bytes: Uint8Array): Recording {
  const magic = new TextDecoder().decode(bytes.subarray(0, MAGIC_BYTES));
  if (bytes.length < FILE_START_BYTES || magic !== MAGIC) throw Error("Not a .pb2ml recording");
  const version = bytes[MAGIC_BYTES] ?? 0;
  if (version < 1 || version > FORMAT_VERSION)
    throw Error("Recording format " + version + "; this reader reads 1 and 2");
  const recording: Recording = {
    version,
    header: null,
    replay: null,
    strings: [],
    players: [],
    frames: [],
    events: [],
    streams: [],
    truncated: false,
  };
  const slots = new Map<number, Sample>();
  const streamState: StreamState = { lastDate: 0, lastMicros: 0 };
  let offset = FILE_START_BYTES;
  while (offset < bytes.length) {
    if (offset + CHUNK_HEAD_BYTES > bytes.length) {
      recording.truncated = true;
      break;
    }
    const head = new DataView(bytes.buffer, bytes.byteOffset + offset, CHUNK_HEAD_BYTES);
    const type = head.getUint8(0);
    const length = head.getUint32(1, true);
    const end = offset + CHUNK_HEAD_BYTES + length;
    if (end > bytes.length) {
      recording.truncated = true;
      break;
    }
    const reader = new Reader(bytes.subarray(offset + CHUNK_HEAD_BYTES, end));
    try {
      readChunk(recording, type, reader, slots, streamState);
    } catch (error) {
      throw Error("Chunk of type " + type + " at byte " + offset + ": " + (error as Error).message);
    }
    offset = end;
  }
  return recording;
}

function readChunk(
  recording: Recording,
  type: number,
  reader: Reader,
  slots: Map<number, Sample>,
  streamState: StreamState,
) {
  const lastFrame = recording.frames.at(-1)?.frame ?? -1;
  if (type === CHUNK.header) recording.header = readHeader(reader);
  else if (type === CHUNK.string) {
    const index = reader.u16();
    recording.strings[index] = reader.string();
  } else if (type === CHUNK.player) {
    const player = {
      slot: reader.u8(),
      loginHash: reader.bytes(LOGIN_HASH_BYTES),
      team: reader.i16(),
      isLocal: reader.u8() === 1,
      afterFrame: lastFrame,
    };
    slots.delete(player.slot);
    recording.players.push(player);
  } else if (type === CHUNK.event) {
    const event = readEvent(reader);
    recording.events.push(event);
    if (event.tag === EVENT_TAG.playerLeft && event.slot !== undefined) slots.delete(event.slot);
  }
  else if (type === CHUNK.replay) recording.replay = readReplay(reader);
  else if (type === CHUNK.stream) {
    const frame = reader.u32();
    const restart = hasBit(reader.u8(), STREAM_RESTART_BIT);
    if (restart) {
      streamState.lastDate = 0;
      streamState.lastMicros = 0;
    }
    const entries = readStreamEntries(reader, streamState);
    const sampled = recording.frames.at(-1);
    const afterSample = sampled !== undefined && sampled.frame >= frame && frame !== PREAMBLE_FRAME;
    recording.streams.push({ frame, restart, entries, ...(afterSample ? { afterSample } : {}) });
  } else if (type === CHUNK.frame) {
    const frame = reader.u32();
    const time = reader.u32();
    const step = reader.u16();
    const fps = reader.u8();
    const flags = reader.u8();
    const count = reader.u8();
    const previous = recording.frames.at(-1);
    let target: Frame;
    if (previous && previous.frame === frame) target = previous;
    else {
      target = { frame, time, step, fps, flags, records: [], slots: new Map() };
      recording.frames.push(target);
    }
    for (let index = 0; index < count; index++) target.records.push(readRecord(reader, slots));
    target.slots = new Map([...slots].map(([slot, sample]) => [slot, { ...sample }]));
  }
  if (reader.left !== 0 && type !== CHUNK.stream && type >= CHUNK.header && type <= CHUNK.stream)
    throw Error(reader.left + " bytes left over");
}

/** A growing little-endian buffer. */
class Writer {
  #bytes: number[] = [];
  u8(value: number) {
    this.#bytes.push(value & 0xff);
    return this;
  }
  #fixed(count: number, write: (view: DataView) => void) {
    const view = new DataView(new ArrayBuffer(count));
    write(view);
    for (const byte of new Uint8Array(view.buffer)) this.#bytes.push(byte);
    return this;
  }
  i8(value: number) {
    return this.#fixed(1, (view) => view.setInt8(0, value));
  }
  u16(value: number) {
    return this.#fixed(2, (view) => view.setUint16(0, value, true));
  }
  i16(value: number) {
    return this.#fixed(2, (view) => view.setInt16(0, value, true));
  }
  u32(value: number) {
    return this.#fixed(4, (view) => view.setUint32(0, value, true));
  }
  i32(value: number) {
    return this.#fixed(4, (view) => view.setInt32(0, value, true));
  }
  f64(value: number) {
    return this.#fixed(8, (view) => view.setFloat64(0, value, true));
  }
  number(kind: NumberKind, value: number) {
    if (kind === "u8") return this.u8(value);
    if (kind === "u16") return this.u16(value);
    if (kind === "i16") return this.i16(value);
    return this.i32(value);
  }
  bytes(values: Uint8Array) {
    for (const byte of values) this.#bytes.push(byte);
    return this;
  }
  string(text: string) {
    const encoded = new TextEncoder().encode(text);
    return this.u16(encoded.length).bytes(encoded);
  }
  varint(value: number) {
    let rest = value;
    while (rest >= VARINT_BASE) {
      this.u8((rest % VARINT_BASE) + VARINT_BASE);
      rest = Math.floor(rest / VARINT_BASE);
    }
    return this.u8(rest);
  }
  done() {
    return Uint8Array.from(this.#bytes);
  }
}

function chunk(type: number, payload: Uint8Array) {
  return new Writer().u8(type).u32(payload.length).bytes(payload).done();
}

/** One record to write: the fields to set, by bit, from `sample`. */
export type WrittenRecord = { slot: number; mask: number; sample: Sample; delta?: [number, number] };

export type WrittenFrame = { frame: number; time: number; step: number; fps: number; flags: number; records: WrittenRecord[] };

/** The parts of a recording to write, in file order. */
export type RecordingParts = {
  header: Header;
  replay?: ReplayHeader;
  chunks: (
    | { kind: "string"; index: number; text: string }
    | { kind: "player"; slot: number; loginHash: Uint8Array; team: number; isLocal: boolean }
    | { kind: "frame"; frame: WrittenFrame }
    | { kind: "event"; event: RecordedEvent }
    | { kind: "stream"; frame: number; restart: boolean; entries: StreamEntry[] }
  )[];
};

function writeStreamEntries(writer: Writer, entries: StreamEntry[], state: StreamState) {
  const head = (kind: number, value: number) => {
    if (value <= STREAM_SMALL_MAX) writer.u8(kind | (value << STREAM_KIND_BITS));
    else writer.u8(kind | (STREAM_VALUE_FOLLOWS << STREAM_KIND_BITS)).varint(value);
  };
  for (const entry of entries) {
    if (entry.kind === "date") {
      if (entry.value === state.lastDate) head(STREAM_KIND.sameDate, 1);
      else {
        head(STREAM_KIND.date, zigzag(entry.value - state.lastDate));
        state.lastDate = entry.value;
      }
    } else if (entry.kind === "performance") {
      const micros = Math.round(entry.value * MICROSECONDS_PER_MS);
      if (Number.isSafeInteger(micros) && micros / MICROSECONDS_PER_MS === entry.value) {
        head(STREAM_KIND.performanceMicros, zigzag(micros - state.lastMicros));
        state.lastMicros = micros;
      } else {
        head(STREAM_KIND.performance, 0);
        writer.f64(entry.value);
      }
    } else if (entry.kind === "random") head(STREAM_KIND.random, entry.count);
    else if (entry.kind === "toolRandom") head(STREAM_KIND.toolRandom, entry.count);
    else if (entry.kind === "message") {
      const encoded = new TextEncoder().encode(entry.text);
      head(STREAM_KIND.message, entry.connection);
      writer.varint(encoded.length).bytes(encoded);
    } else {
      const encoded = new TextEncoder().encode(entry.text);
      head(STREAM_KIND.command, 0);
      writer.varint(encoded.length).bytes(encoded);
    }
  }
}

/** Write a version 2 recording. */
export function writeRecording(parts: RecordingParts): Uint8Array {
  const pieces: Uint8Array[] = [new Writer().bytes(new TextEncoder().encode(MAGIC)).u8(FORMAT_VERSION).done()];
  const header = parts.header;
  pieces.push(
    chunk(
      CHUNK.header,
      new Writer()
        .string(header.gameBuild)
        .string(header.mapId)
        .string(header.matchId)
        .u8(header.role)
        .u8(Number(header.ranked))
        .f64(header.startTime)
        .i8(header.localSlot)
        .string(header.filter)
        .u16(header.presentFields)
        .done(),
    ),
  );
  if (parts.replay) {
    const replay = parts.replay;
    const writer = new Writer().u32(replay.seed).u8(replay.firstRandoms.length);
    for (const value of replay.firstRandoms) writer.f64(value);
    writer.f64(replay.randomCallsBefore).u8(Number(replay.complete)).u8(replay.stock).string(replay.settings);
    pieces.push(chunk(CHUNK.replay, writer.done()));
  }
  const streamState: StreamState = { lastDate: 0, lastMicros: 0 };
  for (const part of parts.chunks) {
    const writer = new Writer();
    if (part.kind === "string") pieces.push(chunk(CHUNK.string, writer.u16(part.index).string(part.text).done()));
    else if (part.kind === "player")
      pieces.push(
        chunk(
          CHUNK.player,
          writer.u8(part.slot).bytes(part.loginHash).i16(part.team).u8(Number(part.isLocal)).done(),
        ),
      );
    else if (part.kind === "event") {
      writer.u32(part.event.frame).u8(part.event.tag);
      if (part.event.slot !== undefined) writer.u8(part.event.slot);
      if (part.event.label !== undefined) writer.string(part.event.label);
      pieces.push(chunk(CHUNK.event, writer.done()));
    } else if (part.kind === "stream") {
      if (part.restart) {
        streamState.lastDate = 0;
        streamState.lastMicros = 0;
      }
      writer.u32(part.frame).u8(Number(part.restart) << STREAM_RESTART_BIT);
      writeStreamEntries(writer, part.entries, streamState);
      pieces.push(chunk(CHUNK.stream, writer.done()));
    } else {
      const frame = part.frame;
      writer.u32(frame.frame).u32(frame.time).u16(frame.step).u8(frame.fps).u8(frame.flags).u8(frame.records.length);
      for (const record of frame.records) {
        writer.u8(record.slot).u16(record.mask);
        if (hasBit(record.mask, FIELD.position)) writer.i32(record.sample.horizontal ?? 0).i32(record.sample.vertical ?? 0);
        if (hasBit(record.mask, FIELD.delta)) writer.i16(record.delta?.[0] ?? 0).i16(record.delta?.[1] ?? 0);
        for (const field of CHANGE_FIELDS) {
          if (!hasBit(record.mask, field.bit)) continue;
          for (const key of field.keys) writer.number(field.kind, record.sample[key] ?? 0);
        }
      }
      pieces.push(chunk(CHUNK.frame, writer.done()));
    }
  }
  const total = pieces.reduce((sum, piece) => sum + piece.length, 0);
  const joined = new Uint8Array(total);
  let at = 0;
  for (const piece of pieces) {
    joined.set(piece, at);
    at += piece.length;
  }
  return joined;
}

export const emptySample = (): Sample => ({ ...EMPTY_SAMPLE });

/**
 * Parts that write `recording` again: the streams before the first frame,
 * the strings, then per frame its players, streams, FRAME and events. A
 * position change is written as the position it led to.
 */
export function recordingParts(recording: Recording): RecordingParts {
  if (!recording.header) throw Error("No HEADER chunk");
  const parts: RecordingParts = { header: { ...recording.header }, chunks: [] };
  if (recording.replay) parts.replay = { ...recording.replay, firstRandoms: [...recording.replay.firstRandoms] };
  const firstFrame = recording.frames[0]?.frame ?? Infinity;
  const isEarly = (frame: number) => frame === PREAMBLE_FRAME || frame < firstFrame;
  for (const stream of recording.streams)
    if (isEarly(stream.frame)) parts.chunks.push({ kind: "stream", ...stream, entries: [...stream.entries] });
  for (const [index, text] of recording.strings.entries()) parts.chunks.push({ kind: "string", index, text });
  for (const frame of recording.frames) {
    for (const player of recording.players)
      if (player.afterFrame === frame.frame - 1 || (player.afterFrame === -1 && frame === recording.frames[0]))
        parts.chunks.push({ kind: "player", ...player });
    for (const stream of recording.streams)
      if (stream.frame === frame.frame && !isEarly(stream.frame) && !stream.afterSample)
        parts.chunks.push({ kind: "stream", frame: stream.frame, restart: stream.restart, entries: [...stream.entries] });
    parts.chunks.push({
      kind: "frame",
      frame: {
        ...frame,
        records: frame.records.map((record) => {
          let mask = record.mask;
          if (hasBit(mask, FIELD.delta)) mask = (mask & ~(1 << FIELD.delta)) | (1 << FIELD.position);
          return { slot: record.slot, mask, sample: { ...record.sample } };
        }),
      },
    });
    for (const stream of recording.streams)
      if (stream.frame === frame.frame && stream.afterSample)
        parts.chunks.push({ kind: "stream", frame: stream.frame, restart: stream.restart, entries: [...stream.entries] });
    for (const event of recording.events) if (event.frame === frame.frame) parts.chunks.push({ kind: "event", event });
  }
  return parts;
}
