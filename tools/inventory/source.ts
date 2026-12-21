import { parse } from "acorn";
import { fullAncestor } from "acorn-walk";
import { readFileSync, readdirSync } from "node:fs";
import { digest, timeline } from "#oracle/source";
import names from "#names" with { type: "json" };

export const frame = "frame2.js";
export const sources = new Map();
export const functions = new Map();
export const vendorFunctions = [];
export const namesByToken = new Map(
  names.map((entry) => [entry.identifier, entry]),
);
export const literals = new Map();
export const flash = readFileSync("flash/" + timeline, "utf8").split("\n");
export const hashes = {};
const read = (file) => {
  const text = readFileSync("game/" + file, "utf8");
  hashes[file] = digest(Buffer.from(text));
  return text;
};
export const vendorRandom = [];
const options = { ecmaVersion: "latest", locations: true };
const strings = parse(read("_strings.js"), options);
fullAncestor(strings, (node) => {
  if (node.type === "AssignmentExpression" && node.right.type === "Literal")
    literals.set(node.left.property?.name, node.right.value);
});

export function token(node) {
  if (!node) return "";
  if (node.type === "Identifier") return node.name;
  if (node.type === "MemberExpression")
    return node.property.name ?? node.property.value;
  return "";
}

function callable(node) {
  return [
    "FunctionExpression",
    "FunctionDeclaration",
    "ArrowFunctionExpression",
  ].includes(node.type);
}

function functionName(node, parent) {
  return node.id?.name || token(parent?.left) || token(parent?.id) || token(parent?.key);
}

function functionLocation(file, node) {
  return file + ":" + node.loc.start.line + ":" + node.loc.start.column;
}

function register(file, source) {
  const tree = parse(source, options);
  const owners = new Map();
  const sites = [];
  const byNode = new Map();
  const roots = [];
  function owner(node, parent) {
    if (byNode.has(node)) return byNode.get(node);
    const name = functionName(node, parent);
    const key = functionLocation(file, node);
    const entry = { key, node, name, file, calls: new Set(), areas: new Set() };
    byNode.set(node, entry);
    functions.set(key, entry);
    if (name) {
      if (!owners.has(name)) owners.set(name, []);
      owners.get(name).push(entry);
    }
    return entry;
  }
  fullAncestor(tree, (node, state, ancestors) => {
    const nearest = ancestors.findLastIndex(callable);
    const parent = ancestors.at(-2);
    let enclosing;
    if (nearest >= 0)
      enclosing = owner(ancestors[nearest], ancestors[nearest - 1]);
    if (node.type === "CallExpression" || node.type === "NewExpression") {
      const name = token(node.callee);
      if (enclosing && name) enclosing.calls.add(name);
      if (enclosing && callable(node.callee))
        enclosing.calls.add(owner(node.callee, node).key);
    }
    if (
      !enclosing &&
      parent?.type === "Program" &&
      node.type !== "EmptyStatement"
    )
      roots.push(node);
    sites.push({ node, parent, enclosing, line: node.loc.start.line });
  });
  sources.set(file, { source, sites, owners, roots });
}

for (const file of readdirSync("game/scripts", { recursive: true }).sort()) {
  if (!file.endsWith(".js")) continue;
  const source = read("scripts/" + file);
  if (/\.min\.js$|easeljs-NEXT|localforage/.test(file)) {
    const tree = parse(source, options);
    fullAncestor(tree, (node, state, ancestors) => {
      if (callable(node)) {
        const name = functionName(node, ancestors.at(-2));
        const key = functionLocation(file, node);
        vendorFunctions.push({ file, node, name, key });
      }
      if (
        node.type === "CallExpression" &&
        source.slice(node.callee.start, node.callee.end) === "Math.random"
      ) {
        const owner = ancestors.findLast(callable);
        vendorRandom.push({ file, node, owner: owner?.loc.start.line });
      }
    });
    sources.set(file, { source, sites: [] });
    continue;
  }
  register(file, source);
}
const definitions = new Map();
for (const entry of functions.values()) {
  if (!entry.name) continue;
  if (!definitions.has(entry.name)) definitions.set(entry.name, []);
  definitions.get(entry.name).push(entry);
}
function visit(entry, area) {
  if (entry.areas.has(area)) return;
  entry.areas.add(area);
  for (const call of entry.calls) {
    if (functions.has(call)) visit(functions.get(call), area);
    for (const target of definitions.get(call) ?? []) visit(target, area);
  }
}
for (const [line, area] of [
  [38276, "tick"],
  [33269, "player"],
  [25063, "physics"],
  [23609, "collision"],
  [24281, "collision"],
]) {
  const root = functions.get(frame + ":" + line + ":0");
  if (!root) throw Error("Missing " + area + " root at " + line);
  visit(root, area);
}

export function text(file, node) {
  return sources.get(file).source.slice(node.start, node.end);
}

export function literal(node) {
  if (node?.type === "Literal") return node.value;
  if (node?.type === "TemplateLiteral" && !node.expressions.length)
    return node.quasis[0].value.cooked;
  return literals.get(node?.name);
}
