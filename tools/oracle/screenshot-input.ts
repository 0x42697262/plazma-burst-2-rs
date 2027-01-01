/**
 * The input a screenshot capture gives the page (whole.ts with
 * `PB2_SCREENSHOT` and `PB2_SCREENSHOT_INPUT=<script.json>`) and the input
 * events the page got, which the desktop app's screenshot tests replay at
 * the same moments (`inputs.json`).
 *
 * A script is a JSON array of steps `{ "before": <dispatch>, "events": [...] }`:
 * the events are sent after dispatch `before - 1` ends and before the
 * frame of dispatch `before`, in order. An event is one of
 * `{ "move": [x, y] }` (the pointer to that page pixel), `{ "press": "left" }`,
 * `{ "release": "left" }` (a mouse button, `"left"` or `"right"`, at the
 * pointer), `{ "keyDown": "D" }` and `{ "keyUp": "D" }` (a letter, a digit,
 * `Space`, `Enter`, `Escape` or `Shift`).
 *
 * The page records each `keydown`, `keyup`, `mousedown`, `mouseup` and
 * `pointermove` its window gets, before the game's handlers, with the
 * dispatch count and `Date.now()` at it: the recorder is a capturing
 * listener that reads the event and runs no game code.
 */
import { readFile } from "node:fs/promises";
import type { CDPSession, Page } from "playwright-core";

/** A mouse button a script presses. */
export type Button = "left" | "right";

/** One input event of a script. */
export type ScriptEvent =
  | { move: [number, number] }
  | { press: Button }
  | { release: Button }
  | { keyDown: string }
  | { keyUp: string };

/** The events sent before one dispatch. */
export type ScriptStep = { before: number; events: ScriptEvent[] };

/** An input event as the page got it. */
export type PageInput = {
  type: "keydown" | "keyup" | "mousedown" | "mouseup" | "pointermove";
  keyCode: number;
  key: string;
  ctrlKey: boolean;
  button: number;
  pageX: number;
  pageY: number;
  /** The dispatches of the level before it. */
  dispatch: number;
  /** `Date.now()` at it. */
  now: number;
};

const BUTTONS: Button[] = ["left", "right"];
/** `MouseEvent.buttons` of each button held. */
const BUTTON_BITS: Record<Button, number> = { left: 1, right: 2 };
const NAMED_KEYS: Record<string, { key: string; code: string; windowsVirtualKeyCode: number }> = {
  Space: { key: " ", code: "Space", windowsVirtualKeyCode: 32 },
  Enter: { key: "Enter", code: "Enter", windowsVirtualKeyCode: 13 },
  Escape: { key: "Escape", code: "Escape", windowsVirtualKeyCode: 27 },
  Shift: { key: "Shift", code: "ShiftLeft", windowsVirtualKeyCode: 16 },
  Alt: { key: "Alt", code: "AltLeft", windowsVirtualKeyCode: 18 },
};

/** The key event fields of a script's key name; throws on another name. */
export function keyFields(name: string) {
  const named = NAMED_KEYS[name];
  if (named) return named;
  if (/^\d$/u.test(name)) return { key: name, code: "Digit" + name, windowsVirtualKeyCode: name.charCodeAt(0) };
  if (/^[A-Z]$/u.test(name)) return { key: name.toLowerCase(), code: "Key" + name, windowsVirtualKeyCode: name.charCodeAt(0) };
  throw Error("Unknown key " + JSON.stringify(name));
}

function checkEvent(event: unknown): ScriptEvent {
  if (typeof event !== "object" || event === null) throw Error("An event is not an object");
  const entries = Object.entries(event);
  if (entries.length !== 1) throw Error("An event has not one field: " + JSON.stringify(event));
  const [[kind, value]] = entries;
  if (kind === "move") {
    if (!Array.isArray(value) || value.length !== 2 || !value.every((part) => Number.isFinite(part)))
      throw Error("A move is not two numbers: " + JSON.stringify(event));
    return { move: [value[0], value[1]] };
  }
  if (kind === "press" || kind === "release") {
    if (!BUTTONS.includes(value)) throw Error("Unknown button: " + JSON.stringify(event));
    return kind === "press" ? { press: value } : { release: value };
  }
  if (kind === "keyDown" || kind === "keyUp") {
    if (typeof value !== "string") throw Error("A key is not a name: " + JSON.stringify(event));
    keyFields(value);
    return kind === "keyDown" ? { keyDown: value } : { keyUp: value };
  }
  throw Error("Unknown event: " + JSON.stringify(event));
}

/**
 * The steps of a script's text, checked: each `before` a whole number
 * from 2 (the first dispatch comes with the level's start) to
 * `dispatches`, rising.
 */
export function parseScript(text: string, dispatches: number): ScriptStep[] {
  const steps: unknown = JSON.parse(text);
  if (!Array.isArray(steps)) throw Error("A script is an array of steps");
  let last = 1;
  return steps.map((step) => {
    if (typeof step !== "object" || step === null) throw Error("A step is not an object");
    const { before, events } = step as { before: unknown; events: unknown };
    if (!Number.isInteger(before) || (before as number) <= last || (before as number) > dispatches)
      throw Error("A step's dispatch is not after the last one, from 2 to " + dispatches + ": " + JSON.stringify(before));
    last = before as number;
    if (!Array.isArray(events) || events.length === 0) throw Error("A step has no events");
    return { before: before as number, events: events.map(checkEvent) };
  });
}

/** The script of `path` for a screenshot of `dispatches` dispatches. */
export async function readScript(path: string, dispatches: number): Promise<ScriptStep[]> {
  return parseScript(await readFile(path, "utf8"), dispatches);
}

/** Where the pointer is and the buttons held, as the script left them. */
export type PointerState = { place: [number, number]; held: Set<Button> };

/**
 * Send `events` in order. Key events finish at once; mouse events finish
 * only once virtual time moves, so they are returned to be awaited after
 * the next advance (as replay-drive.ts `applyInput` does).
 */
export async function sendEvents(session: CDPSession, state: PointerState, events: ScriptEvent[]) {
  const pending: Promise<unknown>[] = [];
  const buttons = () => [...state.held].reduce((bits, button) => bits | BUTTON_BITS[button], 0);
  for (const event of events) {
    if ("move" in event) {
      state.place = event.move;
      pending.push(session.send("Input.dispatchMouseEvent", { type: "mouseMoved", x: event.move[0], y: event.move[1], buttons: buttons() }));
    } else if ("press" in event) {
      state.held.add(event.press);
      pending.push(session.send("Input.dispatchMouseEvent", {
        type: "mousePressed", x: state.place[0], y: state.place[1], button: event.press, buttons: buttons(), clickCount: 1,
      }));
    } else if ("release" in event) {
      state.held.delete(event.release);
      pending.push(session.send("Input.dispatchMouseEvent", {
        type: "mouseReleased", x: state.place[0], y: state.place[1], button: event.release, buttons: buttons(), clickCount: 1,
      }));
    } else if ("keyDown" in event) {
      await session.send("Input.dispatchKeyEvent", { type: "keyDown", ...keyFields(event.keyDown) });
    } else {
      await session.send("Input.dispatchKeyEvent", { type: "keyUp", ...keyFields(event.keyUp) });
    }
  }
  return pending;
}

/** Start recording the input events the page's window gets. */
export async function watchInputs(page: Page) {
  await page.evaluate(() => {
    const records: unknown[] = [];
    const random = Math.random as unknown as { dispatches(): number };
    // The page replaces the globals addEventListener (with the stage's),
    // KeyboardEvent and MouseEvent, so the listener is added through
    // EventTarget's own method and reads the fields by name.
    const record = (event: Event) => {
      const fields = event as unknown as Record<string, unknown>;
      const isKey = event.type.startsWith("key");
      records.push({
        type: event.type,
        keyCode: isKey ? fields.keyCode : 0,
        key: isKey ? fields.key : "",
        ctrlKey: fields.ctrlKey,
        button: isKey ? 0 : fields.button,
        pageX: isKey ? 0 : fields.pageX,
        pageY: isKey ? 0 : fields.pageY,
        dispatch: random.dispatches(),
        now: Date.now(),
      });
    };
    for (const type of ["keydown", "keyup", "mousedown", "mouseup", "pointermove"])
      EventTarget.prototype.addEventListener.call(window, type, record, { capture: true, passive: true });
    Object.defineProperty(Math.random, "inputs", { value: () => records.splice(0) });
  });
}

/** The input events the page got since the last call. */
export async function takeInputs(page: Page): Promise<PageInput[]> {
  return page.evaluate(() => (Math.random as unknown as { inputs(): PageInput[] }).inputs());
}
