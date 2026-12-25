import { test } from "node:test";
import { deepStrictEqual } from "node:assert";
import { changedPackages, changedTests, imports, type Package } from "#check/changed";

const PACKAGES: Package[] = [
  { name: "pb2_js_number", directory: "crates/js_number", dependencies: [], library: true },
  { name: "pb2_game", directory: "crates/game", dependencies: ["pb2_js_number"], library: true },
  { name: "pb2_desktop", directory: "apps/desktop", dependencies: ["pb2_game"], library: false },
  { name: "xtask", directory: "tools/xtask", dependencies: [], library: false },
];

test("a changed crate runs with the packages that depend on it", () => {
  deepStrictEqual(changedPackages(["crates/game/src/lib.rs"], PACKAGES), ["pb2_desktop", "pb2_game"]);
});

test("a leaf package runs alone", () => {
  deepStrictEqual(changedPackages(["apps/desktop/src/main.rs"], PACKAGES), ["pb2_desktop"]);
});

test("a workspace file runs every package", () => {
  deepStrictEqual(changedPackages(["Cargo.lock"], PACKAGES), ["pb2_desktop", "pb2_game", "pb2_js_number", "xtask"]);
});

test("the mapping runs the packages that read it", () => {
  deepStrictEqual(changedPackages(["mapping/v1/names.json"], PACKAGES), ["pb2_desktop", "pb2_game", "xtask"]);
});

test("a Node test file next to the oracle runs no package", () => {
  deepStrictEqual(changedPackages(["tools/oracle/gun-scripts.test.ts"], PACKAGES), []);
  deepStrictEqual(changedPackages(["tools/oracle/replay-values.ts"], PACKAGES), ["pb2_desktop", "pb2_game"]);
});

test("a change outside every package runs none", () => {
  deepStrictEqual(changedPackages(["docs/style.md", "tools/inventory/gaps.ts"], PACKAGES), []);
});

test("imports resolve aliases and relative paths", () => {
  deepStrictEqual(imports("tools/inventory/progress.ts", 'import { a } from "#mapping/mapping";\nimport b from "./ranges.ts";\nimport c from "node:fs";'), [
    "tools/mapping/mapping.ts",
    "tools/inventory/ranges.ts",
  ]);
});

test("a test runs when a file it imports through another changed", () => {
  const files: Record<string, string> = {
    "tools/inventory/test.ts": 'import { progress } from "#inventory/progress";',
    "tools/inventory/progress.ts": 'import { readMapping } from "#mapping/mapping";',
    "tools/mapping/mapping.ts": "",
    "tools/naming/test.ts": 'import { rustName } from "#naming/rust";',
    "tools/naming/rust.ts": "",
  };
  const read = (file: string) => files[file] ?? null;
  const tests = ["tools/inventory/test.ts", "tools/naming/test.ts"];
  deepStrictEqual(changedTests(["tools/mapping/mapping.ts"], tests, read), ["tools/inventory/test.ts"]);
  deepStrictEqual(changedTests(["tools/naming/test.ts"], tests, read), ["tools/naming/test.ts"]);
  deepStrictEqual(changedTests(["package.json"], tests, read), tests);
  deepStrictEqual(changedTests(["README.md"], tests, read), []);
});
