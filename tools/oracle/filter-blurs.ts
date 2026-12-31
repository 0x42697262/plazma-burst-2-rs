/**
 * Every blur the page can give the canvas's `filter`, read from the game's
 * scripts: the desktop app's drop shadow draws a deviation whose box blur
 * window reaches 255 (a deviation above 135.37, which Skia's
 * `FilterResult::Builder::blur` draws through a smaller copy of the image)
 * unblurred, and this shows the page never asks for one.
 *
 * The canvas gets a blur only from the CSS text of a `BlurFilter`
 * (`blur(${0.5*x}px)`, flash.js) or a `DropShadowFilter`
 * (`drop-shadow(x y r c)`), through `MovieClip.getMergedCSSFilter` and
 * `Graphics.setFilter`; `filters` arrays are copied or cloned
 * (`FilterBase.clone`), never changed in their values. So it lists:
 *
 * - each `new BlurFilter(...)` and `new DropShadowFilter(...)` of the
 *   scripts with the deviation it makes (the CSS value: half of a blur
 *   filter's `x`, a drop shadow's `r`), its argument evaluated where it is
 *   a number, a product, sum or negation of them, or a local whose every
 *   assignment in its function is one; `null` where it is anything else
 *   (a value a map, a trigger or the player could set);
 * - each other reference to the two classes (an alias would make a filter
 *   this list does not see);
 * - each string of the scripts and of `_strings.js` holding `blur(` or
 *   `drop-shadow(` outside the two classes' `toCSSFilter`.
 *
 *     node tools/oracle/filter-blurs.ts
 */
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { parse, type Node } from "acorn";
import { ancestor, base, full } from "acorn-walk";

/** The classes whose instances blur. */
export const BLURRING = ["BlurFilter", "DropShadowFilter"];

/** One construction of a blurring filter. */
export type Construction = { file: string; line: number; kind: string; deviation: number | null; source: string };

/** What the scripts hold of blurs. */
export type Blurs = { constructions: Construction[]; aliases: string[]; strings: string[] };

/** `BoxBlurWindow` of Skia's raster blur, `floor(σ·3·√(2π)/4 + 0.5)` at least 1, each step in single precision as Skia computes it. */
export function boxWindow(deviation: number) {
  const root = Math.fround(Math.sqrt(Math.fround(2 * Math.fround(Math.PI))));
  const tripled = Math.fround(Math.fround(deviation) * 3);
  const scaled = Math.fround(Math.fround(tripled * root) / 4);
  return Math.max(1, Math.floor(Math.fround(scaled + 0.5)));
}

/** The largest window the raster blur draws without rescaling the image. */
export const LARGEST_WINDOW = 254;

/** The scripts of the game: every `.js` of `game/scripts` but its libraries. */
function scriptFiles(root: string) {
  const found: string[] = [];
  const walk = (folder: string) => {
    for (const entry of readdirSync(folder, { withFileTypes: true })) {
      const path = join(folder, entry.name);
      if (entry.isDirectory() && entry.name !== "libs") walk(path);
      else if (entry.isFile() && entry.name.endsWith(".js")) found.push(path);
    }
  };
  walk(join(root, "scripts"));
  return found.sort();
}

type AnyNode = Node & Record<string, any>;

/** The value of `node`: a number, or a product, sum, difference, quotient or negation of values, or a local of `scope` whose every assignment is a value. */
function evaluate(node: AnyNode, scope: AnyNode): number | null {
  switch (node.type) {
    case "Literal":
      return typeof node.value === "number" ? node.value : null;
    case "UnaryExpression": {
      const value = evaluate(node.argument, scope);
      return node.operator === "-" && value !== null ? -value : null;
    }
    case "BinaryExpression": {
      const left = evaluate(node.left, scope);
      const right = evaluate(node.right, scope);
      if (left === null || right === null) return null;
      if (node.operator === "*") return left * right;
      if (node.operator === "+") return left + right;
      if (node.operator === "-") return left - right;
      if (node.operator === "/") return left / right;
      return null;
    }
    case "Identifier":
      return localValue(node.name, scope);
    default:
      return null;
  }
}

/** The largest value `name` takes in `scope` where each of its declarations and assignments there is a value and it is declared there; `null` otherwise. */
function localValue(name: string, scope: AnyNode): number | null {
  const values: (number | null)[] = [];
  let declared = false;
  full(scope, (node: AnyNode) => {
    if (node.type === "VariableDeclarator" && node.id.type === "Identifier" && node.id.name === name) {
      declared = true;
      values.push(node.init ? evaluate(node.init, scope) : null);
    } else if (node.type === "AssignmentExpression" && node.left.type === "Identifier" && node.left.name === name) {
      values.push(node.operator === "=" ? evaluate(node.right, scope) : null);
    } else if (node.type === "UpdateExpression" && node.argument.type === "Identifier" && node.argument.name === name) {
      values.push(null);
    }
  });
  if (!declared || values.length === 0 || values.some((value) => value === null)) return null;
  return Math.max(...(values as number[]));
}

/** Whether `ancestors` hold the `toCSSFilter` method of one of the blurring classes. */
function inBlurringMethod(ancestors: AnyNode[]) {
  const method = ancestors.findLast((node) => node.type === "MethodDefinition");
  const owner = ancestors.findLast((node) => node.type === "ClassDeclaration");
  return method?.key?.name === "toCSSFilter" && BLURRING.includes(owner?.id?.name);
}

/** What the game's scripts in `root` hold of blurs. */
export function blurs(root = "game"): Blurs {
  const constructions: Construction[] = [];
  const aliases: string[] = [];
  const strings: string[] = [];
  const isBlurText = (text: string) => /blur\(|drop-shadow\(/.test(text);
  for (const path of scriptFiles(root)) {
    const text = readFileSync(path, "utf8");
    const file = path.slice(root.length + 1);
    const tree = parse(text, { ecmaVersion: "latest", sourceType: "script", locations: true }) as AnyNode;
    ancestor(
      tree,
      {
        NewExpression(node: AnyNode, _state: unknown, ancestors: AnyNode[]) {
          if (node.callee.type !== "Identifier" || !BLURRING.includes(node.callee.name)) return;
          const scope = ancestors.findLast((parent) =>
            ["FunctionDeclaration", "FunctionExpression", "ArrowFunctionExpression"].includes(parent.type),
          ) ?? tree;
          const argument = node.callee.name === "BlurFilter" ? node.arguments[0] : node.arguments[2];
          const value = argument === undefined ? null : evaluate(argument, scope);
          const deviation = value === null ? null : node.callee.name === "BlurFilter" ? 0.5 * value : value;
          constructions.push({
            file,
            line: node.loc.start.line,
            kind: node.callee.name,
            deviation,
            source: text.slice(node.start, node.end),
          });
        },
        Identifier(node: AnyNode, _state: unknown, ancestors: AnyNode[]) {
          if (!BLURRING.includes(node.name)) return;
          const parent = ancestors.at(-2);
          const isConstructed = parent?.type === "NewExpression" && parent.callee === node;
          const isDeclared = parent?.type === "ClassDeclaration" && parent.id === node;
          if (!isConstructed && !isDeclared) aliases.push(file + ":" + node.loc.start.line);
        },
        Literal(node: AnyNode, _state: unknown, ancestors: AnyNode[]) {
          if (typeof node.value === "string" && isBlurText(node.value) && !inBlurringMethod(ancestors))
            strings.push(file + ":" + node.loc.start.line + " " + JSON.stringify(node.value));
        },
        TemplateElement(node: AnyNode, _state: unknown, ancestors: AnyNode[]) {
          if (isBlurText(node.value.cooked ?? "") && !inBlurringMethod(ancestors))
            strings.push(file + ":" + node.loc.start.line + " " + JSON.stringify(node.value.cooked));
        },
      },
      { ...base },
    );
  }
  const table = readFileSync(join(root, "_strings.js"), "utf8");
  for (const match of table.matchAll(/='((?:[^'\\]|\\.)*)'/g))
    if (isBlurText(match[1])) strings.push("_strings.js " + JSON.stringify(match[1].slice(0, 80)));
  return { constructions, aliases, strings };
}

if (import.meta.main) {
  const found = blurs();
  for (const entry of found.constructions)
    console.log(`${entry.file}:${entry.line} ${entry.kind} deviation ${entry.deviation} window ${entry.deviation === null ? "?" : boxWindow(entry.deviation)}: ${entry.source}`);
  console.log(JSON.stringify({ aliases: found.aliases, strings: found.strings }));
}
