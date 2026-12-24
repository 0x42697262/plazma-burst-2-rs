import { readFileSync } from "node:fs";
import { parseArgs } from "node:util";
import { entries } from "#inventory/catalog";
import { BUNDLED_LIBRARY, citedLines } from "#inventory/progress";

/**
 * Print small original functions nobody has translated yet, best first:
 * a list to pick a first function from. Reads only committed files
 * (`checklist/functions.tsv`, `inventory/functions.jsonl` and the Rust
 * `Original:` citations), so it needs no `game/`.
 *
 * A function is listed when its checklist row has no `translated` and no
 * `dead_candidate` evidence, no Rust doc comment cites any of its lines, it
 * is not in a bundled library, and it spans at most `--lines` lines. Ranked
 * by, in order: fewer callees still untranslated (a function whose callees
 * are done can be replayed on its own), called by a translated function
 * (it is next on a path the game already runs), reached during a game tick,
 * named in `names/map.jsonl`, and fewer lines. A call is followed only
 * where its name belongs to one function of the game.
 *
 * Usage: `node tools/inventory/first-functions.ts [--lines 30] [--count 15] [--script frame2.js]`
 */
const CHECKLIST = "checklist/functions.tsv";
const TICK = "tick";
const DEFAULT_LINES = "30";
const DEFAULT_COUNT = "15";
const MINIMUM_LINES = 3;

interface Candidate {
  key: string;
  file: string;
  start: number;
  end: number;
  original: string;
  rust: string;
  lines: number;
  untranslatedCallees: number;
  calledByTranslated: boolean;
  inTick: boolean;
}

function checklistRows() {
  const [header, ...rows] = readFileSync(CHECKLIST, "utf8").trim().split("\n");
  const columns = header.split("\t");
  return rows.map((row) => {
    const cells = row.split("\t");
    const cell = (name: string) => cells[columns.indexOf(name)];
    return {
      file: cell("source_file").replace("game/scripts/", ""),
      start: Number(cell("start_line")),
      column: Number(cell("start_column")),
      end: Number(cell("end_line")),
      original: cell("original_name"),
      rust: cell("rust_name"),
      translated: cell("translated"),
      dead: cell("dead_candidate"),
    };
  });
}

export function firstFunctions(maximumLines: number, script: string | undefined) {
  const cited = citedLines();
  const functions = entries("functions");
  const rows = new Map(checklistRows().map((row) => [row.file + ":" + row.start + ":" + row.column, row]));
  const isDone = (key: string) => {
    const row = rows.get(key);
    if (!row) return false;
    if (row.translated) return true;
    const lines = cited.get(row.file);
    if (!lines) return false;
    for (let line = row.start; line <= row.end; line++) if (lines.has(line)) return true;
    return false;
  };
  const bySymbol = new Map<string, string[]>();
  for (const entry of functions) {
    if (!entry.symbol) continue;
    bySymbol.set(entry.symbol, [...(bySymbol.get(entry.symbol) ?? []), entry.owner]);
  }
  const ownerOf = (symbol: string) => {
    const owners = bySymbol.get(symbol) ?? [];
    if (owners.length === 1) return owners;
    return [];
  };
  const calledByTranslated = new Set<string>();
  for (const entry of functions) {
    if (!isDone(entry.owner)) continue;
    for (const callee of entry.calls ?? []) for (const owner of ownerOf(callee)) calledByTranslated.add(owner);
  }
  const candidates: Candidate[] = [];
  for (const entry of functions) {
    const row = rows.get(entry.owner);
    if (!row || isDone(entry.owner) || row.dead || BUNDLED_LIBRARY.test(row.file)) continue;
    if (script && row.file !== script) continue;
    const lines = row.end - row.start + 1;
    if (lines < MINIMUM_LINES || lines > maximumLines) continue;
    const callees = new Set<string>((entry.calls ?? []).flatMap((callee: string) => ownerOf(callee)));
    callees.delete(entry.owner);
    candidates.push({
      key: entry.owner,
      file: row.file,
      start: row.start,
      end: row.end,
      original: row.original,
      rust: row.rust,
      lines,
      untranslatedCallees: [...callees].filter((callee) => !isDone(callee)).length,
      calledByTranslated: calledByTranslated.has(entry.owner),
      inTick: (entry.reach ?? []).includes(TICK),
    });
  }
  const rank = (candidate: Candidate) => [
    candidate.untranslatedCallees,
    Number(!candidate.calledByTranslated),
    Number(!candidate.inTick),
    Number(!candidate.rust),
    candidate.lines,
  ];
  return candidates.sort((first, second) => {
    const left = rank(first);
    const right = rank(second);
    const differs = left.findIndex((value, index) => value !== right[index]);
    if (differs >= 0) return left[differs] - right[differs];
    return first.key < second.key ? -1 : 1;
  });
}

if (import.meta.main) {
  const { values } = parseArgs({
    options: {
      lines: { type: "string", default: DEFAULT_LINES },
      count: { type: "string", default: DEFAULT_COUNT },
      script: { type: "string" },
    },
  });
  const found = firstFunctions(Number(values.lines), values.script);
  console.log("| Original | Lines | Rust name | Callees left | Called by translated code | In a tick |");
  console.log("|---|---:|---|---:|---|---|");
  for (const candidate of found.slice(0, Number(values.count))) {
    const name = candidate.original || "(anonymous)";
    const rust = candidate.rust || "—";
    let caller = "no";
    if (candidate.calledByTranslated) caller = "yes";
    let tick = "no";
    if (candidate.inTick) tick = "yes";
    console.log("| `" + name + "` " + candidate.file + ":" + candidate.start + "–" + candidate.end + " | " +
      candidate.lines + " | " + rust + " | " + candidate.untranslatedCallees + " | " + caller + " | " + tick + " |");
  }
  console.log("\n" + found.length + " untranslated functions of " + MINIMUM_LINES + " to " + values.lines +
    " lines. Read one with: node tools/naming/show.ts <frame2.js line>");
}
