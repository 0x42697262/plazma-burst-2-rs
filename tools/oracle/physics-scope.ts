import { parse } from "acorn";
import { ancestor, base } from "acorn-walk";
import { readFileSync } from "node:fs";

/**
 * Physics follows direct calls into physics and collision declarations.
 * Player samples PlayerLogic (frame2.js:33269), its nested rotate and the
 * listed callees only, so the existing physics captures keep their scope.
 * It also samples the projectile helpers the gun fire and the death block
 * call, and five blocks of PlayerLogic from a first statement to the first
 * of the statements that can follow them: bot control (33949, ends before
 * 34994), the death block (35007, before 35415) and the gun drop (35427,
 * before 35510, or 35915 when its sword recovery is skipped), and the
 * fire block (35510, before 35915) with shoot_bullet (31688),
 * is_fast_firing (31628), p_alert (17934), heal_gun_applied (5222) with
 * make_dying (16656) and apply_lowered_hp (2228), and
 * set_atom_original_position (4641), and the map's bounds and pushers
 * (35915, before 36010) with verift_mp, hurt and flow_at. A block reads
 * what is referenced from its first statement up to its first exit.
 */
/**
 * Functions the fire block calls, directly or through them, whose globals
 * and properties its samples also record, so that a replay of the block
 * can run them: shoot_bullet, apply_recoil, is_fast_firing, p_alert,
 * heal_gun_applied, make_dying, apply_lowered_hp,
 * set_atom_original_position, the projectile slot helpers, new_bullet,
 * the projectile sync, create_point, the line traces, the gun change,
 * hurt, wake_up_atom and dispose_atom.
 */
const fireCallees = [31688, 31646, 31628, 17934, 5222, 16656, 2228, 4641, 6725, 6744, 31432,
  31576, 31611, 6990, 18935, 18745, 19739, 19680, 16730, 7065, 7089, 4649];

const scopes = {
  physics: {
    roots: [6912, 6924, 23599, 23609, 24281, 25006, 25011, 25063, 25773, 25779, 25835],
    follows: ["physics", "collision"],
    blocks: [],
  },
  player: {
    roots: [
      33269, 33423, 2325, 17682, 17742, 17783, 23593, 19505, 19603, 18745, 19042,
      19245, 2193, 7259, 31646, 6990, 6725, 6744, 31432, 31576, 31611, 32052, 5153,
      19739, 19680, 7065, 7081, 7089, 15710, 16695, 31688, 31628, 17934, 5222, 4641,
      16656, 2228,
    ],
    follows: [],
    blocks: [[33949, [34994]], [35007, [35415]], [35427, [35510, 35915]], [35510, [35915], fireCallees],
      [35915, [36010], [17682, 16730, 6674]]],
  },
};

/** The outermost statement of a function body that starts at a line. */
function statementAt(body, line: number) {
  let found;
  ancestor(body, {
    Statement(node) {
      if (node.loc.start.line !== line || node.type === "BlockStatement") return;
      if (!found || node.start < found.start || node.end > found.end) found = node;
    },
  }, { ...base, Function() {} });
  if (!found) throw Error("No statement at " + line);
  return found;
}

/**
 * Identifiers, computed and named properties read or written between two
 * source offsets of a function body, without nested functions. A name is
 * local only where every use lies in a block that declares it with let or
 * const; a var of the enclosing function lives in its frame and is kept.
 */
function references(node, from: number, to: number) {
  const scopes = new Map<string, [number, number][]>();
  const uses: [string, number][] = [];
  const computed = new Set<string>();
  const properties = new Set<string>();
  const inside = (start: number) => start >= from && start < to;
  const use = (name: string, start: number) => {
    if (inside(start)) uses.push([name, start]);
  };
  ancestor(node, {
    VariableDeclaration(inner, ancestors) {
      if (inner.kind === "var" || !inside(inner.start)) return;
      const scope = ancestors.slice(0, -1).findLast(item =>
        /^(BlockStatement|For(In|Of)?Statement|SwitchStatement)$/.test(item.type));
      for (const declarator of inner.declarations) {
        if (declarator.id.type !== "Identifier") continue;
        if (!scopes.has(declarator.id.name)) scopes.set(declarator.id.name, []);
        scopes.get(declarator.id.name).push([scope.start, scope.end]);
      }
    },
    Identifier(inner) { use(inner.name, inner.start); },
    AssignmentExpression(inner) {
      if (inner.left.type === "Identifier") use(inner.left.name, inner.left.start);
    },
    UpdateExpression(inner) {
      if (inner.argument.type === "Identifier") use(inner.argument.name, inner.argument.start);
    },
    VariablePattern(inner) { use(inner.name, inner.start); },
    MemberExpression(inner) {
      if (!inside(inner.start)) return;
      if (!inner.computed) properties.add(inner.property.name);
      else if (inner.property.type === "Identifier") computed.add(inner.property.name);
      else if (inner.property.type === "Literal") properties.add(String(inner.property.value));
    },
  }, { ...base, Function() {} });
  const names = new Set<string>();
  for (const [name, start] of uses) {
    const declared = scopes.get(name) ?? [];
    if (!declared.some(([first, last]) => start >= first && start < last)) names.add(name);
  }
  return { names, computed, properties };
}

export function scopeName() {
  const name = process.env.PB2_SCOPE ?? "physics";
  if (!Object.hasOwn(scopes, name)) throw Error("Unknown scope " + name);
  return name;
}

/** Resolve direct calls to top-level declarations, excluding same-named methods. */
export function physicsScope() {
  const { roots: lines, follows, blocks } = scopes[scopeName()];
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
  // Globals, properties and computed keys a function reads or writes.
  function functionReferences(statement) {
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
    return {
      returns, properties: [...properties],
      computed: [...computed].filter(key => !locals.has(key) && references.has(key)),
      globals: [...references].filter(reference => !locals.has(reference) && !declarations.has(reference)),
    };
  }
  for (const name of selected) {
    const { statement, row } = declarations.get(name);
    const found = functionReferences(statement);
    const statements = statement.body.body;
    plans.push({
      name, offset: statement.start, owner: row.owner, line: row.line, end: row.end,
      entry: statements[0]?.loc.start, last: statements.at(-1)?.loc.start,
      computed: found.computed, returns: found.returns, properties: found.properties,
      globals: found.globals,
    });
  }
  const byLine = new Map([...declarations.values()].map(found => [found.statement.loc.start.line, found]));
  for (const [first, after, callees = []] of blocks) {
    const enclosing = plans.find(plan => plan.line <= first && first <= plan.end);
    if (!enclosing) throw Error("No sampled function around " + first);
    const { statement } = declarations.get(enclosing.name);
    const entry = statementAt(statement.body, first);
    const exits = after.map(line => statementAt(statement.body, line));
    const found = references(statement.body, entry.start, exits[0].start);
    const globals = new Set([...found.names].filter(name => !declarations.has(name)));
    const properties = new Set(found.properties);
    const computed = new Set([...found.computed].filter(key => found.names.has(key)));
    for (const line of callees) {
      const callee = byLine.get(line);
      if (!callee) throw Error("No declaration at " + line);
      const more = functionReferences(callee.statement);
      for (const name of more.globals) globals.add(name);
      for (const name of more.properties) properties.add(name);
      for (const name of more.computed) computed.add(name);
    }
    plans.push({
      name: enclosing.name, offset: enclosing.offset, owner: enclosing.owner,
      line: first, end: after.at(-1), block: true,
      entry: entry.loc.start, exits: exits.map(exit => exit.loc.start), returns: [],
      computed: [...computed], properties: [...properties], globals: [...globals],
    });
  }
  return plans;
}
