import { parse } from "acorn";
import { ancestor, base } from "acorn-walk";
import { readFileSync } from "node:fs";

/**
 * Read the gun frame scripts of game/scripts/guns.js without running them.
 * Each `Guns.gun_class_scripts[KEY]={frames:{N:`...`}}` holds ActionScript
 * text that `$АpННAA` (guns.js:6825–6880) turns into a function after
 * removing type annotations and `MovieClip(root).`. The same removals are
 * applied here and the text is parsed with acorn as a function body; the
 * class name comes from the string table in game/_strings.js.
 */
export function stringTable() {
  const text = readFileSync("game/_strings.js", "utf8");
  const table = new Map<string, string>();
  const pattern = /\$1leеTO\.(\$[^=]+)=(?:"((?:[^"\\]|\\.)*)"|'((?:[^'\\]|\\.)*)'|`([^`]*)`)/g;
  for (const match of text.matchAll(pattern)) table.set(match[1], match[2] ?? match[3] ?? match[4]);
  return table;
}

/** The keys of `Guns.gun_class_scripts`, in the order guns.js assigns them. */
export function gunClassNames(): string[] {
  const table = stringTable();
  const program = parse(readFileSync("game/scripts/guns.js", "utf8"), { ecmaVersion: "latest" });
  const names: string[] = [];
  ancestor(program, {
    AssignmentExpression(node) {
      const target = node.left;
      if (target.type !== "MemberExpression" || !target.computed) return;
      if (target.object.type !== "MemberExpression" || target.object.property.name !== "gun_class_scripts") return;
      if (target.property.type !== "Identifier" || node.right.type !== "ObjectExpression") return;
      const gun = table.get(target.property.name);
      if (!gun) throw Error("Unknown gun key " + target.property.name);
      if (!names.includes(gun)) names.push(gun);
    },
  }, { ...base });
  return names;
}

/** The text a frame script becomes before `new Function` (guns.js:6838–6849). */
function prepared(source: string) {
  let text = source;
  for (const removed of [":void", ":Number", ":Boolean", "MovieClip(root).", "if(MovieClip(root)!=null)"])
    text = text.split(removed).join("");
  return text;
}

export type FrameFunction = { gun: string; frame: string; name: string; line: number; end: number; body: string };

/** Every function a frame script of a gun class declares, with its guns.js lines. */
export function frameFunctions(): FrameFunction[] {
  return readFrames().functions;
}

export type FrameScript = { gun: string; frame: string; line: number };

export type FrameText = { gun: string; frame: string; line: number; text: string };

/** Every frame text of every gun class as `$АpННAA` compiles it (guns.js:6838–6849). */
export function frameTexts(): FrameText[] {
  return readFrames().texts;
}

/** Every frame script of a gun class with statements besides function declarations. */
export function frameScripts(): FrameScript[] {
  return readFrames().scripted;
}

function readFrames() {
  const scripted: FrameScript[] = [];
  const texts: FrameText[] = [];
  const table = stringTable();
  const source = readFileSync("game/scripts/guns.js", "utf8");
  const program = parse(source, { ecmaVersion: "latest", locations: true });
  const found: FrameFunction[] = [];
  ancestor(program, {
    AssignmentExpression(node) {
      const target = node.left;
      if (target.type !== "MemberExpression" || !target.computed) return;
      if (target.object.type !== "MemberExpression" || target.object.property.name !== "gun_class_scripts") return;
      if (target.property.type !== "Identifier" || node.right.type !== "ObjectExpression") return;
      const gun = table.get(target.property.name);
      if (!gun) throw Error("Unknown gun key " + target.property.name);
      const frames = node.right.properties.find(property => property.key.name === "frames");
      if (!frames) return;
      for (const frame of frames.value.properties) {
        if (frame.value.type !== "TemplateLiteral" || frame.value.expressions.length) throw Error("Frame script is not plain text in " + gun);
        const raw = frame.value.quasis[0].value.cooked;
        const text = prepared(raw);
        texts.push({ gun, frame: String(frame.key.value ?? frame.key.name), line: frame.value.loc.start.line, text });
        const script = parse("function frame(){\n" + text + "\n}", { ecmaVersion: "latest", locations: true });
        const first = frame.value.loc.start.line;
        const statements = script.body[0].body.body
          .filter(statement => statement.type !== "FunctionDeclaration" && statement.type !== "EmptyStatement");
        if (statements.length) scripted.push({ gun, frame: String(frame.key.value ?? frame.key.name), line: first });
        for (const statement of script.body[0].body.body) {
          if (statement.type !== "FunctionDeclaration") continue;
          found.push({
            gun, frame: String(frame.key.value ?? frame.key.name), name: statement.id.name,
            line: first + statement.loc.start.line - 2, end: first + statement.loc.end.line - 2,
            body: text.slice(statement.body.start - "function frame(){\n".length, statement.body.end - "function frame(){\n".length),
          });
        }
      }
    },
  }, { ...base });
  return { functions: found, scripted, texts };
}

/**
 * The properties the `onmade` scripts (`$ATрIeО`) write on their clip:
 * the names of `this.<name>` members, and the globals that hold the key of
 * a `this[<global>]` member, for the LoadMap sampler (load-map.ts). A
 * called member (`this.addChild(...)`) is a method, not state.
 */
export function onmadeReferences() {
  const properties = new Set<string>();
  const computed = new Set<string>();
  for (const entry of frameFunctions().filter(item => item.name === "$ATрIeО")) {
    const program = parse("function onmade()" + entry.body, { ecmaVersion: "latest" });
    ancestor(program, {
      MemberExpression(node, state, ancestors) {
        if (node.object.type !== "ThisExpression") return;
        const parent = ancestors[ancestors.length - 2];
        if (parent.type === "CallExpression" && parent.callee === node) return;
        if (!node.computed) properties.add(node.property.name);
        else if (node.property.type === "Identifier") computed.add(node.property.name);
      },
    }, { ...base });
  }
  return { properties: [...properties].sort(), computed: [...computed].sort() };
}

if (import.meta.main) {
  for (const entry of frameFunctions())
    console.log(entry.gun, entry.frame, entry.name, entry.line + "–" + entry.end, entry.body.replace(/\s+/g, " "));
}
