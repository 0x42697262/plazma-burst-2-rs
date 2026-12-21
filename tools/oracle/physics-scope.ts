import { parse } from "acorn";
import { ancestor, base } from "acorn-walk";
import { readFileSync } from "node:fs";

/**
 * Physics follows direct calls into physics and collision declarations.
 * Player samples PlayerLogic (frame2.js:33269), its nested rotate and the
 * listed callees only, so the existing physics captures keep their scope.
 */
const scopes = {
  physics: {
    roots: [6912, 6924, 23599, 23609, 24281, 25006, 25011, 25063, 25773, 25779, 25835],
    follows: ["physics", "collision"],
  },
  player: {
    roots: [
      33269, 33423, 2325, 17682, 17742, 17783, 23593, 19505, 19603, 18745, 19042,
      19245, 2193, 7259, 31646,
    ],
    follows: [],
  },
};

export function scopeName() {
  const name = process.env.PB2_SCOPE ?? "physics";
  if (!Object.hasOwn(scopes, name)) throw Error("Unknown scope " + name);
  return name;
}

/** Resolve direct calls to top-level declarations, excluding same-named methods. */
export function physicsScope() {
  const { roots: lines, follows } = scopes[scopeName()];
  const roots = new Set(lines);
  const inventory = new Map();
  for (const line of readFileSync("inventory/functions.jsonl", "utf8").trim().split("\n")) {
    const row = JSON.parse(line);
    if (row.file === "frame2.js") inventory.set(row.owner, row);
  }
  const program = parse(readFileSync("game/scripts/frame2.js", "utf8"), {
    ecmaVersion: "latest", locations: true, allowReturnOutsideFunction: true,
  });
  const declarations = new Map();
  const selected = new Set<string>();
  const functions = [...program.body];
  ancestor(program, {
    FunctionDeclaration(node, ancestors) {
      if (ancestors.length > 2 && roots.has(node.loc.start.line)) functions.push(node);
    },
  });
  for (const statement of functions) {
    if (statement.type !== "FunctionDeclaration") continue;
    const { line, column } = statement.loc!.start;
    const row = inventory.get(`frame2.js:${line}:${column}`);
    if (!row) throw Error("Missing inventory entry at " + line);
    declarations.set(statement.id.name, { statement, row });
    if (roots.has(line)) selected.add(statement.id.name);
  }
  if (selected.size !== roots.size) throw Error("Missing physics declarations");
  const plans = [];
  for (const name of selected) {
    const { statement, row } = declarations.get(name);
    const locals = new Set<string>(statement.params.map(parameter => parameter.left?.name ?? parameter.name));
    const references = new Set<string>();
    const computed = new Set<string>();
    const properties = new Set<string>();
    const returns = [];
    ancestor(statement.body, {
      FunctionDeclaration(node) { locals.add(node.id.name); },
      VariableDeclarator(node) {
        if (node.id.type === "Identifier") locals.add(node.id.name);
      },
      Identifier(node) { references.add(node.name); },
      AssignmentExpression(node) {
        if (node.left.type === "Identifier") references.add(node.left.name);
      },
      UpdateExpression(node) {
        if (node.argument.type === "Identifier") references.add(node.argument.name);
      },
      MemberExpression(node) {
        if (!node.computed) properties.add(node.property.name);
        else if (node.property.type === "Identifier") computed.add(node.property.name);
        else if (node.property.type === "Literal") properties.add(String(node.property.value));
      },
      ReturnStatement(node) { returns.push(node.loc.start); },
      CallExpression(node) {
        if (node.callee.type !== "Identifier") return;
        const called = declarations.get(node.callee.name);
        if (called && follows.includes(called.row.area))
          selected.add(node.callee.name);
      },
    }, {
      ...base, Function() {},
    });
    const statements = statement.body.body;
    plans.push({
      name, offset: statement.start, owner: row.owner, line: row.line, end: row.end,
      entry: statements[0]?.loc.start, last: statements.at(-1)?.loc.start,
      computed: [...computed].filter(key => !locals.has(key) && references.has(key)),
      returns, properties: [...properties],
      globals: [...references].filter(reference => !locals.has(reference) && !declarations.has(reference)),
    });
  }
  return plans;
}
