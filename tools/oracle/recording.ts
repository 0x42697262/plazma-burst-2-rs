/**
 * Reader of a `.pb2ml` replay recording, format versions 1 to 5, and
 * writer of versions 1 to 3: a player's game recorded frame by frame with the random seed, every
 * clock read, random call, received message and console command of the
 * page, and in version 3 every input event the page received and the
 * state at the recording's start.
 *
 * The file is little-endian: the magic `PB2ML`, a version byte, then
 * chunks of `[type u8, length u32, payload]`. A chunk of an unknown type is
 * skipped by its length; a last chunk cut short ends the file. The chunk
 * types are HEADER 1, STRING 2, PLAYER 3, FRAME 4, EVENT 5, REPLAY 6,
 * STREAM 7 and START 8. Version 1 files have no REPLAY or STREAM chunk;
 * version 2 files have no START chunk, no input entries and a shorter
 * REPLAY chunk.
 *
 * Version 3 adds to the stream: tagged entries (kind 7) whose tag 0 is a
 * console command and every other tag an input event (key, pointer, mouse
 * button, wheel, focus, visibility, pointer lock, view size, the game's
 * pointer, text input); `performance.now` values in 100 µs steps with
 * float noise, and runs of a repeated `performance.now` value. Input
 * numbers are "exact": a varint head, then a whole change from a base, a
 * float32 bit-pattern change from a base, or an f64.
 *
 * Version 4 adds task markers to the stream (tags 18 to 24: an animation
 * frame or timer callback with its handle, a continuation, a script, an
 * asset's arrival with its path, an event with its type) and the PAGE
 * chunk (type 9): the page's clocks, path and storage when the recorder
 * started, before any game script.
 *
 * Version 5 adds the session fields at the end of PAGE (the page ran in a
 * fresh in-memory session emptied before its load, which page load of it
 * this was, the `localStorage` keys copied in, and the IndexedDB, Cache
 * Storage and service worker counts at page load, each + 1, 0 unknown),
 * resource markers 11 to 19 (a digest, the clipboard, a `Blob` read, a
 * peer connection step settled; the same fields, an empty path) and a
 * `blob:` URL stored as `blob:` alone.
 *
 * The writer exists for tests and for recordings the oracle makes of its
 * own runs; it writes every record as a keyframe-free change list the
 * reader accepts.
 */

export const MAGIC = "PB2ML";
export const FORMAT_VERSION = 3;
/**
 * The newest version read. Version 4 adds task markers to the stream and
 * the PAGE chunk (the state at page load); the reader keeps the markers as
 * `task` entries with their fields and PAGE as `page`. Version 5 adds
 * PAGE's `session`.
 */
const READ_VERSION = 5;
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
  start: 8,
  page: 9,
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
export const STOCK = Object.freeze({ hooks: 0, mods: 1, settings: 2, taskGuard: 3, binds: 4 });
export const FRAME_FLAG = Object.freeze({ lowPhysics: 0 });
export const STREAM_KIND = Object.freeze({
  sameDate: 0,
  date: 1,
  performance: 2,
  random: 3,
  toolRandom: 4,
  message: 5,
  performanceMicros: 6,
  tagged: 7,
});
/** The tags of tagged stream entries: 0 a console command, every other an input event (version 3). */
export const INPUT_TAG = Object.freeze({
  command: 0,
  keyDown: 1,
  keyUp: 2,
  pointerMove: 3,
  mouseDown: 4,
  mouseUp: 5,
  click: 6,
  contextMenu: 7,
  wheel: 8,
  focus: 9,
  blur: 10,
  visibility: 11,
  pointerLock: 12,
  view: 13,
  gamePointer: 14,
  mouseOver: 15,
  mouseOut: 16,
  input: 17,
});
/** The DOM event type of each input tag. View entries come from `load` and `resize`. */
export const INPUT_EVENT_TYPE: Readonly<Record<number, string>> = Object.freeze({
  [INPUT_TAG.keyDown]: "keydown",
  [INPUT_TAG.keyUp]: "keyup",
  [INPUT_TAG.pointerMove]: "pointermove",
  [INPUT_TAG.mouseDown]: "mousedown",
  [INPUT_TAG.mouseUp]: "mouseup",
  [INPUT_TAG.click]: "click",
  [INPUT_TAG.contextMenu]: "contextmenu",
  [INPUT_TAG.wheel]: "wheel",
  [INPUT_TAG.focus]: "focus",
  [INPUT_TAG.blur]: "blur",
  [INPUT_TAG.visibility]: "visibilitychange",
  [INPUT_TAG.pointerLock]: "pointerlockchange",
  [INPUT_TAG.view]: "resize",
  [INPUT_TAG.mouseOver]: "mouseover",
  [INPUT_TAG.mouseOut]: "mouseout",
  [INPUT_TAG.input]: "input",
});
/** Bits of an input entry's flags byte. */
export const INPUT_FLAG = Object.freeze({ shift: 0, ctrl: 1, alt: 2, meta: 3, synthetic: 4, appTook: 5, redacted: 6 });
/** An input entry's target kinds. */
export const TARGET = Object.freeze({ window: 0, document: 1, body: 2, canvas: 3, textField: 4, element: 5, app: 6, none: 7 });
/** START kinds: the recording began at a level start, or in the middle of a level. */
export const START_KIND = Object.freeze({ levelStart: 0, midLevel: 1 });
/** START difficulties, 0 when the recorder could not tell. */
export const DIFFICULTY = Object.freeze({ unknown: 0, easy: 1, normal: 2, hard: 3, impossible: 4 });
/** Bits of a START storage item's flags. */
export const STORAGE_FLAG = Object.freeze({ redacted: 0, notStored: 1 });
const PERFORMANCE_FORM = Object.freeze({ raw: 0, coarse: 1, repeatOffset: 1 });
const COARSE_STEPS_PER_MS = 10;
const NUMBER_FORM = Object.freeze({ whole: 0, single: 1, double: 3 });
const NUMBER_FORM_STEP = 2;
const NUMBER_FORM_SINGLE_STEP = 4;
const EXACT_WHOLE_MAX = 2 ** 50;
const DOUBLE_MANTISSA_BITS = 52;
const DOUBLE_EXPONENT_SHIFT = 4;
const DOUBLE_EXPONENT_MASK = 0x7ff;
const DOUBLE_EXPONENT_BIAS = 1023;
const KEY_LOCATION_MASK = 0b11;
const KEY_EVENT_BIT = Object.freeze({ repeat: 2, composing: 3 });
const MOUSE_BIT = Object.freeze({ page: 0, movement: 1 });
const SHA256_BYTES = 32;
const VIEW_NUMBERS = 7;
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
  /** Version 3: the features that were on, ids joined by `,`; empty before. */
  features?: string;
  /** Version 3: the capabilities that were on, ids joined by `,`. */
  capabilities?: string;
  /** Version 3: `key=owner` for each setting, joined by `; `. */
  settingOwners?: string;
  /** Version 3: the console key binds, `key=command` joined by `; `. */
  binds?: string;
};

/** The view at a START: the window, pixel ratio and the game canvas's size, offset and scale. */
export type StartView = {
  innerWidth: number;
  innerHeight: number;
  pixelRatio: number;
  canvasWidth: number;
  canvasHeight: number;
  canvasLeft: number;
  canvasTop: number;
  canvasScale: number;
};

/** A `localStorage` item at a START; `text` is empty when not kept (flag bit 1). */
export type StoredItem = { name: string; flags: number; bytes: number; text: string };

/** The START chunk (version 3): the state at the recording's first frame. */
export type StartState = {
  kind: number;
  pageFrame: number;
  randomCalls: number;
  dateReads: number;
  performanceReads: number;
  streamBytes: number;
  difficulty: number;
  multiplayer: boolean;
  mapHash: Uint8Array;
  mapBytes: number;
  /** JSON of the game's settings globals, keys sorted. */
  gameSettings: string;
  view: StartView;
  pointerLock: number;
  gamePointerX: number;
  gamePointerY: number;
  storage: StoredItem[];
};

/**
 * An input event of the stream (version 3), as the page received it. The
 * fields present depend on the tag: keys carry `code` to `composing`,
 * mouse events `button` to `movementY` (a wheel also the deltas), a
 * view its sizes, the game pointer `x` and `y` only (its `flags` and
 * `target` are 0).
 */
export type InputEntry = {
  tag: number;
  flags: number;
  target: number;
  code?: string;
  key?: string;
  keyCode?: number;
  which?: number;
  location?: number;
  repeat?: boolean;
  composing?: boolean;
  button?: number;
  buttons?: number;
  clientX?: number;
  clientY?: number;
  pageX?: number;
  pageY?: number;
  movementX?: number;
  movementY?: number;
  deltaMode?: number;
  deltaX?: number;
  deltaY?: number;
  deltaZ?: number;
  state?: number;
  lockTarget?: number;
  innerWidth?: number;
  innerHeight?: number;
  pixelRatio?: number;
  clientWidth?: number;
  clientHeight?: number;
  scrollX?: number;
  scrollY?: number;
  value?: string;
  x?: number;
  y?: number;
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
  | { kind: "command"; text: string }
  | { kind: "input"; input: InputEntry }
  | TaskEntry;

/**
 * A task marker (version 4): which task the page runs from here to the
 * next marker. `id` is the handle `requestAnimationFrame`, `setTimeout` or
 * `setInterval` returned; `app` that the app's own code registered it.
 */
export type TaskEntry = {
  kind: "task";
  tag: number;
  id?: number;
  app?: boolean;
  delay?: number;
  script?: { index: number; src: string };
  resource?: { what: number; flags: number; path: string; size: number; arrival: number; detail: string; width?: number; height?: number };
  event?: { target: number; flags: number; type: string; resultKind?: number; resultSize?: number };
};

/**
 * The session fields of a version 5 PAGE chunk. `fresh`: the page ran in
 * the recorder's in-memory session, emptied of every storage and cache
 * before this page load, with only the `copied` `localStorage` keys copied
 * in. `load` counts the page loads of that session from 1 (0 when not
 * fresh). The counts are what the page had at page load, null unknown.
 */
export type PageSession = {
  flags: number;
  fresh: boolean;
  load: number;
  copied: string[];
  databases: number | null;
  caches: number | null;
  workers: number | null;
};

/** The PAGE chunk (version 4): the page's state when the tap started, before any game script. */
export type PageState = {
  timeOrigin: number;
  dateNow: number;
  performanceNow: number;
  path: string;
  observed: number;
  storage: StoredItem[];
  /** Version 5: the session the page ran in; null for a version 4 file. */
  session: PageSession | null;
};

/** PAGE `observed` bits: the scheduling points the recorder wrapped. */
export const OBSERVED = Object.freeze({
  animationFrames: 0,
  timeouts: 1,
  intervals: 2,
  listeners: 3,
  handlers: 4,
  fetch: 5,
  bodies: 6,
  audioDecoding: 7,
  scripts: 8,
  appCallers: 9,
  digest: 11,
  clipboard: 12,
  blobReads: 13,
  peerConnections: 14,
});
/** PAGE session flag bits (version 5). */
export const SESSION_FLAG = Object.freeze({ fresh: 0 });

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
  /** The START chunk (version 3), or null. */
  start: StartState | null;
  /** The PAGE chunk (version 4), or null. */
  page: PageState | null;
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
  /** Version 3 `text`: a varint byte length, then UTF-8. */
  text() {
    return new TextDecoder().decode(this.bytes(this.varint()));
  }
  /** Version 3 `long string`: a u32 byte length, then UTF-8. */
  longString() {
    return new TextDecoder().decode(this.bytes(this.u32()));
  }
  /** Version 3 `exact`: a double read back bit for bit, as a change from `base`. */
  exact(base = 0) {
    const head = this.varint();
    if (head % NUMBER_FORM_STEP === NUMBER_FORM.whole) return base + unzigzag(head / NUMBER_FORM_STEP);
    if (head % NUMBER_FORM_SINGLE_STEP === NUMBER_FORM.single)
      return singleOf(singleBits(base) + unzigzag((head - NUMBER_FORM.single) / NUMBER_FORM_SINGLE_STEP));
    if (head === NUMBER_FORM.double) return this.f64();
    throw Error("Unknown number form " + head);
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

const singleView = new DataView(new ArrayBuffer(4));
function singleBits(value: number) {
  singleView.setFloat32(0, value);
  return singleView.getUint32(0);
}
function singleOf(bits: number) {
  singleView.setUint32(0, bits >>> 0);
  return singleView.getFloat32(0);
}
const isSingle = (value: number) => Object.is(Math.fround(value), value);

const exponentView = new DataView(new ArrayBuffer(8));
/** The unit in the last place of `value`: 2^(exponent − 52). */
function ulpOf(value: number) {
  exponentView.setFloat64(0, value);
  const exponent = ((exponentView.getUint16(0) >>> DOUBLE_EXPONENT_SHIFT) & DOUBLE_EXPONENT_MASK) - DOUBLE_EXPONENT_BIAS;
  return 2 ** (exponent - DOUBLE_MANTISSA_BITS);
}
const coarseValueOf = (tenths: number, steps: number) => {
  const coarse = tenths / COARSE_STEPS_PER_MS;
  return coarse + steps * ulpOf(coarse);
};
/** A `performance.now` value as 100 µs steps plus float noise, or null when it is not one. */
function coarseFormOf(value: number) {
  const tenths = Math.round(value * COARSE_STEPS_PER_MS);
  const coarse = tenths / COARSE_STEPS_PER_MS;
  if (!Number.isSafeInteger(tenths) || coarse === 0) return null;
  const unit = ulpOf(coarse);
  const steps = (value - coarse) / unit;
  if (Number.isSafeInteger(steps) && coarse + steps * unit === value) return { tenths, steps };
  return null;
}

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

function readReplay(reader: Reader, version: number): ReplayHeader {
  const seed = reader.u32();
  const count = reader.u8();
  const firstRandoms: number[] = [];
  for (let index = 0; index < count; index++) firstRandoms.push(reader.f64());
  const replay: ReplayHeader = {
    seed,
    firstRandoms,
    randomCallsBefore: reader.f64(),
    complete: reader.u8() === 1,
    stock: reader.u8(),
    settings: reader.string(),
  };
  if (version < 3) return replay;
  return {
    ...replay,
    features: reader.longString(),
    capabilities: reader.longString(),
    settingOwners: reader.longString(),
    binds: reader.longString(),
  };
}

function readStart(reader: Reader): StartState {
  const kind = reader.u8();
  const pageFrame = reader.u32();
  const randomCalls = reader.f64();
  const dateReads = reader.f64();
  const performanceReads = reader.f64();
  const streamBytes = reader.f64();
  const difficulty = reader.u8();
  const multiplayer = reader.u8() === 1;
  const mapHash = reader.bytes(SHA256_BYTES);
  const mapBytes = reader.u32();
  const gameSettings = reader.longString();
  const view: StartView = {
    innerWidth: reader.f64(),
    innerHeight: reader.f64(),
    pixelRatio: reader.f64(),
    canvasWidth: reader.f64(),
    canvasHeight: reader.f64(),
    canvasLeft: reader.f64(),
    canvasTop: reader.f64(),
    canvasScale: reader.f64(),
  };
  const pointerLock = reader.u8();
  const gamePointerX = reader.f64();
  const gamePointerY = reader.f64();
  const count = reader.u16();
  const storage: StoredItem[] = [];
  for (let index = 0; index < count; index++)
    storage.push({ name: reader.string(), flags: reader.u8(), bytes: reader.u32(), text: reader.longString() });
  return {
    kind,
    pageFrame,
    randomCalls,
    dateReads,
    performanceReads,
    streamBytes,
    difficulty,
    multiplayer,
    mapHash,
    mapBytes,
    gameSettings,
    view,
    pointerLock,
    gamePointerX,
    gamePointerY,
    storage,
  };
}

/**
 * What the stream entries are coded against: the last `Date.now` value,
 * the last `performance.now` value in µs, in tenths and as read, the last
 * mouse event's client position and the last game pointer.
 */
type StreamState = {
  lastDate: number;
  lastMicros: number;
  lastTenths: number;
  lastPerformance: number | null;
  lastClientX: number;
  lastClientY: number;
  lastGameX: number;
  lastGameY: number;
  /** The last animation frame id and the last timer id of the task markers (version 4). */
  lastFrameId: number;
  lastTimerId: number;
};

const freshStreamState = (): StreamState => ({
  lastDate: 0,
  lastMicros: 0,
  lastTenths: 0,
  lastPerformance: null,
  lastClientX: 0,
  lastClientY: 0,
  lastGameX: 0,
  lastGameY: 0,
  lastFrameId: 0,
  lastTimerId: 0,
});

const MOUSE_TAGS: number[] = [
  INPUT_TAG.pointerMove,
  INPUT_TAG.mouseDown,
  INPUT_TAG.mouseUp,
  INPUT_TAG.click,
  INPUT_TAG.contextMenu,
  INPUT_TAG.mouseOver,
  INPUT_TAG.mouseOut,
];

function readMouse(reader: Reader, state: StreamState) {
  const bits = reader.u8();
  const button = unzigzag(reader.varint());
  const buttons = reader.u8();
  const clientX = reader.exact(state.lastClientX);
  const clientY = reader.exact(state.lastClientY);
  let pageX = clientX;
  let pageY = clientY;
  if (hasBit(bits, MOUSE_BIT.page)) {
    pageX = reader.exact(clientX);
    pageY = reader.exact(clientY);
  }
  let movementX = 0;
  let movementY = 0;
  if (hasBit(bits, MOUSE_BIT.movement)) {
    movementX = reader.exact();
    movementY = reader.exact();
  }
  state.lastClientX = clientX;
  state.lastClientY = clientY;
  return { button, buttons, clientX, clientY, pageX, pageY, movementX, movementY };
}

function readInput(reader: Reader, state: StreamState, tag: number): InputEntry {
  if (tag === INPUT_TAG.gamePointer) {
    state.lastGameX = reader.exact(state.lastGameX);
    state.lastGameY = reader.exact(state.lastGameY);
    return { tag, flags: 0, target: TARGET.none, x: state.lastGameX, y: state.lastGameY };
  }
  const base = { tag, flags: reader.u8(), target: reader.u8() };
  if (tag === INPUT_TAG.keyDown || tag === INPUT_TAG.keyUp) {
    const bits = reader.u8();
    const keyCode = reader.varint();
    const which = reader.varint();
    const code = reader.text();
    const key = reader.text();
    return {
      ...base,
      code,
      key,
      keyCode,
      which,
      location: bits & KEY_LOCATION_MASK,
      repeat: hasBit(bits, KEY_EVENT_BIT.repeat),
      composing: hasBit(bits, KEY_EVENT_BIT.composing),
    };
  }
  if (tag === INPUT_TAG.wheel) {
    const mouse = readMouse(reader, state);
    const deltaMode = reader.u8();
    return { ...base, ...mouse, deltaMode, deltaX: reader.exact(), deltaY: reader.exact(), deltaZ: reader.exact() };
  }
  if (tag === INPUT_TAG.visibility) return { ...base, state: reader.u8() };
  if (tag === INPUT_TAG.pointerLock) return { ...base, lockTarget: reader.u8() };
  if (tag === INPUT_TAG.view) {
    const numbers = Array.from({ length: VIEW_NUMBERS }, () => reader.exact());
    const [innerWidth, innerHeight, pixelRatio, clientWidth, clientHeight, scrollX, scrollY] = numbers;
    return { ...base, innerWidth, innerHeight, pixelRatio, clientWidth, clientHeight, scrollX, scrollY };
  }
  if (tag === INPUT_TAG.input) return { ...base, value: reader.text() };
  if (tag === INPUT_TAG.focus || tag === INPUT_TAG.blur) return base;
  if (MOUSE_TAGS.includes(tag)) return { ...base, ...readMouse(reader, state) };
  throw Error("Unknown input tag " + tag);
}

function readPerformance(reader: Reader, state: StreamState, form: number, entries: StreamEntry[]) {
  if (form === PERFORMANCE_FORM.raw) {
    state.lastPerformance = reader.f64();
    entries.push({ kind: "performance", value: state.lastPerformance });
  } else if (form === PERFORMANCE_FORM.coarse) {
    state.lastTenths += unzigzag(reader.varint());
    state.lastPerformance = coarseValueOf(state.lastTenths, unzigzag(reader.varint()));
    entries.push({ kind: "performance", value: state.lastPerformance });
  } else {
    const value = state.lastPerformance ?? 0;
    for (let index = 0; index < form - PERFORMANCE_FORM.repeatOffset; index++) entries.push({ kind: "performance", value });
  }
}

/** The task markers of a version 4 stream, by tag. */
export const TASK_TAG = Object.freeze({
  animationFrame: 18,
  timeout: 19,
  interval: 20,
  continuation: 21,
  script: 22,
  resource: 23,
  event: 24,
});
/** A resource marker's `what` of an image that loaded, which carries its size. */
const RESOURCE_IMAGE_LOADED = 4;
/** An event marker's target kind of an IndexedDB request, whose `success` carries its result. */
const EVENT_TARGET_DATABASE_REQUEST = 9;

/** An id field of a task marker: zigzag(id − last) × 2 + app. */
function readMarkerId(reader: Reader, last: number) {
  const value = reader.varint();
  const app = value % 2 === 1;
  return { id: last + unzigzag(Math.floor(value / 2)), app };
}

/** Read one task marker (version 4): which task runs next, with its fields. */
function readTaskMarker(reader: Reader, tag: number, state: StreamState): TaskEntry {
  const entry: TaskEntry = { kind: "task", tag };
  if (tag === TASK_TAG.animationFrame) {
    const { id, app } = readMarkerId(reader, state.lastFrameId);
    state.lastFrameId = id;
    Object.assign(entry, { id, app });
  } else if (tag === TASK_TAG.timeout || tag === TASK_TAG.interval) {
    const { id, app } = readMarkerId(reader, state.lastTimerId);
    state.lastTimerId = id;
    Object.assign(entry, { id, app, delay: reader.varint() });
  } else if (tag === TASK_TAG.script) {
    entry.script = { index: reader.varint() - 1, src: reader.text() };
  } else if (tag === TASK_TAG.resource) {
    const what = reader.u8();
    const flags = reader.u8();
    const path = reader.text();
    const size = reader.varint() - 1;
    const arrival = reader.f64();
    const detail = reader.text();
    entry.resource = { what, flags, path, size, arrival, detail };
    if (what === RESOURCE_IMAGE_LOADED) Object.assign(entry.resource, { width: reader.varint(), height: reader.varint() });
  } else if (tag === TASK_TAG.event) {
    const target = reader.u8();
    const flags = reader.u8();
    const type = reader.text();
    entry.event = { target, flags, type };
    if (target === EVENT_TARGET_DATABASE_REQUEST && type === "success")
      Object.assign(entry.event, { resultKind: reader.u8(), resultSize: reader.varint() - 1 });
  }
  return entry;
}

/** A version 5 count field: the count + 1, 0 unknown. */
const countOf = (field: number) => {
  if (field === 0) return null;
  return field - 1;
};

/** The session fields at the end of a version 5 PAGE chunk. */
function readSession(reader: Reader): PageSession {
  const flags = reader.u8();
  const load = reader.varint();
  const count = reader.u16();
  const copied: string[] = [];
  for (let index = 0; index < count; index++) copied.push(reader.string());
  const databases = countOf(reader.varint());
  const caches = countOf(reader.varint());
  const workers = countOf(reader.varint());
  return { flags, fresh: hasBit(flags, SESSION_FLAG.fresh), load, copied, databases, caches, workers };
}

function readPage(reader: Reader, version: number): PageState {
  const timeOrigin = reader.f64();
  const dateNow = reader.f64();
  const performanceNow = reader.f64();
  const path = reader.string();
  const observed = reader.u32();
  const count = reader.u16();
  const storage: StoredItem[] = [];
  for (let index = 0; index < count; index++)
    storage.push({ name: reader.string(), flags: reader.u8(), bytes: reader.u32(), text: reader.longString() });
  const session = version >= 5 && reader.left > 0 ? readSession(reader) : null;
  return { timeOrigin, dateNow, performanceNow, path, observed, storage, session };
}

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
      readPerformance(reader, state, value, entries);
    } else if (kind === STREAM_KIND.performanceMicros) {
      state.lastMicros += unzigzag(value);
      state.lastPerformance = state.lastMicros / MICROSECONDS_PER_MS;
      entries.push({ kind: "performance", value: state.lastPerformance });
    } else if (kind === STREAM_KIND.random) {
      entries.push({ kind: "random", count: value });
    } else if (kind === STREAM_KIND.toolRandom) {
      entries.push({ kind: "toolRandom", count: value });
    } else if (kind === STREAM_KIND.message) {
      const text = new TextDecoder().decode(reader.bytes(reader.varint()));
      entries.push({ kind: "message", connection: value, text });
    } else if (value === INPUT_TAG.command) {
      entries.push({ kind: "command", text: reader.text() });
    } else if (value >= TASK_TAG.animationFrame && value <= TASK_TAG.event) {
      entries.push(readTaskMarker(reader, value, state));
    } else {
      entries.push({ kind: "input", input: readInput(reader, state, value) });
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
  if (version < 1 || version > READ_VERSION)
    throw Error("Recording format " + version + "; this reader reads 1 to " + READ_VERSION);
  const recording: Recording = {
    version,
    header: null,
    replay: null,
    strings: [],
    players: [],
    frames: [],
    events: [],
    streams: [],
    start: null,
    page: null,
    truncated: false,
  };
  const slots = new Map<number, Sample>();
  const streamState = freshStreamState();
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
  else if (type === CHUNK.replay) recording.replay = readReplay(reader, recording.version);
  else if (type === CHUNK.start) recording.start = readStart(reader);
  else if (type === CHUNK.page) recording.page = readPage(reader, recording.version);
  else if (type === CHUNK.stream) {
    const frame = reader.u32();
    const restart = hasBit(reader.u8(), STREAM_RESTART_BIT);
    if (restart) Object.assign(streamState, freshStreamState());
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
  if (reader.left !== 0 && type !== CHUNK.stream && type >= CHUNK.header && type <= CHUNK.page)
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
  text(value: string) {
    const encoded = new TextEncoder().encode(value);
    return this.varint(encoded.length).bytes(encoded);
  }
  longString(value: string) {
    const encoded = new TextEncoder().encode(value);
    return this.u32(encoded.length).bytes(encoded);
  }
  exact(value: number, base = 0) {
    const change = value - base;
    const isWhole =
      Number.isSafeInteger(change) && Math.abs(change) <= EXACT_WHOLE_MAX && base + change === value && !Object.is(value, -0);
    if (isWhole) return this.varint(zigzag(change) * NUMBER_FORM_STEP + NUMBER_FORM.whole);
    if (isSingle(value) && isSingle(base))
      return this.varint(zigzag(singleBits(value) - singleBits(base)) * NUMBER_FORM_SINGLE_STEP + NUMBER_FORM.single);
    return this.varint(NUMBER_FORM.double).f64(value);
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
  /** The format version to write, 3 when left out. Version 2 has no START, inputs or v3 REPLAY fields. */
  version?: number;
  header: Header;
  replay?: ReplayHeader;
  chunks: (
    | { kind: "start"; start: StartState }
    | { kind: "string"; index: number; text: string }
    | { kind: "player"; slot: number; loginHash: Uint8Array; team: number; isLocal: boolean }
    | { kind: "frame"; frame: WrittenFrame }
    | { kind: "event"; event: RecordedEvent }
    | { kind: "stream"; frame: number; restart: boolean; entries: StreamEntry[] }
  )[];
};

function writeMouse(writer: Writer, state: StreamState, input: InputEntry) {
  const clientX = input.clientX ?? 0;
  const clientY = input.clientY ?? 0;
  const pageX = input.pageX ?? clientX;
  const pageY = input.pageY ?? clientY;
  const movementX = input.movementX ?? 0;
  const movementY = input.movementY ?? 0;
  const pageDiffers = !Object.is(pageX, clientX) || !Object.is(pageY, clientY);
  const moved = !Object.is(movementX, 0) || !Object.is(movementY, 0);
  writer
    .u8(Number(pageDiffers) << MOUSE_BIT.page | (Number(moved) << MOUSE_BIT.movement))
    .varint(zigzag(input.button ?? 0))
    .u8(input.buttons ?? 0);
  writer.exact(clientX, state.lastClientX).exact(clientY, state.lastClientY);
  if (pageDiffers) writer.exact(pageX, clientX).exact(pageY, clientY);
  if (moved) writer.exact(movementX).exact(movementY);
  state.lastClientX = clientX;
  state.lastClientY = clientY;
}

function writeInput(writer: Writer, state: StreamState, input: InputEntry) {
  if (input.tag === INPUT_TAG.gamePointer) {
    writer.exact(input.x ?? 0, state.lastGameX).exact(input.y ?? 0, state.lastGameY);
    state.lastGameX = input.x ?? 0;
    state.lastGameY = input.y ?? 0;
    return;
  }
  writer.u8(input.flags).u8(input.target);
  if (input.tag === INPUT_TAG.keyDown || input.tag === INPUT_TAG.keyUp) {
    const bits =
      ((input.location ?? 0) & KEY_LOCATION_MASK) |
      (Number(input.repeat === true) << KEY_EVENT_BIT.repeat) |
      (Number(input.composing === true) << KEY_EVENT_BIT.composing);
    writer.u8(bits).varint(input.keyCode ?? 0).varint(input.which ?? 0).text(input.code ?? "").text(input.key ?? "");
  } else if (input.tag === INPUT_TAG.wheel) {
    writeMouse(writer, state, input);
    writer.u8(input.deltaMode ?? 0).exact(input.deltaX ?? 0).exact(input.deltaY ?? 0).exact(input.deltaZ ?? 0);
  } else if (input.tag === INPUT_TAG.visibility) writer.u8(input.state ?? 0);
  else if (input.tag === INPUT_TAG.pointerLock) writer.u8(input.lockTarget ?? TARGET.none);
  else if (input.tag === INPUT_TAG.view)
    for (const value of [input.innerWidth, input.innerHeight, input.pixelRatio, input.clientWidth, input.clientHeight, input.scrollX, input.scrollY])
      writer.exact(value ?? 0);
  else if (input.tag === INPUT_TAG.input) writer.text(input.value ?? "");
  else if (MOUSE_TAGS.includes(input.tag)) writeMouse(writer, state, input);
}

function writeStart(start: StartState) {
  const writer = new Writer()
    .u8(start.kind)
    .u32(start.pageFrame)
    .f64(start.randomCalls)
    .f64(start.dateReads)
    .f64(start.performanceReads)
    .f64(start.streamBytes)
    .u8(start.difficulty)
    .u8(Number(start.multiplayer))
    .bytes(start.mapHash.subarray(0, SHA256_BYTES))
    .u32(start.mapBytes)
    .longString(start.gameSettings);
  const view = start.view;
  for (const value of [view.innerWidth, view.innerHeight, view.pixelRatio, view.canvasWidth, view.canvasHeight, view.canvasLeft, view.canvasTop, view.canvasScale])
    writer.f64(value);
  writer.u8(start.pointerLock).f64(start.gamePointerX).f64(start.gamePointerY).u16(start.storage.length);
  for (const item of start.storage) writer.string(item.name).u8(item.flags).u32(item.bytes).longString(item.text);
  return chunk(CHUNK.start, writer.done());
}

function writeStreamEntries(writer: Writer, entries: StreamEntry[], state: StreamState, version: number) {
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
      const coarse = coarseFormOf(entry.value);
      const isRepeat = version >= 3 && state.lastPerformance !== null && Object.is(entry.value, state.lastPerformance);
      if (isRepeat) head(STREAM_KIND.performance, PERFORMANCE_FORM.repeatOffset + 1);
      else if (Number.isSafeInteger(micros) && micros / MICROSECONDS_PER_MS === entry.value && !Object.is(entry.value, -0)) {
        head(STREAM_KIND.performanceMicros, zigzag(micros - state.lastMicros));
        state.lastMicros = micros;
      } else if (version >= 3 && coarse) {
        head(STREAM_KIND.performance, PERFORMANCE_FORM.coarse);
        writer.varint(zigzag(coarse.tenths - state.lastTenths)).varint(zigzag(coarse.steps));
        state.lastTenths = coarse.tenths;
      } else {
        head(STREAM_KIND.performance, PERFORMANCE_FORM.raw);
        writer.f64(entry.value);
      }
      state.lastPerformance = entry.value;
    } else if (entry.kind === "random") head(STREAM_KIND.random, entry.count);
    else if (entry.kind === "toolRandom") head(STREAM_KIND.toolRandom, entry.count);
    else if (entry.kind === "message") {
      const encoded = new TextEncoder().encode(entry.text);
      head(STREAM_KIND.message, entry.connection);
      writer.varint(encoded.length).bytes(encoded);
    } else if (entry.kind === "command") {
      head(STREAM_KIND.tagged, INPUT_TAG.command);
      writer.text(entry.text);
    } else {
      if (version < 3) throw Error("Input entries need format version 3");
      head(STREAM_KIND.tagged, entry.input.tag);
      writeInput(writer, state, entry.input);
    }
  }
}

/** Write a recording, version 3 unless `parts.version` says otherwise. */
export function writeRecording(parts: RecordingParts): Uint8Array {
  const version = parts.version ?? FORMAT_VERSION;
  const pieces: Uint8Array[] = [new Writer().bytes(new TextEncoder().encode(MAGIC)).u8(version).done()];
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
    if (version >= 3)
      writer
        .longString(replay.features ?? "")
        .longString(replay.capabilities ?? "")
        .longString(replay.settingOwners ?? "")
        .longString(replay.binds ?? "");
    pieces.push(chunk(CHUNK.replay, writer.done()));
  }
  const streamState = freshStreamState();
  for (const part of parts.chunks) {
    const writer = new Writer();
    if (part.kind === "start") {
      if (version < 3) throw Error("A START chunk needs format version 3");
      pieces.push(writeStart(part.start));
    } else if (part.kind === "string") pieces.push(chunk(CHUNK.string, writer.u16(part.index).string(part.text).done()));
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
      if (part.restart) Object.assign(streamState, freshStreamState());
      writer.u32(part.frame).u8(Number(part.restart) << STREAM_RESTART_BIT);
      writeStreamEntries(writer, part.entries, streamState, version);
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
  const parts: RecordingParts = { version: recording.version, header: { ...recording.header }, chunks: [] };
  if (recording.replay) parts.replay = { ...recording.replay, firstRandoms: [...recording.replay.firstRandoms] };
  const firstFrame = recording.frames[0]?.frame ?? Infinity;
  const isEarly = (frame: number) => frame === PREAMBLE_FRAME || frame < firstFrame;
  for (const stream of recording.streams)
    if (isEarly(stream.frame)) parts.chunks.push({ kind: "stream", ...stream, entries: [...stream.entries] });
  if (recording.start) parts.chunks.push({ kind: "start", start: recording.start });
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
