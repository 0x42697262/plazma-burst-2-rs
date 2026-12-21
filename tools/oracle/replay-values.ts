import { globSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { gunzipSync } from "node:zlib";
import { deserialize } from "node:v8";
import assert from "node:assert/strict";

function load(path: string) {
  return deserialize(gunzipSync(readFileSync(path)));
}

function bits(value) {
  const [tag, low, high] = value;
  assert.equal(tag, "bits");
  return (BigInt(high) << 32n | BigInt(low)).toString(16).padStart(16, "0");
}

const names = new Map(readFileSync("names/map.jsonl", "utf8").trim().split("\n")
  .map(row => JSON.parse(row)).map(row => [row.obfuscated, row.rust]));

// Assignment targets and collision switches in frame2.js:23609–24107.
const contactNames = {
  u: "horizontal_contact", v: "vertical_contact", $00MMр: "fall_impact_stability",
  $IcеНе: "game_mode", $АAНHe: "body_hit", $IAАОН: "wall_hit",
  $НHоАH: "lastshot", x: "position_horizontal", y: "position_vertical",
};
for (const [key, name] of Object.entries(contactNames)) names.set(key, name);

function decode(graph, value) {
  if (!Array.isArray(value)) return value;
  if (value[0] === "bits") return bits(value);
  if (value[0] !== "ref") return value;
  const record = graph.objects[value[1]];
  if (record.length !== undefined) {
    const array = new Array(record.length);
    for (const [key, child] of record.fields) array[key] = decode(graph, child);
    return array;
  }
  return Object.fromEntries(record.fields.map(([key, child]) =>
    [names.get(key) ?? key, decode(graph, child)]));
}

function namedGlobals(group, graph) {
  return Object.fromEntries(group.globals.map((key, slot) =>
    [names.get(key) ?? key, decode(graph, graph.globals[slot])]));
}

// Draws taken at phys_hit's Math.random sites, frame2.js:24477 and 24632, per tick.
function physHitDraws(directory) {
  const [trace] = globSync(join(directory, "*.pb2trace"));
  if (!trace) return null;
  const observation = JSON.parse(readFileSync(trace, "utf8").split("\n")[0]);
  return observation.ticks.map(tick => tick.input.draws.filter((_, index) =>
    /^scripts\/frame2\.js:(24477|24632):/.test(tick.expected.origins[index])));
}

// World boxes, doors and grid; every sample of the readers in a directory must agree.
function staticGlobals(inputs, line, skip) {
  const group = inputs.get(line);
  if (!group) return null;
  const states = new Set(group.pairs.map(pair => {
    const globals = namedGlobals(group, pair.input);
    for (const key of skip) delete globals[key];
    return JSON.stringify(globals);
  }));
  assert.equal(states.size, 1, "changing globals at " + line);
  return JSON.parse([...states][0]);
}

const line = Number(process.argv[2]);
for (const root of ["crates/game/tests/fixtures", "target/physics-values"]) {
  for (const path of globSync(join(root, "**/inputs.bin.gz")).sort()) {
    if (/\.(failed|incomplete)-/.test(path)) continue;
    const directory = dirname(path);
    if (root.startsWith("target/")) {
      const manifest = join(directory, "manifest.json");
      if (!globSync(manifest).length) continue;
      if (!JSON.parse(readFileSync(manifest,"utf8")).complete) continue;
    }
    const inputs = load(path);
    const group = inputs.get(line);
    if (!group) continue;
    const draws = line === 24281 ? physHitDraws(directory) : null;
    const traced = line === 24281 ? staticGlobals(inputs, 19660, ["i3"]) : null;
    const grid = line === 24281 || line === 19660 ? staticGlobals(inputs, 10348, []) : null;
    const outputs = load(join(directory, "expected.bin.gz")).get(line);
    assert.equal(group.pairs.length, outputs.length);
    for (const [index, pair] of group.pairs.entries()) {
      const result = outputs[index];
      assert.equal(pair.ordinal, result.ordinal);
      const label = directory + "#" + pair.ordinal;

      if (line === 23609) {
        assert.deepEqual(result.returned.args, [["undefined"]], label);
        function contact(graph) {
          const globals = Object.fromEntries(group.globals.map((key, slot) =>
            [names.get(key) ?? key, decode(graph, graph.globals[slot])]));
          const [player, ...args] = graph.args.map(value => decode(graph, value));
          return {globals, player, args};
        }
        console.log(JSON.stringify({label, input: contact(pair.input), output: contact(result.output)}));
        continue;
      }
      if (line === 24281) {
        function hit(graph) {
          return {globals: namedGlobals(group, graph), args: graph.args.map(value => decode(graph, value))};
        }
        console.log(JSON.stringify({label, directory, tick: pair.tick,
          complete: group.count === group.pairs.length && !group.incomplete,
          draws: draws?.[pair.tick] ?? null,
          world: traced && grid && {...traced, ...grid},
          input: hit(pair.input), output: hit(result.output),
          returned: decode(result.returned, result.returned.args[0])}));
        continue;
      }
      if (line === 19551 || line === 19660) {
        const sample = graph => ({globals: namedGlobals(group, graph),
          args: graph.args.map(value => decode(graph, value))});
        console.log(JSON.stringify({label, grid, input: sample(pair.input),
          output: sample(result.output),
          returned: decode(result.returned, result.returned.args[0])}));
        continue;
      }
      if (line === 10348) {
        assert.deepEqual(pair.input.globals, result.output.globals, label);
        assert.deepEqual(pair.input.objects, result.output.objects, label);
        const globals = Object.fromEntries(group.globals.map((key, slot) =>
          [names.get(key) ?? key, decode(pair.input, pair.input.globals[slot])]));
        console.log(JSON.stringify({label, globals,
          args: pair.input.args.map(value => decode(pair.input, value)),
          exit: result.output.args.map(value => decode(result.output, value)),
          returned: decode(result.returned, result.returned.args[0])}));
        continue;
      }
      assert.deepEqual(pair.input, result.output, label);
      if (line === 336) {
        assert.equal(pair.input.args.length, 0);
        assert.equal(group.globals.length, 1);
        console.log(label, pair.input.globals[0], result.returned.args[0]);
        continue;
      }
      if (line === 6896) {
        assert.equal(pair.input.args.length, 4);
        console.log(label, ...pair.input.args.map(bits), bits(result.returned.args[0]));
        continue;
      }
      assert.equal(pair.input.args.length, 1);
      assert.equal(group.globals.length, 0);
      console.log(label, bits(pair.input.args[0]), bits(result.returned.args[0]));
    }
  }
}
