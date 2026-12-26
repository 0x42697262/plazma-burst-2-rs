/**
 * The order of the quick save's copies (`PB2_QUICKSAVE_ORDER=1` in
 * whole.ts): after a scene that made a quick save with F5, the last save
 * of the class QuickSave is read in the page. A save is a Map from each
 * object the walk met (quicksave.js:62–205) to its copy, in the order the
 * walk met them, which is the order the load writes them back
 * (quicksave.js:342). Each object of `mens` and `guns` and the roots are
 * listed with their place in that order. Nothing is written in the page.
 */
import { readFile } from "node:fs/promises";
import type { Page } from "playwright-core";

/** The obfuscated identifier of each readable name of names/map.jsonl. */
async function identifiers(names: string[]) {
  const rows = (await readFile("names/map.jsonl", "utf8")).trim().split("\n").map((line) => JSON.parse(line));
  return Object.fromEntries(names.map((name) => {
    const row = rows.find((item) => item.rust === name);
    if (!row) throw Error("No identifier for " + name);
    return [name, row.obfuscated];
  }));
}

export async function readSaveOrder(page: Page) {
  const ids = await identifiers(["quick_save_class", "quick_saves", "mens", "guns"]);
  return page.evaluate((ids) => {
    const scope = globalThis as unknown as Record<string, unknown>;
    const saves = (scope[ids.quick_save_class] as Record<string, Map<unknown, unknown>[]>)[ids.quick_saves];
    const save = saves.at(-1);
    if (!save) throw Error("No quick save");
    const keys = [...save.keys()];
    const place = (object: unknown) => keys.indexOf(object);
    const mens = scope[ids.mens] as unknown[];
    const guns = scope[ids.guns] as unknown[];
    return {
      size: keys.length,
      globalThis: place(globalThis),
      stage: place(scope.stage),
      game: place(scope.game),
      myCursor: place(scope.myCursor),
      mens: mens.map(place),
      guns: guns.map(place),
    };
  }, ids);
}
