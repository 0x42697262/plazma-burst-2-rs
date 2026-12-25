import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname } from "node:path";
import { outline, type DocBlock } from "#mapping/outline";
import { splitCitations, type Citation, type FlashCitation } from "#mapping/citations";
import { rewriteLines, type ProseContext } from "#mapping/prose";
import { emptyTable, flashAliases, harnessNames, identifiers, itemNames, offer, proseAliases, stringNames, uniqueNames, type NameTable } from "#mapping/names";
import {
  BUILD,
  MANIFEST,
  MANUAL_NAMES,
  NAMES,
  canonicalLines,
  incompleteLines,
  mappingPath,
  readManualNames,
  readModule,
  serializeManifest,
  serializeModule,
  serializeNames,
  type MappedItem,
  type MappedModule,
} from "#mapping/mapping";

/**
 * Moves every reference to the original game out of the Rust sources and into
 * `mapping/<build>/`, once:
 *
 * - each `Original:` and `Flash:` doc line becomes an entry of the documented
 *   item in `mapping/<build>/rust/<file>.json`, with the lines an
 *   `# Incomplete` section declares;
 * - prose that cites a script or names an obfuscated identifier is rewritten
 *   (`#mapping/prose`), and the paragraph as it was is kept with the item
 *   (`notes`);
 * - `mapping/<build>/names.json` lists the readable name of every obfuscated
 *   identifier the sources mention (`#mapping/names`), plus the names given by
 *   hand in `mapping/<build>/manual-names.json`.
 *
 * Deterministic and safe to run again: entries are merged into the mapping
 * files that exist, and a file with nothing left to move is not changed.
 *
 * Usage: `node tools/mapping/migrate.ts` reports what it would do and the
 * identifiers it cannot name; `--write` does it; `--mapping-only` writes the
 * mapping and leaves the Rust sources as they are.
 */
const CHECKLIST = "checklist/functions.tsv";
const NAMES_MAP = "names/map.jsonl";
const ORACLE_NAMES = "tools/oracle/names.json";
const STRINGS = "game/_strings.js";

interface ChecklistRow {
  file: string;
  start: number;
  end: number;
  original: string;
  rust: string;
}

interface Parsed {
  file: string;
  source: string;
  blocks: { block: DocBlock; kept: string[]; citations: Citation[]; flash: FlashCitation[] }[];
}

export function rustSources() {
  const listed = execFileSync("git", ["ls-files", "--cached", "--others", "--exclude-standard", "*.rs"], { encoding: "utf8" });
  return [...new Set(listed.trim().split("\n").filter(Boolean))].filter((file) => existsSync(file)).sort();
}

function checklistRows(): ChecklistRow[] {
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
      rust: cells[at("rust_name")],
    };
  });
}

function parse(files: string[]): Parsed[] {
  return files.map((file) => {
    const source = readFileSync(file, "utf8");
    const blocks = outline(source).map((block) => ({ block, ...splitCitations(block.text) }));
    return { file, source, blocks };
  });
}

/**
 * Names that hold in one Rust file only: those its own prose and items give,
 * and the names given by hand for that file. The obfuscator reuses the names
 * of locals across functions, so a local's name from one file must not
 * rename the same identifier in another.
 */
export function fileTables(parsed: Parsed[]) {
  const tables = new Map<string, NameTable>();
  const manual = Object.entries(readManualNames());
  for (const { file, blocks } of parsed) {
    const table = emptyTable();
    for (const [key, entry] of manual) {
      const [obfuscated, scope] = key.split(" ");
      if (scope === file) offer(table, obfuscated, entry.name, "manual");
    }
    for (const [key, entry] of manual) if (!key.includes(" ")) offer(table, key, entry.name, "manual");
    for (const { block } of blocks) for (const [obfuscated, name] of proseAliases(block.text.join("\n"))) offer(table, obfuscated, name, "prose");
    for (const { block, kept, citations } of blocks) for (const [obfuscated, name] of itemNames(block, citations, kept)) offer(table, obfuscated, name, "item");
    for (const { block } of blocks) for (const [obfuscated, name] of flashAliases(block.text.join("\n"))) offer(table, obfuscated, name, "flash");
    tables.set(file, table);
  }
  return tables;
}

/** The readable name table from every source `#mapping/names` lists. */
export function nameTable(parsed: Parsed[]): NameTable {
  const table = emptyTable();
  for (const [key, entry] of Object.entries(readManualNames())) if (!key.includes(" ")) offer(table, key, entry.name, "manual");
  for (const line of readFileSync(NAMES_MAP, "utf8").trim().split("\n")) {
    const row = JSON.parse(line);
    if (row.rust) offer(table, row.obfuscated, row.rust, "names/map.jsonl");
  }
  for (const row of JSON.parse(readFileSync(ORACLE_NAMES, "utf8"))) offer(table, row.identifier, row.name, "tools/oracle/names.json");
  if (!existsSync(STRINGS)) throw Error(STRINGS + " is missing: the migration needs the pinned game (sh tools/setup.sh)");
  for (const [obfuscated, value] of stringNames(readFileSync(STRINGS, "utf8"))) offer(table, obfuscated, value, STRINGS);
  for (const { blocks } of parsed)
    for (const { block } of blocks) for (const [obfuscated, name] of proseAliases(block.text.join("\n"))) offer(table, obfuscated, name, "prose");
  const candidates = new Map<string, Map<string, string>>();
  const propose = (obfuscated: string, name: string, source: string) => {
    const names = candidates.get(obfuscated) ?? new Map<string, string>();
    if (!names.has(name)) names.set(name, source);
    candidates.set(obfuscated, names);
  };
  for (const { blocks } of parsed)
    for (const { block, kept, citations } of blocks) for (const [obfuscated, name] of itemNames(block, citations, kept)) propose(obfuscated, name, "item");
  for (const { blocks } of parsed)
    for (const { block } of blocks) for (const [obfuscated, name] of flashAliases(block.text.join("\n"))) propose(obfuscated, name, "flash");
  for (const { file, source } of parsed)
    if (file.includes("/tests/")) for (const [obfuscated, name] of harnessNames(source)) propose(obfuscated, name, "harness");
  for (const [obfuscated, names] of candidates) {
    if (names.size !== 1) continue;
    const [[name, source]] = [...names];
    offer(table, obfuscated, name, source);
  }
  return table;
}

/** The innermost translated function or checklist name that holds a script line. */
function functionFinder(parsed: Parsed[], rows: ChecklistRow[]) {
  const cited: { file: string; start: number; end: number; name: string }[] = [];
  for (const { blocks } of parsed)
    for (const { block, citations } of blocks) {
      if (block.kind !== "fn") continue;
      const name = block.item.split("::").slice(-2).join("::").replace(/#\d+$/u, "").replace(/^<([^ ]+) as [^>]+>::/u, "$1::");
      for (const citation of citations) {
        const script = citation.file.replace(/^game\/scripts\//u, "").replace(/^game\//u, "");
        for (const match of citation.lines.matchAll(/(\d+)(?:\s*[–-]\s*(\d+))?/gu))
          cited.push({ file: script, start: Number(match[1]), end: Number(match[2] ?? match[1]), name });
      }
    }
  return (script: string, line: number) => {
    const containing = cited.filter((entry) => entry.file === script && entry.start <= line && line <= entry.end);
    containing.sort((left, right) => left.end - left.start - (right.end - right.start));
    if (containing.length) return containing[0].name;
    const named = rows.filter((row) => row.file === script && row.rust && row.start <= line && line <= row.end);
    named.sort((left, right) => left.end - left.start - (right.end - right.start));
    return named[0]?.rust;
  };
}

export interface Migration {
  modules: Map<string, MappedModule>;
  rewritten: Map<string, string>;
  unresolved: Map<string, string[]>;
  emptied: string[];
  table: NameTable;
}

export function migrate(files: string[]): Migration {
  const parsed = parse(files);
  const rows = checklistRows();
  const table = nameTable(parsed);
  const scoped = fileTables(parsed);
  const functionAt = functionFinder(parsed, rows);
  const modules = new Map<string, MappedModule>();
  const rewritten = new Map<string, string>();
  const unresolved = new Map<string, string[]>();
  const emptied: string[] = [];
  for (const { file, source, blocks } of parsed) {
    const module = readModule(file);
    const lines = source.split("\n");
    const local = scoped.get(file);
    const context: ProseContext = {
      readable: (obfuscated) => local?.names.get(obfuscated)?.name ?? table.names.get(obfuscated)?.name,
      functionAt,
    };
    const replacements: { start: number; end: number; lines: string[] }[] = [];
    for (const { block, kept, citations, flash } of blocks) {
      const prose = rewriteLines(kept, context);
      for (const identifier of prose.unresolved) {
        const where = unresolved.get(identifier) ?? [];
        where.push(file + ":" + block.start);
        unresolved.set(identifier, where);
      }
      const changed = citations.length > 0 || flash.length > 0 || prose.changed.length > 0;
      if (!changed) continue;
      const entry: MappedItem = { item: block.item, kind: block.kind, original: [], flash: [], incomplete: [], notes: [] };
      entry.original = citations.map((citation) => ({ ...citation, lines: canonicalLines(citation.lines) }));
      entry.flash = flash;
      entry.incomplete = incompleteLines(block.text.join("\n"), citations, rows);
      entry.notes = prose.changed;
      mergeItem(module, entry);
      if (prose.lines.length === 0) {
        emptied.push(file + ":" + block.start + " " + block.kind + " " + block.item);
        const described = citations.map((citation) => citation.description).find((description) => /^frames? \d+ of `[^`$]+`$/u.test(description));
        if (described) prose.lines.push(described[0].toUpperCase() + described.slice(1) + ".");
      }
      const prefix = block.indent + block.marker;
      replacements.push({
        start: block.start,
        end: block.end,
        lines: prose.lines.map((line) => {
          if (line === "") return prefix;
          return prefix + " " + line;
        }),
      });
    }
    if (module.items.length) modules.set(file, module);
    if (!replacements.length) continue;
    for (const replacement of replacements.reverse()) lines.splice(replacement.start - 1, replacement.end - replacement.start + 1, ...replacement.lines);
    rewritten.set(file, lines.join("\n"));
  }
  for (const { file, source } of parsed) {
    const code = (rewritten.get(file) ?? source).split("\n").filter((line) => !/^\s*\/\/[/!]/u.test(line)).join("\n");
    for (const identifier of identifiers(code)) if (!table.names.has(identifier)) {
      const where = unresolved.get(identifier) ?? [];
      where.push(file + " (code)");
      unresolved.set(identifier, where);
    }
  }
  return { modules, rewritten, unresolved, emptied, table };
}

function mergeItem(module: MappedModule, entry: MappedItem) {
  const existing = module.items.find((item) => item.item === entry.item);
  if (!existing) {
    module.items.push(entry);
    return;
  }
  const add = <Value>(list: Value[], values: Value[]) => {
    for (const value of values) if (!list.some((known) => JSON.stringify(known) === JSON.stringify(value))) list.push(value);
  };
  add(existing.original, entry.original);
  add(existing.flash, entry.flash);
  add(existing.incomplete, entry.incomplete);
  add(existing.notes, entry.notes);
}

if (import.meta.main) {
  const result = migrate(rustSources());
  const mappingOnly = process.argv.includes("--mapping-only");
  const write = process.argv.includes("--write") || mappingOnly;
  const kept = new Map<string, { name: string; source: string }>();
  if (existsSync(NAMES)) for (const [obfuscated, entry] of Object.entries(JSON.parse(readFileSync(NAMES, "utf8")).names)) kept.set(obfuscated, entry as { name: string; source: string });
  for (const [obfuscated, entry] of result.table.names) if (!kept.has(obfuscated) || entry.source === "manual") kept.set(obfuscated, entry);
  const names: Record<string, { name: string; source: string }> = {};
  for (const [obfuscated, entry] of uniqueNames([...kept].map(([key, entry]) => [key, { ...entry, name: entry.name.replace(/#\d+$/u, "") }]))) names[obfuscated] = entry;
  if (write) {
    for (const [file, module] of result.modules) {
      const path = mappingPath(file);
      mkdirSync(dirname(path), { recursive: true });
      writeFileSync(path, serializeModule(module));
    }
    if (!mappingOnly) for (const [file, text] of result.rewritten) writeFileSync(file, text);
    writeFileSync(NAMES, serializeNames(names));
    writeFileSync(MANIFEST, serializeManifest());
  }
  console.log("Build " + BUILD + ": " + result.modules.size + " mapped files, " + result.rewritten.size + " Rust files rewritten");
  console.log(result.table.names.size + " readable names, " + result.table.disagreements.length + " disagreements");
  console.log(result.emptied.length + " doc comments left empty");
  for (const line of result.emptied) console.log("  empty " + line);
  console.log(result.unresolved.size + " identifiers without a readable name (add them to " + MANUAL_NAMES + "):");
  for (const [identifier, where] of [...result.unresolved].sort()) console.log("  " + identifier + " " + where.slice(0, 3).join(", ") + (where.length > 3 ? " …" : ""));
  if (process.argv.includes("--disagreements"))
    for (const entry of result.table.disagreements) console.log("  " + entry.obfuscated + " " + entry.kept.name + " (" + entry.kept.source + ") / " + entry.other.name + " (" + entry.other.source + ")");
}
