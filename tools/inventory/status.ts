import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, relative, sep } from "node:path";
import { entries } from "#inventory/catalog";

/**
 * The checklist's evidence, one small JSON file per original function:
 * `checklist/status/<script>/<start line>-<start column>.json`, for the
 * checklist row `<script>:<start line>:<start column>`. Two people who
 * translate different functions write different files, so their changes
 * never touch the same lines. Each file holds the filled evidence columns
 * only, in checklist order; `node tools/inventory/split.ts --write` writes
 * them in that form.
 *
 * Usage, to set or clear evidence of one function:
 * `node tools/inventory/status.ts <script>:<line>[:<column>] <column>=<text> …`
 * An empty text clears that column; a file left empty is removed.
 */
export const STATUS_ROOT = "checklist/status";
export const LEGACY_STATUS = "checklist/status.json";
export const evidenceColumns = [
  "named",
  "translated",
  "reviewed",
  "function_checked",
  "fuzz_checked",
  "dead_candidate",
];
const FILE_NAME = /^(\d+)-(\d+)\.json$/u;
const KEY = /^(.+):(\d+):(\d+)$/u;
const JSON_INDENT = 2;

export type Evidence = Record<string, string>;

/** The status file of a checklist key, under `root`. */
export function statusPath(key: string, root = STATUS_ROOT) {
  const match = KEY.exec(key);
  if (!match) throw Error("Invalid checklist key " + key);
  const [, script, line, column] = match;
  return join(root, ...script.split("/"), line + "-" + column + ".json");
}

/** The checklist key of a status file, from its path under `root`. */
export function statusKey(path: string, root = STATUS_ROOT) {
  const parts = relative(root, path).split(sep);
  const match = FILE_NAME.exec(parts.at(-1) ?? "");
  if (parts.length < 2 || !match) throw Error("Unexpected status file " + path);
  return parts.slice(0, -1).join("/") + ":" + match[1] + ":" + match[2];
}

/** Every evidence column filled, in checklist order; refuses anything else. */
export function canonicalEvidence(key: string, evidence: Evidence) {
  const ordered: Evidence = {};
  for (const [column, value] of Object.entries(evidence)) {
    const isKnown = evidenceColumns.includes(column);
    const isPlainText = typeof value === "string" && !/[\t\r\n]/u.test(value);
    if (!isKnown || !isPlainText) throw Error("Invalid checklist evidence at " + key);
  }
  for (const column of evidenceColumns) {
    const value = evidence[column];
    if (value) ordered[column] = value;
  }
  return ordered;
}

/** The text of one status file. */
export function serializeEvidence(key: string, evidence: Evidence) {
  return JSON.stringify(canonicalEvidence(key, evidence), null, JSON_INDENT) + "\n";
}

function statusFiles(directory: string): string[] {
  if (!existsSync(directory)) return [];
  const files: string[] = [];
  for (const entry of readdirSync(directory, { withFileTypes: true })) {
    const path = join(directory, entry.name);
    if (entry.isDirectory()) files.push(...statusFiles(path));
    else files.push(path);
  }
  return files.sort();
}

/** Evidence of every function that has some, by checklist key. */
export function readStatus(root = STATUS_ROOT) {
  const states = new Map<string, Evidence>();
  for (const path of statusFiles(root)) {
    const key = statusKey(path, root);
    states.set(key, JSON.parse(readFileSync(path, "utf8")));
  }
  return states;
}

/** Write one function's evidence, or remove its file when none is left. */
export function writeEvidence(key: string, evidence: Evidence, root = STATUS_ROOT) {
  const path = statusPath(key, root);
  const ordered = canonicalEvidence(key, evidence);
  if (Object.keys(ordered).length === 0) {
    rmSync(path, { force: true });
    return;
  }
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, serializeEvidence(key, ordered));
}

/** The checklist key of `<script>:<line>[:<column>]`, from the inventory. */
function resolveKey(location: string) {
  if (KEY.test(location)) return location;
  const owners = entries("functions")
    .map((entry) => entry.owner as string)
    .filter((owner) => owner.startsWith(location + ":"));
  if (owners.length === 1) return owners[0];
  if (owners.length === 0) throw Error("No function starts at " + location);
  throw Error("Several functions start at " + location + ": " + owners.join(", "));
}

if (import.meta.main) {
  const [location, ...assignments] = process.argv.slice(2);
  if (!location || assignments.length === 0)
    throw Error("Usage: node tools/inventory/status.ts <script>:<line>[:<column>] <column>=<text> …");
  const key = resolveKey(location);
  const evidence = readStatus().get(key) ?? {};
  for (const assignment of assignments) {
    const separator = assignment.indexOf("=");
    if (separator < 0) throw Error("Expected <column>=<text>, got " + assignment);
    evidence[assignment.slice(0, separator)] = assignment.slice(separator + 1);
  }
  writeEvidence(key, evidence);
  console.log(statusPath(key));
}
