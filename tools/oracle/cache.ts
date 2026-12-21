import type { Page } from "playwright-core";
import { readFile } from "node:fs/promises";
import { identifier } from "#oracle/names";
import { build, digest } from "#oracle/source";

interface Entry {
  id: string;
  sha256: string;
}
interface Campaign {
  schemaVersion: number;
  build: string;
  maps: Entry[];
}

/** frame2.js:2369,19857–19949 builds this cache before the level selection. */
const campaignCount = 42;

export async function checkCache(loaded: Record<string, unknown>) {
  const manifest: Campaign = JSON.parse(
    await readFile("maps/campaign/manifest.json", "utf8"),
  );
  if (
    manifest.schemaVersion !== 1 ||
    manifest.build !== build ||
    manifest.maps.length !== campaignCount ||
    Object.keys(loaded).length !== campaignCount
  )
    throw Error("Incomplete campaign cache");
  for (const [index, { id, sha256 }] of manifest.maps.entries()) {
    if (id !== "c" + index + "a") throw Error("Unexpected level order");
    const text = loaded[id];
    const file = await readFile("maps/campaign/" + id + ".map");
    if (
      typeof text !== "string" ||
      !Buffer.from(text).equals(file) ||
      digest(file) !== sha256
    )
      throw Error("Campaign cache mismatch " + id);
  }
  return manifest.maps[0].sha256;
}

export async function campaignHash(page: Page) {
  const loaded = await page.evaluate(
    (key) =>
      Object.fromEntries(
        Object.entries(globalThis[key]).filter(([name]) =>
          /^c[0-9]+a$/.test(name),
        ),
      ),
    identifier("CACHED_MAPS"),
  );
  return checkCache(loaded);
}
