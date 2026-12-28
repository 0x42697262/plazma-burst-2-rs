import { readFile } from "node:fs/promises";
import { INPUT_TAG, readRecording } from "#oracle/recording";
import { replayPlan } from "#oracle/recording-check";
import { inputSpecOf, pageInputs } from "#oracle/replay-drive";

/**
 * The key events a version 3 recording gives as an input script
 * (input-script.ts) before each tick, for the replay of the keys between
 * ticks (crates/game/tests/page_replay.rs): trace tick `t` is the dispatch
 * of level frame `t + 1`, whose input events come before it.
 *
 *     node tools/oracle/script-keys.ts <file.pb2ml>
 *
 * Prints one JSON line per tick that has key events: `tick` and `keys`,
 * each `{ down, keyCode, key, ctrl }` in the order the page got them. A
 * tick with any other input event (pointer, focus) is printed with
 * `other: true`. Nothing is written.
 */
const file = process.argv[2];
if (!file) {
  console.error("Usage: node tools/oracle/script-keys.ts <file.pb2ml>");
  process.exit(2);
}
const recording = readRecording(new Uint8Array(await readFile(file)));
const plan = replayPlan(recording);
const inputs = pageInputs(plan);
void inputSpecOf;
for (let frameIndex = 1; frameIndex < inputs.length; frameIndex++) {
  const specs = inputs[frameIndex] ?? [];
  if (!specs.length) continue;
  const keys = [];
  let other = false;
  for (const spec of specs) {
    if (spec.tag !== INPUT_TAG.keyDown && spec.tag !== INPUT_TAG.keyUp) {
      other = true;
      continue;
    }
    const init = spec.init as { key?: string; ctrlKey?: boolean };
    const define = spec.define as { keyCode?: number };
    keys.push({ down: spec.tag === INPUT_TAG.keyDown, keyCode: define.keyCode ?? 0, key: init.key ?? null, ctrl: Boolean(init.ctrlKey) });
  }
  console.log(JSON.stringify({ tick: frameIndex - 1, keys, ...(other ? { other } : {}) }));
}
