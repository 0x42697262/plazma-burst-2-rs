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
    const group = load(path).get(line);
    if (!group) continue;
    const outputs = load(join(directory, "expected.bin.gz")).get(line);
    assert.equal(group.pairs.length, outputs.length);
    for (const [index, pair] of group.pairs.entries()) {
      const result = outputs[index];
      assert.equal(pair.ordinal, result.ordinal);
      const label = directory + "#" + pair.ordinal;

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
      assert.equal(pair.input.args.length, 1);
      assert.equal(group.globals.length, 0);
      console.log(label, bits(pair.input.args[0]), bits(result.returned.args[0]));
    }
  }
}
