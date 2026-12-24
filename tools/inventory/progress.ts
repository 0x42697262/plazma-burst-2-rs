import { existsSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { citations, docBlocks } from "#inventory/gaps";

/**
 * Generate `docs/progress.md`: how much of the original game is translated,
 * computed only from evidence in the repository, so it cannot drift.
 *
 * - Lines translated: the union of the original line ranges that Rust doc
 *   comments cite as `Original: <name>, game/scripts/<file>:<start>–<end>`,
 *   with every range and single line of a cited list (`citations` in
 *   `tools/inventory/gaps.ts`).
 * - Checked: checklist rows whose `function_checked` column is filled.
 * - Milestones: `checklist/milestones.json` names the functions each one
 *   needs; a milestone is done when every one of them is checked and every
 *   manual item is marked done.
 *
 * Script lengths come from `game/scripts` when present and are recorded in
 * `checklist/script-lines.json`, so a checkout without the game can still
 * check this page. Bundled third-party libraries are not counted.
 */
const OUTPUT = "docs/progress.md";
const CHECKLIST = "checklist/functions.tsv";
const MILESTONES = "checklist/milestones.json";
const LENGTHS = "checklist/script-lines.json";
const SCRIPTS = "game/scripts";
export const BUNDLED_LIBRARY = /\.min\.js$|easeljs-NEXT|localforage/u;
const RUST_ROOT = "crates/game/src";
const PERCENT_DIGITS = 1;
const PERCENT = 100;
const TOP_FILES = 12;
const DONE = "✅";
const PARTIAL = "⏳";
const NOT_STARTED = "❌";

interface ChecklistRow {
  file: string;
  start: number;
  end: number;
  original: string;
  rust: string;
  translated: string;
  checked: string;
}

interface Milestone {
  name: string;
  goal: string;
  functions: string[];
  manual: { what: string; done: boolean }[];
}

function rustFiles(directory: string): string[] {
  const files: string[] = [];
  for (const entry of readdirSync(directory, { withFileTypes: true })) {
    const path = join(directory, entry.name);
    if (entry.isDirectory()) files.push(...rustFiles(path));
    if (entry.isFile() && entry.name.endsWith(".rs")) files.push(path);
  }
  return files.sort();
}

/** Original lines cited by Rust doc comments, per game script. */
export function citedLines() {
  const lines = new Map<string, Set<number>>();
  for (const file of rustFiles(RUST_ROOT)) {
    for (const block of docBlocks(readFileSync(file, "utf8"))) {
      for (const { script, start, end } of citations(block)) {
        const set = lines.get(script) ?? new Set<number>();
        for (let line = start; line <= end; line++) set.add(line);
        lines.set(script, set);
      }
    }
  }
  return lines;
}

function checklistRows() {
  const [header, ...rows] = readFileSync(CHECKLIST, "utf8").trim().split("\n");
  const columns = header.split("\t");
  const at = (name: string) => columns.indexOf(name);
  return rows.map((row): ChecklistRow => {
    const cells = row.split("\t");
    return {
      file: cells[at("source_file")].replace("game/scripts/", ""),
      start: Number(cells[at("start_line")]),
      end: Number(cells[at("end_line")]),
      original: cells[at("original_name")],
      rust: cells[at("rust_name")],
      translated: cells[at("translated")],
      checked: cells[at("function_checked")],
    };
  });
}

/** Line counts of the game's own scripts. */
export function scriptLengths() {
  if (!existsSync(SCRIPTS)) {
    const recorded: Record<string, number> = JSON.parse(readFileSync(LENGTHS, "utf8"));
    return new Map(Object.entries(recorded));
  }
  const lengths = new Map<string, number>();
  const files = readdirSync(SCRIPTS, { recursive: true, encoding: "utf8" })
    .filter((file) => file.endsWith(".js") && !BUNDLED_LIBRARY.test(file))
    .sort();
  for (const file of files)
    lengths.set(file, readFileSync(join(SCRIPTS, file), "utf8").split("\n").length);
  return lengths;
}

function serializeLengths(lengths: Map<string, number>) {
  return JSON.stringify(Object.fromEntries(lengths), null, 2) + "\n";
}

function percent(part: number, whole: number) {
  if (whole === 0) return "0.0%";
  return ((PERCENT * part) / whole).toFixed(PERCENT_DIGITS) + "%";
}

function covered(lines: Map<string, Set<number>>, row: ChecklistRow) {
  const set = lines.get(row.file);
  if (!set) return 0;
  let count = 0;
  for (let line = row.start; line <= row.end; line++) if (set.has(line)) count++;
  return count;
}

function rowStatus(row: ChecklistRow, coveredLines: number) {
  if (row.checked) return DONE + " checked";
  const isWhole = coveredLines === row.end - row.start + 1;
  if (isWhole || (row.translated && coveredLines === 0)) return PARTIAL + " translated, not checked";
  if (coveredLines > 0) return PARTIAL + " partly translated";
  return NOT_STARTED + " not started";
}

function milestoneSection(
  milestone: Milestone,
  rows: Map<string, ChecklistRow>,
  lines: Map<string, Set<number>>,
) {
  const output: string[] = [];
  let total = 0;
  let translated = 0;
  let allChecked = true;
  const table = ["| Function | Original | Lines | Translated | Status |", "|---|---|---:|---:|---|"];
  for (const key of milestone.functions) {
    const row = rows.get(key);
    if (!row) throw Error("Milestone " + milestone.name + " names unknown function " + key);
    const length = row.end - row.start + 1;
    const coveredLines = covered(lines, row);
    total += length;
    translated += coveredLines;
    if (!row.checked) allChecked = false;
    table.push(
      "| `" + (row.rust || "?") + "` | `" + row.original + "` " + row.file + ":" + row.start + "–" + row.end +
        " | " + length + " | " + percent(coveredLines, length) + " | " + rowStatus(row, coveredLines) + " |",
    );
  }
  const manualDone = milestone.manual.every((item) => item.done);
  const manualStarted = milestone.manual.some((item) => item.done);
  let status = NOT_STARTED;
  if (allChecked && manualDone) status = DONE;
  else if (translated > 0 || manualStarted) status = PARTIAL;
  output.push("### " + status + " " + milestone.name, "", milestone.goal);
  if (milestone.functions.length > 0)
    output.push(
      "",
      "Translated: " + translated + " of " + total + " original lines (" + percent(translated, total) + ").",
      "",
      ...table,
    );
  for (const item of milestone.manual) {
    let mark = NOT_STARTED;
    if (item.done) mark = DONE;
    output.push("", "- " + mark + " " + item.what);
  }
  return output;
}

export function progress() {
  const lines = citedLines();
  const rows = checklistRows();
  const byKey = new Map(rows.map((row) => [row.file + ":" + row.start, row]));
  const lengths = scriptLengths();
  const milestones: Milestone[] = JSON.parse(readFileSync(MILESTONES, "utf8")).milestones;
  const checkedRows = rows.filter((row) => row.checked);
  const fileRows = [...lengths]
    .map(([script, length]) => ({ script, length, done: lines.get(script)?.size ?? 0 }))
    .filter((entry) => entry.done > 0 || entry.length > 0)
    .sort((first, second) => second.done - first.done || second.length - first.length || (first.script < second.script ? -1 : 1));
  const totalLines = fileRows.reduce((sum, entry) => sum + entry.length, 0);
  const totalDone = fileRows.reduce((sum, entry) => sum + entry.done, 0);
  const output = [
    "# Progress",
    "",
    "Generated by `node tools/inventory/progress.ts --write` from the Rust `Original:` citations,",
    "`checklist/functions.tsv` and `checklist/milestones.json`. Do not edit; CI fails when it is stale.",
    "",
    "## Summary",
    "",
    "| Measure | Value |",
    "|---|---:|",
    "| Original lines translated (all game scripts) | " + totalDone + " of " + totalLines + " (" + percent(totalDone, totalLines) + ") |",
    "| Functions checked against the original | " + checkedRows.length + " of " + rows.length + " |",
    "",
    "## Milestones",
    "",
  ];
  for (const milestone of milestones) output.push(...milestoneSection(milestone, byKey, lines), "");
  output.push(
    "## By file",
    "",
    "Scripts with the most translated lines first; the rest are not started.",
    "",
    "| Script | Translated lines | Total | Share |",
    "|---|---:|---:|---:|",
  );
  for (const entry of fileRows.slice(0, TOP_FILES))
    output.push("| " + entry.script + " | " + entry.done + " | " + entry.length + " | " + percent(entry.done, entry.length) + " |");
  output.push(
    "",
    "## Checked functions",
    "",
    "| Function | Original | Evidence |",
    "|---|---|---|",
  );
  for (const row of checkedRows)
    output.push("| `" + (row.rust || "?") + "` | `" + row.original + "` " + row.file + ":" + row.start + "–" + row.end + " | " + row.checked.replaceAll("|", "\\|") + " |");
  return output.join("\n") + "\n";
}

if (import.meta.main) {
  const content = progress();
  const lengths = serializeLengths(scriptLengths());
  if (process.argv.includes("--write")) {
    writeFileSync(OUTPUT, content);
    writeFileSync(LENGTHS, lengths);
  } else if (readFileSync(OUTPUT, "utf8") !== content || readFileSync(LENGTHS, "utf8") !== lengths)
    throw Error(OUTPUT + " is out of date: run node tools/inventory/progress.ts --write");
}
