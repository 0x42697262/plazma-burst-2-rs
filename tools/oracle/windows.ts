import { readFileSync } from "node:fs";
import { writeFile } from "node:fs/promises";
import { executions } from "#inventory/ranges";
import { physicsScope } from "#oracle/physics-scope";
import { watchFunctions } from "#oracle/function-samples";
import type { CDPSession } from "playwright-core";

/**
 * A discovery pass drains V8 counters once per tick, before the sampling
 * replay: the branches of the sampled functions, in every script that
 * holds one (frame2.js, and actions.js for the trigger runner).
 */
export async function scanWindows(session: CDPSession, output: string) {
  const plans = physicsScope();
  const owners = new Map(plans.map(plan => [plan.file + ":" + plan.offset, plan.owner]));
  const files = new Set(plans.map(plan => plan.file));
  const branches = new Map();
  for (const line of readFileSync("inventory/branches.jsonl", "utf8").trim().split("\n")) {
    const row = JSON.parse(line);
    if (!files.has(row.file)) continue;
    if (!branches.has(row.owner)) branches.set(row.owner, []);
    branches.get(row.owner).push(row);
  }
  const ticks = [];
  await session.send("Debugger.setBreakpointsActive", {active: false});
  await session.send("Profiler.takePreciseCoverage");
  return {
    async afterTick() {
      const hits = new Set();
      const { result } = await session.send("Profiler.takePreciseCoverage");
      for (const script of result) {
        const file = [...files].find(name => script.url.endsWith("/scripts/" + name));
        if (!file) continue;
        for (const fn of script.functions) {
          if (!fn.isBlockCoverage) continue;
          const owner = owners.get(file + ":" + fn.ranges[0].startOffset);
          for (const row of branches.get(owner) ?? [])
            if (executions(fn.ranges, row.offset)) hits.add(row.id);
          // A tick that calls a root outside frame2.js, such as the
          // trigger runner, is always new: every such tick is sampled.
          if (owner && file !== "frame2.js" && fn.ranges[0].count > 0)
            hits.add("calls " + owner + " in tick " + ticks.length);
        }
      }
      ticks.push([...hits]);
    },
    async finish() {
      await writeFile(output + "/windows.json", JSON.stringify(ticks), {flag:"wx"});
    },
  };
}

export function selectWindows(ticks: string[][]) {
  const seen = new Set<string>();
  const selected = new Set<number>();
  for (const [index, hits] of ticks.entries()) {
    if (index % 20 < 2 || hits.some(id => !seen.has(id))) {
      selected.add(index);
      for (const id of hits) seen.add(id);
    }
  }
  return selected;
}

/**
 * `PB2_SAMPLE_RANGE=<first>-<end>`: sample every tick from `first` to
 * before `end` and no other, instead of a window plan (input-script.ts).
 */
export function sampleRange() {
  const text = process.env.PB2_SAMPLE_RANGE;
  if (!text) return null;
  const match = /^(\d+)-(\d+)$/u.exec(text);
  if (!match) throw Error("PB2_SAMPLE_RANGE is <first>-<end>");
  const first = Number(match[1]);
  const end = Number(match[2]);
  if (end <= first) throw Error("PB2_SAMPLE_RANGE ends before it starts");
  return { first, end };
}

export async function captureWindows(session: CDPSession, output: string) {
  const path = process.env.PB2_WINDOW_PLAN;
  let ticks = [];
  if (path) ticks = JSON.parse(readFileSync(path, "utf8"));
  const selected = selectWindows(ticks);
  const range = sampleRange();
  const isSampled = (index: number) =>
    range ? index >= range.first && index < range.end : index % 20 < 2 || selected.has(index);
  let active = false;
  await session.send("Debugger.setBreakpointsActive", { active });
  const sampler = await watchFunctions(session, output);
  return {
    async beforeTick(index: number) {
      sampler.tick(index);
      const enabled = isSampled(index);
      if (enabled === active) return;
      active = enabled;
      await session.send("Debugger.setBreakpointsActive", { active });
    },
    async finish() {
      await session.send("Debugger.setBreakpointsActive", {active:false});
      await sampler.finish();
    },
  };
}
