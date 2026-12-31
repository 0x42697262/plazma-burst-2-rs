import test from "node:test";
import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import { blurs, boxWindow, LARGEST_WINDOW } from "#oracle/filter-blurs";

const hasSource = existsSync("game/scripts/flash.js") && existsSync("game/_strings.js");

test("the box blur window reaches 255 above a deviation of 135.37", () => {
  assert.equal(boxWindow(135), 254);
  assert.equal(boxWindow(135.37), 254);
  assert.equal(boxWindow(135.38), 255);
  assert.equal(boxWindow(0.55), 1);
});

test("no filter the page can make blurs with a window above 254", { skip: !hasSource }, () => {
  const found = blurs();
  assert.deepEqual(found.aliases, [], "a blurring filter class referenced other than by new");
  assert.deepEqual(found.strings, [], "a blur written outside the two filters' toCSSFilter");
  assert.ok(found.constructions.length > 0);
  for (const entry of found.constructions) {
    assert.notEqual(entry.deviation, null, `${entry.file}:${entry.line} blurs by a value that is not constant: ${entry.source}`);
    assert.ok(boxWindow(entry.deviation ?? Infinity) <= LARGEST_WINDOW, `${entry.file}:${entry.line}`);
  }
  const largest = Math.max(...found.constructions.map((entry) => entry.deviation ?? Infinity));
  assert.equal(largest, 8);
});
