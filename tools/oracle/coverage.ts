import type { CDPSession } from "playwright-core";
import { writeFile } from "node:fs/promises";
import { gzipSync } from "node:zlib";

async function request(session: CDPSession, method: string, params = {}) {
  let timer;
  try {
    return await Promise.race([
      session.send(method, params),
      new Promise((resolve, reject) => {
        timer = setTimeout(() => reject(Error("Timeout " + method)), 30000);
      }),
    ]);
  } finally {
    clearTimeout(timer);
  }
}

export async function beginCoverage(session: CDPSession) {
  await request(session, "Profiler.enable");
  await request(session, "Profiler.startPreciseCoverage", {
    callCount: true,
    detailed: true,
  });
}
export async function finishCoverage(
  session: CDPSession,
  origin: string,
  output: string,
) {
  const { result } = await request(session, "Profiler.takePreciseCoverage");
  await request(session, "Profiler.stopPreciseCoverage");
  await request(session, "Profiler.disable");
  const scripts = [];
  for (const script of result) {
    if (!script.url.startsWith(origin + "/scripts/")) continue;
    const file = new URL(script.url).pathname.slice("/scripts/".length);
    if (/\.min\.js$|easeljs-NEXT|localforage/.test(file)) continue;
    scripts.push({ file, functions: script.functions });
  }
  if (!scripts.some((script) => script.file === "frame2.js"))
    throw Error("No game coverage");
  await writeFile(
    output + "/coverage.json.gz",
    gzipSync(JSON.stringify(scripts)),
    { flag: "wx" },
  );
}
export async function resetCoverage(session: CDPSession) {
  await request(session, "Profiler.takePreciseCoverage");
}
