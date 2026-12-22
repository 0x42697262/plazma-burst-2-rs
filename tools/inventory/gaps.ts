import { existsSync, readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";

/**
 * Lists the original lines a translated function skips. A function is
 * checked when its checklist row is translated, or when a Rust doc comment
 * cites it as a whole (`Original: `<name>`, game/scripts/<file>:<lines>`,
 * the description being the name alone). Every line of its range that is
 * not blank and not only braces must be inside some `Original:` citation
 * of the same script, or inside a
 * range that the `# Incomplete` section of a doc comment citing the
 * function by its name declares (a sentence `Translated: …` there lists
 * what is done and is not read). Exits 1 when a line is left, printing each one.
 *
 * A citation is `Original: [<description>, ]game/scripts/<file>:` followed
 * by a list of ranges `N–M` and single lines `N`, separated by commas and
 * `and`, which may continue on the next doc line.
 *
 * `--incomplete` also lists, per function, the lines its `# Incomplete`
 * section declares and no citation covers: what is left to translate.
 *
 * Usage: `node tools/inventory/gaps.ts [--incomplete]`
 */
const RUST_ROOT = "crates/game/src";
const CHECKLIST = "checklist/functions.tsv";
const SCRIPTS = "game/scripts";
const LIST_ITEM = String.raw`\d+(?:[–-]\d+)?(?=[,.;)]|\s+and\s+\d|\s*$|\s*\n)`;
const CITATION = new RegExp(
  String.raw`Original: (?:([^\n]*?),? )?game\/scripts\/([^:\s]+):(\d+(?:[–-]\d+)?(?:(?:,\s*and|,|\s+and)\s+${LIST_ITEM})*)`,
  "gu",
);
const LIST_RANGE = /(\d+)(?:[–-](\d+))?/gu;
const WHOLE_NAME = /^`([^`]+)`$/u;
const BRACES_ONLY = /^[{}();,\s]*$/u;
const LINE_NUMBER = /(?:([A-Za-z0-9_/.]+\.js):)?(\d{2,6})(?:\s*[–-]\s*(\d{2,6}))?/gu;

interface Citation { script: string; start: number; end: number; description: string; block: number }

/** Every cited range of a doc block, one entry per range or single line of each list. */
export function citations(block: string) {
  const found: { script: string; start: number; end: number; description: string }[] = [];
  for (const match of block.matchAll(CITATION)) {
    const [, description, script, list] = match;
    for (const range of list.matchAll(LIST_RANGE)) {
      const [, start, end] = range;
      found.push({ script, start: Number(start), end: Number(end ?? start), description: (description ?? "").trim() });
    }
  }
  return found;
}
interface Row { file: string; start: number; end: number; original: string; translated: string }

function rustFiles(directory: string): string[] {
  const files: string[] = [];
  for (const entry of readdirSync(directory, { withFileTypes: true })) {
    const path = join(directory, entry.name);
    if (entry.isDirectory()) files.push(...rustFiles(path));
    if (entry.isFile() && entry.name.endsWith(".rs")) files.push(path);
  }
  return files.sort();
}

/** Doc comment blocks: consecutive `///` or `//!` lines. */
export function docBlocks(text: string): string[] {
  const blocks: string[] = [];
  let current: string[] = [];
  for (const line of text.split("\n")) {
    const match = line.match(/^\s*\/\/[/!] ?(.*)$/u);
    if (match) current.push(match[1]);
    else if (current.length) {
      blocks.push(current.join("\n"));
      current = [];
    }
  }
  if (current.length) blocks.push(current.join("\n"));
  return blocks;
}

/** The `# Incomplete` section of a doc block: up to the next heading. */
export function incompleteSection(block: string) {
  const start = block.indexOf("# Incomplete");
  if (start < 0) return "";
  const rest = block.slice(start + "# Incomplete".length);
  const next = rest.search(/\n# /u);
  const section = next < 0 ? rest : rest.slice(0, next);
  // "Translated: <lines>" lists what is done, not what is left out.
  return section.replace(/Translated:[\s\S]*?\.(?:\s|$)/gu, "");
}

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

export function findGaps() {
  const cited: Citation[] = [];
  const blocks: string[] = [];
  for (const file of rustFiles(RUST_ROOT)) {
    for (const block of docBlocks(readFileSync(file, "utf8"))) {
      const index = blocks.length;
      blocks.push(block);
      for (const citation of citations(block)) cited.push({ ...citation, block: index });
    }
  }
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
    const declared = new Set<number>();
    const scriptName = row.file.split("/").pop() ?? row.file;
    for (const citation of cited) {
      if (citation.script !== row.file || citation.end < row.start || citation.start > row.end) continue;
      if (citation.description.match(WHOLE_NAME)?.[1] !== row.original) continue;
      for (const match of incompleteSection(blocks[citation.block]).matchAll(LINE_NUMBER)) {
        const [, named, start, end] = match;
        if (named && !named.endsWith(scriptName)) continue;
        for (let line = Number(start); line <= Number(end ?? start); line++) declared.add(line);
      }
    }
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
