import { existsSync, readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import type { NameRow } from "#naming/propose";

/**
 * Names given by hand, one JSON file per name:
 * `names/manual/<kind>/<Rust name>.json` (a raw identifier such as `r#type`
 * is stored as `type.json`). Two people who name different identifiers
 * write different files. `node tools/naming/propose.ts --write` merges them
 * into `names/map.jsonl`; `node tools/inventory/split.ts --write` writes
 * them in the form below.
 */
export const MANUAL_ROOT = "names/manual";
export const LEGACY_MANUAL = "names/manual.jsonl";
const FIELDS: (keyof NameRow)[] = [
  "kind",
  "obfuscated",
  "rust",
  "flash",
  "script_line",
  "flash_line",
  "source",
  "evidence",
];
const KINDS: NameRow["kind"][] = ["function", "global", "property"];
const RAW_PREFIX = "r#";
const JSON_INDENT = 2;
const EXTENSION = ".json";

/** The file of a manual name, under `root`. */
export function manualPath(row: NameRow, root = MANUAL_ROOT) {
  return join(root, row.kind, row.rust.replace(RAW_PREFIX, "") + EXTENSION);
}

/** The text of one manual name's file, its fields in a fixed order. */
export function serializeManual(row: NameRow) {
  const unknown = Object.keys(row).filter((field) => !FIELDS.includes(field as keyof NameRow));
  if (unknown.length) throw Error("Unknown fields " + unknown.join(", ") + " in name " + row.obfuscated);
  const ordered = Object.fromEntries(FIELDS.map((field) => [field, row[field]]));
  return JSON.stringify(ordered, null, JSON_INDENT) + "\n";
}

/** Every manual name; each file must sit where `manualPath` puts it. */
export function readManual(root = MANUAL_ROOT): NameRow[] {
  const rows: NameRow[] = [];
  for (const kind of KINDS) {
    const directory = join(root, kind);
    if (!existsSync(directory)) continue;
    for (const name of readdirSync(directory).sort()) {
      const path = join(directory, name);
      const row: NameRow = JSON.parse(readFileSync(path, "utf8"));
      if (manualPath(row, root) !== path)
        throw Error(path + " holds " + row.kind + " " + row.rust + ": run node tools/inventory/split.ts --write");
      rows.push(row);
    }
  }
  if (existsSync(root)) {
    const stray = readdirSync(root).filter((name) => !KINDS.includes(name as NameRow["kind"]));
    if (stray.length) throw Error("Unexpected " + stray.map((name) => join(root, name)).join(", "));
  }
  return rows;
}
