import test from "node:test";
import assert from "node:assert/strict";
import { INPUT_TAG, PREAMBLE_FRAME, TASK_TAG, type Recording, type StreamChunk } from "#oracle/recording";
import { pageTasks } from "#oracle/page-tasks";

/** A recording with these stream chunks and a save. */
function recordingOf(streams: StreamChunk[]): Recording {
  const page = { storage: [{ name: "plazma_burst2", flags: 0, bytes: 2, text: JSON.stringify({ framerate: 2 }) }] };
  return { streams, page } as unknown as Recording;
}

const frame = (id: number) => ({ kind: "task", tag: TASK_TAG.animationFrame, id, app: false }) as const;
const date = (value: number) => ({ kind: "date", value }) as const;

test("the two frame callbacks alternate and the tick is the frame its chunk ends in", () => {
  const tasks = pageTasks(recordingOf([
    { frame: PREAMBLE_FRAME, restart: false, entries: [frame(1), date(10), frame(2), date(11), date(12)] },
    { frame: 0, restart: false, entries: [frame(3), date(20), date(21), date(22)] },
    { frame: 1, restart: false, entries: [date(23), date(24), frame(4), date(30)] },
  ]));
  assert.deepEqual(tasks[0], { kind: "save", data: { framerate: 2 } });
  assert.deepEqual(tasks.slice(1).map((task) => task.kind === "frame" && [task.callback, task.dates, task.tick ?? null, task.tickAt ?? null]), [
    ["tick", [10], null, null],
    ["render", [11, 12], null, null],
    ["tick", [20, 21, 22, 23, 24], 0, 3],
    ["render", [30], 1, 1],
  ]);
});

test("an input event is a task of its own, with the reads after it; the recorder's pointer is left out", () => {
  const key = { tag: INPUT_TAG.keyDown, flags: 0, target: 2, keyCode: 68, repeat: false };
  const pointer = { tag: INPUT_TAG.gamePointer, flags: 0, target: 7, x: 1, y: 2 };
  const tasks = pageTasks(recordingOf([
    { frame: PREAMBLE_FRAME, restart: false, entries: [frame(1), date(10), { kind: "input", input: key }, date(11)] },
    { frame: 0, restart: false, entries: [frame(2), date(12), { kind: "input", input: pointer }] },
  ]));
  assert.equal(tasks.length, 4);
  assert.deepEqual(tasks[3], { kind: "frame", callback: "render", dates: [12], tick: 0, tickAt: 1 });
  assert.deepEqual(tasks[2], { kind: "input", dates: [11], tag: INPUT_TAG.keyDown, flags: 0, target: 2, keyCode: 68, repeat: false,
    pageX: undefined, pageY: undefined, button: undefined, innerWidth: undefined, innerHeight: undefined });
});
