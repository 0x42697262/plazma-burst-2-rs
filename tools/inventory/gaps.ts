import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { citedRanges, lineRanges, readMapping, type CitedRange, type MappedModule } from "#mapping/mapping";

/**
 * Lists the original lines a translated function skips. A function is
 * checked when its checklist row is translated, or when a mapped Rust item
 * cites it as a whole (its citation in `mapping/<build>/` describes it by its
 * name alone, `` `<name>` ``). Every line of its range that is not blank and
 * not only braces must be inside some citation of the same script, or among
 * the lines an item citing the function by its name declares `incomplete`
 * (the `# Incomplete` section its doc had). Exits 1 when a line is left,
 * printing each one.
 *
 * `--incomplete` also lists, per function, the lines declared incomplete that
 * no citation covers: what is left to translate.
 *
 * Usage: `node tools/inventory/gaps.ts [--incomplete]`
 */
const RUST_ROOT = "crates/game/src/";
const CHECKLIST = "checklist/functions.tsv";
const SCRIPTS = "game/scripts";
const WHOLE_NAME = /^`([^`]+)`$/u;
const BRACES_ONLY = /^[{}();,\s]*$/u;

interface Row { file: string; start: number; end: number; original: string; translated: string }

function readRows(): Row[] {
  const [header, ...rows] = readFileSync(CHECKLIST, "utf8").trim().split("\n");
  const columns = header.split("\t");
  const at = (name: string) => columns.indexOf(name);
  return rows.map((row) => {
    const cells = row.split("\t");
    return {
      file: cells[at("source_file")].replace("game/scripts/", ""),
      start: Number(cells[at("start_line")]),
      end: Number(cells[at("end_line")]),
      original: cells[at("original_name")],
      translated: cells[at("translated")],
    };
  });
}

/** Lines declared incomplete for a function, by the items that cite it by its name. */
function declaredLines(modules: MappedModule[], row: Row) {
  const declared = new Set<number>();
  for (const module of modules) {
    if (!module.file.startsWith(RUST_ROOT)) continue;
    for (const item of module.items) {
      const citesRow = item.original.some((citation) => {
        if (citation.description.match(WHOLE_NAME)?.[1] !== row.original) return false;
        if (citation.file !== "game/scripts/" + row.file) return false;
        return lineRanges(citation.lines).some(([start, end]) => end >= row.start && start <= row.end);
      });
      if (!citesRow) continue;
      for (const incomplete of item.incomplete) {
        if (incomplete.file !== "game/scripts/" + row.file) continue;
        for (const [start, end] of lineRanges(incomplete.lines)) for (let line = start; line <= end; line++) declared.add(line);
      }
    }
  }
  return declared;
}

export function findGaps(modules: MappedModule[] = readMapping()) {
  const cited: CitedRange[] = citedRanges(modules, RUST_ROOT);
  const rows = readRows();
  const checked = new Set<Row>();
  for (const row of rows) if (row.translated) checked.add(row);
  for (const citation of cited) {
    const name = citation.description.match(WHOLE_NAME)?.[1];
    if (!name) continue;
    const row = rows.find((candidate) => candidate.file === citation.script && candidate.original === name &&
      candidate.start <= citation.start && citation.start <= candidate.end);
    if (row) checked.add(row);
  }
  const covered = new Map<string, Set<number>>();
  for (const citation of cited) {
    const set = covered.get(citation.script) ?? new Set<number>();
    for (let line = citation.start; line <= citation.end; line++) set.add(line);
    covered.set(citation.script, set);
  }
  const sources = new Map<string, string[]>();
  const gaps: { row: Row; lines: number[]; untranslated: number[] }[] = [];
  for (const row of [...checked].sort((left, right) => left.file.localeCompare(right.file) || left.start - right.start)) {
    const path = join(SCRIPTS, row.file);
    if (!existsSync(path)) continue;
    if (!sources.has(row.file)) sources.set(row.file, readFileSync(path, "utf8").split("\n"));
    const source = sources.get(row.file) ?? [];
    const declared = declaredLines(modules, row);
    const set = covered.get(row.file) ?? new Set<number>();
    const lines: number[] = [];
    const untranslated: number[] = [];
    for (let line = row.start; line <= row.end; line++) {
      const text = source[line - 1] ?? "";
      if (BRACES_ONLY.test(text) || set.has(line)) continue;
      if (declared.has(line)) untranslated.push(line);
      else lines.push(line);
    }
    if (lines.length || untranslated.length) gaps.push({ row, lines, untranslated });
  }
  return gaps;
}

/** `10632, 10634–10636` for a sorted list. */
function ranges(lines: number[]) {
  const parts: string[] = [];
  let first = lines[0];
  let last = lines[0];
  for (const line of lines.slice(1).concat([Number.NaN])) {
    if (line === last + 1) {
      last = line;
      continue;
    }
    parts.push(first === last ? String(first) : first + "–" + last);
    first = line;
    last = line;
  }
  return parts.join(", ");
}

if (import.meta.main) {
  const found = findGaps();
  if (process.argv.includes("--incomplete")) {
    for (const { row, untranslated } of found) {
      if (untranslated.length)
        console.log(`${row.file}:${row.start}–${row.end} ${row.original}: ${untranslated.length} lines declared incomplete: ${ranges(untranslated)}`);
    }
  }
  const gaps = found.filter((entry) => entry.lines.length);
  for (const { row, lines } of gaps)
    console.log(`${row.file}:${row.start}–${row.end} ${row.original}: ${lines.length} uncited lines: ${ranges(lines)}`);
  if (gaps.length) {
    console.error(`gaps: ${gaps.length} translated functions skip original lines`);
    process.exit(1);
  }
  console.error("gaps: every translated function cites each of its lines");
}
