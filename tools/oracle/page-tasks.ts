/**
 * The page's tasks of a version 5 `.pb2ml` recording, in order from page
 * load, for the replay of the window's own path
 * (crates/game/tests/page_replay.rs).
 *
 *     node tools/oracle/page-tasks.ts <file.pb2ml>
 *
 * Prints one JSON line per task. The first line is the save the page
 * started with (`kind: "save"`, the PAGE chunk's `plazma_burst2` item).
 * Then each task of the stream: an animation frame of the game loop
 * (`kind: "frame"`, `callback` "tick" for the first of the two callbacks
 * main.js:1278–1295 requests each frame and "render" for the second: they
 * alternate, the first first), a timer (`kind: "timeout"` with its
 * delay), an input event the page got (`kind: "input"` with the fields its
 * handlers read; the stream writes it where the browser dispatched it),
 * and any other task (`kind: "other"`, such as a sound's `ended`). Each
 * carries `dates`, the `Date.now()` values the page read during it, in
 * order. The frame during which the recorder's frame listener wrote
 * frame `t` (the dispatch of tick `t`) has `tick: t` and `tickAt`, the
 * number of its reads before that listener ran.
 *
 * The recorder's own tasks (`app`) are `other`; its game pointer
 * entries, which its frame listener writes, are left out. Nothing is written; the save goes to stdout only, for the test
 * that reads it.
 */
import { readFile } from "node:fs/promises";
import { INPUT_TAG, PREAMBLE_FRAME, TASK_TAG, readRecording, type InputEntry, type Recording } from "#oracle/recording";

/** The localStorage item of the game's save. */
const SAVE_ITEM = "plazma_burst2";

/** The input fields the page's handlers read. */
type InputFields = Pick<InputEntry, "tag" | "flags" | "target" | "keyCode" | "repeat" | "pageX" | "pageY" | "button" | "innerWidth" | "innerHeight">;

export type PageTask =
  | { kind: "save"; data: Record<string, unknown> }
  | { kind: "frame"; callback: "tick" | "render"; dates: number[]; tick?: number; tickAt?: number }
  | { kind: "timeout"; delay: number; dates: number[] }
  | ({ kind: "input"; dates: number[] } & InputFields)
  | { kind: "other"; dates: number[] };

/** The fields of an input entry the page's handlers read. */
function inputFields(input: InputEntry): InputFields {
  const { tag, flags, target, keyCode, repeat, pageX, pageY, button, innerWidth, innerHeight } = input;
  return { tag, flags, target, keyCode, repeat, pageX, pageY, button, innerWidth, innerHeight };
}

/** The save's `data` object of the recording's PAGE chunk, empty without one. */
export function saveOf(recording: Recording): Record<string, unknown> {
  const item = recording.page?.storage.find((stored) => stored.name === SAVE_ITEM);
  if (!item) return {};
  return JSON.parse(item.text) as Record<string, unknown>;
}

/** The page's tasks of a recording, in order, after its save. */
export function pageTasks(recording: Recording): PageTask[] {
  const tasks: PageTask[] = [{ kind: "save", data: saveOf(recording) }];
  let current: PageTask | null = null;
  let isTickCallback = true;
  const start = (task: PageTask) => {
    tasks.push(task);
    current = task;
  };
  for (const chunk of recording.streams) {
    for (const entry of chunk.entries) {
      if (entry.kind === "task") {
        if (entry.tag === TASK_TAG.animationFrame && !entry.app) {
          start({ kind: "frame", callback: isTickCallback ? "tick" : "render", dates: [] });
          isTickCallback = !isTickCallback;
        } else if (entry.tag === TASK_TAG.timeout && !entry.app) {
          start({ kind: "timeout", delay: entry.delay ?? 0, dates: [] });
        } else {
          start({ kind: "other", dates: [] });
        }
      } else if (entry.kind === "input") {
        if (entry.input.tag !== INPUT_TAG.gamePointer) start({ kind: "input", dates: [], ...inputFields(entry.input) });
      } else if (entry.kind === "date") {
        if (current === null) start({ kind: "other", dates: [] });
        (current as unknown as { dates: number[] }).dates.push(entry.value);
      }
    }
    const isFrameChunk = chunk.frame !== PREAMBLE_FRAME && !chunk.afterSample;
    if (isFrameChunk && current !== null) {
      const task = current as PageTask;
      if (task.kind !== "frame") throw Error(`frame ${chunk.frame} was written outside an animation frame (${task.kind})`);
      task.tick = chunk.frame;
      task.tickAt = task.dates.length;
    }
  }
  return tasks;
}

if (import.meta.main) {
  const [path] = process.argv.slice(2);
  if (!path) throw Error("Usage: node tools/oracle/page-tasks.ts <file.pb2ml>");
  const recording = readRecording(new Uint8Array(await readFile(path)));
  for (const task of pageTasks(recording)) process.stdout.write(JSON.stringify(task) + "\n");
}
