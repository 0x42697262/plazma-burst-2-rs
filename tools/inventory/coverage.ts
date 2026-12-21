import { executions } from "#inventory/ranges";
import { virtualCode } from "#oracle/input";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { gunzipSync, gzipSync } from "node:zlib";
import { digest, build } from "#oracle/source";
import { inventory } from "#inventory/catalog";
import { functions, sources } from "#inventory/source";

const rows = inventory();
const starts = new Map();
for (const [file, unit] of sources) {
  const entries = [...functions.values()].filter(
    (entry) => entry.file === file,
  );
  const owners = new Map();
  for (const row of rows.filter((row) => row.file === file)) {
    let owner = functions.get(row.owner ?? row.handler);
    if (!owner) {
      for (const candidate of entries) {
        if (
          candidate.node.start > row.offset ||
          candidate.node.end <= row.offset
        )
          continue;
        if (!owner || candidate.node.start > owner.node.start)
          owner = candidate;
      }
    }
    if (!owner) continue;
    const start = owner.node.start;
    if (!owners.has(start)) owners.set(start, []);
    owners.get(start).push(row);
  }
  starts.set(file, owners);
}

export function mapCoverage(directory, trace) {
  const raw = readFileSync(resolve(directory, "coverage.json.gz"));
  const scripts = JSON.parse(gunzipSync(raw));
  const hits = new Map();
  const pressed = new Set();
  const released = new Set();
  let primary = false;
  let primaryReleased = false;
  let previous = [];
  for (const tick of trace.ticks) {
    if (primary && tick.input.primary === false) primaryReleased = true;
    if (tick.input.primary) primary = true;
    const current = tick.input.keys;
    for (const key of tick.input.released ?? []) released.add(virtualCode(key));
    for (const key of current) pressed.add(virtualCode(key));
    for (const key of previous)
      if (!current.includes(key)) released.add(virtualCode(key));
    previous = current;
  }
  let complete = false;
  for (const script of scripts) {
    const owners = starts.get(script.file);
    if (!owners) continue;
    for (const fn of script.functions) {
      const outer = fn.ranges[0];
      if (!outer.count) continue;
      for (const row of owners.get(outer.startOffset) ?? []) {
        if (
          row.kind === "functions" &&
          row.name === "onEnterFrame" &&
          fn.isBlockCoverage
        ) {
          if (outer.count < trace.count + 1)
            throw Error("Short tick coverage " + directory);
          complete = true;
        }
        if (row.kind !== "functions" && !fn.isBlockCoverage) continue;
        if (row.kind === "inputs" && row.type === "mouse") {
          if (row.line !== 28108 || !primaryReleased) continue;
        } else if (row.kind === "inputs") {
          if (row.type !== "keyCode" || row.file !== "frame2.js") continue;
          let keys = pressed;
          if (row.line >= 27768) keys = released;
          if (!keys.has(row.code)) continue;
        }
        let count = executions(fn.ranges, row.offset);
        if (row.kind === "functions") count = outer.count;
        if (count > 0) hits.set(row.id, (hits.get(row.id) ?? 0) + count);
      }
    }
  }
  if (!complete) throw Error("Missing detailed tick coverage " + directory);
  return hits;
}

export function sidecar(name, archive, settings) {
  const counts = {};
  for (const [index, hits] of settings.entries()) {
    for (const [id, count] of hits) {
      counts[id] ??= Array(6).fill(0);
      counts[id][index] = count;
    }
  }
  const result = {
    schema: 1,
    build,
    name,
    sha256: digest(archive),
    sources: digest(readFileSync("inventory/sources.json")),
    counts,
  };
  return gzipSync(JSON.stringify(result), { level: 9 });
}
