import { existsSync, globSync, readFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { gunzipSync } from "node:zlib";
import { deserialize } from "node:v8";
import { readManual } from "#naming/manual";
import { writeLine } from "#oracle/output-line";

/**
 * Prints one JSON line per LoadMap capture (load-map.ts) for the Rust
 * replay `replay_load_map`: the map's name and text, the elements of the
 * original XML reader, and each sample's draws and globals, named by
 * `names/map.jsonl` where a name exists. Numbers are the hexadecimal bits of
 * their binary64 value; `undefined` is `["undefined"]`, a function
 * `["function"]`, an array hole `["hole"]`, and a display object's parent
 * `["parent"]`. A
 * global's value is printed only when it differs from the first sample's,
 * so each sample lists exactly what LoadMap has written so far; `--all`
 * prints every global. A sample a fixture keeps without values prints
 * only its stop address, draws and clock, with `globals` null.
 *
 * Usage: `node tools/oracle/load-map-values.ts [--all] [--entry]
 * [--line=<line>] [--xml] [capture root…]`; the default root is
 * `target/load-map`. `--line` prints one sample, `--entry` adds the
 * first sample's globals, `--xml` prints only the map text and elements.
 */
const names = new Map<string, string>();
const mapRows = existsSync("names/map.jsonl")
  ? readFileSync("names/map.jsonl", "utf8").trim().split("\n").filter(Boolean).map(line => JSON.parse(line))
  : [];
for (const row of [...mapRows, ...readManual()])
  if (!names.has(row.obfuscated)) names.set(row.obfuscated, row.rust);

function bits(value) {
  const [, low, high] = value;
  return (BigInt(high) << 32n | BigInt(low)).toString(16).padStart(16, "0");
}

/**
 * Decode a sampled value. An object is written out where it is first met
 * in global order; met again, it is `["same", path]` with the path of its
 * first place, so the output stays linear in the size of the graph.
 */
function decode(graph, value, seen: Map<number, string>, path: string) {
  // A display object's parent leads into the whole display tree: it is
  // written as ["parent"] and the tree is read where a global names it.
  if (path.endsWith(".parent") && Array.isArray(value) && value[0] === "ref") return ["parent"];
  if (!Array.isArray(value)) return value;
  if (value[0] === "bits") return bits(value);
  if (value[0] !== "ref") return value;
  const known = seen.get(value[1]);
  if (known !== undefined) return ["same", known];
  seen.set(value[1], path);
  const record = graph.objects[value[1]];
  let decoded;
  if (record.length !== undefined) {
    decoded = new Array(record.length).fill(["hole"]);
    for (const [key, child] of record.fields) {
      if (/^\d+$/.test(key)) decoded[Number(key)] = decode(graph, child, seen, path + "." + key);
    }
    const named = record.fields.filter(([key]) => !/^\d+$/.test(key));
    if (named.length) decoded = { elements: decoded, ...Object.fromEntries(named.map(([key, child]) =>
      [names.get(key) ?? key, decode(graph, child, seen, path + "." + (names.get(key) ?? key))])) };
  } else {
    decoded = Object.fromEntries(record.fields.map(([key, child]) =>
      [names.get(key) ?? key, decode(graph, child, seen, path + "." + (names.get(key) ?? key))]));
    if (record.entries) decoded.entries = record.entries.map(([key, child], index) =>
      [decode(graph, key, seen, path + ".key" + index), decode(graph, child, seen, path + ".entry" + index)]);
  }
  return decoded;
}

function globalsOf(capture, sample) {
  const values = sample.values;
  const seen = new Map<number, string>();
  return Object.fromEntries(capture.globals.map((key, slot) =>
    [names.get(key) ?? key, decode(values, values.globals[slot], seen, names.get(key) ?? key)]));
}

const options = process.argv.slice(2).filter(argument => argument.startsWith("--"));
const all = options.includes("--all");
const xmlOnly = options.includes("--xml");
const withEntry = options.includes("--entry");
const lineOption = options.find(option => option.startsWith("--line="));
const onlyLine = lineOption ? Number(lineOption.slice("--line=".length)) : null;
const roots = process.argv.slice(2).filter(argument => !argument.startsWith("--"));
const directories = (roots.length ? roots : ["target/load-map"])
  .flatMap(root => globSync(join(root, "**/load-map.bin.gz")).map(path => dirname(path))).sort();
console.error("load-map-values: " + directories.length + " captures");
for (const directory of directories) {
  const capture = deserialize(gunzipSync(readFileSync(join(directory, "load-map.bin.gz"))));
  const exit = capture.samples.find(sample => sample.exit);
  if (xmlOnly) {
    writeLine(JSON.stringify({ map: basename(directory), text: exit?.text, elements: exit?.elements }));
    continue;
  }
  const first = globalsOf(capture, capture.samples[0]);
  const firstText = JSON.stringify(Object.entries(first).map(([key, value]) => [key, JSON.stringify(value)]));
  const known = new Map(JSON.parse(firstText));
  const stopOnly = capture.samples.filter(sample => (onlyLine === null || sample.line === onlyLine) && !sample.values &&
    sample.stopAddress !== undefined && sample.clock !== undefined).map(sample => ({ line: sample.line, exit: sample.exit,
    clock: bits(["bits", ...words(sample.clock)]), stopAddress: String(sample.stopAddress),
    draws: sample.draws.map(draw => ({ bits: draw.value === undefined ? null : bits(["bits", ...words(draw.value)]), site: draw.site })),
    globals: null }));
  const samples = capture.samples.filter(sample => (onlyLine === null || sample.line === onlyLine) && sample.values).map(sample => {
    const globals = globalsOf(capture, sample);
    const changed = Object.fromEntries(Object.entries(globals)
      .filter(([key, value]) => all || known.get(key) !== JSON.stringify(value)));
    return { line: sample.line, exit: sample.exit, clock: bits(["bits", ...words(sample.values.clock)]),
      stopAddress: sample.stopAddress === undefined ? undefined : String(sample.stopAddress),
      draws: sample.draws.map(draw => ({ bits: draw.value === undefined ? null : bits(["bits", ...words(draw.value)]), site: draw.site })),
      globals: changed };
  });
  writeLine(JSON.stringify({ map: basename(directory), unreadable: capture.unreadable,
    entry: withEntry ? first : undefined, samples: [...samples, ...stopOnly].sort((left, right) => left.line - right.line) }));
}

function words(value: number) {
  const numbers = new Float64Array([value]);
  const parts = new Uint32Array(numbers.buffer);
  return [parts[0], parts[1]];
}
