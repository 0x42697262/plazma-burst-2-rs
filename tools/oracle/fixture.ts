import { readFileSync, writeFileSync, mkdirSync, globSync } from "node:fs";
import { join } from "node:path";
import { gunzipSync, gzipSync } from "node:zlib";
import { deserialize, serialize } from "node:v8";

/**
 * Keep the listed declaration lines of a capture's value files, and of its
 * trace only the draws and their origins, which replay-values.ts reads.
 * Usage: node tools/oracle/fixture.ts <capture> <new fixture> <line>...
 */
const [source, destination, ...lines] = process.argv.slice(2);
if (!source || !destination || !lines.length) throw Error("Supply a capture, a fixture and lines");
const kept = new Set(lines.map(Number));
mkdirSync(destination);
for (const name of ["inputs.bin.gz", "expected.bin.gz"]) {
  const groups = deserialize(gunzipSync(readFileSync(join(source, name))));
  const filtered = new Map([...groups].filter(([line]) => kept.has(line)));
  if (filtered.size !== kept.size) throw Error("Missing lines in " + name);
  writeFileSync(join(destination, name), gzipSync(serialize(filtered)), { flag: "wx" });
}
const [trace] = globSync(join(source, "*.pb2trace"));
const observation = JSON.parse(readFileSync(trace, "utf8"));
const ticks = observation.ticks.map((tick) => ({
  input: { draws: tick.input.draws },
  expected: { origins: tick.expected.origins },
}));
writeFileSync(join(destination, "draws.pb2trace"), JSON.stringify({ scene: observation.scene, ticks }) + "\n", { flag: "wx" });
