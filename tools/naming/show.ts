import { readFileSync } from "node:fs";
import { MAP, readRows, type NameRow } from "#naming/propose";
import { SCRIPT_PATH, readStrings } from "#naming/sources";
import { parse } from "acorn";

/**
 * Reading aid for translation: print one function of the original
 * `frame2.js` to the terminal, unchanged, with a note under each line naming
 * its obfuscated identifiers. Writes no file and produces nothing runnable.
 *
 * Usage: `node tools/naming/show.ts <line> [script]`, the script being
 * `game/scripts/frame2.js` unless given.
 */
const NOTE_PREFIX = "      ↳ ";
const IDENTIFIER = /[\p{L}$_][\p{L}\p{N}$_]*/gu;
const OBFUSCATED = /[^\x00-\x7f]|^\$/u;

function enclosingFunction(text: string, line: number) {
  const tree = parse(text, { ecmaVersion: "latest", locations: true });
  const declaration = tree.body.find(
    (node) =>
      node.type === "FunctionDeclaration" &&
      node.loc.start.line <= line &&
      node.loc.end.line >= line,
  );
  if (!declaration) throw Error("No top-level function contains line " + line);
  return { start: declaration.loc.start.line, end: declaration.loc.end.line };
}

function describe(identifier: string, names: Map<string, NameRow[]>, strings: Map<string, string>) {
  const rows = names.get(identifier) ?? [];
  const described = rows.map((row) => row.rust + " (" + row.kind + ")");
  const literal = strings.get(identifier);
  if (literal !== undefined && !rows.length) described.push(JSON.stringify(literal));
  if (!described.length) return identifier + " = ?";
  return identifier + " = " + described.join(" / ");
}

export function show(line: number, path = SCRIPT_PATH) {
  const text = readFileSync(path, "utf8");
  const lines = text.split("\n");
  const { start, end } = enclosingFunction(text, line);
  const names = new Map<string, NameRow[]>();
  for (const row of readRows<NameRow>(MAP))
    names.set(row.obfuscated, [...(names.get(row.obfuscated) ?? []), row]);
  const strings = readStrings();
  const output: string[] = [];
  for (let number = start; number <= end; number++) {
    const source = lines[number - 1];
    output.push(String(number).padStart(6) + "  " + source);
    const found = [...new Set(source.match(IDENTIFIER) ?? [])].filter((name) => OBFUSCATED.test(name));
    if (found.length)
      output.push(NOTE_PREFIX + found.map((name) => describe(name, names, strings)).join(", "));
  }
  return output.join("\n");
}

if (import.meta.main) {
  const line = Number(process.argv[2]);
  if (!Number.isInteger(line) || line < 1) throw Error("Usage: node tools/naming/show.ts <line> [script]");
  console.log(show(line, process.argv[3]));
}
