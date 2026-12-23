import type { Page } from "playwright-core";
import type { StreamEntry } from "#oracle/recording";

/**
 * The page side of recording and replaying a `.pb2ml` stream.
 *
 * Both modes wrap `Date.now`, `performance.now` and `Math.random`, and are
 * installed before the observer (sample.ts `observe`), whose `Math.random`
 * wrapper then calls this one, so its draw sites stay the game's. The
 * controls hang on the new `Date.now` function. They are browser built-ins; no game
 * function or global binding is replaced. A call counts as the page's when
 * its stack holds a frame of the served origin (a game script or its page);
 * calls of the observer's own evaluations hold none and are left out, as
 * the recorder leaves out its own reads.
 *
 * `installTap` records the page's reads from page load: `Date.now.tap`
 * `.cut()` returns the entries since the last cut, `.firstRandoms()` the
 * first 20 values.
 *
 * `installReplay` serves the recorded stream from page load: each page read
 * of `Date.now` or `performance.now` returns the next recorded value of
 * that kind, each `Math.random` call takes one of the next recorded run of
 * game calls, and a recorded run of the recorder's own calls is drawn and
 * thrown away before the next entry. The first read whose kind is not the
 * next entry's stops the replay there: from then on every read passes
 * through, and `Date.now.replay.status()` reports where. Observer reads
 * get the last value served of their kind; `Date.now.observerClock` reads
 * it without a side effect, for the sampler's debug-evaluate.
 */

/** A stream entry as the page holds it: `[kind, value]`. */
type PageEntry = [number, number];
const PAGE_KIND = { date: 0, performance: 1, random: 2, toolRandom: 3 };

/**
 * The stream entries the page serves, from page load. Messages and
 * commands are not served: the caller rejects recordings that hold
 * messages, and a command only prints.
 */
export function pageEntries(entries: StreamEntry[]): PageEntry[] {
  const served: PageEntry[] = [];
  for (const entry of entries) {
    if (entry.kind === "date") served.push([PAGE_KIND.date, entry.value]);
    else if (entry.kind === "performance") served.push([PAGE_KIND.performance, entry.value]);
    else if (entry.kind === "random") served.push([PAGE_KIND.random, entry.count]);
    else if (entry.kind === "toolRandom") served.push([PAGE_KIND.toolRandom, entry.count]);
    else if (entry.kind === "message") throw Error("Received messages cannot be replayed yet");
  }
  return served;
}

export async function installTap(page: Page, origin: string) {
  await page.addInitScript((origin: string) => {
    const nativeDate = Date.now.bind(Date);
    const nativePerformance = performance.now.bind(performance);
    const nativeRandom = Math.random;
    const firstRandoms: number[] = [];
    let entries: [number, number][] = [];
    const isPage = () => (new Error().stack ?? "").includes(origin + "/");
    const run = (kind: number) => {
      const last = entries.at(-1);
      if (last && last[0] === kind) last[1]++;
      else entries.push([kind, 1]);
    };
    const tapped = function now() {
      const value = nativeDate();
      if (isPage()) entries.push([0, value]);
      return value;
    };
    performance.now = function now() {
      const value = nativePerformance();
      if (isPage()) entries.push([1, value]);
      return value;
    };
    Math.random = function random() {
      const value = nativeRandom();
      if (firstRandoms.length < 20) firstRandoms.push(value);
      if (isPage()) run(2);
      else run(3);
      return value;
    };
    Date.now = Object.assign(tapped, {
      observerClock: nativeDate,
      tap: {
        cut() {
          const taken = entries;
          entries = [];
          return taken;
        },
        firstRandoms: () => [...firstRandoms],
      },
    });
  }, origin);
}

export async function installReplay(page: Page, origin: string, entries: PageEntry[]) {
  await page.addInitScript(
    ({ origin, entries }: { origin: string; entries: [number, number][] }) => {
      const nativeDate = Date.now.bind(Date);
      const nativePerformance = performance.now.bind(performance);
      const nativeRandom = Math.random;
      const names = ["Date.now", "performance.now", "Math.random", "the recorder's Math.random"];
      const firstRandoms: number[] = [];
      let cursor = 0;
      let used = 0;
      let served = 0;
      let mismatch: { entry: number; expected: string; read: string } | null = null;
      const last = [0, 0];
      const isPage = () => (new Error().stack ?? "").includes(origin + "/");
      const next = (kind: number) => {
        if (mismatch) return undefined;
        for (;;) {
          const entry = entries[cursor];
          if (!entry) {
            mismatch = { entry: cursor, expected: "the end of the recording", read: names[kind] ?? "" };
            return undefined;
          }
          if (entry[0] === 3) {
            for (; used < entry[1]; used++) nativeRandom();
            cursor++;
            used = 0;
            continue;
          }
          if (entry[0] !== kind) {
            mismatch = { entry: cursor, expected: names[entry[0]] ?? "", read: names[kind] ?? "" };
            return undefined;
          }
          served++;
          if (kind === 2) {
            used++;
            if (used >= entry[1]) {
              cursor++;
              used = 0;
            }
            return 0;
          }
          cursor++;
          return entry[1];
        }
      };
      const replayed = function now() {
        if (!isPage()) return last[0];
        const value = next(0);
        if (value === undefined) return nativeDate();
        last[0] = value;
        return value;
      };
      performance.now = function now() {
        if (!isPage()) return last[1];
        const value = next(1);
        if (value === undefined) return nativePerformance();
        last[1] = value;
        return value;
      };
      Math.random = function random() {
        if (isPage()) next(2);
        const value = nativeRandom();
        if (firstRandoms.length < 20) firstRandoms.push(value);
        return value;
      };
      const lastDate = () => last[0];
      Date.now = Object.assign(replayed, {
        observerClock: lastDate,
        replay: {
          status: () => ({ cursor, served, total: entries.length, mismatch }),
          firstRandoms: () => [...firstRandoms],
        },
      });
    },
    { origin, entries },
  );
}
