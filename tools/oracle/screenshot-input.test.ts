import { test } from "node:test";
import assert from "node:assert/strict";
import { keyFields, parseScript } from "#oracle/screenshot-input";

test("a script's steps are read in order with their events", () => {
  const steps = parseScript(
    JSON.stringify([
      { before: 2, events: [{ move: [700, 270] }, { press: "left" }] },
      { before: 10, events: [{ keyDown: "D" }, { release: "left" }, { keyUp: "Space" }] },
    ]),
    61,
  );
  assert.deepEqual(steps, [
    { before: 2, events: [{ move: [700, 270] }, { press: "left" }] },
    { before: 10, events: [{ keyDown: "D" }, { release: "left" }, { keyUp: "Space" }] },
  ]);
});

test("a step before the second dispatch, past the last or out of order is refused", () => {
  const step = (before: number) => ({ before, events: [{ press: "left" }] });
  assert.throws(() => parseScript(JSON.stringify([step(1)]), 61));
  assert.throws(() => parseScript(JSON.stringify([step(62)]), 61));
  assert.throws(() => parseScript(JSON.stringify([step(5), step(5)]), 61));
  assert.throws(() => parseScript(JSON.stringify([step(6), step(5)]), 61));
  assert.throws(() => parseScript(JSON.stringify([{ before: 3, events: [] }]), 61));
});

test("an unknown event, button or key is refused", () => {
  const steps = (event: unknown) => JSON.stringify([{ before: 3, events: [event] }]);
  assert.throws(() => parseScript(steps({ wheel: 1 }), 61));
  assert.throws(() => parseScript(steps({ press: "middle" }), 61));
  assert.throws(() => parseScript(steps({ keyDown: "F5" }), 61));
  assert.throws(() => parseScript(steps({ move: [1] }), 61));
  assert.throws(() => parseScript(steps({ move: [1, 2], press: "left" }), 61));
});

test("keys give the browser's key, code and key code", () => {
  assert.deepEqual(keyFields("D"), { key: "d", code: "KeyD", windowsVirtualKeyCode: 68 });
  assert.deepEqual(keyFields("2"), { key: "2", code: "Digit2", windowsVirtualKeyCode: 50 });
  assert.deepEqual(keyFields("Space"), { key: " ", code: "Space", windowsVirtualKeyCode: 32 });
});
