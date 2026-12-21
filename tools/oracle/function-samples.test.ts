import assert from "node:assert/strict";
import test from "node:test";
import { sampleSlot } from "#oracle/function-samples";
import { sampleValues } from "#oracle/sample-values";

test("numeric payloads and missing elements survive graph capture", () => {
  const buffer = new ArrayBuffer(8);
  new BigUint64Array(buffer)[0] = 0x7ff8000012345678n;
  const values = [-0, new Float64Array(buffer)[0], , undefined, null];
  const result = sampleValues([values], [values], []);
  assert.deepEqual(result.args, [["ref", 0]]);
  assert.deepEqual(result.globals, result.args);
  assert.deepEqual(result.objects, [{
    length: 5,
    fields: [
      ["0", ["bits", 0, 0x80000000]],
      ["1", ["bits", 0x12345678, 0x7ff80000]],
      ["3", ["undefined"]],
      ["4", null],
    ],
  }]);
});

test("every sample records the clock the call reads", () => {
  const before = Date.now();
  const result = sampleValues([], [], []);
  assert.equal(typeof result.clock, "number");
  assert.ok(result.clock >= before && result.clock <= Date.now());
});

test("cycles are references and getters are never invoked", () => {
  const object = { get unsafe() { throw Error("getter invoked"); } };
  object.link = object;
  const result = sampleValues([object], [], ["link", "unsafe"]);
  assert.deepEqual(result.objects, [{ fields: [["link", ["ref", 0]]] }]);
});

test("bounded sampling retains calls throughout a long run", () => {
  const slots = [];
  for (let ordinal = 1; ordinal <= 10000; ordinal++) {
    const slot = sampleSlot(ordinal);
    if (slot !== undefined) slots[slot] = ordinal;
  }
  assert.equal(slots.length, 200);
  assert.equal(slots[0], 1);
  for (let start = 1; start <= 10000; start += 1000)
    assert.ok(slots.some(value => value >= start && value < start + 1000));
});

test("windows include late first hits and skip repeated branches", async () => {
  const { selectWindows } = await import("#oracle/windows");
  const ticks = Array.from({length: 24}, () => ["common"]);
  ticks[7].push("rare");
  ticks[8].push("rare");
  assert.deepEqual([...selectWindows(ticks)], [0, 1, 7, 20, 21]);
});

test("collision includes write-only globals in both snapshots", async () => {
  const { physicsScope } = await import("#oracle/physics-scope");
  const collision = physicsScope().find(plan => plan.line === 23609);
  assert.ok(collision.globals.includes("$pНАMA"));
  assert.ok(collision.globals.includes("ok"));
  assert.ok(collision.globals.includes("rx"));
  assert.ok(!collision.globals.includes("cx"));
});
