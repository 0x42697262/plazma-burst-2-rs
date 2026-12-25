import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join, relative } from "node:path";
import { parse } from "acorn";
import { ancestor } from "acorn-walk";
import { BUILD, BUILD_ROOT, MAPPING_ROOT, readRoots } from "#mapping/mapping";

/**
 * Maps a new build of the game onto the mapped one and reports what changed,
 * so the oracle and the mapping follow a new build without reading the Rust.
 *
 * Every top-level function of both builds is read with its place and its
 * signature: the names a minifier keeps (the obfuscated globals and
 * properties, `$…`, and every other property after a `.`) and the string
 * literals, in order; numbers are left out, as a minifier rewrites them
 * (`!0` for `true`, `1e3` for `1000`). Functions pair first by a name
 * both builds have once (a build that kept the global names), then by an
 * equal signature, then by the most similar signature with its `$` names
 * made alike (a build that renamed them), at least half alike, where the
 * rest of the signature (properties and strings) is at least half alike
 * too. A pair whose signatures are
 * equal is the same function, moved when its place differs; any other pair
 * changed; an old function without a pair is gone, a new one is new.
 * Identifiers of paired functions pair in order where both signatures list
 * the same number of them, which gives the new build's readable names.
 *
 * Usage: `node tools/mapping/new-build.ts <new game folder> <build name>`
 * writes `mapping/<build name>/` (manifest, functions, roots, names) and its
 * `report.md`, and prints the counts. The new build's scripts are read where
 * they are and never copied.
 */

export interface BuildFunction {
  name: string;
  /** The script, relative to the build's folder. */
  file: string;
  line: number;
  column: number;
  end: number;
  signature: string[];
}

export interface Pair {
  old: BuildFunction;
  new: BuildFunction;
  status: "same" | "moved" | "changed";
  similarity: number;
}

export interface Alignment {
  pairs: Pair[];
  gone: BuildFunction[];
  added: BuildFunction[];
}

const SIMILAR = 0.5;
const LIBRARY = /\.min\.js$|easeljs|localforage|socket\.io|simplepeer|js\.cookie/u;
type Node = { type: string; start: number; end: number; loc: { start: { line: number; column: number }; end: { line: number } } };

/**
 * The tokens of a function body a minifier keeps: `$` names, properties and
 * string literals. A string constant of the build (`strings`) reads as its
 * text: `[$c]` as the property `.x` it names, `$c` alone as the string, as a
 * minifier may inline either.
 */
export function signatureOf(text: string, strings: Map<string, string> = new Map()) {
  const kept: string[] = [];
  text = text.replace(/\[\s*(\$[\p{L}\p{N}$_]+)\s*\]/gu, (whole, name: string) => {
    const value = strings.get(name);
    if (value !== undefined && /^[\p{L}_][\p{L}\p{N}_]*$/u.test(value)) return "." + value;
    return whole;
  });
  text = text.replace(/\$[\p{L}\p{N}$_]+/gu, (name) => {
    const value = strings.get(name);
    if (value === undefined) return name;
    return JSON.stringify(value);
  });
  const pattern = /("(?:[^"\\\n]|\\.)*"|'(?:[^'\\\n]|\\.)*'|`(?:[^`\\]|\\.)*`)|(\.\s*[\p{L}_][\p{L}\p{N}$_]*)|(\$[\p{L}\p{N}$_]+)/gu;
  for (const match of text.matchAll(pattern)) {
    if (match[1]) kept.push("s:" + match[1].slice(1, -1));
    else if (match[2]) kept.push("p:" + match[2].replace(/^\.\s*/u, ""));
    else if (match[3]) kept.push(match[3]);
  }
  return kept;
}

/** The string constants a build's scripts define: `$x="text"` on the global object. */
export function stringsOf(scripts: Map<string, string>) {
  const strings = new Map<string, string>();
  for (const text of scripts.values())
    for (const match of text.matchAll(/\.(\$[\p{L}\p{N}$_]+)\s*=\s*("(?:[^"\\\n]|\\.)*"|'(?:[^'\\\n]|\\.)*')/gu)) {
      if (strings.has(match[1])) continue;
      const literal = match[2];
      strings.set(match[1], literal.slice(1, -1).replace(/\\(.)/gu, "$1"));
    }
  return strings;
}

/** Every function of a script that no other function holds, with its signature. */
export function functionsOf(file: string, text: string, strings: Map<string, string> = new Map()): BuildFunction[] {
  let tree;
  try {
    tree = parse(text, { ecmaVersion: "latest", sourceType: "script", locations: true, allowHashBang: true });
  } catch {
    try {
      tree = parse(text, { ecmaVersion: "latest", sourceType: "module", locations: true, allowHashBang: true });
    } catch {
      console.error("new-build: " + file + " does not parse; left out");
      return [];
    }
  }
  const found: BuildFunction[] = [];
  ancestor(tree, {
    FunctionDeclaration(node: Node & { id: { name: string } | null; body: Node }, _state: unknown, ancestors: Node[]) {
      const nested = ancestors.slice(0, -1).some((parent) => /Function/u.test(parent.type));
      if (nested || !node.id) return;
      found.push({
        name: node.id.name,
        file,
        line: node.loc.start.line,
        column: node.loc.start.column,
        end: node.loc.end.line,
        signature: signatureOf(text.slice(node.body.start, node.body.end), strings),
      });
    },
  } as never);
  return found;
}

/** Every script of a build folder, by its path in it, without bundled libraries. */
export function scriptsOf(root: string): Map<string, string> {
  const scripts = new Map<string, string>();
  const walk = (folder: string) => {
    for (const entry of readdirSync(folder, { withFileTypes: true }).sort((left, right) => (left.name < right.name ? -1 : 1))) {
      const path = join(folder, entry.name);
      if (entry.isDirectory()) walk(path);
      else if (entry.name.endsWith(".js") && !LIBRARY.test(entry.name)) scripts.set(relative(root, path), readFileSync(path, "utf8"));
    }
  };
  walk(root);
  return scripts;
}

/** Dice similarity of two signatures, as multisets. */
export function similarity(first: string[], second: string[]) {
  if (!first.length && !second.length) return 1;
  const counts = new Map<string, number>();
  for (const token of first) counts.set(token, (counts.get(token) ?? 0) + 1);
  let shared = 0;
  for (const token of second) {
    const count = counts.get(token) ?? 0;
    if (count > 0) {
      shared++;
      counts.set(token, count - 1);
    }
  }
  return (2 * shared) / (first.length + second.length);
}

/** A signature with its `$` names made alike, for a build that renamed them. */
function abstract(signature: string[]) {
  return signature.map((token) => {
    if (token.startsWith("$")) return "$";
    return token;
  });
}

function classify(old: BuildFunction, current: BuildFunction, score: number): Pair {
  const equal = old.signature.join("\u0000") === current.signature.join("\u0000");
  let status: Pair["status"] = "changed";
  if (equal) status = old.file === current.file && old.line === current.line ? "same" : "moved";
  return { old, new: current, status, similarity: score };
}

/** Pairs the functions of two builds: by a name both have once, then by signature. */
export function align(oldFunctions: BuildFunction[], newFunctions: BuildFunction[]): Alignment {
  const count = (list: BuildFunction[]) => {
    const counts = new Map<string, number>();
    for (const entry of list) counts.set(entry.name, (counts.get(entry.name) ?? 0) + 1);
    return counts;
  };
  const oldCounts = count(oldFunctions);
  const newCounts = count(newFunctions);
  const byName = new Map(newFunctions.filter((entry) => newCounts.get(entry.name) === 1).map((entry) => [entry.name, entry]));
  const pairs: Pair[] = [];
  const pairedNew = new Set<BuildFunction>();
  const rest: BuildFunction[] = [];
  for (const old of oldFunctions) {
    const current = oldCounts.get(old.name) === 1 ? byName.get(old.name) : undefined;
    if (current) {
      pairs.push(classify(old, current, similarity(old.signature, current.signature)));
      pairedNew.add(current);
    } else rest.push(old);
  }
  const candidates = newFunctions.filter((entry) => !pairedNew.has(entry));
  const exact = new Map<string, BuildFunction[]>();
  for (const entry of candidates) {
    const key = entry.signature.join("\u0000");
    exact.set(key, [...(exact.get(key) ?? []), entry]);
  }
  const gone: BuildFunction[] = [];
  for (const old of rest) {
    const same = (exact.get(old.signature.join("\u0000")) ?? []).filter((entry) => !pairedNew.has(entry));
    let best: BuildFunction | undefined = same[0];
    let score = 1;
    if (!best) {
      score = 0;
      const shape = abstract(old.signature);
      const plain = old.signature.filter((token) => !token.startsWith("$"));
      for (const entry of candidates) {
        if (pairedNew.has(entry) || !plain.length) continue;
        const kept = entry.signature.filter((token) => !token.startsWith("$"));
        if (similarity(plain, kept) < SIMILAR) continue;
        const value = similarity(shape, abstract(entry.signature));
        if (value > score) {
          score = value;
          best = entry;
        }
      }
    }
    if (best && score >= SIMILAR) {
      pairs.push(classify(old, best, score));
      pairedNew.add(best);
    } else gone.push(old);
  }
  const added = newFunctions.filter((entry) => !pairedNew.has(entry));
  return { pairs, gone, added };
}

/** Old identifier to new, voted by the `$` names of paired functions listed in the same order. */
export function identifierPairs(pairs: Pair[]) {
  const votes = new Map<string, Map<string, number>>();
  const vote = (old: string, current: string) => {
    const counts = votes.get(old) ?? new Map<string, number>();
    counts.set(current, (counts.get(current) ?? 0) + 1);
    votes.set(old, counts);
  };
  for (const pair of pairs) {
    vote(pair.old.name, pair.new.name);
    const oldNames = pair.old.signature.filter((token) => token.startsWith("$"));
    const newNames = pair.new.signature.filter((token) => token.startsWith("$"));
    if (oldNames.length !== newNames.length) continue;
    oldNames.forEach((name, index) => vote(name, newNames[index]));
  }
  const result = new Map<string, string>();
  for (const [old, counts] of votes) {
    const [best] = [...counts].sort((left, right) => right[1] - left[1] || (left[0] < right[0] ? -1 : 1));
    result.set(old, best[0]);
  }
  return result;
}

function place(entry: BuildFunction) {
  return entry.file + ":" + entry.line + ":" + entry.column;
}

/** The report of an alignment, in Markdown. */
export function report(alignment: Alignment, build: string, from: string) {
  const counts = { same: 0, moved: 0, changed: 0 };
  for (const pair of alignment.pairs) counts[pair.status]++;
  const lines = [
    "# " + build + " against " + from,
    "",
    "Generated by `node tools/mapping/new-build.ts`. Functions of " + from + ": " +
      (alignment.pairs.length + alignment.gone.length) + "; of " + build + ": " + (alignment.pairs.length + alignment.added.length) + ".",
    "",
    "| Result | Functions |",
    "|---|---:|",
    "| Same body, same place | " + counts.same + " |",
    "| Same body, moved | " + counts.moved + " |",
    "| Changed | " + counts.changed + " |",
    "| Gone | " + alignment.gone.length + " |",
    "| New | " + alignment.added.length + " |",
    "",
    "## Changed",
    "",
  ];
  for (const pair of alignment.pairs.filter((entry) => entry.status === "changed").sort((left, right) => left.similarity - right.similarity))
    lines.push("- `" + pair.old.name + "` " + pair.old.file + ":" + pair.old.line + " → `" + pair.new.name + "` " + place(pair.new) +
      " (" + pair.similarity.toFixed(2) + ")");
  lines.push("", "## Gone", "");
  for (const entry of alignment.gone) lines.push("- `" + entry.name + "` " + entry.file + ":" + entry.line);
  lines.push("", "## New", "");
  for (const entry of alignment.added) lines.push("- `" + entry.name + "` " + place(entry));
  return lines.join("\n") + "\n";
}

if (import.meta.main) {
  const [folder, build] = process.argv.slice(2);
  if (!folder || !build || !existsSync(folder)) throw Error("Usage: node tools/mapping/new-build.ts <new game folder> <build name>");
  const oldScripts = scriptsOf("game/scripts");
  const oldStrings = stringsOf(new Map([["_strings.js", readFileSync("game/_strings.js", "utf8")]]));
  const oldFunctions = [...oldScripts].flatMap(([file, text]) => functionsOf(file, text, oldStrings));
  const newScripts = scriptsOf(folder);
  const newStrings = stringsOf(newScripts);
  const newFunctions = [...newScripts].flatMap(([file, text]) => functionsOf(file, text, newStrings));
  const alignment = align(oldFunctions, newFunctions);
  const identifiers = identifierPairs(alignment.pairs);
  const root = join(MAPPING_ROOT, build);
  mkdirSync(root, { recursive: true });
  const scripts: Record<string, string> = {};
  for (const [file, text] of newScripts) scripts[file] = createHash("sha256").update(text).digest("hex");
  writeFileSync(join(root, "manifest.json"), JSON.stringify({ schema_version: 1, build, aligned_to: BUILD, scripts }, null, 2) + "\n");
  const functions = alignment.pairs.map((pair) => ({ old: pair.old.file + ":" + pair.old.line, name: pair.old.name, new: place(pair.new), new_name: pair.new.name, status: pair.status, similarity: Number(pair.similarity.toFixed(3)) }));
  writeFileSync(join(root, "functions.json"), JSON.stringify({ schema_version: 1, functions, gone: alignment.gone.map((entry) => entry.file + ":" + entry.line), added: alignment.added.map(place) }, null, 2) + "\n");
  const oldNames = JSON.parse(readFileSync(join(BUILD_ROOT, "names.json"), "utf8")).names as Record<string, { name: string }>;
  const names: Record<string, { name: string; source: string }> = {};
  for (const [old, current] of [...identifiers].sort(([left], [right]) => (left < right ? -1 : 1))) {
    const readable = oldNames[old]?.name;
    if (readable) names[current] = { name: readable, source: BUILD + " " + old };
  }
  writeFileSync(join(root, "names.json"), JSON.stringify({ schema_version: 1, build, names }, null, 2) + "\n");
  const roots: Record<string, string> = {};
  const unmapped: string[] = [];
  for (const [name, at] of Object.entries(readRoots())) {
    const [script, line] = at.split(":");
    const holder = alignment.pairs
      .filter((pair) => pair.old.file === script && pair.old.line <= Number(line) && Number(line) <= pair.old.end)
      .sort((left, right) => left.old.end - left.old.line - (right.old.end - right.old.line))[0];
    if (holder) roots[name] = place(holder.new) + (holder.old.line === Number(line) ? "" : " (block in " + holder.new.name + ")");
    else unmapped.push(name);
  }
  writeFileSync(join(root, "roots.json"), JSON.stringify({ schema_version: 1, build, roots, unmapped }, null, 2) + "\n");
  writeFileSync(join(root, "report.md"), report(alignment, build, BUILD));
  const counts = { same: 0, moved: 0, changed: 0 };
  for (const pair of alignment.pairs) counts[pair.status]++;
  console.log(build + ": " + oldFunctions.length + " functions mapped from " + BUILD + ", " + newFunctions.length + " in the new build; paired " +
    alignment.pairs.length + " (same " + counts.same + ", moved " + counts.moved + ", changed " + counts.changed + "), gone " +
    alignment.gone.length + ", new " + alignment.added.length + "; " + Object.keys(names).length + " names; roots " +
    Object.keys(roots).length + " mapped, " + unmapped.length + " not");
}
