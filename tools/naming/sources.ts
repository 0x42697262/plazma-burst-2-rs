import { parse } from "acorn";
import { simple } from "acorn-walk";
import type { FunctionDeclaration, Pattern } from "acorn";
import { readFileSync } from "node:fs";
import { timeline } from "#oracle/source";
import {
  normalizeFlash,
  normalizeScript,
  statements,
  tokenize,
  type Statement,
} from "#naming/tokens";

/**
 * The two sources the names map is recovered from: the obfuscated HTML5
 * `frame2.js` and the decompiled Flash main timeline. Only reads files.
 */
export interface SourceFunction {
  name: string;
  line: number;
  end: number;
  statements: Statement[];
  locals: Set<string>;
}

export const SCRIPT = "frame2.js";
export const SCRIPT_PATH = "game/scripts/" + SCRIPT;
export const STRINGS_PATH = "game/_strings.js";
export const FLASH_PATH = "flash/" + timeline;
const PARSE_OPTIONS = { ecmaVersion: "latest", locations: true } as const;
const FLASH_FUNCTION = /^ {6}public function (\w+)\(/u;
const FLASH_FIELD = /^ {6}public var (\w+):/u;

export function readStrings() {
  const strings = new Map<string, string>();
  const tree = parse(readFileSync(STRINGS_PATH, "utf8"), PARSE_OPTIONS);
  simple(tree, {
    AssignmentExpression(node) {
      const target = node.left;
      const value = node.right;
      if (target.type !== "MemberExpression" || value.type !== "Literal") return;
      if (target.property.type !== "Identifier") return;
      if (typeof value.value !== "string") return;
      strings.set(target.property.name, value.value);
    },
  });
  return strings;
}

function patternNames(pattern: Pattern, names: Set<string>) {
  if (pattern.type === "Identifier") names.add(pattern.name);
  if (pattern.type === "AssignmentPattern") patternNames(pattern.left, names);
  if (pattern.type === "RestElement") patternNames(pattern.argument, names);
  if (pattern.type === "ArrayPattern")
    for (const element of pattern.elements) if (element) patternNames(element, names);
  if (pattern.type === "ObjectPattern")
    for (const property of pattern.properties) {
      if (property.type === "RestElement") patternNames(property.argument, names);
      else patternNames(property.value, names);
    }
}

/** Parameters and every name declared inside the function body. */
function localNames(node: FunctionDeclaration) {
  const names = new Set<string>();
  for (const parameter of node.params) patternNames(parameter, names);
  simple(node.body, {
    VariableDeclarator(declarator) {
      patternNames(declarator.id, names);
    },
    Function(inner) {
      for (const parameter of inner.params) patternNames(parameter, names);
    },
    CatchClause(clause) {
      if (clause.param) patternNames(clause.param, names);
    },
  });
  return names;
}

export function scriptSource() {
  const text = readFileSync(SCRIPT_PATH, "utf8");
  const tree = parse(text, PARSE_OPTIONS);
  const strings = readStrings();
  const functions: SourceFunction[] = [];
  const globals = new Map<string, number>();
  for (const node of tree.body) {
    if (node.type === "FunctionDeclaration" && node.id) {
      const body = text.slice(node.body.start + 1, node.body.end - 1);
      functions.push({
        name: node.id.name,
        line: node.loc.start.line,
        end: node.loc.end.line,
        statements: statements(normalizeScript(tokenize(body), strings)),
        locals: localNames(node),
      });
    }
    if (node.type === "VariableDeclaration") {
      for (const declaration of node.declarations) {
        if (declaration.id.type === "Identifier")
          globals.set(declaration.id.name, declaration.loc.start.line);
      }
    }
  }
  return { functions, globals, strings };
}

function stringEnd(text: string, opening: number) {
  const quote = text[opening];
  for (let offset = opening + 1; offset < text.length; offset++) {
    if (text[offset] === "\\") offset++;
    else if (text[offset] === quote || text[offset] === "\n") return offset;
  }
  return text.length;
}

function closingBrace(text: string, opening: number) {
  let depth = 0;
  for (let offset = opening; offset < text.length; offset++) {
    const character = text[offset];
    if (character === '"' || character === "'") {
      offset = stringEnd(text, offset);
      continue;
    }
    if (character === "{") depth++;
    if (character === "}") {
      depth--;
      if (depth === 0) return offset;
    }
  }
  throw Error("Unbalanced Flash function at offset " + opening);
}

export function flashSource() {
  const text = readFileSync(FLASH_PATH, "utf8");
  const lines = text.split("\n");
  const offsets: number[] = [];
  let offset = 0;
  for (const line of lines) {
    offsets.push(offset);
    offset += line.length + 1;
  }
  const functions: SourceFunction[] = [];
  const fields = new Map<string, number>();
  lines.forEach((line, index) => {
    const field = line.match(FLASH_FIELD);
    if (field) fields.set(field[1], index + 1);
    const header = line.match(FLASH_FUNCTION);
    if (!header) return;
    const opening = text.indexOf("{", offsets[index]);
    const closing = closingBrace(text, opening);
    functions.push({
      name: header[1],
      line: index + 1,
      end: text.slice(0, closing).split("\n").length,
      statements: statements(normalizeFlash(tokenize(text.slice(opening + 1, closing)))),
      locals: new Set(),
    });
  });
  const methods = new Map(functions.map((entry) => [entry.name, entry.line]));
  return { functions, fields, methods };
}
