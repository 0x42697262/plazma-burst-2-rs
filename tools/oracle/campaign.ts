import { mkdir, readFile, writeFile } from "node:fs/promises";
import { resolve } from "node:path";
import { build, digest, verify } from "#oracle/source";

await verify(resolve("game"));
const root = "maps/campaign";
const frame = (await readFile("game/scripts/frame2.js", "utf8")).split("\n");
const strings = await readFile("game/_strings.js", "utf8");
const version = "https://www.plazmaburst2.com/h5/versions/" + build + "/";
const count = 42;

function literal(token: string) {
  const marker = "$1leеTO." + token + "=";
  const start = strings.indexOf(marker);
  if (start < 0) throw Error("Unknown literal " + token);
  const rest = strings.slice(start + marker.length);
  const match = /^(?:"([^"]*)"|'((?:[^'\\]|\\')*)');/.exec(rest);
  if (!match) throw Error("Unexpected literal " + token);
  return (match[1] ?? match[2]).replaceAll("\\'", "'");
}

const maps = [];
await mkdir(root, { recursive: true });
for (const [index, line] of frame.entries()) {
  const match = /^\$poToНA\[([^\]]+)\]=(.+);$/.exec(line);
  if (!match) continue;
  const id = literal(match[1]);
  if (id !== "c" + maps.length + "a")
    throw Error("Unexpected campaign order " + id);
  let data: string;
  let source = "_strings.js";
  if (match[2].startsWith("`")) {
    source = "scripts/frame2.js";
    data = match[2].slice(1, -1);
    if (/[\\$`]/.test(data)) throw Error("Review template escapes");
  } else {
    data = literal(match[2]);
  }
  if (!data.startsWith("<")) throw Error("Unexpected map " + id);
  const bytes = Buffer.from(data);
  const sha256 = digest(bytes);
  const path = root + "/" + id + ".map";
  if (process.argv.includes("--check")) {
    if (digest(await readFile(path)) !== sha256) throw Error("Changed " + id);
  } else await writeFile(path, bytes, { flag: "wx" });
  maps.push({
    id,
    title: String(maps.length + 1),
    source: version + source,
    line: index + 1,
    sha256,
  });
}
if (maps.length !== count) throw Error("Incomplete campaign");
const path = root + "/manifest.json";
const manifest = {
  schemaVersion: 1,
  build,
  fetched: new Date().toISOString().slice(0, 10),
  maps,
};
if (process.argv.includes("--check")) {
  const saved = JSON.parse(await readFile(path, "utf8"));
  manifest.fetched = saved.fetched;
  if (JSON.stringify(saved) !== JSON.stringify(manifest))
    throw Error("Campaign metadata mismatch");
} else
  await writeFile(path, JSON.stringify(manifest, null, 2) + "\n", {
    flag: "wx",
  });
console.log(count, "campaign maps");
