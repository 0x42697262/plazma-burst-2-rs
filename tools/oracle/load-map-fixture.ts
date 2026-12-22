import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { deserialize, serialize } from "node:v8";
import { gunzipSync, gzipSync } from "node:zlib";

/**
 * Writes a small LoadMap capture for `crates/game/tests/fixtures/`: the
 * first sample, the samples at the given lines and the return's map text
 * and elements, without the return's globals; the other samples keep only
 * their line, draws, clock and stop address.
 *
 * Usage: `node tools/oracle/load-map-fixture.ts <capture> <new directory> <line…>`
 */
const [source, target, ...lines] = process.argv.slice(2);
if (!source || !target || !lines.length) throw Error("Usage: <capture> <new directory> <line…>");
const kept = new Set(lines.map(Number));
const capture = deserialize(gunzipSync(readFileSync(join(source, "load-map.bin.gz"))));
const samples = capture.samples.flatMap((sample, index) => {
  if (index === 0 || kept.has(sample.line)) return [sample];
  // Every other sample keeps its line, draws, clock and stop address, so
  // the replay checks the stop address there.
  if (sample.exit || sample.stopAddress !== undefined)
    return [{ ...sample, clock: sample.values?.clock, values: null }];
  return [];
});
mkdirSync(target);
writeFileSync(join(target, "load-map.bin.gz"), gzipSync(serialize({ ...capture, samples }), { level: 9 }),
  { flag: "wx" });
