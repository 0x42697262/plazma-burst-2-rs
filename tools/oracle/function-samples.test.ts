import { existsSync, readFileSync } from "node:fs";
import assert from "node:assert/strict";
import test from "node:test";
import { sampleSlot } from "#oracle/function-samples";
import { sampleValues } from "#oracle/sample-values";

/** The scopes are read from game/scripts, which a fresh clone and CI lack. */
const hasSource = existsSync("game/scripts/frame2.js") && existsSync("game/scripts/actions.js");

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

test("methods of Object.prototype keep their names, and the prototype is marked", () => {
  const other = () => 0;
  const result = sampleValues([Object.prototype.valueOf, Object.prototype.constructor, Object.prototype, other], [], []);
  assert.deepEqual(result.args, [["function", "valueOf"], ["function", "constructor"], ["prototype"], ["function"]]);
  assert.deepEqual(result.objects, []);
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

test("collision includes write-only globals in both snapshots", { skip: !hasSource }, async () => {
  const { physicsScope } = await import("#oracle/physics-scope");
  const collision = physicsScope().find(plan => plan.line === 23609);
  assert.ok(collision.globals.includes("$pНАMA"));
  assert.ok(collision.globals.includes("ok"));
  assert.ok(collision.globals.includes("rx"));
  assert.ok(!collision.globals.includes("cx"));
});

test("blocks of PlayerLogic read only what comes before their first exit", { skip: !hasSource }, async () => {
  const { physicsScope } = await import("#oracle/physics-scope");
  process.env.PB2_SCOPE = "player";
  try {
    const drop = physicsScope().find(plan => plan.block && plan.line === 35427);
    assert.equal(drop.name, physicsScope().find(plan => plan.line === 33269).name);
    assert.deepEqual(drop.exits.map(exit => exit.line), [35510, 35915]);
    assert.ok(drop.globals.includes("$lo0Тр"));
    assert.ok(!drop.globals.includes("$1leoI"));
    // xx is a global the death block writes and a let of an inner block.
    const xx = JSON.parse(readFileSync("names/map.jsonl", "utf8").split("\n")
      .find(row => row.includes('"rust":"xx"'))).obfuscated;
    const death = physicsScope().find(plan => plan.block && plan.line === 35007);
    assert.ok(death.globals.includes(xx));
    // The last block of the loop body ends at the operator of the loop's
    // update i++ and reads up to the end of that body.
    const rest = physicsScope().find(plan => plan.block && plan.line === 37485);
    assert.deepEqual(rest.exits.map(({ line, column }) => [line, column]), [[33273, 18]]);
    assert.ok(rest.properties.length > 0);
    const standing = physicsScope().find(plan => plan.block && plan.line === 36386);
    assert.deepEqual(standing.exits.map(exit => exit.line), [36901]);
  } finally {
    delete process.env.PB2_SCOPE;
  }
});

test("blocks read data a clip inherits, never an accessor", () => {
  const prototype = { shown: true, get unsafe() { throw Error("getter invoked"); } };
  const clip = Object.create(prototype);
  assert.deepEqual(sampleValues([clip], [], ["shown", "unsafe"]).objects, [{ fields: [] }]);
  assert.deepEqual(sampleValues([clip], [], ["shown", "unsafe"], true).objects,
    [{ fields: [["shown", true]] }]);
  class Clip { _visible = false; get visible() { throw Error("getter invoked"); } }
  assert.deepEqual(sampleValues([new Clip()], [], ["visible"], true).objects,
    [{ fields: [["visible", false]] }]);
});

test("a TrackNaNProperty accessor reads the value its closure keeps", () => {
  const projectile = {};
  let v = 4;
  Object.defineProperty(projectile, "x", { get: ()=>
  {
  return v;
  }, enumerable: true, configurable: true });
  Object.defineProperty(projectile, "other", { get: () => v + 1, enumerable: true });
  assert.deepEqual(sampleValues([projectile], [], ["x", "other"]).objects,
    [{ fields: [["x", ["bits", 0, 0x40100000]]] }]);
});

test("the whole scope skips the display tree of clips and bounds a sample", { skip: !hasSource }, async () => {
  const { physicsScope } = await import("#oracle/physics-scope");
  class MovieClip { parent = null; children = []; x = 1; }
  globalThis.MovieClip = MovieClip;
  try {
    const stage = new MovieClip();
    const clip = new MovieClip();
    stage.children.push(clip);
    clip.parent = stage;
    const attachment = { parent: clip, child: stage };
    const keys = ["parent", "children", "x", "child"];
    assert.deepEqual(sampleValues([clip], [], keys, false, ["parent", "children"]).objects,
      [{ fields: [["x", ["bits", 0, 1072693248]]] }]);
    assert.equal(sampleValues([attachment], [], keys, false, ["parent", "children"]).objects.length, 3);
    assert.equal(sampleValues([clip], [], keys).objects.length, 4);
    assert.throws(() => sampleValues([attachment], [], keys, false, [], 2), /More than 2 objects/);
    process.env.PB2_SCOPE = "whole";
    const plan = physicsScope().find(found => found.line === 38276);
    assert.ok(plan.displaySkipped.includes("children") && plan.properties.includes("children"));
    assert.ok(Number.isFinite(plan.limit));
  } finally {
    delete globalThis.MovieClip;
    delete process.env.PB2_SCOPE;
  }
});

test("the trigger runner of actions.js is a root with the globals of its callees", { skip: !hasSource }, async () => {
  const { physicsScope } = await import("#oracle/physics-scope");
  try {
    for (const scope of ["trigger", "whole"]) {
      process.env.PB2_SCOPE = scope;
      const plans = physicsScope();
      const runner = plans.find(found => found.key === "actions.js:47");
      assert.equal(runner.file, "actions.js");
      assert.equal(runner.name, "$pАTIТ");
      // The triggers ($eННА, frame2.js:4697) and the door clips the
      // first case moves ($АAHОе, actions.js:152) are read by the runner;
      // the character list ($0Ме1А) only by the callees, such as the
      // character redraw $о1eНp (frame2.js:19680) of case 312.
      for (const name of ["$eННА", "$АAHОе", "$0Ме1А"]) assert.ok(runner.globals.includes(name), name);
    }
    const frame = physicsScope().find(found => found.key === 38276);
    assert.ok(frame.globals.includes("$eННА"));
  } finally {
    delete process.env.PB2_SCOPE;
  }
});
