import { createHash } from "node:crypto";
import { readFile, readdir } from "node:fs/promises";
import { join } from "node:path";
import manifest from "#manifest" with { type: "json" };

export const build = manifest.build;
export const files = new Map(Object.entries(manifest.files));
/**
 * Cloudflare injects a challenge script into every HTML page it serves, with
 * a ray id and a time of its own (`window.__CF$cv$params={r:'…',t:'…'}` and
 * `ray=…`), so a fresh download of a pinned page never repeats its bytes.
 * The manifest keeps the ray and time each pinned page was saved with;
 * `pinChallenge` puts them back, and the page must then match its pinned
 * hash like every other file.
 */
const challenges = new Map<string, { ray: string; time: string }>(Object.entries(manifest.challenges ?? {}));
const CHALLENGE_PARAMETERS = /window\.__CF\$cv\$params=\{r:'[0-9a-f]+',t:'[A-Za-z0-9+/=]+'\}/gu;
const CHALLENGE_RAY = /ray=[0-9a-f]+'/gu;

/** A downloaded page with the pinned challenge ray and time; other files unchanged. */
export function pinChallenge(name: string, data: Buffer) {
  const challenge = challenges.get(name);
  if (!challenge) return data;
  const text = data.toString("latin1");
  const parameters = [...text.matchAll(CHALLENGE_PARAMETERS)].length;
  const rays = [...text.matchAll(CHALLENGE_RAY)].length;
  if (parameters !== 1 || rays !== 1) return data;
  const pinned = text
    .replace(CHALLENGE_PARAMETERS, () => "window.__CF$cv$params={r:'" + challenge.ray + "',t:'" + challenge.time + "'}")
    .replace(CHALLENGE_RAY, () => "ray=" + challenge.ray + "'");
  return Buffer.from(pinned, "latin1");
}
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
