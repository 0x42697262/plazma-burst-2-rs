import { test } from "node:test";
import assert from "node:assert/strict";
import { VirtualClock } from "#oracle/lobby-clock";

const noYield = async () => {};

test("the clock follows the wall clock until it is set, then only moves forward", async () => {
  let wall = 1000;
  const clock = new VirtualClock(() => wall);
  assert.equal(clock.now(), 1000);
  wall = 1500;
  assert.equal(clock.now(), 1500);
  await clock.advance(5000, noYield);
  assert.equal(clock.isDriven(), true);
  wall = 9000;
  assert.equal(clock.now(), 5000);
  await clock.advance(4000, noYield);
  assert.equal(clock.now(), 5000);
  await clock.advance(5017, noYield);
  assert.equal(clock.now(), 5017);
});

test("timers run in due order with the clock at their due time", async () => {
  const clock = new VirtualClock(() => 0);
  await clock.advance(100, noYield);
  const runs: string[] = [];
  clock.add(() => runs.push("b@" + clock.now()), 30, false, []);
  clock.add(() => runs.push("a@" + clock.now()), 10, false, []);
  clock.add(() => runs.push("c@" + clock.now()), 30, false, []);
  await clock.advance(120, noYield);
  assert.deepEqual(runs, ["a@110"]);
  await clock.advance(200, noYield);
  assert.deepEqual(runs, ["a@110", "b@130", "c@130"]);
  assert.equal(clock.now(), 200);
});

test("an interval repeats until cleared and a jump runs it once", async () => {
  const clock = new VirtualClock(() => 0);
  await clock.advance(0, noYield);
  const runs: number[] = [];
  const interval = clock.add(() => runs.push(clock.now()), 50, true, []);
  await clock.advance(160, noYield);
  assert.deepEqual(runs, [50, 100, 150]);
  clock.clear(Number(interval));
  await clock.advance(400, noYield);
  assert.deepEqual(runs, [50, 100, 150]);
  const fresh = new VirtualClock(() => 0);
  const jumped: number[] = [];
  fresh.add(() => jumped.push(fresh.now()), 50, true, []);
  await fresh.advance(1_000_000, noYield);
  assert.deepEqual(jumped, [1_000_000]);
});

test("a delay that is not a number from 1 is 1 ms", async () => {
  const clock = new VirtualClock(() => 0);
  await clock.advance(0, noYield);
  const runs: number[] = [];
  clock.add(() => runs.push(clock.now()), "abc", false, []);
  clock.add(() => runs.push(clock.now()), 0, false, []);
  await clock.advance(5, noYield);
  assert.deepEqual(runs, [1, 1]);
});

test("a released clock follows the wall clock from where it stood", async () => {
  let wall = 1000;
  const clock = new VirtualClock(() => wall);
  await clock.advance(50_000, noYield);
  const runs: number[] = [];
  clock.add(() => runs.push(clock.now()), 100, false, []);
  wall = 3000;
  assert.equal(clock.now(), 50_000);
  clock.release();
  assert.equal(clock.isDriven(), false);
  wall = 3050;
  assert.equal(clock.now(), 50_050);
  clock.runOne(clock.now());
  assert.deepEqual(runs, []);
  wall = 3100;
  clock.runOne(clock.now());
  assert.deepEqual(runs, [50_100]);
});
