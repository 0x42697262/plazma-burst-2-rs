import test from "node:test";
import assert from "node:assert/strict";
import { firstFunctions } from "#inventory/first-functions";
import { readStatus } from "#inventory/status";

const MAXIMUM_LINES = 30;

test("first functions are small, untranslated and ranked by the callees left", () => {
  const found = firstFunctions(MAXIMUM_LINES, undefined);
  assert.ok(found.length > 0);
  const states = readStatus();
  for (const candidate of found) {
    assert.ok(candidate.lines <= MAXIMUM_LINES, candidate.key);
    assert.ok(!states.get(candidate.key)?.translated, candidate.key);
    assert.ok(!states.get(candidate.key)?.dead_candidate, candidate.key);
  }
  for (let index = 1; index < found.length; index++)
    assert.ok(found[index - 1].untranslatedCallees <= found[index].untranslatedCallees);
  assert.ok(firstFunctions(MAXIMUM_LINES, "frame2.js").every((candidate) => candidate.file === "frame2.js"));
});
