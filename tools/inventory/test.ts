import test from "node:test";
import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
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

test("gaps lists the lines of a function its mapped items leave out", { skip: !existsSync("game/scripts/frame2.js") }, async () => {
  const { findGaps } = await import("#inventory/gaps");
  const item = (lines: string, incomplete: string) => ({
    item: "math_abs", kind: "fn", flash: [], notes: [],
    original: [{ description: "`$сTpНО`", file: "game/scripts/frame2.js", lines, note: "" }],
    incomplete: incomplete ? [{ file: "game/scripts/frame2.js", lines: incomplete }] : [],
  });
  const gapsOf = (lines: string, incomplete: string) => {
    const modules = [{ schema_version: 1, file: "crates/game/src/physics.rs", items: [item(lines, incomplete)] }];
    return findGaps(modules).filter((gap) => gap.row.original === "$сTpНО").map((gap) => [gap.lines, gap.untranslated]);
  };
  assert.deepEqual(gapsOf("5443–5448", ""), []);
  assert.deepEqual(gapsOf("5443–5445", ""), [[[5446, 5447], []]]);
  assert.deepEqual(gapsOf("5443–5445", "5446"), [[[5447], [5446]]]);
});
