import type { CDPSession, Page } from "playwright-core";
import { identifier } from "#oracle/names";
import { transition } from "#oracle/input";
import {
  EVENT_TAG,
  FIELD,
  INPUT_EVENT_TYPE,
  INPUT_FLAG,
  INPUT_TAG,
  hasBit,
  type InputEntry,
  NO_GUN,
  PRESENT,
  ROLE,
  emptySample,
  type RecordingParts,
  type StartState,
  type StreamEntry,
} from "#oracle/recording";
import { createHash } from "node:crypto";
import { inputsOf, sampleOf, type CharacterReading, type ReplayPlan } from "#oracle/recording-check";
import { pageEntries, pageParts, type InputSpec, type PageChunk, type TapFrame } from "#oracle/replay-page";

/**
 * The Node side of recording and replaying `.pb2ml` files: the input a
 * frame asks for and how it reaches the page, and the recording the tap's
 * frames make.
 *
 * Input goes through the page events the game handles: CDP key events
 * (main.js:1375 `onkeydown`, 1478 `onkeyup`), left button presses
 * (1482, 1540) and pointer moves (1340–1366 store the page position;
 * `$HpcIAA`, 1297–1331, turns it into the stage's `mouseX` and `mouseY`
 * when the next dispatch starts). The tick copies the pointer into
 * `mouse_x` (frame2.js:38330–38334) and aims the local character at
 * `(mouse_x − game.x) / game_scale` (frame2.js:33879–33880).
 */

/** One frame's input: held keys, the left button, the pointer in stage units, and keys pressed once. */
export type FrameInput = {
  keys: string[];
  button: boolean;
  /** The right button: recorded by version 3 only. */
  rightButton?: boolean;
  pointer: [number, number] | null;
  press: string[];
};

export const idleInput = (): FrameInput => ({ keys: [], button: false, pointer: null, press: [] });

/** What the page holds of the input so far. */
export type InputState = { keys: string[]; button: boolean; rightButton?: boolean; page: [number, number] };

export const startInput = (): InputState => ({ keys: [], button: false, rightButton: false, page: [400, 300] });

/** The stage's pointer bounds (main.js:1311–1319). */
const STAGE_WIDTH = 800;
const STAGE_HEIGHT = 400;

/** The canvas placement of main.js:871–877: the left and top offsets, the canvas width and its scale. */
const CANVAS = "[$TpplАТ, $HlсMАТ, game_canvas.width, $pHсOТc]";

export async function stageToPage(page: Page, [horizontal, vertical]: [number, number]): Promise<[number, number]> {
  const [left, top, width, scale] = await page.evaluate<[number, number, number, number]>(CANVAS);
  const factor = (width * scale) / STAGE_WIDTH;
  return [horizontal * factor + left, vertical * factor + top];
}

/** The camera and zoom the next tick aims with: `game.x`, `game.y` and `game_scale`. */
export async function camera(page: Page) {
  const expression =
    "[game[" + identifier("positionHorizontal") + "], game[" + identifier("positionVertical") + "], $оМMОО]";
  const [horizontal, vertical, scale] = await page.evaluate<[number, number, number]>(expression);
  return { horizontal, vertical, scale };
}

/**
 * The stage pointer that makes the local character aim at the recorded
 * aim of a frame: the aim point is the recorded position (1/8 px) plus the
 * recorded aim (whole px), so the replay is within half a pixel of it.
 */
export function pointerForAim(
  view: { horizontal: number; vertical: number; scale: number },
  position: [number, number],
  aim: [number, number],
): [number, number] {
  const target = [position[0] / 8 + aim[0], position[1] / 8 + aim[1]];
  const horizontal = Math.min(STAGE_WIDTH, Math.max(0, (target[0] ?? 0) * view.scale + view.horizontal));
  const vertical = Math.min(STAGE_HEIGHT, Math.max(0, (target[1] ?? 0) * view.scale + view.vertical));
  return [horizontal, vertical];
}

/** The key code of a key name: letters, digits and the named keys of input.ts. */
function keyEvent(key: string) {
  if (key === "Escape") return { key, code: key, windowsVirtualKeyCode: 27 };
  if (key === "Enter") return { key, code: key, windowsVirtualKeyCode: 13 };
  if (key === "Space") return { key: " ", code: key, windowsVirtualKeyCode: 32 };
  if (/^\d$/u.test(key)) return { key, code: "Digit" + key, windowsVirtualKeyCode: key.charCodeAt(0) };
  return { key: key.toLowerCase(), code: "Key" + key, windowsVirtualKeyCode: key.charCodeAt(0) };
}

/**
 * Send one frame's input: pointer, held keys, keys pressed once, then the
 * button. Mouse events finish only once virtual time moves, so they are
 * returned unawaited; await them after the next advance.
 */
export async function applyInput(session: CDPSession, page: Page, state: InputState, input: FrameInput) {
  const pending: Promise<unknown>[] = [];
  const buttons = Number(state.button);
  if (input.pointer) {
    const target = await stageToPage(page, input.pointer);
    if (target[0] !== state.page[0] || target[1] !== state.page[1]) {
      pending.push(session.send("Input.dispatchMouseEvent", { type: "mouseMoved", x: target[0], y: target[1], buttons }));
      state.page = target;
    }
  }
  await transition(session, state.keys, input.keys);
  state.keys = [...input.keys];
  for (const key of input.press) {
    await session.send("Input.dispatchKeyEvent", { type: "keyDown", ...keyEvent(key) });
    await session.send("Input.dispatchKeyEvent", { type: "keyUp", ...keyEvent(key) });
  }
  if (input.button !== state.button) {
    let type: "mousePressed" | "mouseReleased" = "mouseReleased";
    if (input.button) type = "mousePressed";
    pending.push(session.send("Input.dispatchMouseEvent", {
      type,
      x: state.page[0],
      y: state.page[1],
      button: "left",
      buttons: Number(input.button),
      clickCount: 1,
    }));
    state.button = input.button;
  }
  const right = input.rightButton === true;
  if (right !== (state.rightButton === true)) {
    let type: "mousePressed" | "mouseReleased" = "mouseReleased";
    if (right) type = "mousePressed";
    pending.push(session.send("Input.dispatchMouseEvent", {
      type,
      x: state.page[0],
      y: state.page[1],
      button: "right",
      buttons: (Number(state.button) * 1) | (Number(right) * 2),
      clickCount: 1,
    }));
    state.rightButton = right;
  }
  return pending;
}

/**
 * The digit key that puts `model` in the local character's hand, as the
 * weapon keys of frame2.js:27558–27584 do: 0 for no gun, else the slot
 * (`wep`) of a gun the character carries with that model. Null when no
 * carried gun has it.
 */
export async function weaponKey(page: Page, model: string | null) {
  if (model === null) return "0";
  const slot = await page.evaluate(
    ({ model, guns, players, local, wep }) => {
      const global = globalThis as unknown as Record<string, unknown>;
      const list = global[guns] as Record<string, unknown>[];
      const me = global[local] as number;
      void players;
      for (const gun of list) {
        if (!gun || !gun.io || gun.picken_by !== me || gun.model !== model) continue;
        return gun[wep] as number;
      }
      return null;
    },
    { model, guns: "$ОpMрс", players: identifier("mens"), local: identifier("MP_myid"), wep: "$cppее" },
  );
  if (slot === null || slot < 1 || slot > 9) return null;
  return String(slot);
}

/**
 * The input that replays the step to frame `index + 1`: the keys, button
 * and aim the local slot shows there (through a pause, those of the first
 * frame after it, which shows what the paused ticks read), and the weapon key when frame
 * `index`'s gun is not the one in hand (a weapon key acts at once, so its
 * gun shows in the frame sampled in the same dispatch).
 */
export async function replayInput(page: Page, plan: ReplayPlan, index: number, held: string | null) {
  const input = idleInput();
  let ahead = index + 1;
  while (plan.frames[ahead] && !plan.frames[ahead]?.written) ahead++;
  const next = plan.frames[ahead]?.slots.get(plan.localSlot);
  if (next) {
    const wanted = inputsOf(next);
    input.keys = wanted.keys;
    input.button = wanted.firing;
    if (
      next.horizontal !== null &&
      next.vertical !== null &&
      next.aimHorizontal !== null &&
      next.aimVertical !== null
    )
      input.pointer = pointerForAim(
        await camera(page),
        [next.horizontal, next.vertical],
        [next.aimHorizontal, next.aimVertical],
      );
  }
  const now = plan.frames[index]?.slots.get(plan.localSlot);
  if (now && now.gun !== null) {
    let model = null;
    if (now.gun !== NO_GUN) model = plan.strings[now.gun] ?? null;
    if (model !== held) {
      const key = await weaponKey(page, model);
      if (key) input.press.push(key);
    }
  }
  return input;
}

/** The DOM event of an input entry, with its recorded fields; null for tags the page is not given. */
export function inputSpecOf(at: number, input: InputEntry): InputSpec | null {
  const type = INPUT_EVENT_TYPE[input.tag];
  if (!type) return null;
  const modifiers = {
    shiftKey: hasBit(input.flags, INPUT_FLAG.shift),
    ctrlKey: hasBit(input.flags, INPUT_FLAG.ctrl),
    altKey: hasBit(input.flags, INPUT_FLAG.alt),
    metaKey: hasBit(input.flags, INPUT_FLAG.meta),
  };
  const base = { at, tag: input.tag, target: input.target, type };
  if (input.tag === INPUT_TAG.keyDown || input.tag === INPUT_TAG.keyUp)
    return {
      ...base,
      constructor: "KeyboardEvent",
      init: {
        ...modifiers,
        key: input.key,
        code: input.code,
        location: input.location,
        repeat: input.repeat,
        isComposing: input.composing,
        bubbles: true,
        cancelable: true,
        composed: true,
      },
      define: { keyCode: input.keyCode ?? 0, which: input.which ?? 0 },
    };
  if (input.tag === INPUT_TAG.focus || input.tag === INPUT_TAG.blur)
    return { ...base, constructor: "FocusEvent", init: { composed: true }, define: {} };
  const isMouse = input.clientX !== undefined;
  if (!isMouse) return null;
  const bubbles = true;
  const init: Record<string, unknown> = {
    ...modifiers,
    clientX: input.clientX,
    clientY: input.clientY,
    screenX: input.clientX,
    screenY: input.clientY,
    button: Math.max(0, input.button ?? 0),
    buttons: input.buttons,
    movementX: input.movementX,
    movementY: input.movementY,
    bubbles,
    cancelable: input.tag !== INPUT_TAG.pointerMove,
    composed: true,
  };
  const define = {
    button: input.button ?? 0,
    clientX: input.clientX ?? 0,
    clientY: input.clientY ?? 0,
    pageX: input.pageX ?? 0,
    pageY: input.pageY ?? 0,
    movementX: input.movementX ?? 0,
    movementY: input.movementY ?? 0,
  };
  if (input.tag === INPUT_TAG.pointerMove)
    return { ...base, constructor: "PointerEvent", init: { ...init, pointerId: 1, pointerType: "mouse", isPrimary: true, width: 1, height: 1 }, define };
  if (input.tag === INPUT_TAG.wheel)
    return {
      ...base,
      constructor: "WheelEvent",
      init: { ...init, deltaMode: input.deltaMode, deltaX: input.deltaX, deltaY: input.deltaY, deltaZ: input.deltaZ },
      define,
    };
  return { ...base, constructor: "MouseEvent", init, define };
}

/** The input events the replay gives the page before each frame's dispatch, by plan frame. */
export function pageInputs(plan: ReplayPlan): InputSpec[][] {
  return plan.frames.map((frame) =>
    pageParts(frame.entries)
      .inputs.map(({ at, input }) => inputSpecOf(at, input))
      .filter((spec): spec is InputSpec => spec !== null),
  );
}

/** The chunks the replay page serves, one per recorded frame. */
export function pageChunks(plan: ReplayPlan): PageChunk[] {
  return plan.frames.map((frame) => ({
    entries: pageEntries(frame.entries),
    randomsAtEnd: frame.randomsAtEnd,
    trailingToolRandoms: frame.trailingToolRandoms,
    lastDate: frame.lastDate,
    lastPerformance: frame.lastPerformance,
  }));
}

function streamOf(entries: [number, number][], inputs: InputEntry[]): StreamEntry[] {
  return entries.map(([kind, value]): StreamEntry => {
    if (kind === 0) return { kind: "date", value };
    if (kind === 1) return { kind: "performance", value };
    if (kind === 2) return { kind: "random", count: value };
    if (kind === 5) {
      const input = inputs[value];
      if (!input) throw Error("No input " + value + " in the tap");
      return { kind: "input", input };
    }
    return { kind: "toolRandom", count: value };
  });
}

/** The START state the tap read at the level's first frame, with the map text still in it. */
export type TapStart = Omit<StartState, "mapHash" | "mapBytes"> & { mapText: string };

/** Every record field and every present part, as the recorder writes them in singleplayer. */
export const ORACLE_PRESENT_FIELDS =
  (1 << FIELD.position) |
  (1 << FIELD.delta) |
  (1 << FIELD.velocity) |
  (1 << FIELD.aim) |
  (1 << FIELD.keys) |
  (1 << FIELD.state) |
  (1 << FIELD.hp) |
  (1 << FIELD.gun) |
  (1 << FIELD.control) |
  (1 << FIELD.crouch) |
  (1 << PRESENT.fireKey) |
  (1 << PRESENT.limpKey) |
  (1 << PRESENT.onGround);
const RECORDED_MASK = ORACLE_PRESENT_FIELDS & ~(1 << FIELD.delta) & ((1 << PRESENT.fireKey) - 1);
const STEP_SCALE = 1000;
const U16_MAX = 0xffff;

/**
 * The recording the tap's frames make, as the recorder writes it: the
 * stream from page load to the first frame, then per frame its stream
 * chunk and a full record of every character.
 */
export function recordingOf(
  options: { build: string; mapId: string; seed: number; firstRandoms: number[] },
  preamble: [number, number][],
  frames: TapFrame[],
  rest: [number, number][],
  inputs: InputEntry[] = [],
  tapStart: TapStart | null = null,
): RecordingParts {
  const first = frames.find((frame) => frame.written);
  const parts: RecordingParts = {
    header: {
      gameBuild: options.build,
      mapId: options.mapId,
      matchId: "",
      role: ROLE.singleplayer,
      ranked: false,
      startTime: 0,
      localSlot: first?.local ?? -1,
      filter: "all",
      presentFields: ORACLE_PRESENT_FIELDS,
    },
    replay: {
      seed: options.seed,
      firstRandoms: options.firstRandoms,
      randomCallsBefore: 0,
      complete: true,
      stock: 0,
      settings: "",
      features: "",
      capabilities: "",
      settingOwners: "",
      binds: "",
    },
    chunks: [{ kind: "stream", frame: 0xffffffff, restart: false, entries: streamOf(preamble, inputs) }],
  };
  if (tapStart) {
    const { mapText, ...rest } = tapStart;
    const mapHash = new Uint8Array(createHash("sha256").update(mapText, "utf8").digest());
    const mapBytes = new TextEncoder().encode(mapText).length;
    parts.chunks.push({ kind: "start", start: { ...rest, mapHash, mapBytes } });
  } else parts.version = 2;
  const strings = new Map<string, number>();
  const players = new Set<number>();
  let lastFrame = 0;
  for (const frame of frames) {
    lastFrame = frame.frame;
    if (frame.entries.length)
      parts.chunks.push({ kind: "stream", frame: frame.frame, restart: false, entries: streamOf(frame.entries, inputs) });
    if (!frame.written) continue;
    for (const reading of frame.readings) {
      if (players.has(reading.slot)) continue;
      players.add(reading.slot);
      parts.chunks.push({ kind: "player", slot: reading.slot, loginHash: new Uint8Array(8), team: 0, isLocal: reading.slot === frame.local });
    }
    const gunOf = (model: string | null) => {
      if (model === null) return NO_GUN;
      let index = strings.get(model);
      if (index === undefined) {
        index = strings.size;
        strings.set(model, index);
        parts.chunks.push({ kind: "string", index, text: model });
      }
      return index;
    };
    parts.chunks.push({
      kind: "frame",
      frame: {
        frame: frame.frame,
        time: 0,
        step: Math.min(U16_MAX, Math.round(frame.step * STEP_SCALE)),
        fps: frame.fps,
        flags: Number(frame.lite),
        records: frame.readings.map((reading: CharacterReading) => ({
          slot: reading.slot,
          mask: RECORDED_MASK,
          sample: { ...emptySample(), ...sampleOf(reading), gun: gunOf(reading.gunModel) },
        })),
      },
    });
  }
  if (rest.length) parts.chunks.push({ kind: "stream", frame: lastFrame, restart: false, entries: streamOf(rest, inputs) });
  parts.chunks.push({ kind: "event", event: { frame: lastFrame, tag: EVENT_TAG.end } });
  return parts;
}
