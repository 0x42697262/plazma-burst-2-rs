import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { outline } from "#mapping/outline";
import { parseOriginal } from "#mapping/citations";
import { canonicalLines, mappingPath, readMapping, readModule, serializeModule, type MappedModule } from "#mapping/mapping";
import { checkSites } from "#mapping/sites";
import { checkPlaces } from "#mapping/places";

/**
 * Keeps `mapping/<build>/rust/` in step with the Rust sources:
 *
 * - `node tools/mapping/check.ts` fails when a mapped Rust file is gone or a
 *   mapped item is no longer documented in it (renamed, moved or removed),
 *   so the citation follows the item in the same commit;
 * - `node tools/mapping/check.ts cite <file.rs> <item> <citation>` adds a
 *   citation to an item, where `<citation>` reads as the old doc line did:
 *   `` "block in `$0Мpеol`, game/scripts/frame2.js:120–130" ``. The item is
 *   its path in the file (`Type::method`, `Enum::Variant`, `NAME`);
 * - it also checks the sites table (`#mapping/sites`): every site of
 *   `mapping/<build>/sites.json` is named in the Rust sources and every
 *   `Site::<Name>` they name is in it.
 */

/** Problems of one mapped file against its Rust source. */
export function problems(module: MappedModule, source: string | null) {
  if (source === null) return [module.file + ": the Rust file is gone; move or remove " + mappingPath(module.file)];
  const items = new Set(outline(source).map((block) => block.item));
  return module.items
    .filter((item) => !items.has(item.item))
    .map((item) => module.file + ": no documented item " + JSON.stringify(item.item) + " (renamed or removed?)");
}

/** The module with one more citation for `item`. */
export function cite(module: MappedModule, source: string, item: string, text: string): MappedModule {
  const block = outline(source).find((entry) => entry.item === item);
  if (!block) throw Error(module.file + " documents no item " + JSON.stringify(item) + "; give it a doc comment first");
  const citation = parseOriginal("Original: " + text);
  if (!citation) throw Error("Not a citation of the game: " + text);
  citation.lines = canonicalLines(citation.lines);
  const items = module.items.map((entry) => ({ ...entry, original: [...entry.original] }));
  let entry = items.find((candidate) => candidate.item === item);
  if (!entry) {
    entry = { item, kind: block.kind, original: [], flash: [], incomplete: [], notes: [] };
    items.push(entry);
    const order = new Map(outline(source).map((found, index) => [found.item, index]));
    items.sort((left, right) => (order.get(left.item) ?? 0) - (order.get(right.item) ?? 0));
  }
  entry.original.push(citation);
  return { ...module, items };
}

function readSource(file: string) {
  if (!existsSync(file)) return null;
  return readFileSync(file, "utf8");
}

if (import.meta.main) {
  const [command, file, item, text] = process.argv.slice(2);
  if (command === "cite") {
    const source = readSource(file);
    if (source === null || !item || !text) throw Error("Usage: node tools/mapping/check.ts cite <file.rs> <item> <citation>");
    writeFileSync(mappingPath(file), serializeModule(cite(readModule(file), source, item, text)));
  } else {
    const found = [...readMapping().flatMap((module) => problems(module, readSource(module.file))), ...checkSites(), ...checkPlaces()];
    for (const problem of found) console.error(problem);
    if (found.length) {
      console.error("mapping: " + found.length + " stale entries in mapping/");
      process.exit(1);
    }
    console.error("mapping: every mapped item is documented in its Rust file");
  }
}
