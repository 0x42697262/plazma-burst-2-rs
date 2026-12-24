import { existsSync, readFileSync } from "node:fs";

/**
 * Lines of frame2.js that call Math.random, which the replays use to tell
 * which draws of a tick belong to the replayed function. They are read
 * from `game/scripts/frame2.js`; without `game/`, as in a fresh clone or
 * CI, the committed inventory's random sites (`inventory/random.jsonl`,
 * checked against the source by `tools/inventory/generate.ts`) stand in.
 * `tools/oracle/test.ts` checks that both agree whenever the source is there.
 */
const SOURCE = "game/scripts/frame2.js";
const INVENTORY = "inventory/random.jsonl";
const SCRIPT = "frame2.js";

/** Lines from `first` to `last` of the source that name Math.random. */
export function sourceRandomSites(first: number, last: number) {
  return readFileSync(SOURCE, "utf8").split("\n").slice(first - 1, last)
    .flatMap((text, offset) => {
      if (text.includes("Math.random")) return [first + offset];
      return [];
    });
}

/** Lines from `first` to `last` with a Math.random call in the inventory. */
export function inventoryRandomSites(first: number, last: number) {
  const lines = new Set<number>();
  for (const row of readFileSync(INVENTORY, "utf8").trim().split("\n")) {
    const site = JSON.parse(row);
    if (site.file === SCRIPT && site.line >= first && site.line <= last) lines.add(site.line);
  }
  return [...lines].sort((left, right) => left - right);
}

/** The random sites from `first` to `last`, from the source when it is there. */
export function randomSites(first: number, last: number) {
  if (existsSync(SOURCE)) return sourceRandomSites(first, last);
  return inventoryRandomSites(first, last);
}
