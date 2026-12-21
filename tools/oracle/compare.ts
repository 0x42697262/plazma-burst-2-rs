import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { join, resolve } from "node:path";
import { version } from "#oracle/browser";
import { held, scenarios } from "#oracle/input";
import { build, digest, verify } from "#oracle/source";
import { checkStep } from "#oracle/trace";

interface State {
  counter: number;
  vehicle: number;
  rate: number;
  lite: boolean;
  grounded: boolean;
  values: string[];
  drawCount: number;
  origins: string[];
}

interface RecordTick {
  input: { budget: number; elapsed: number; keys: string[]; draws: string[] };
  expected: State;
}

interface Trace {
  schema: number;
  scene: string;
  browser: string;
  build: string;
  mapHash: string;
  count: number;
  initial: State;
  ticks: RecordTick[];
}

const matrixCount = 24;
const stateSize = 40;
const rates = [20, 30, 60];

function numberFromBits(bits: string) {
  assert.match(bits, /^[0-9a-f]{16}$/);
  const value = Buffer.from(bits, "hex").readDoubleBE();
  assert(Number.isFinite(value));
  return value;
}

export function checkDraw(site: string, bits: string, lines: string[]) {
  const match = /^scripts\/frame2\.js:(\d+):(\d+)$/.exec(site);
  assert(match, "Unreviewed draw site " + site);
  const line = lines[Number(match[1]) - 1];
  const start = Number(match[2]) - 1 - "Math.".length;
  assert(
    start >= 0 && line?.startsWith("Math.random()", start),
    "Source mismatch " + site,
  );
  const value = numberFromBits(bits);
  assert(value >= 0 && value < 1);
}

function validateState(state: State, rate: number, mode: string) {
  assert.equal(state.rate, rates.indexOf(rate) + 1);
  assert.equal(state.lite, mode === "lite");
  assert.equal(state.vehicle, -1);
  assert.equal(typeof state.grounded, "boolean");
  assert.equal(state.values.length, stateSize);
  state.values.forEach(numberFromBits);
  assert(Number.isInteger(state.counter) && state.counter > 0);
  assert.equal(state.drawCount, state.origins.length);
}

async function load(
  root: string,
  scene: string,
  rate: number,
  mode: string,
  mapHash: string,
  lines: string[],
) {
  const path = join(root, [scene, rate, mode].join("-"));
  const manifest = JSON.parse(
    await readFile(join(path, "manifest.json"), "utf8"),
  );
  assert.equal(manifest.complete, true);
  assert.equal(manifest.build, build);
  assert.equal(manifest.version, version);
  assert.deepEqual(manifest.blocked, []);
  const bytes = await readFile(join(path, scene + ".pb2trace"));
  const trace: Trace = JSON.parse(bytes.toString());
  assert.equal(trace.schema, 1);
  assert.equal(trace.scene, "c0a-" + scene);
  assert.equal(trace.build, build);
  assert.equal(trace.browser, version);
  assert.equal(trace.mapHash, mapHash);
  assert.equal(trace.count, matrixCount);
  assert.equal(trace.ticks.length, trace.count);
  validateState(trace.initial, rate, mode);
  assert.equal(trace.initial.drawCount, 0);
  let previous = trace.initial.counter;
  for (const [index, { input, expected }] of trace.ticks.entries()) {
    checkStep(previous, expected.counter);
    previous = expected.counter;
    validateState(expected, rate, mode);
    assert(Number.isInteger(input.elapsed) && input.elapsed >= 0);
    assert(Number.isInteger(input.budget) && input.budget > 0);
    assert.deepEqual(input.keys, held(scene, index, trace.count));
    assert.equal(input.draws.length, expected.drawCount);
    for (const [ordinal, site] of expected.origins.entries())
      checkDraw(site, input.draws[ordinal], lines);
  }
  return { hash: digest(bytes), trace };
}

async function compare(first: string, second: string) {
  await verify(resolve("game"));
  const lines = (await readFile("game/scripts/frame2.js", "utf8")).split("\n");
  const mapHash = digest(await readFile("maps/campaign/c0a.map"));
  const counts = [new Map<string, number>(), new Map<string, number>()];
  const results = [];
  for (const scene of scenarios.slice(1))
    for (const rate of rates)
      for (const mode of ["full", "lite"]) {
        const pair = await Promise.all(
          [first, second].map((root) =>
            load(root, scene, rate, mode, mapHash, lines),
          ),
        );
        const [left, right] = pair;
        const windows = pair.map(({ trace }, index) => {
          const totals = counts[index];
          for (const { expected } of trace.ticks)
            for (const site of expected.origins)
              totals.set(site, (totals.get(site) ?? 0) + 1);
          const opening = trace.ticks[0];
          return {
            counter: opening.expected.counter,
            site: opening.expected.origins[0],
            bits: opening.input.draws[0],
            grounded: trace.ticks.filter((tick) => tick.expected.grounded)
              .length,
          };
        });
        const elapsed = pair.map((item) =>
          item.trace.ticks.map((tick) => tick.input.elapsed),
        );
        const draws = pair.map((item) =>
          item.trace.ticks.map((tick) => tick.input.draws),
        );
        results.push({
          scene,
          rate,
          mode,
          windows,
          identical: left.hash === right.hash,
          sameIntervals:
            JSON.stringify(elapsed[0]) === JSON.stringify(elapsed[1]),
          sameDraws: JSON.stringify(draws[0]) === JSON.stringify(draws[1]),
        });
      }
  console.log(
    JSON.stringify(
      { results, counts: counts.map((total) => Object.fromEntries(total)) },
      null,
      2,
    ),
  );
}

if (import.meta.main) await compare(process.argv[2], process.argv[3]);
