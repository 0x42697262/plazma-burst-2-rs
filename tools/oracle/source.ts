import { createHash } from "node:crypto";
import { readFile, readdir } from "node:fs/promises";
import { join } from "node:path";
import manifest from "#manifest" with { type: "json" };

export const build = manifest.build;
export const files = new Map(Object.entries(manifest.files));
export const timeline = "pb2_re34_fla/MainTimeline.as";
export const digest = (bytes: Uint8Array) =>
  createHash("sha256").update(bytes).digest("hex");

export async function checkFlash(root: string) {
  if (digest(await readFile(join(root, timeline))) !== manifest.flash)
    throw Error("Flash timeline mismatch");
}

export async function verify(root: string) {
  const entries = await readdir(root, { recursive: true, withFileTypes: true });
  for (const entry of entries) {
    if (entry.isDirectory()) continue;
    const name = join(entry.parentPath, entry.name).slice(root.length + 1);
    if (!entry.isFile() || !files.has(name))
      throw Error("Unexpected file " + name);
  }
  for (const [name, hash] of files) {
    if (digest(await readFile(join(root, name))) !== hash)
      throw Error("Mismatch " + name);
  }
}
