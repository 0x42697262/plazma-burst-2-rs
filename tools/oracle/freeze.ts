import { mapCoverage, sidecar } from "#inventory/coverage";
import { block, encode } from "#oracle/binary";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { deflateSync } from "node:zlib";

const [, , captures, output] = process.argv;
const scenes = [
  ["blade", "blade"],
  ["clock", "clock"],
  ["tap", "tap"],
  ["aliases", "aliases"],
  ["limp", "limp"],
  ["slow", "slow"],
  ["kinetic", "kinetic"],
  ["floor", "entry"],
  ["corridor", "walk"],
  ["corridor", "jump"],
  ["corridor", "crouch"],
  ["wall", "wall"],
  ["ceiling", "jump"],
  ["edge", "walk"],
  ["corner", "walk"],
  ["rebound", "jump"],
  ["deep", "entry"],
  ["tie", "entry"],
  ["lip", "entry"],
  ["pointer", "entry"],
  ["pinch", "entry"],
  ["squeeze", "entry"],
  ["strike", "entry"],
  ["headhit", "entry"],
  ["overlap", "entry"],

  ["shelves", "entry"],
  ["stagger", "entry"],
];

function pack(
  coverage,
  map: string,
  sequence: string,
  rate: number,
  mode: string,
) {
  const setting = rate + "-" + mode;
  let scene = map;
  if (map === "corridor") scene = sequence;
  let directory = resolve(captures, "move-" + setting, scene);
  if (map === "floor") directory = resolve(captures, "fall-b", setting);
  const manifest = JSON.parse(
    readFileSync(resolve(directory, "manifest.json"), "utf8"),
  );
  assert.equal(manifest.complete, true);
  const trace = JSON.parse(
    readFileSync(resolve(directory, sequence + ".pb2trace"), "utf8"),
  );
  const source = readFileSync(resolve("maps/test", map + ".xml"));
  assert.equal(
    trace.mapHash,
    createHash("sha256").update(source).digest("hex"),
  );
  assert.equal(trace.scene, map + "-" + sequence);
  assert.equal(trace.schema, 2);
  assert.equal(trace.count, trace.ticks.length);
  assert.equal(trace.initial.rate, [0, 20, 30, 60].indexOf(rate));
  assert.equal(trace.initial.lite, mode === "lite");
  coverage.push(mapCoverage(directory, trace));
  const inputs = [];
  for (const tick of trace.ticks) {
    inputs.push(tick.input);
    delete tick.input;
  }
  const { firstInput, startup } = trace.start;
  delete trace.start.firstInput;
  delete trace.start.startup;
  return block(
    deflateSync(
      Buffer.concat([
        block(source),
        encode({ firstInput, startup, inputs }),
        encode(trace),
      ]),
      { level: 9 },
    ),
  );
}

mkdirSync(output);
for (const [map, sequence] of scenes) {
  if (process.argv.length > 4 && !process.argv.slice(4).includes(map)) continue;
  const coverage = [];
  const parts = [Buffer.from("PB2B02")];
  for (const rate of [20, 30, 60]) {
    for (const mode of ["full", "lite"])
      parts.push(pack(coverage, map, sequence, rate, mode));
  }
  const name = map + "-" + sequence;
  const bytes = Buffer.concat(parts);
  writeFileSync(
    resolve(output, name + ".coverage.gz"),
    sidecar(name, bytes, coverage),
    { flag: "wx" },
  );
  writeFileSync(
    resolve(output, map + "-" + sequence + ".pb2"),
    Buffer.concat(parts),
    { flag: "wx" },
  );
}
