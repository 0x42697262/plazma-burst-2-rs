import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { LEGACY_STATUS, STATUS_ROOT, serializeEvidence, statusKey, statusPath, type Evidence } from "#inventory/status";
import { LEGACY_MANUAL, MANUAL_ROOT, manualPath, serializeManual } from "#naming/manual";
import type { NameRow } from "#naming/propose";

/**
 * Keep the files that every translation edits apart, so two people who work
 * on different functions do not change the same lines:
 *
 * - `checklist/status.json` becomes one file per function under
 *   `checklist/status/` (`#inventory/status`).
 * - `names/manual.jsonl` becomes one file per name under `names/manual/`
 *   (`#naming/manual`).
 * - The module declarations of `crates/game/src/lib.rs` are sorted by name,
 *   one per paragraph, so a new module lands at its own place instead of
 *   the end of the file.
 *
 * The migration is deterministic and can run again: a legacy file that
 * comes back (a branch merged from before the split) is split again, its
 * rows replacing the files of the same function or name, and then removed.
 * Files it does not list are kept.
 *
 * Usage: `node tools/inventory/split.ts` checks that nothing is left to do
 * (CI); `--write` does it.
 */
export const LIBRARY = "crates/game/src/lib.rs";
const MODULE = /^(?:pub(?:\([a-z]+\))? )?mod ([a-z0-9_]+);$/u;
const ITEM_PREFIX = /^(?:#\[|\/\/\/)/u;
const MIGRATED_FILE_LIMIT = 5;

interface Change {
  path: string;
  content: string | null;
  note: string;
}

function readText(path: string) {
  if (!existsSync(path)) return null;
  return readFileSync(path, "utf8");
}

function filesUnder(directory: string): string[] {
  if (!existsSync(directory)) return [];
  const files: string[] = [];
  for (const entry of readdirSync(directory, { withFileTypes: true })) {
    const path = join(directory, entry.name);
    if (entry.isDirectory()) files.push(...filesUnder(path));
    else files.push(path);
  }
  return files.sort();
}

/** Changes that split `checklist/status.json` and rewrite every status file canonically. */
export function statusChanges(root: string) {
  const statusRoot = join(root, STATUS_ROOT);
  const legacyPath = join(root, LEGACY_STATUS);
  const wanted = new Map<string, string | null>();
  for (const path of filesUnder(statusRoot)) {
    const key = statusKey(path, statusRoot);
    wanted.set(path, serializeEvidence(key, JSON.parse(readFileSync(path, "utf8"))));
  }
  const legacy = readText(legacyPath);
  const changes: Change[] = [];
  if (legacy !== null) {
    const states: Record<string, Evidence> = JSON.parse(legacy);
    for (const [key, evidence] of Object.entries(states)) {
      const content = serializeEvidence(key, evidence);
      wanted.set(statusPath(key, statusRoot), content === "{}\n" ? null : content);
    }
    changes.push({ path: legacyPath, content: null, note: "split into " + STATUS_ROOT });
  }
  for (const [path, content] of wanted)
    if (readText(path) !== content) changes.push({ path, content, note: "status" });
  return changes;
}

/** Changes that split `names/manual.jsonl` and put every name file where its name says. */
export function manualChanges(root: string) {
  const manualRoot = join(root, MANUAL_ROOT);
  const legacyPath = join(root, LEGACY_MANUAL);
  const rows = new Map<string, NameRow>();
  const identity = (row: NameRow) => row.kind + "\t" + row.obfuscated;
  const existing = filesUnder(manualRoot);
  for (const path of existing) {
    const row: NameRow = JSON.parse(readFileSync(path, "utf8"));
    if (rows.has(identity(row))) throw Error(path + " names " + row.obfuscated + " a second time");
    rows.set(identity(row), row);
  }
  const legacy = readText(legacyPath);
  const changes: Change[] = [];
  if (legacy !== null) {
    for (const line of legacy.split("\n").filter(Boolean)) {
      const row: NameRow = JSON.parse(line);
      rows.set(identity(row), row);
    }
    changes.push({ path: legacyPath, content: null, note: "split into " + MANUAL_ROOT });
  }
  const wanted = new Map<string, string>();
  for (const row of rows.values()) {
    const path = manualPath(row, manualRoot);
    if (wanted.has(path)) throw Error("Two names would be written to " + path);
    wanted.set(path, serializeManual(row));
  }
  for (const path of existing)
    if (!wanted.has(path)) changes.push({ path, content: null, note: "moved" });
  for (const [path, content] of wanted)
    if (readText(path) !== content) changes.push({ path, content, note: "name" });
  return changes;
}

/**
 * `lib.rs` with its module declarations sorted by name, one per paragraph,
 * each with the attributes and doc lines above it. Everything before the
 * first declaration stays as it is; anything else after it is refused.
 */
export function sortModules(text: string) {
  const lines = text.replace(/\n+$/u, "").split("\n");
  const first = lines.findIndex((line) => ITEM_PREFIX.test(line) || MODULE.test(line));
  if (first < 0) return text;
  const header = lines.slice(0, first);
  while (header.length && header.at(-1) === "") header.pop();
  const items: { name: string; lines: string[] }[] = [];
  let pending: string[] = [];
  for (const [index, line] of lines.slice(first).entries()) {
    const declaration = MODULE.exec(line);
    if (declaration) {
      items.push({ name: declaration[1], lines: [...pending, line] });
      pending = [];
    } else if (ITEM_PREFIX.test(line)) pending.push(line);
    else if (line !== "" || pending.length)
      throw Error("Line " + (first + index + 1) + " is not a module declaration: " + line);
  }
  if (pending.length) throw Error("Attributes after the last module declaration");
  const names = new Set(items.map((item) => item.name));
  if (names.size !== items.length) throw Error("A module is declared twice");
  items.sort((left, right) => Buffer.compare(Buffer.from(left.name), Buffer.from(right.name)));
  const body = items.map((item) => item.lines.join("\n")).join("\n\n");
  return [...header, "", body].join("\n") + "\n";
}

export function moduleChanges(root: string) {
  const path = join(root, LIBRARY);
  const text = readText(path);
  if (text === null) return [];
  const sorted = sortModules(text);
  if (sorted === text) return [];
  return [{ path, content: sorted, note: "module declarations sorted" }];
}

export function changes(root: string) {
  return [...statusChanges(root), ...manualChanges(root), ...moduleChanges(root)];
}

export function apply(found: Change[]) {
  for (const change of found) {
    if (change.content === null) rmSync(change.path, { force: true });
    else {
      mkdirSync(dirname(change.path), { recursive: true });
      writeFileSync(change.path, change.content);
    }
  }
}

function summary(found: Change[]) {
  const byNote = new Map<string, Change[]>();
  for (const change of found) byNote.set(change.note, [...(byNote.get(change.note) ?? []), change]);
  const lines: string[] = [];
  for (const [note, list] of byNote) {
    const shown = list.slice(0, MIGRATED_FILE_LIMIT).map((change) => change.path).join(", ");
    let more = "";
    if (list.length > MIGRATED_FILE_LIMIT) more = " and " + (list.length - MIGRATED_FILE_LIMIT) + " more";
    lines.push(note + ": " + list.length + " (" + shown + more + ")");
  }
  return lines.join("\n");
}

if (import.meta.main) {
  const found = changes(".");
  if (process.argv.includes("--write")) {
    apply(found);
    if (found.length) console.log(summary(found));
  } else if (found.length) {
    console.error(summary(found));
    throw Error("The split layout is out of date: run node tools/inventory/split.ts --write");
  }
}
