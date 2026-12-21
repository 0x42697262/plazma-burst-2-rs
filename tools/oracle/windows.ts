import { readFileSync } from "node:fs";
import { writeFile } from "node:fs/promises";
import { executions } from "#inventory/ranges";
import { physicsScope } from "#oracle/physics-scope";
import { watchFunctions } from "#oracle/function-samples";
import type { CDPSession } from "playwright-core";

/** A discovery pass drains V8 counters once per tick, before the sampling replay. */
export async function scanWindows(session: CDPSession, output: string) {
  const owners = new Map(physicsScope().map(plan => [plan.offset, plan.owner]));
  const branches = new Map();
  for (const line of readFileSync("inventory/branches.jsonl", "utf8").trim().split("\n")) {
    const row = JSON.parse(line);
    if (row.file !== "frame2.js") continue;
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
        if (!script.url.includes("/scripts/frame2.js")) continue;
        for (const fn of script.functions) {
          if (!fn.isBlockCoverage) continue;
          const owner = owners.get(fn.ranges[0].startOffset);
          for (const row of branches.get(owner) ?? [])
            if (executions(fn.ranges, row.offset)) hits.add(row.id);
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

export async function captureWindows(session: CDPSession, output: string) {
  const path = process.env.PB2_WINDOW_PLAN;
  let ticks = [];
  if (path) ticks = JSON.parse(readFileSync(path, "utf8"));
  const selected = selectWindows(ticks);
  let active = false;
  await session.send("Debugger.setBreakpointsActive", { active });
  const sampler = await watchFunctions(session, output);
  return {
    async beforeTick(index: number) {
      sampler.tick(index);
      const enabled = index % 20 < 2 || selected.has(index);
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
