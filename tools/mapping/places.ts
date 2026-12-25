import { existsSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { parse } from "acorn";
import { ancestor } from "acorn-walk";
import { BUILD_ROOT, citedRanges, readMapping, readNames, readRoots, ROOTS } from "#mapping/mapping";

/**
 * The lines of the game's scripts the oracle tools name (breakpoints,
 * block bounds, the callees whose globals a sample records, the call
 * sites of `Math.random`), by a stable name: `mapping/<build>/places.json`
 * with the sample roots of `roots.json`. A tool asks for a place by name
 * (`place("update_death")`), so its tables hold no line of the original and
 * a new build of the game changes this table only.
 *
 * - `node tools/mapping/places.ts` (run by `node tools/mapping/check.ts`)
 *   checks the table: every place is a `<script>:<line>`, no name is both a
 *   root and a place, every name a tool asks for is there and every place is
 *   asked for;
 * - `node tools/mapping/places.ts name <script>:<line> …` proposes a name
 *   for each line (the readable name of the function declared there, else
 *   of the Rust item that translates it), for adding a place.
 */

export const PLACES = join(BUILD_ROOT, "places.json");

export interface PlacesTable {
  schema_version: number;
  build: string;
  note: string;
  places: Record<string, string>;
}

export function readPlaces(path = PLACES): Record<string, string> {
  if (!existsSync(path)) return {};
  return (JSON.parse(readFileSync(path, "utf8")) as PlacesTable).places;
}

let known: Record<string, string> | undefined;

/** Every named place of the build: the roots, then the places. */
export function allPlaces(): Record<string, string> {
  known ??= { ...readRoots(), ...readPlaces() };
  return known;
}

/**
 * The place a stable name stands for as the samplers and replays key it: a
 * line of `frame2.js` as a number, `<script>:<line>` for another script.
 */
export function place(name: string): number {
  const found = placeOf(name);
  if (typeof found !== "number") throw Error("The place " + name + " is not in frame2.js: " + found);
  return found;
}

/** [`place`] for a place of any script: a number in `frame2.js`, else `<script>:<line>`. */
export function placeOf(name: string): number | string {
  const found = allPlaces()[name];
  if (found === undefined) throw Error("No place named " + name + " in " + PLACES + " or " + ROOTS);
  const [script, line] = found.split(":");
  if (script === "frame2.js") return Number(line);
  return found;
}

/** The lines from `first` to `last` of `frame2.js`, by the names of their bounds. */
export function placeRange(first: string, last: string): [number, number] {
  return [place(first), place(last)];
}

/** What is wrong with the table. */
export function placeProblems(places: Record<string, string>, roots: Record<string, string>): string[] {
  const problems: string[] = [];
  for (const [name, at] of Object.entries(places)) {
    if (!/^[\w.#]+$/u.test(name)) problems.push(PLACES + ": " + name + " is no stable name (letters, digits, _, . and #)");
    if (!/^[\w./]+\.js:\d+$/u.test(at)) problems.push(PLACES + ": " + name + " is not at <script>:<line>: " + at);
    if (name in roots) problems.push(PLACES + ": " + name + " is a sample root of " + ROOTS + " too");
  }
  return problems;
}

/** The functions of a script with the line each starts at and its identifier. */
function declaredFunctions(script: string): Map<number, string> {
  const path = "game/scripts/" + script;
  const found = new Map<number, string>();
  if (!existsSync(path)) return found;
  const program = parse(readFileSync(path, "utf8"), { ecmaVersion: "latest", locations: true, allowReturnOutsideFunction: true });
  ancestor(program, {
    FunctionDeclaration(node) {
      if (node.id && !found.has(node.loc!.start.line)) found.set(node.loc!.start.line, node.id.name);
    },
  });
  return found;
}

/**
 * A stable name for each `<script>:<line>`: the root's name where it is a
 * sample root; the readable name of the function declared at that line; the
 * Rust item whose citation starts there, or `<item>.end` where one ends
 * there; else `<item>.<k>` for the k-th such line inside the innermost
 * item that cites it. A name already given keeps its line.
 */
export function proposeNames(lines: string[], taken: Record<string, string> = allPlaces()): Record<string, string> {
  const names = readNames();
  const ranges = citedRanges(readMapping());
  const functions = new Map<string, Map<number, string>>();
  const byPlace = new Map(Object.entries(taken).map(([name, at]) => [at, name]));
  const used = new Set(Object.keys(taken));
  const proposed: Record<string, string> = {};
  const unique = (base: string) => {
    let name = base;
    for (let index = 2; used.has(name); index++) name = base + "#" + index;
    used.add(name);
    return name;
  };
  const inside = new Map<string, number>();
  for (const at of [...new Set(lines)].sort((left, right) => {
    const [leftScript, leftLine] = left.split(":");
    const [rightScript, rightLine] = right.split(":");
    return leftScript === rightScript ? Number(leftLine) - Number(rightLine) : leftScript < rightScript ? -1 : 1;
  })) {
    if (byPlace.has(at)) continue;
    const [script, text] = at.split(":");
    const line = Number(text);
    if (!functions.has(script)) functions.set(script, declaredFunctions(script));
    const declared = functions.get(script)!.get(line);
    const readable = declared ? names.get(declared) : undefined;
    const item = (wanted: (range: { start: number; end: number }) => boolean) =>
      ranges.filter((range) => range.script === script && wanted(range))
        .sort((left, right) => (left.kind === "fn" ? 0 : 1) - (right.kind === "fn" ? 0 : 1) || (right.end - right.start) - (left.end - left.start))[0];
    const clean = (path: string) => path.replaceAll("::", ".").replace(/[^\w.#]/gu, "_");
    let base: string;
    if (readable && /^\w+$/u.test(readable)) base = readable;
    else if (item((range) => range.start === line)) base = clean(item((range) => range.start === line)!.item);
    else if (item((range) => range.end === line)) base = clean(item((range) => range.end === line)!.item) + ".end";
    else {
      const around = ranges.filter((range) => range.script === script && range.start <= line && line <= range.end)
        .sort((left, right) => (left.end - left.start) - (right.end - right.start))[0];
      const owner = around ? clean(around.item) : script.replace(/\.js$/u, "").replace(/\W/gu, "_");
      const count = (inside.get(owner) ?? 0) + 1;
      inside.set(owner, count);
      base = owner + "." + count;
    }
    const name = unique(base);
    proposed[name] = at;
    byPlace.set(at, name);
  }
  return proposed;
}

/** The names the oracle tools ask for (`place("…")`, `placeOf("…")`), by tool. */
export function namedPlaces(sources: Map<string, string>): Map<string, Set<string>> {
  const found = new Map<string, Set<string>>();
  for (const [file, source] of sources)
    found.set(file, new Set([...source.matchAll(/\bplace(?:Of)?\("([^"]+)"\)/gu)].map((match) => match[1])));
  return found;
}

/** The table's problems, a name a tool asks for that it lacks, and a place no tool names. */
export function checkPlaces(): string[] {
  const roots = readRoots();
  const places = readPlaces();
  const problems = placeProblems(places, roots);
  const sources = new Map<string, string>();
  for (const entry of readdirSync("tools/oracle")) if (entry.endsWith(".ts")) sources.set(join("tools/oracle", entry), readFileSync(join("tools/oracle", entry), "utf8"));
  const used = new Set<string>();
  for (const [file, names] of namedPlaces(sources))
    for (const name of names) {
      used.add(name);
      if (!(name in places) && !(name in roots)) problems.push(file + ": no place named " + name + " in " + PLACES + " or " + ROOTS);
    }
  for (const name of Object.keys(places)) if (!used.has(name)) problems.push(PLACES + ": no tool names the place " + name + "; remove it");
  return problems;
}

if (import.meta.main) {
  const [command, ...rest] = process.argv.slice(2);
  if (command === "name") {
    for (const [name, at] of Object.entries(proposeNames(rest))) console.log(name + " " + at);
  } else {
    const found = checkPlaces();
    for (const problem of found) console.error(problem);
    if (found.length) process.exit(1);
    console.error("places: " + Object.keys(readPlaces()).length + " places and " + Object.keys(readRoots()).length + " roots by stable name");
  }
}

export function writePlaces(places: Record<string, string>, build: string, path = PLACES) {
  const sorted = Object.fromEntries(Object.entries(places).sort(([left], [right]) => (left < right ? -1 : left > right ? 1 : 0)));
  const table: PlacesTable = {
    schema_version: 1,
    build,
    note: "The lines of the game's scripts the oracle tools name, by a stable name (tools/mapping/places.ts `place`); the sample roots are in roots.json.",
    places: sorted,
  };
  writeFileSync(path, JSON.stringify(table, null, 2) + "\n");
}
