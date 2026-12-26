import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";

const [, , path, rate, mode, length, sequence, map] = process.argv;
const rates = ["20", "30", "60"];
const trace = JSON.parse(readFileSync(path, "utf8"));
let mapPath = resolve("maps/test", map + ".xml");
if (/^c(?:[0-9]|[123][0-9]|4[01])a$/.test(map)) mapPath = resolve("maps/campaign", map + ".map");
const source = readFileSync(mapPath);
assert.equal(trace.schema, 2);
assert.equal(trace.build, "v1769098419");
assert.equal(trace.browser, "156.0.8078.4");
assert.equal(trace.scene, map + "-" + sequence);
assert.equal(trace.mapHash, createHash("sha256").update(source).digest("hex"));
assert.ok(rates.includes(rate));
assert.equal(trace.initial.rate, rates.indexOf(rate) + 1);
assert.ok(["full", "lite"].includes(mode));
assert.equal(trace.initial.lite, mode === "lite");
assert.equal(trace.count, trace.ticks.length);
// A scene that ended where the stage left the level (PB2_END_AT_LEAVE)
// holds fewer ticks.
if (trace.leftPlay) assert.ok(trace.count < Number(length) + (trace.neutralTicks ?? 0));
else assert.equal(trace.count, Number(length) + (trace.neutralTicks ?? 0));
