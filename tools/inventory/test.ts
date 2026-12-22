import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { entries as rows } from "#inventory/catalog";
import { checklist } from "#inventory/checklist";
import { check } from "#inventory/check";
import { executions } from "#inventory/ranges";
test("source controls include X, Z, mouse and wheel with tick references", () => {
  const inputs = rows("inputs");
  const reads = JSON.parse(readFileSync("inventory/reads.json", "utf8"));
  for (const [line, code, variable] of [
    [27402, 88, "key_fall"],
    [27405, 90, "timeshift"],
    [27302, 86, "key_grab"],
  ]) {
    const row = inputs.find((item) => item.line === line && item.code === code);
    const write = row.writes.find((item) => item.name === variable);
    assert.ok(reads[write.symbol].length);
  }
  assert.ok(inputs.some((item) => item.code === "wheel"));
  assert.ok(inputs.some((item) => item.type === "button" && item.code === 2));
});
test("inventory anchors and ids are distinct", () => {
  const seen = new Set();
  for (const kind of [
    "inputs",
    "functions",
    "branches",
    "random",
    "settings",
    "initialization",
    "elements",
    "actions",
  ])
    for (const row of rows(kind)) {
      assert.ok(!seen.has(row.id), row.id);
      assert.ok(row.offset < row.limit && row.line <= row.end);
      seen.add(row.id);
    }
  assert.ok(
    rows("elements").some(
      (row) => row.tags?.includes("box") && row.name === "#x",
    ),
  );
  assert.ok(
    rows("functions").some(
      (row) => row.name === "Physics" && row.reach.includes("tick"),
    ),
  );
  assert.ok(
    rows("random").some(
      (row) => row.file === "frame2.js" && row.line === 33902,
    ),
  );
});

test("inventory and recording evidence match", async () => {
  await check();
});

test("an unexecuted V8 block overrides the enclosing count", () => {
  const outer = { startOffset: 10, endOffset: 40, count: 5 };
  const inner = { startOffset: 15, endOffset: 22, count: 0 };
  for (const ranges of [
    [outer, inner],
    [inner, outer],
  ]) {
    assert.equal(executions(ranges, 14), 5);
    assert.equal(executions(ranges, 15), 0);
    assert.equal(executions(ranges, 22), 5);
    assert.equal(executions(ranges, 40), 0);
  }
});

test("checklist includes anonymous and bundled functions with distinct positions", () => {
  const functions = rows("functions");
  const [, ...lines] = checklist().trimEnd().split("\n");
  assert.equal(lines.length, functions.length);
  const anchors = new Set();
  for (const line of lines) {
    const [file, start, column] = line.split("\t");
    const anchor = [file, start, column].join(":");
    assert.ok(!anchors.has(anchor), anchor);
    anchors.add(anchor);
  }
  assert.ok(functions.some((entry) => !entry.symbol));
  assert.ok(functions.some((entry) => entry.file === "libs/socket.io.min.js"));
  assert.equal(checklist(), readFileSync("checklist/functions.tsv", "utf8"));
});

test("gaps reads doc blocks and leaves the translated list out of # Incomplete", async () => {
  const { docBlocks, incompleteSection } = await import("#inventory/gaps");
  const blocks = docBlocks("/// First\n/// Original: `f`, game/scripts/frame2.js:10–20\nfn f() {}\n//! Crate\n");
  assert.deepEqual(blocks, ["First\nOriginal: `f`, game/scripts/frame2.js:10–20", "Crate"]);
  const section = incompleteSection("Load.\n\n# Incomplete\nTranslated: frame2.js:10–20, every block. Not translated: 14 and 16–17.\n\n# Errors\n99");
  assert.ok(!section.includes("10–20"));
  assert.ok(section.includes("16–17"));
  assert.ok(!section.includes("99"));
});

test("gaps reads every range and single line of a cited list", async () => {
  const { citations } = await import("#inventory/gaps");
  const lines = (text: string) => citations(text).map((entry) => [entry.description, entry.start, entry.end]);
  assert.deepEqual(lines("Original: game/scripts/frame2.js:4785 and 4783"), [["", 4785, 4785], ["", 4783, 4783]]);
  assert.deepEqual(lines("Original: block in `f`, game/scripts/frame2.js:10–12,\n30, 41 and 50–52\nNext"), [
    ["block in `f`", 10, 12], ["block in `f`", 30, 30], ["block in `f`", 41, 41], ["block in `f`", 50, 52],
  ]);
  assert.deepEqual(lines("Original: `f`, game/scripts/frame2.js:10–20, 12 calls"), [["`f`", 10, 20]]);
});
