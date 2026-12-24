import test from "node:test";
import assert from "node:assert/strict";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { LIBRARY, apply, changes, sortModules } from "#inventory/split";
import { LEGACY_STATUS, STATUS_ROOT, readStatus, statusPath } from "#inventory/status";
import { LEGACY_MANUAL, MANUAL_ROOT, manualPath, readManual } from "#naming/manual";
import type { NameRow } from "#naming/propose";

function scratch() {
  return mkdtempSync(join(tmpdir(), "pb2-split-"));
}

function put(path: string, text: string) {
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, text);
}

function name(kind: NameRow["kind"], obfuscated: string, rust: string): NameRow {
  return {
    kind,
    obfuscated,
    rust,
    flash: "",
    script_line: null,
    flash_line: null,
    source: "manual",
    evidence: "test",
  };
}

test("the committed evidence and names survive a round trip through the legacy files", () => {
  const root = scratch();
  try {
    const states = readStatus();
    put(join(root, LEGACY_STATUS), JSON.stringify(Object.fromEntries(states), null, 2) + "\n");
    const rows = readManual();
    put(join(root, LEGACY_MANUAL), rows.map((row) => JSON.stringify(row)).join("\n") + "\n");
    apply(changes(root));
    assert.ok(!existsSync(join(root, LEGACY_STATUS)));
    assert.ok(!existsSync(join(root, LEGACY_MANUAL)));
    assert.deepEqual(readStatus(join(root, STATUS_ROOT)), states);
    assert.deepEqual(readManual(join(root, MANUAL_ROOT)), rows);
    assert.deepEqual(changes(root), []);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("a legacy status file replaces the functions it lists and keeps the others", () => {
  const root = scratch();
  const statusRoot = join(root, STATUS_ROOT);
  try {
    put(statusPath("frame2.js:10:0", statusRoot), '{"translated":"old"}');
    put(statusPath("frame2.js:20:4", statusRoot), '{"dead_candidate":"kept"}');
    put(statusPath("screens/Credits.js:30:2", statusRoot), '{"translated":"gone"}');
    put(join(root, LEGACY_STATUS), JSON.stringify({
      "frame2.js:10:0": { function_checked: "replay", translated: "new" },
      "screens/Credits.js:30:2": {},
    }));
    apply(changes(root));
    assert.equal(
      readFileSync(statusPath("frame2.js:10:0", statusRoot), "utf8"),
      '{\n  "translated": "new",\n  "function_checked": "replay"\n}\n',
    );
    assert.deepEqual(readStatus(statusRoot), new Map([
      ["frame2.js:10:0", { translated: "new", function_checked: "replay" }],
      ["frame2.js:20:4", { dead_candidate: "kept" }],
    ]));
    assert.deepEqual(changes(root), []);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("unknown evidence columns are refused", () => {
  const root = scratch();
  try {
    put(join(root, LEGACY_STATUS), JSON.stringify({ "frame2.js:10:0": { done: "yes" } }));
    assert.throws(() => changes(root), /Invalid checklist evidence at frame2.js:10:0/u);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("a legacy name replaces the file of the same identifier, even under a new Rust name", () => {
  const root = scratch();
  const manualRoot = join(root, MANUAL_ROOT);
  try {
    put(manualPath(name("global", "$first", "old_name"), manualRoot),
      JSON.stringify(name("global", "$first", "old_name")));
    put(manualPath(name("property", "$second", "speed"), manualRoot),
      JSON.stringify(name("property", "$second", "speed")));
    put(join(root, LEGACY_MANUAL), JSON.stringify(name("global", "$first", "new_name")) + "\n" +
      JSON.stringify(name("property", "$third", "r#type")) + "\n");
    apply(changes(root));
    assert.ok(!existsSync(join(manualRoot, "global", "old_name.json")));
    assert.ok(existsSync(join(manualRoot, "property", "type.json")));
    assert.deepEqual(readManual(manualRoot).map((row) => row.rust).sort(), ["new_name", "r#type", "speed"]);
    assert.deepEqual(changes(root), []);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("a name file in the wrong place is moved, and refused until then", () => {
  const root = scratch();
  const manualRoot = join(root, MANUAL_ROOT);
  try {
    put(join(manualRoot, "global", "wrong.json"), JSON.stringify(name("global", "$first", "right")));
    assert.throws(() => readManual(manualRoot), /holds global right/u);
    apply(changes(root));
    assert.deepEqual(readManual(manualRoot).map((row) => row.rust), ["right"]);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("module declarations are sorted with their attributes, one per paragraph", () => {
  const text = [
    "//! Docs.",
    "#![no_std]",
    "",
    "extern crate alloc;",
    "",
    "#[cfg(feature = \"physics\")]",
    "pub mod zeta;",
    "/// Private.",
    "mod beta;",
    "",
    "",
    "pub mod alpha;",
    "",
  ].join("\n");
  const sorted = sortModules(text);
  assert.equal(sorted, [
    "//! Docs.",
    "#![no_std]",
    "",
    "extern crate alloc;",
    "",
    "pub mod alpha;",
    "",
    "/// Private.",
    "mod beta;",
    "",
    "#[cfg(feature = \"physics\")]",
    "pub mod zeta;",
    "",
  ].join("\n"));
  assert.equal(sortModules(sorted), sorted);
  assert.throws(() => sortModules(text + "pub use alpha::Thing;\n"), /not a module declaration/u);
  assert.throws(() => sortModules(text + "pub mod alpha;\n"), /declared twice/u);
});

test("the committed layout needs no migration", () => {
  assert.ok(existsSync(LIBRARY));
  assert.deepEqual(changes("."), []);
});
