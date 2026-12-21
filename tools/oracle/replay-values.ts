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
      assert.deepEqual(pair.input, result.output, label);
      assert.equal(pair.input.args.length, 1);
      assert.equal(group.globals.length, 0);
      console.log(label, bits(pair.input.args[0]), bits(result.returned.args[0]));
    }
  }
}
