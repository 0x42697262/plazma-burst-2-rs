import { existsSync, readFileSync, readdirSync } from "node:fs";
import { join, relative } from "node:path";
import { lineRanges, type Citation, type FlashCitation } from "#mapping/citations";
export { lineRanges };
import manifest from "#manifest" with { type: "json" };

/**
 * The mapping between the Rust sources and the original game, for one game
 * build: `mapping/<build>/`.
 *
 * - `manifest.json`: the build, the SHA-256 of each game script and of the
 *   Flash decompile the mapping was made against.
 * - `rust/<Rust file without .rs>.json`: for each documented Rust item of that
 *   file (by its path in the file, `#mapping/outline`), the original lines it
 *   translates (`original`: file, lines and what they are, such as
 *   `` block in `$0Мpеol` ``), its Flash name and place (`flash`), the lines an
 *   unfinished translation declares left out (`incomplete`), and the doc
 *   paragraphs as they read before the references were taken out (`notes`).
 * - `names.json`: the readable name of each obfuscated identifier
 *   (`#mapping/names`); `manual-names.json`: names given by hand, each with
 *   the source lines that show what it is.
 *
 * The Rust sources name no original file, line or obfuscated identifier: a
 * tool that needs them reads them here.
 */
export const BUILD: string = manifest.build;
export const MAPPING_ROOT = "mapping";
export const BUILD_ROOT = join(MAPPING_ROOT, BUILD);
export const RUST_ROOT = join(BUILD_ROOT, "rust");
export const NAMES = join(BUILD_ROOT, "names.json");
export const MANUAL_NAMES = join(BUILD_ROOT, "manual-names.json");
export const MANIFEST = join(BUILD_ROOT, "manifest.json");
export const SCHEMA_VERSION = 1;

export interface MappedItem {
  /** Path of the item in its Rust file (`#mapping/outline`). */
  item: string;
  kind: string;
  original: Citation[];
  flash: FlashCitation[];
  incomplete: { file: string; lines: string }[];
  notes: string[];
}

export interface MappedModule {
  schema_version: number;
  /** The Rust file, such as `crates/game/src/physics.rs`. */
  file: string;
  items: MappedItem[];
}

/** `mapping/<build>/rust/crates/game/src/physics.json` for `crates/game/src/physics.rs`. */
export function mappingPath(file: string, root = RUST_ROOT) {
  return join(root, file.replace(/\.rs$/u, ".json"));
}

/** The mapping of one Rust file, empty when it has none. */
export function readModule(file: string, root = RUST_ROOT): MappedModule {
  const path = mappingPath(file, root);
  if (!existsSync(path)) return { schema_version: SCHEMA_VERSION, file, items: [] };
  const module: MappedModule = JSON.parse(readFileSync(path, "utf8"));
  if (module.schema_version !== SCHEMA_VERSION)
    throw Error(path + ": schema_version " + module.schema_version + " is not " + SCHEMA_VERSION + "; update tools/mapping");
  return module;
}

export function serializeModule(module: MappedModule) {
  return JSON.stringify(module, null, 2) + "\n";
}

/**
 * The manifest of the build's mapping: the game build, the SHA-256 of every
 * game script it maps (from the pinned `tools/oracle/build.json`), and the
 * Flash decompile the Flash names come from.
 */
export function buildManifest() {
  const scripts: Record<string, string> = {};
  for (const [file, hash] of Object.entries(manifest.files as Record<string, string>).sort(([left], [right]) => (left < right ? -1 : 1)))
    if (file.endsWith(".js")) scripts[file] = hash;
  return {
    schema_version: SCHEMA_VERSION,
    build: BUILD,
    scripts,
    flash: {
      swf: "pb2_re34.swf",
      swf_sha256: "7527f07d3eeb2f2e6805b8779189cf9c3d0adbb6b319d703f707e3480caff22b",
      decompiler: "JPEXS FFDec 26.6.0",
      timeline: "flash/pb2_re34_fla/MainTimeline.as",
      timeline_sha256: manifest.flash,
    },
  };
}

export function serializeManifest() {
  return JSON.stringify(buildManifest(), null, 2) + "\n";
}

export function serializeNames(names: Record<string, { name: string; source: string }>) {
  return JSON.stringify({ schema_version: SCHEMA_VERSION, build: BUILD, names }, null, 2) + "\n";
}

/** Names given by hand: identifier to `{ name, evidence }`. */
export function readManualNames(path = MANUAL_NAMES): Record<string, { name: string; evidence: string }> {
  if (!existsSync(path)) return {};
  return JSON.parse(readFileSync(path, "utf8")).names;
}

/** The readable name of each obfuscated identifier of this build. */
export function readNames(path = NAMES): Map<string, string> {
  const parsed = JSON.parse(readFileSync(path, "utf8"));
  return new Map(Object.entries(parsed.names).map(([obfuscated, entry]) => [obfuscated, (entry as { name: string }).name]));
}

/** Every mapped Rust file under `root`, sorted. */
export function readMapping(root = RUST_ROOT): MappedModule[] {
  if (!existsSync(root)) return [];
  const files = readdirSync(root, { recursive: true, encoding: "utf8" })
    .filter((file) => file.endsWith(".json"))
    .sort();
  return files.map((file) => {
    const module: MappedModule = JSON.parse(readFileSync(join(root, file), "utf8"));
    const expected = relative(root, mappingPath(module.file, root));
    if (expected !== file) throw Error(join(root, file) + " maps " + module.file + ", which belongs in " + expected);
    return module;
  });
}

/** `10–12, 30 and 41–41` written canonically: `10–12, 30, 41`. */
export function canonicalLines(list: string) {
  return lineRanges(list)
    .map(([start, end]) => {
      if (start === end) return String(start);
      return start + "–" + end;
    })
    .join(", ");
}

/** The script a citation's file names, relative to `game/scripts/`: `frame2.js`, `screens/HUD.js`. */
export function scriptOf(file: string) {
  return file.replace(/^game\/scripts\//u, "");
}

interface FunctionRow {
  file: string;
  start: number;
  end: number;
  original: string;
}

const WHOLE_NAME = /^`([^`]+)`$/u;
const LINE_NUMBER = /(?:([A-Za-z0-9_/.]+\.js):)?(\d{2,6})(?:\s*[–-]\s*(\d{2,6}))?/gu;

/** The `# Incomplete` section of a doc block: up to the next heading, without its `Translated:` sentence. */
export function incompleteSection(block: string) {
  const start = block.indexOf("# Incomplete");
  if (start < 0) return "";
  const rest = block.slice(start + "# Incomplete".length);
  const next = rest.search(/\n# /u);
  const section = next < 0 ? rest : rest.slice(0, next);
  return section.replace(/Translated:[\s\S]*?\.(?:\s|$)/gu, "");
}

/**
 * The lines the `# Incomplete` section of a doc block declares left out of
 * the functions the block cites by their whole name: every line number in the
 * section that lies in such a function and is not qualified by another
 * script's name.
 */
export function incompleteLines(block: string, citations: Citation[], rows: FunctionRow[]) {
  const section = incompleteSection(block);
  if (!section) return [];
  const found: { file: string; lines: string }[] = [];
  for (const citation of citations) {
    const name = citation.description.match(WHOLE_NAME)?.[1];
    if (!name) continue;
    const script = scriptOf(citation.file);
    const scriptName = script.split("/").pop() ?? script;
    const [first] = lineRanges(citation.lines);
    if (!first) continue;
    const row = rows.find((candidate) => candidate.file === script && candidate.original === name &&
      candidate.start <= first[0] && first[0] <= candidate.end);
    if (!row) continue;
    const declared = new Set<number>();
    for (const match of section.matchAll(LINE_NUMBER)) {
      const [, named, start, end] = match;
      if (named && !named.endsWith(scriptName)) continue;
      for (let line = Number(start); line <= Number(end ?? start); line++) if (row.start <= line && line <= row.end) declared.add(line);
    }
    if (declared.size) found.push({ file: citation.file, lines: rangesText([...declared].sort((left, right) => left - right)) });
  }
  return found;
}

/** `10632, 10634–10636` for a sorted list of lines. */
export function rangesText(lines: number[]) {
  const parts: string[] = [];
  let first = lines[0];
  let last = lines[0];
  for (const line of lines.slice(1).concat([Number.NaN])) {
    if (line === last + 1) {
      last = line;
      continue;
    }
    if (first !== undefined) parts.push(first === last ? String(first) : first + "–" + last);
    first = line;
    last = line;
  }
  return parts.join(", ");
}

export interface CitedRange {
  /** The Rust file. */
  rust: string;
  /** The item's path in it. */
  item: string;
  kind: string;
  /** The script under `game/scripts/`, such as `frame2.js`. */
  script: string;
  start: number;
  end: number;
  description: string;
}

/**
 * Every range of `game/scripts/` lines the mapped items translate, one entry
 * per range or single line of each citation, for the Rust files under
 * `prefix` (all when empty). Citations of other game files (`_strings.js`,
 * the sprite sheet scripts) carry no script lines and are left out.
 */
export function citedRanges(modules: MappedModule[], prefix = ""): CitedRange[] {
  const found: CitedRange[] = [];
  for (const module of modules) {
    if (!module.file.startsWith(prefix)) continue;
    for (const item of module.items)
      for (const citation of item.original) {
        if (!citation.file.startsWith("game/scripts/")) continue;
        for (const [start, end] of lineRanges(citation.lines))
          found.push({ rust: module.file, item: item.item, kind: item.kind, script: scriptOf(citation.file), start, end, description: citation.description });
      }
  }
  return found;
}

export const ROOTS = join(BUILD_ROOT, "roots.json");

/**
 * The sample root a stable name stands for, as `replay-values.ts` takes it:
 * a line of `frame2.js` as a number, or `<script>:<line>` for another script.
 * A line or `<script>:<line>` given already is returned as it is.
 */
export function resolveRoot(name: string, roots: Record<string, string> = readRoots()): number | string {
  if (/^\d+$/u.test(name)) return Number(name);
  if (name.includes(":")) return name;
  const root = roots[name];
  if (root === undefined) throw Error("No sample root named " + name + " in " + ROOTS);
  const [script, line] = root.split(":");
  if (script === "frame2.js") return Number(line);
  return root;
}

/** The sample roots of this build, by stable name. */
export function readRoots(path = ROOTS): Record<string, string> {
  return JSON.parse(readFileSync(path, "utf8")).roots;
}
