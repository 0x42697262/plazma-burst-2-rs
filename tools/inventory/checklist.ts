import { entries } from "#inventory/catalog";
import { MAP, readRows, type NameRow } from "#naming/propose";
import { readFileSync, writeFileSync } from "node:fs";

const output = "checklist/functions.tsv";
const statusFile = "checklist/status.json";
const evidenceColumns = [
  "named",
  "translated",
  "reviewed",
  "function_checked",
  "fuzz_checked",
  "dead_candidate",
];
const header = [
  "source_file",
  "start_line",
  "start_column",
  "end_line",
  "original_name",
  "rust_name",
  ...evidenceColumns,
];

const NAMED_SCRIPT = "frame2.js";

/** Rust names of `frame2.js` functions from the names map, by name and line. */
function functionNames() {
  const names = new Map<string, NameRow>();
  for (const row of readRows<NameRow>(MAP)) {
    if (row.kind !== "function" || row.script_line === null) continue;
    names.set(row.obfuscated + "@" + row.script_line, row);
  }
  return names;
}

export function checklist() {
  const names = functionNames();
  const states = new Map(Object.entries(JSON.parse(readFileSync(statusFile, "utf8"))));
  const rows = [header.join("\t")];
  for (const entry of entries("functions")) {
    const column = Number(entry.owner.slice(entry.owner.lastIndexOf(":") + 1));
    const state = states.get(entry.owner) ?? {};
    states.delete(entry.owner);
    if (
      Object.keys(state).some((key) => !evidenceColumns.includes(key)) ||
      Object.values(state).some((value) => typeof value !== "string" || /[\t\r\n]/u.test(value))
    )
      throw Error("Invalid checklist evidence at " + entry.owner);
    let named: NameRow | undefined;
    if (entry.file === NAMED_SCRIPT) named = names.get((entry.symbol ?? "") + "@" + entry.line);
    const evidence = evidenceColumns.map((name) => state[name] ?? "");
    if (named && !state.named) evidence[0] = "names/map.jsonl " + named.source;
    rows.push([
      "game/scripts/" + entry.file,
      entry.line,
      column,
      entry.end,
      entry.symbol ?? "",
      named?.rust ?? "",
      ...evidence,
    ].join("\t"));
  }
  if (states.size) throw Error("Unknown function location " + states.keys().next().value);
  return rows.join("\n") + "\n";
}

if (import.meta.main) {
  const content = checklist();
  if (process.argv.includes("--write")) writeFileSync(output, content);
  else process.stdout.write(content);
}
