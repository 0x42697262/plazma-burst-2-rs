import { globSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { deserialize } from "node:v8";
import { gunzipSync } from "node:zlib";
import { physicsScope } from "#oracle/physics-scope";

const [, , scans, captures, destination] = process.argv;
const functions = physicsScope();
const samples = new Map();
const variables = new Map();
const observed = new Set();
let bytes = 0;
let recordings = 0;
let plans = 0;

function count(path, type) {
  if (!variables.has(path)) variables.set(path, new Map());
  const counts = variables.get(path);
  counts.set(type, (counts.get(type) ?? 0) + 1);
}

function profile(graph, globals, prefix, returned = false) {
  const ancestors = new Set();
  function visit(path, value) {
    if (value === null) return count(path, "null");
    if (!Array.isArray(value)) return count(path, typeof value);
    const [tag, index] = value;
    if (tag === "bits") return count(path, "number");
    if (tag !== "ref") return count(path, tag);
    const record = graph.objects[index];
    let type = "object";
    if (record.entries) type = "map";
    if (record.length !== undefined) type = "array";
    count(path, type);
    if (ancestors.has(index)) return;
    ancestors.add(index);
    for (const [key, child] of record.fields) {
      let field = "." + key;
      if (type === "array" && /^\d+$/.test(key)) field = "[]";
      visit(path + field, child);
    }
    for (const [key, child] of record.entries ?? []) {
      visit(path + ".key", key);
      visit(path + ".value", child);
    }
    ancestors.delete(index);
  }
  if (returned) visit(prefix + ".return", graph.args[0]);
  else graph.args.forEach((value, index) => visit(prefix + ".argument" + index, value));
  graph.globals.forEach((value, index) => visit(prefix + "." + globals[index], value));
}

function load(path) {
  const compressed = readFileSync(path);
  bytes += compressed.length;
  if (bytes > 30_000_000) throw Error("Fixture limit exceeded: " + bytes);
  return deserialize(gunzipSync(compressed));
}

for (const file of globSync("**/windows.json", {cwd:scans})) {
  if (file.includes(".failed-") || file.includes(".incomplete-")) continue;
  const ticks = JSON.parse(readFileSync(join(scans, file), "utf8"));
  for (const tick of ticks) for (const id of tick) observed.add(id);
  plans++;
}
for (const file of globSync("**/expected.bin.gz", {cwd:captures})) {
  if (file.includes(".failed-") || file.includes(".incomplete-")) continue;
  const directory = dirname(join(captures, file));
  const inputs = load(join(directory, "inputs.bin.gz"));
  const expected = load(join(directory, "expected.bin.gz"));
  for (const [line, group] of inputs) {
    const outputs = expected.get(line);
    if (group.pairs.length !== outputs.length) throw Error("Pair count at " + line);
    for (const [index, pair] of group.pairs.entries()) {
      const result = outputs[index];
      if (pair.ordinal !== result.ordinal) throw Error("Pair order at " + line);
      profile(pair.input, group.globals, String(line));
      profile(result.output, group.globals, String(line));
      profile(result.returned, [], String(line), true);
    }
    samples.set(line, (samples.get(line) ?? 0) + group.pairs.length);
  }
  recordings++;
}
const branches = readFileSync("inventory/branches.jsonl","utf8").trim().split("\n").map(JSON.parse);
const rows = ["line\tfunction\tsamples\tscan_hits\tscan_unseen\tunseen_lines"];
const names = new Map(readFileSync("checklist/functions.tsv","utf8").split("\n")
  .map(line => line.split("\t")).filter(row => row[0] === "game/scripts/frame2.js")
  .map(row => [Number(row[1]), row[5]]));
for (const plan of functions.sort((left,right) => left.line - right.line)) {
  const owned = branches.filter(row => row.owner === plan.owner);
  const unseen = owned.filter(row => !observed.has(row.id));
  rows.push([plan.line, names.get(plan.line), samples.get(plan.line) ?? 0,
    owned.length - unseen.length, unseen.length, unseen.map(row => row.line).join(",")].join("\t"));
}
const types = ["path\ttype\tobservations"];
for (const [path, counts] of [...variables].sort(([left],[right]) => left.localeCompare(right)))
  for (const [type, total] of counts) types.push([path, type, total].join("\t"));
writeFileSync(join(destination,"physics-coverage.tsv"), rows.join("\n") + "\n");
writeFileSync(join(destination,"physics-types.tsv"), types.join("\n") + "\n");
console.log({plans, recordings, bytes, variables:variables.size});
