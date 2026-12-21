import { simple } from "acorn-walk";
import {
  vendorRandom,
  vendorFunctions,
  frame,
  sources,
  functions,
  literal,
  text,
  token,
  hashes,
  flash,
  namesByToken,
} from "#inventory/source";
import { checkNames } from "#oracle/names";
import { digest } from "#oracle/source";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";

const data = new Map();
const identifiers = new Map();
const readings = new Map();
const reference = new Map();
for (const [index, line] of flash.entries()) {
  const found = line.match(/public function (\w+)\(/);
  if (found) reference.set(found[1], index + 1);
}
function add(kind, file, node, area, info, probe = node) {
  const line = node.loc.start.line;
  const end = node.loc.end.line;
  const suffix = digest(Buffer.from(text(file, node))).slice(0, 16);
  const key = [kind, file, info.type ?? "", info.code ?? "", suffix].join(":");
  const occurrence = (identifiers.get(key) ?? 0) + 1;
  identifiers.set(key, occurrence);
  const id = key + ":" + occurrence;
  const row = {
    id,
    kind,
    file,
    line,
    end,
    area,
    offset: probe.start,
    limit: probe.end,
    flash: null,
    ...info,
  };
  if (!data.has(kind)) data.set(kind, []);
  data.get(kind).push(row);
  return row;
}
function identity(entry) {
  if (!entry) return { owner: "module" };
  const known = namesByToken.get(entry.name);
  const result = { owner: entry.key };
  if (known?.kind === "function" && known.line === entry.node.loc.start.line) {
    result.name = known.name;
    result.evidence = known.evidence;
    if (known.flash) result.flash = [known.flash, known.flash];
  } else if (entry.name) {
    result.symbol = entry.name;
    if (reference.has(entry.name) && entry.file === frame) {
      const start = reference.get(entry.name);
      result.flash = [start, start];
    }
  }
  return result;
}
function area(entry) {
  for (const name of ["collision", "physics", "player", "tick"])
    if (entry?.areas.has(name)) return name;
  return "support";
}
function first(node) {
  if (node.type === "BlockStatement") return node.body[0] ?? node;
  return node;
}
function indexFunctions() {
  for (const entry of functions.values()) {
    const children = [...entry.calls].sort();
    add(
      "functions",
      entry.file,
      entry.node,
      area(entry),
      {
        ...identity(entry),
        symbol: entry.name || undefined,
        reach: [...entry.areas],
        calls: children,
      },
      first(entry.node.body),
    );
  }
  for (const entry of vendorFunctions) {
    add(
      "functions",
      entry.file,
      entry.node,
      "vendor",
      { owner: entry.key, symbol: entry.name || undefined },
      first(entry.node.body),
    );
  }
}
function readSite(file, site) {
  const { node, parent, enclosing, line } = site;
  if (
    !enclosing?.areas.size ||
    !["Identifier", "MemberExpression"].includes(node.type)
  )
    return;
  if (
    parent?.type === "AssignmentExpression" &&
    parent.operator === "=" &&
    parent.left === node
  )
    return;
  const name = token(node);
  if (!name) return;
  if (!readings.has(name)) readings.set(name, new Set());
  readings.get(name).add(file + ":" + line);
}
function branches(file, site) {
  const { node, enclosing } = site;
  if (!enclosing?.areas.size) return;
  function arm(type, target) {
    if (!target) return;
    add(
      "branches",
      file,
      target,
      area(enclosing),
      { type, owner: enclosing.key, condition: node.loc.start.line },
      first(target),
    );
  }
  switch (node.type) {
    case "IfStatement":
      arm("if", node.consequent);
      arm("else", node.alternate);
      break;
    case "ConditionalExpression":
      arm("then", node.consequent);
      arm("otherwise", node.alternate);
      break;
    case "LogicalExpression":
      arm(node.operator, node.right);
      break;
    case "SwitchCase":
      arm("case", node.consequent[0] ?? node);
      break;
    case "ForStatement":
    case "ForOfStatement":
    case "ForInStatement":
    case "WhileStatement":
    case "DoWhileStatement":
      arm(node.type, node.body);
      break;
  }
}
function variables(node) {
  const found = new Set();
  if (node)
    simple(node, {
      AssignmentExpression(item) {
        found.add(token(item.left));
      },
      UpdateExpression(item) {
        found.add(token(item.argument));
      },
      VariableDeclarator(item) {
        found.add(token(item.id));
      },
    });
  found.delete("");
  return [...found].map((symbol) => {
    const known = namesByToken.get(symbol);
    const result = { symbol };
    if (readings.has(symbol)) result.reads = "reads.json#" + symbol;
    if (known)
      Object.assign(result, {
        name: known.name,
        evidence: known.evidence,
        flash: known.flash,
      });
    return result;
  });
}
function inputs(file, site) {
  const { node, parent, enclosing, line } = site;
  if (
    file === frame &&
    [27839, 28108, 28113].includes(line) &&
    node.type === "FunctionDeclaration"
  ) {
    add(
      "inputs",
      file,
      node,
      "mouse",
      { type: "mouse", code: "any", writes: variables(node.body) },
      first(node.body),
    );
  }
  if (node.type !== "MemberExpression") return;
  const field = token(node);
  if (
    ![
      "button",
      "buttons",
      "keyCode",
      "deltaY",
      "wheelDelta",
      "ctrlKey",
      "shiftKey",
      "altKey",
    ].includes(field)
  )
    return;
  if (!["event", "e", "evt"].includes(token(node.object))) return;
  let codes = ["dynamic"];
  if (field === "deltaY") codes = ["wheel"];
  if (parent.type === "BinaryExpression") {
    let other = parent.left;
    if (parent.left === node) other = parent.right;
    const value = literal(other);
    if (typeof value === "number") codes = [value];
    if (token(other) === "CONTROL") codes = [17];
    if (line === 27558 && value === 57) return;
    if (line === 27558 && value === 48)
      codes = Array.from({ length: 10 }, (_, index) => 48 + index);
  }
  const guards = sources.get(file).guards;
  const guard = guards.find(
    (item) => item.test.start <= node.start && item.test.end >= node.end,
  );
  const target = guard?.consequent ?? parent;
  for (const code of codes) {
    const details = {
      type: field,
      code,
      handler: enclosing?.key,
      writes: variables(target),
      test: parent.type,
    };
    if (file === frame) {
      const pair = keyFlash.get(line);
      if (pair) details.flash = [pair, pair];
    }
    add("inputs", file, node, "controls", details, first(target));
  }
}
const keyFlash = new Map([
  [27189, 24915],
  [27191, 24919],
  [27213, 24941],
  [27396, 25060],
  [27398, 25064],
  [27400, 25068],
  [27402, 25072],
  [27405, 25076],
  [27793, 25391],
  [27795, 25395],
  [27797, 25399],
  [27799, 25403],
  [27806, 25415],
  [27809, 25419],
]);
function loadMap(unit) {
  const tests = [];
  for (const { node, line } of unit.sites) {
    if (line < 10554 || line > 14566 || node.type !== "IfStatement") continue;
    simple(node.test, {
      BinaryExpression(test) {
        if (test.left.name !== "a" || !["==", "==="].includes(test.operator))
          return;
        const name = literal(test.right);
        if (!name) return;
        tests.push({ body: node.consequent, name });
        add(
          "elements",
          frame,
          test,
          "map",
          { type: "tag", name, evidence: "_strings.js " + test.right.name },
          first(node.consequent),
        );
      },
    });
  }
  for (const { node, line } of unit.sites) {
    if (
      line < 10554 ||
      line > 14566 ||
      node.type !== "MemberExpression" ||
      node.object.name !== "b"
    )
      continue;
    const keys = tests
      .filter(({ body }) => body.start <= node.start && body.end >= node.end)
      .map((test) => test.name);
    let name = literal(node.property);
    if (!name) name = text(frame, node.property);
    add("elements", frame, node, "map", {
      type: "attribute",
      tags: keys,
      name,
      evidence: "LoadMap lookup " + text(frame, node.property),
    });
  }
}
function collect() {
  indexFunctions();
  for (const { file, node, owner } of vendorRandom)
    add("random", file, node, "vendor", { owner });
  for (const [file, unit] of sources) {
    unit.guards = [];
    for (const site of unit.sites) {
      if (site.node.type === "IfStatement") unit.guards.push(site.node);
      readSite(file, site);
    }
  }
  for (const [file, unit] of sources) {
    for (const site of unit.sites) {
      const { node, parent, line, enclosing } = site;
      if (
        !enclosing &&
        [
          "VariableDeclaration",
          "ClassDeclaration",
          "ExpressionStatement",
        ].includes(node.type)
      ) {
        const details = { type: node.type };
        const symbol = node.id?.name ?? node.declarations?.[0]?.id.name;
        const known = namesByToken.get(symbol);
        if (known?.line === line && (known.script ?? frame) === file) {
          details.name = known.name;
          details.evidence = known.evidence;
          if (known.flash) details.flash = [known.flash, known.flash];
        }
        add("initialization", file, node, "startup", details);
      }
      branches(file, site);
      inputs(file, site);
      if (
        node.type === "CallExpression" &&
        text(file, node.callee) === "Math.random"
      )
        add("random", file, node, area(enclosing), identity(enclosing));
      if (
        file === "actions.js" &&
        parent?.type === "SwitchStatement" &&
        parent.loc.start.line === 137 &&
        node.type === "SwitchCase"
      )
        add(
          "actions",
          file,
          node,
          "triggers",
          { code: literal(node.test) },
          node.consequent[0] ?? node,
        );
      if (file !== frame) continue;
      if (node.type === "CallExpression" && node.callee.name === "$сМOсо") {
        const name = literal(node.arguments[0]);
        const variable = literal(node.arguments[2]);
        add("settings", file, node, "settings", {
          name,
          variable,
          reads: [...(readings.get(variable) ?? [])],
          evidence: "Preference registration at frame2.js:2855",
        });
      }
      if (line === 4753 && node.type === "VariableDeclarator")
        add("settings", file, node, "timing", {
          name: "timeshift",
          variable: node.id.name,
          reads: [...(readings.get(node.id.name) ?? [])],
          evidence: namesByToken.get(node.id.name).evidence,
          flash: [2465, 2465],
        });
    }
  }
  loadMap(sources.get(frame));
  return data;
}
export async function generate(write = false) {
  await checkNames();
  const rows = collect();
  mkdirSync("inventory", { recursive: true });
  const changed = [];
  for (const [kind, items] of rows) {
    items.sort(
      (left, right) =>
        left.file.localeCompare(right.file, "en") ||
        left.line - right.line ||
        left.offset - right.offset,
    );
    const path = "inventory/" + kind + ".jsonl";
    const output = items.map((row) => JSON.stringify(row)).join("\n") + "\n";
    if (write) writeFileSync(path, output);
    else {
      const existing = readFileSync(path, "utf8").trimEnd().split("\n");
      const byId = new Map(items.map((row) => [row.id, JSON.stringify(row)]));
      for (const line of existing) {
        const row = JSON.parse(line);
        if (byId.get(row.id) !== line)
          changed.push(
            row.id +
              " at " +
              row.file +
              ":" +
              row.line +
              " moved, changed or disappeared",
          );
        byId.delete(row.id);
      }
      for (const id of byId.keys()) changed.push("New " + id);
    }
    console.log(kind, items.length);
  }
  const lookup = "inventory/reads.json";
  const required = new Set(
    rows
      .get("inputs")
      .flatMap((row) => row.writes.map((write) => write.symbol)),
  );
  const reads =
    JSON.stringify(
      Object.fromEntries(
        [...required]
          .sort()
          .map((key) => [key, [...(readings.get(key) ?? [])]]),
      ),
      null,
      2,
    ) + "\n";
  if (write) writeFileSync(lookup, reads);
  else if (readFileSync(lookup, "utf8") !== reads)
    changed.push("Tick variable reads changed");
  const path = "inventory/sources.json";
  const snapshot = JSON.stringify(hashes, null, 2) + "\n";
  if (write) writeFileSync(path, snapshot);
  else if (readFileSync(path, "utf8") !== snapshot)
    changed.push("Source hashes changed");
  if (changed.length)
    throw Error(
      changed.length + " changes\n" + changed.slice(0, 15).join("\n"),
    );
}
if (import.meta.main) await generate(process.argv.includes("--write"));
