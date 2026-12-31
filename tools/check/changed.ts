import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { dirname, join, relative, resolve } from "node:path";

/**
 * What `tools/check.sh` checks for the files changed since `HEAD`: the Cargo
 * packages whose clippy and tests run, and the Node test files that run.
 *
 * - A package runs when a file under its directory changed, when a package it
 *   depends on runs, or when a file it reads outside its directory changed
 *   (`EXTRA_INPUTS`). A change to a workspace file (`Cargo.toml`,
 *   `Cargo.lock`, the toolchain, clippy or rustfmt settings) runs every package.
 * - A Node test file runs when it, or a file it imports (directly or through
 *   other imports, `#oracle/…` and relative paths alike), changed; a change to
 *   `package.json` runs them all.
 *
 * Usage: `node tools/check/changed.ts packages` prints `-p <name>` arguments
 * (or nothing); `library-packages` prints those of them that have a library,
 * whose doctests `cargo test --doc` runs; `node-tests` prints test files.
 */

export interface Package {
  name: string;
  /** The package directory, relative to the workspace root. */
  directory: string;
  /** Workspace packages it depends on, including dev-dependencies. */
  dependencies: string[];
  /** Whether it has a library target, the only kind with doctests. */
  library: boolean;
}

const WORKSPACE_FILES = new Set(["Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "clippy.toml", "rustfmt.toml", "deny.toml"]);
/** Files packages read outside their own directory, by path prefix. */
export const EXTRA_INPUTS: [string, string[]][] = [
  ["mapping/", ["pb2_game", "xtask"]],
  ["maps/", ["pb2_game", "pb2_desktop", "pb2_map_format"]],
  ["assets/", ["pb2_desktop", "pb2_asset_import_cli"]],
  ["tools/oracle/", ["pb2_game"]],
];
export const NODE_TESTS = [
  "tools/oracle/function-samples.test.ts",
  "tools/oracle/gun-scripts.test.ts",
  "tools/oracle/filter-blurs.test.ts",
  "tools/oracle/sprite-frames.test.ts",
  "tools/oracle/test.ts",
  "tools/oracle/recording.test.ts",
  "tools/oracle/evidence.test.ts",
  "tools/oracle/page-tasks.test.ts",
  "tools/oracle/lobby-clock.test.ts",
  "tools/oracle/screenshot-input.test.ts",
  "tools/inventory/test.ts",
  "tools/inventory/split.test.ts",
  "tools/inventory/first-functions.test.ts",
  "tools/naming/test.ts",
  "tools/mapping/test.ts",
  "tools/check/test.ts",
  "tools/assets/test.ts",
];
const IMPORT = /^\s*(?:import|export)\s[^;]*?from\s+["']([^"']+)["']/gmu;
const ALIAS = /^#(oracle|inventory|naming|mapping|check)\/(.+)$/u;

/** Packages to check: those changed, those reading changed inputs, and everything that depends on them. */
export function changedPackages(changed: string[], packages: Package[]) {
  if (changed.some((file) => WORKSPACE_FILES.has(file))) return packages.map((entry) => entry.name).sort();
  const selected = new Set<string>();
  for (const file of changed) {
    for (const entry of packages) if (file.startsWith(entry.directory + "/")) selected.add(entry.name);
    const isNodeTest = /(?:^|\/)(?:test|[\w-]+\.test)\.ts$/u.test(file);
    for (const [prefix, names] of EXTRA_INPUTS) if (file.startsWith(prefix) && !isNodeTest) for (const name of names) selected.add(name);
  }
  const known = new Set(packages.map((entry) => entry.name));
  for (const name of [...selected]) if (!known.has(name)) selected.delete(name);
  let grew = true;
  while (grew) {
    grew = false;
    for (const entry of packages) {
      if (selected.has(entry.name)) continue;
      if (entry.dependencies.some((dependency) => selected.has(dependency))) {
        selected.add(entry.name);
        grew = true;
      }
    }
  }
  return [...selected].sort();
}

/** The local files a TypeScript file imports, resolved against the repository root. */
export function imports(file: string, text: string) {
  const found: string[] = [];
  for (const match of text.matchAll(IMPORT)) {
    const target = match[1];
    const alias = target.match(ALIAS);
    if (alias) found.push(join("tools", alias[1], alias[2] + ".ts"));
    else if (target.startsWith(".")) found.push(relative(".", resolve(dirname(file), target)));
  }
  return found;
}

/** Test files to run: those whose own file or any file they import, at any depth, changed. */
export function changedTests(changed: string[], tests: string[], read: (file: string) => string | null) {
  if (changed.includes("package.json")) return [...tests];
  const changedSet = new Set(changed);
  const closures = new Map<string, Set<string>>();
  const closure = (start: string) => {
    const seen = new Set<string>();
    const pending = [start];
    while (pending.length) {
      const file = pending.pop() as string;
      if (seen.has(file)) continue;
      seen.add(file);
      const text = read(file);
      if (text !== null) pending.push(...imports(file, text));
    }
    return seen;
  };
  return tests.filter((test) => {
    if (!closures.has(test)) closures.set(test, closure(test));
    return [...(closures.get(test) ?? [])].some((file) => changedSet.has(file));
  });
}

function git(...parameters: string[]) {
  return execFileSync("git", parameters, { encoding: "utf8" }).split("\n").filter(Boolean);
}

/** Files changed since `HEAD`: modified, staged, deleted and untracked. */
export function changedFiles() {
  return [...new Set([...git("diff", "--name-only", "HEAD"), ...git("ls-files", "--others", "--exclude-standard")])].sort();
}

function workspacePackages(): Package[] {
  const metadata = JSON.parse(execFileSync("cargo", ["metadata", "--locked", "--no-deps", "--format-version=1"], { encoding: "utf8" }));
  const root = metadata.workspace_root;
  const names = new Set(metadata.packages.map((entry: { name: string }) => entry.name));
  type Metadata = { name: string; manifest_path: string; dependencies: { name: string }[]; targets: { kind: string[] }[] };
  return metadata.packages.map((entry: Metadata) => ({
    name: entry.name,
    directory: relative(root, dirname(entry.manifest_path)),
    dependencies: entry.dependencies.map((dependency) => dependency.name).filter((name) => names.has(name)),
    library: entry.targets.some((target) => target.kind.some((kind) => kind.endsWith("lib") || kind === "proc-macro")),
  }));
}

function readIfPresent(file: string) {
  if (!existsSync(file)) return null;
  return readFileSync(file, "utf8");
}

if (import.meta.main) {
  const changed = changedFiles();
  const mode = process.argv[2];
  if (mode === "packages" || mode === "library-packages") {
    const packages = workspacePackages();
    let selected = changedPackages(changed, packages);
    if (mode === "library-packages") selected = selected.filter((name) => packages.some((entry) => entry.name === name && entry.library));
    console.log(selected.map((name) => "-p " + name).join(" "));
  } else if (mode === "node-tests") {
    const present = NODE_TESTS.filter((file) => existsSync(file));
    for (const file of readdirSync("tools", { recursive: true, encoding: "utf8" }))
      if (/(?:^|\/)(?:test|[\w-]+\.test)\.ts$/u.test(file) && !present.includes(join("tools", file)))
        throw Error("tools/" + file + " is not in NODE_TESTS of tools/check/changed.ts");
    console.log(changedTests(changed, present, readIfPresent).join(" "));
  } else {
    console.error("Usage: node tools/check/changed.ts packages|library-packages|node-tests");
    process.exit(2);
  }
}
