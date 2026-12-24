import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";

/**
 * A fresh clone and CI have the committed fixtures and no local captures,
 * so every Rust replay that reads `tools/oracle/replay-values.ts` must skip
 * when that reader exits for missing evidence (crates/game/tests/evidence):
 * each call that waits for its output asks `evidence::is_missing`, and each
 * "no samples" assertion accepts `evidence::skipped()`.
 */
const TESTS = "crates/game/tests";
const READER = '.arg("tools/oracle/replay-values.ts")';
const COUNT_ASSERTION = /assert!\(\s*([a-z_.]+) > 0\s*(\|\|\s*evidence::skipped\(\)\s*)?,/gu;

function replayFiles() {
  return readdirSync(TESTS, { recursive: true, encoding: "utf8" })
    .filter((name) => name.endsWith(".rs"))
    .map((name) => join(TESTS, name))
    .filter((path) => readFileSync(path, "utf8").includes(READER))
    .sort();
}

test("every replay of replay-values.ts skips without evidence instead of failing", () => {
  const files = replayFiles();
  assert.ok(files.length > 0);
  const problems: string[] = [];
  for (const path of files) {
    const text = readFileSync(path, "utf8");
    const waits = text.split(READER).slice(1).filter((rest) => /^[^;]*\.output\(\)\?;/u.test(rest)).length;
    const asks = text.split("evidence::is_missing(&output)?").length - 1;
    if (asks < waits) problems.push(path + ": " + waits + " reads of replay-values.ts, " + asks + " ask evidence::is_missing");
    for (const match of text.matchAll(COUNT_ASSERTION)) {
      if (match[2]) continue;
      const line = text.slice(0, match.index).split("\n").length;
      problems.push(path + ":" + line + ": assert!(" + match[1] + " > 0 || evidence::skipped(), …)");
    }
  }
  assert.deepEqual(problems, []);
});
