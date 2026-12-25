import { parse } from "acorn";
import { ancestor, base } from "acorn-walk";
import { readFileSync, writeFileSync } from "node:fs";
import { gunClassNames, stringTable } from "#oracle/gun-scripts";
import { SCHEMA_VERSION, mappingPath, serializeModule } from "#mapping/mapping";

/**
 * The frame count of every sprite sheet part, read as the page reads it,
 * without running it. `$HHНTH1` (game/scripts/spritesheets.js) loads each
 * `flash_export/<name>.js` its `$1еOAHT` calls name: the text is split into
 * trimmed lines (`DisassembleStringTrimAndDo`, libs/tools.js:253–265), and
 * each line holding `frames:` adds one frame per entry of the JSON array
 * after it to the part named by the symbol before the first `.`, with `_`
 * read as a space and the name cut at ` instance ` (spritesheets.js:2542–2617).
 * A file loaded without the third argument adds only to parts
 * `SpriteSheets.recognized_parts` already lists (spritesheets.js:36–97, and
 * a part per gun class, 171–180). `$ТТMMHА` gives its part one frame per
 * image. `InstallFrameChangeLogic` sets a clip's `totalFrames` to the frame
 * count of its part (spritesheets.js:349).
 *
 * `SpriteSheets.$АllеIH` (spritesheets.js:103–180) names the part of each
 * resource; `AssembleEffectMovieClip` (441–545) reads it.
 *
 * `--write` regenerates crates/game/src/sprite_sheet/frames.rs; without it the
 * tool prints the parts.
 */
const SPRITESHEETS = "game/scripts/spritesheets.js";
const RUST_FILE = "crates/game/src/sprite_sheet/frames.rs";

type Load = { file: string; everything: boolean };
type Part = { name: string; frames: number; first: { file: string; line: number; symbol: string } | null };

function program() {
  return parse(readFileSync(SPRITESHEETS, "utf8"), { ecmaVersion: "latest", locations: true });
}

function isMember(node, object: string, property: string) {
  return node.type === "MemberExpression" && !node.computed && node.object.type === "Identifier"
    && node.object.name === object && node.property.name === property;
}

/** The parts `recognized_parts` lists before loading, in order. */
function listedParts(tree): string[] {
  const listed: string[] = [];
  ancestor(tree, {
    AssignmentExpression(node) {
      if (!isMember(node.left, "SpriteSheets", "recognized_parts") || node.right.type !== "ObjectExpression") return;
      for (const property of node.right.properties) listed.push(property.key.value ?? property.key.name);
    },
  }, { ...base });
  return listed;
}

/** `SpriteSheets.$АllеIH` as `init_class` fills it, with its lines. */
export function resourceParts(): { resource: string; part: string; line: number }[] {
  const table = stringTable();
  const found: { resource: string; part: string; line: number }[] = [];
  ancestor(program(), {
    AssignmentExpression(node) {
      const target = node.left;
      if (target.type !== "MemberExpression" || !target.computed || !isMember(target.object, "SpriteSheets", "$АllеIH")) return;
      if (target.property.type !== "Identifier" || node.right.type !== "Identifier") return;
      if (target.property.name === "$Т11АAO") return;
      const resource = table.get(target.property.name);
      const part = table.get(node.right.name);
      if (resource === undefined || part === undefined) throw Error("Unknown string at line " + node.loc.start.line);
      found.push({ resource, part, line: node.loc.start.line });
    },
  }, { ...base });
  const named = new Set(found.map(entry => entry.resource));
  for (const gun of gunClassNames())
    if (!named.has(gun)) {
      named.add(gun);
      found.push({ resource: gun, part: gun.split("_").join(" "), line: 0 });
    }
  return found;
}

/** The sheet loads `$HHНTH1` starts, in order, and the image parts of `$ТТMMHА`. */
function loads(tree) {
  const table = stringTable();
  const sheets: Load[] = [];
  const images: { part: string; count: number }[] = [];
  ancestor(tree, {
    CallExpression(node, _state, ancestors) {
      if (node.callee.type !== "Identifier") return;
      const inside = ancestors.some(parent => parent.type === "FunctionDeclaration" && parent.id?.name === "$HHНTH1");
      if (!inside) return;
      const argument = node.arguments[0];
      if (argument?.type !== "Identifier") return;
      if (node.callee.name === "$1еOAHT") {
        const file = table.get(argument.name);
        if (file === undefined) throw Error("Unknown sheet at line " + node.loc.start.line);
        const flag = node.arguments[2];
        sheets.push({ file, everything: flag?.type === "Literal" && flag.value === true });
      }
      if (node.callee.name === "$ТТMMHА") {
        const path = table.get(argument.name);
        if (path === undefined) throw Error("Unknown images at line " + node.loc.start.line);
        images.push({ part: path.split("/").pop(), count: node.arguments[1].value });
      }
    },
  }, { ...base });
  return { sheets, images };
}

/** The text of a sheet file as the page reads it (spritesheets.js:2526–2540). */
function sheetText(file: string) {
  const data = readFileSync("game/" + file + ".js", "utf8");
  if (data.charAt(0) === "(") return data;
  if (data.charAt(2) !== "(") throw Error("Unreadable sheet " + file);
  let text = "";
  for (let index = 2; index < data.length; index += 2) text += data[index];
  return text;
}

/** Every part with its frame count after loading, and the first symbol that adds to it. */
export function partFrames(): Part[] {
  const tree = program();
  const parts = new Map<string, Part>();
  const add = (name: string) => parts.set(name, { name, frames: 0, first: null });
  for (const name of listedParts(tree)) add(name);
  for (const gun of gunClassNames()) {
    const name = gun.split("_").join(" ");
    if (!parts.has(name)) add(name);
  }
  const { sheets, images } = loads(tree);
  for (const { file, everything } of sheets) {
    const lines = sheetText(file).split("\r").join("").split("\n");
    lines.forEach((raw, index) => {
      const line = raw.trim();
      if (!line.length || (line.charAt(0) === "/" && line.charAt(1) === "/")) return;
      let start = line.indexOf("frames:");
      if (start === -1) return;
      start += "frames:".length;
      const entries = JSON.parse(line.substring(start, line.indexOf("}", start)));
      const symbol = line.substring(0, line.indexOf("."));
      let name = symbol.split("_").join(" ");
      const cut = name.indexOf(" instance ");
      if (cut !== -1) name = name.substring(0, cut);
      if (!everything && !parts.has(name)) return;
      if (!parts.has(name)) add(name);
      const part = parts.get(name);
      part.frames += entries.length;
      part.first ??= { file: "game/" + file + ".js", line: index + 1, symbol };
    });
  }
  for (const { part, count } of images) {
    if (!parts.has(part)) add(part);
    const found = parts.get(part);
    found.frames = Math.max(found.frames, count);
  }
  return [...parts.values()].filter(part => part.frames > 0).sort((left, right) => left.name < right.name ? -1 : 1);
}

function number(value: number) {
  return Number.isInteger(value) ? value.toFixed(1) : String(value);
}

/** The Rust file `--write` writes. */
export function rustFile() {
  const parts = partFrames();
  const resources = resourceParts().filter(entry => entry.line > 0);
  const lines = [
    "//! The frame count of each sprite sheet part and the part of each",
    "//! resource, generated by `node tools/oracle/sprite-frames.ts --write`",
    "//! from the game's sprite sheets; do not edit. A clip's frame logic",
    "//! `InstallFrameChangeLogic` sets its `totalFrames` to the frame count of",
    "//! its part at each frame change, the first time as it is installed",
    "//! (`onFrameChanged`).",
    "",
    "/// Frames of each part `SpriteSheets.recognized_parts` holds after the",
    "/// sheets are loaded, by part name: one per entry of the `frames` arrays",
    "/// of its symbols, or one per image.",
  ];
  lines.push("pub(crate) const PART_FRAMES: [(&str, f64); " + parts.length + "] = [");
  for (const part of parts) lines.push("    (" + JSON.stringify(part.name) + ", " + number(part.frames) + "),");
  lines.push("];", "");
  lines.push(
    "/// The part of each resource `init_class` names,",
    "/// `SpriteSheets.symbol_frames`; a gun class it does not name has the",
    "/// part of its name with spaces for `_`.",
  );
  lines.push("pub(crate) const RESOURCE_PARTS: [(&str, &str); " + resources.length + "] = [");
  for (const entry of resources) lines.push("    (" + JSON.stringify(entry.resource) + ", " + JSON.stringify(entry.part) + "),");
  lines.push("];", "");
  return lines.join("\n");
}

/** The mapping of the Rust file to the original lines it is generated from, which `--write` writes. */
export function mappingFile() {
  const parts = partFrames();
  const resources = resourceParts().filter(entry => entry.line > 0);
  const citation = (description: string, file: string, lines: string) => ({ description, file, lines, note: "" });
  const partCitations = [citation("block in `$HHНTH1`", "game/scripts/spritesheets.js", "2542–2617")];
  for (const part of parts)
    if (part.first) partCitations.push(citation("frames of `" + part.first.symbol + "`", part.first.file, String(part.first.line)));
  const empty = { flash: [], incomplete: [], notes: [] };
  return serializeModule({
    schema_version: SCHEMA_VERSION,
    file: RUST_FILE,
    items: [
      { item: "", kind: "module", original: [], ...empty, notes: [MODULE_NOTE] },
      { item: "PART_FRAMES", kind: "const", original: partCitations, ...empty },
      {
        item: "RESOURCE_PARTS",
        kind: "const",
        original: [citation("block in `init_class`", "game/scripts/spritesheets.js", resources[0].line + "–" + resources[resources.length - 1].line)],
        ...empty,
      },
    ],
  });
}

/** Where the module's own doc used to point: the frame logic and its installation. */
const MODULE_NOTE = "The frame count is set at each frame change (game/scripts/spritesheets.js:349), the first time as the logic " +
  "is installed (`onFrameChanged`, game/scripts/flash.js:930–944).";

if (import.meta.main) {
  if (process.argv.includes("--write")) {
    writeFileSync(RUST_FILE, rustFile());
    writeFileSync(mappingPath(RUST_FILE), mappingFile());
  }
  else for (const part of partFrames()) console.log(part.frames, JSON.stringify(part.name), part.first ? part.first.file + ":" + part.first.line : "");
}
