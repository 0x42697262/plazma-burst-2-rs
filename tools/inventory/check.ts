import { existsSync, readFileSync, readdirSync } from "node:fs";
import { gunzipSync } from "node:zlib";
import { digest, build, files } from "#oracle/source";
import { inventory } from "#inventory/catalog";

export const folder = "crates/sim/tests/fixtures/whole/";
const sources = "inventory/sources.json";
export function proofs(rows, root = folder) {
  const ids = new Set(rows.map((row) => row.id));
  const covered = new Map();
  const archives = readdirSync(root)
    .filter((file) => file.endsWith(".pb2"))
    .sort();
  if (!archives.length) throw Error("No frozen recordings");
  for (const archive of archives) {
    const scene = archive.slice(0, -4);
    const raw = readFileSync(root + scene + ".coverage.gz");
    const proof = JSON.parse(
      gunzipSync(raw, { maxOutputLength: 16 * 1024 * 1024 }),
    );
    if (
      proof.schema !== 1 ||
      proof.build !== build ||
      proof.name !== scene ||
      proof.sources !== digest(readFileSync(sources)) ||
      proof.sha256 !== digest(readFileSync(root + archive))
    )
      throw Error("Stale coverage " + scene);
    for (const [id, counts] of Object.entries(proof.counts)) {
      if (
        !ids.has(id) ||
        !Array.isArray(counts) ||
        counts.length !== 6 ||
        !counts.every((count) => Number.isSafeInteger(count) && count >= 0) ||
        !counts.some(Boolean)
      )
        throw Error("Invalid coverage " + scene + " " + id);
      if (!covered.has(id)) covered.set(id, new Map());
      covered.get(id).set(scene, counts);
    }
  }
  return covered;
}
export async function check() {
  for (const [path, hash] of Object.entries(
    JSON.parse(readFileSync(sources, "utf8")),
  )) {
    if (files.get(path) !== hash) throw Error("Build mismatch " + path);
  }
  if (existsSync("game") || existsSync("flash/pb2_re34_fla/MainTimeline.as")) {
    const { generate } = await import("#inventory/generate");
    await generate();
  } else console.log("Source trees absent. Checking pinned manifest only.");
  const rows = inventory();
  proofs(rows);
}
if (import.meta.main) await check();
