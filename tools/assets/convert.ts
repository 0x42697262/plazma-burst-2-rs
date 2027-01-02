import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import manifest from "#manifest" with { type: "json" };

/**
 * Builds `assets/` from the pinned game's `game/flash_export`, so the
 * desktop, web and mobile apps need no download:
 *
 * - every media file (the sprite sheets' pictures, `images/`, `sky/`,
 *   `sounds/`, `menu_reference.jpg`) is copied as it is;
 * - each sprite sheet script `<sheet>.js` becomes `sheets/<sheet>.json`: the
 *   sheet's picture and, per symbol in declaration order, its frames
 *   `[left, top, width, height, rotation, registration x, registration y]`
 *   as the page reads them and the line that declares it;
 * - the page's fonts (`game/fonts`, which its `@font-face` rules load:
 *   `EuropeExt`, `DejaVuSansMono`, `Roboto`) are copied into `fonts/`;
 * - no script and no page (`.js`, `.html`) is copied;
 * - `manifest.json` lists every file with its SHA-256 and the game build;
 * - `fallback-fonts/` is not the game's: the system fonts the pinned
 *   browser falls back to for characters the page's fonts lack, added by
 *   hand with their license (`fallback-fonts/README.md`); it is kept as it
 *   is and not checked.
 *
 * Deterministic: the same game gives the same bytes. Usage:
 * `node tools/assets/convert.ts` checks `assets/` against `game/` (it says
 * so and passes when `game/` is missing); `--write` rewrites `assets/`.
 */
export const SOURCE = "game/flash_export";
export const ASSETS = "assets";
export const FONTS = "game/fonts";
export const BITMAP_OVERRIDES = "game/bitmap_overrides";
const FONTS_FOLDER = "fonts";
const BITMAP_OVERRIDES_FOLDER = "bitmap_overrides";
const SHEETS = "sheets";
const MANIFEST = "manifest.json";
/** The folder of `assets/` added by hand, kept and not checked. */
export const KEPT = "fallback-fonts";
const LEFT_OUT = /\.(?:js|html)$/u;
const DECLARATION = "._SpriteSheet = new SpriteSheet({images: [\"";
const FRAMES = "\"], frames: ";
const END = "});";
export const SCHEMA_VERSION = 1;

export interface Sheet {
  schema_version: number;
  image: string;
  parts: { symbol: string; line: number; frames: number[][] }[];
}

/**
 * The text of a sheet script as the page reads it: a file whose third
 * character opens the script holds it in every second character.
 */
export function sheetText(data: string) {
  if (data.charAt(0) === "(") return data;
  if (data.charAt(2) !== "(") throw Error("Unreadable sheet script");
  let text = "";
  for (let index = 2; index < data.length; index += 2) text += data[index];
  return text;
}

/** The sheet data of a sheet script, in declaration order. */
export function sheetData(script: string): Sheet {
  let image = "";
  const parts: Sheet["parts"] = [];
  sheetText(script).split("\r").join("").split("\n").forEach((raw, index) => {
    const line = raw.trim();
    const at = line.indexOf(DECLARATION);
    if (at <= 0) return;
    const symbol = line.slice(0, at);
    const body = line.slice(at + DECLARATION.length);
    const split = body.indexOf(FRAMES);
    if (split < 0 || !body.endsWith(END)) throw Error("Unreadable declaration of " + symbol);
    const declared = body.slice(0, split);
    if (image && declared !== image) throw Error("Two pictures in one sheet: " + image + ", " + declared);
    image = declared;
    const frames: number[][] = JSON.parse(body.slice(split + FRAMES.length, body.length - END.length));
    parts.push({ symbol, line: index + 1, frames });
  });
  if (!parts.length) throw Error("No sprite sheet declaration");
  return { schema_version: SCHEMA_VERSION, image, parts };
}

/** The sheet data written one symbol per line, so a change shows as a line. */
export function serializeSheet(sheet: Sheet) {
  const parts = sheet.parts.map((part) => "    " + JSON.stringify(part));
  return "{\n  \"schema_version\": " + sheet.schema_version + ",\n  \"image\": " + JSON.stringify(sheet.image) +
    ",\n  \"parts\": [\n" + parts.join(",\n") + "\n  ]\n}\n";
}

function filesUnder(root: string): string[] {
  const files: string[] = [];
  for (const entry of readdirSync(root, { withFileTypes: true })) {
    const path = join(root, entry.name);
    if (entry.isDirectory()) files.push(...filesUnder(path));
    else files.push(path);
  }
  return files.sort();
}

/** Every file of `assets/` with its bytes, from the game's `flash_export`. */
export function assetFiles(source = SOURCE, fonts = FONTS, bitmapOverrides = BITMAP_OVERRIDES) {
  const files = new Map<string, Buffer>();
  for (const path of filesUnder(fonts)) files.set(join(FONTS_FOLDER, relative(fonts, path)), readFileSync(path));
  if (existsSync(bitmapOverrides)) {
    for (const path of filesUnder(bitmapOverrides)) {
      if (LEFT_OUT.test(path)) continue;
      files.set(join(BITMAP_OVERRIDES_FOLDER, relative(bitmapOverrides, path)), readFileSync(path));
    }
  }
  for (const path of filesUnder(source)) {
    const name = relative(source, path);
    if (name.endsWith(".js") && !name.includes("/") && name !== "just_sounds_and_bitmaps.js") {
      const sheet = name.replace(/\.js$/u, "");
      files.set(join(SHEETS, sheet + ".json"), Buffer.from(serializeSheet(sheetData(readFileSync(path, "utf8")))));
      continue;
    }
    if (LEFT_OUT.test(name)) continue;
    files.set(name, readFileSync(path));
  }
  const listed: Record<string, string> = {};
  for (const name of [...files.keys()].sort()) listed[name] = createHash("sha256").update(files.get(name) ?? "").digest("hex");
  const text = JSON.stringify({ schema_version: SCHEMA_VERSION, build: manifest.build, source: SOURCE, files: listed }, null, 2) + "\n";
  files.set(MANIFEST, Buffer.from(text));
  return files;
}

/** Differences between `assets/` and the files it should hold. */
export function differences(files: Map<string, Buffer>, root = ASSETS) {
  const found: string[] = [];
  const present = existsSync(root) ? filesUnder(root).map((path) => relative(root, path)) : [];
  for (const name of present) if (!files.has(name) && !name.startsWith(KEPT + "/")) found.push("extra " + name);
  for (const [name, bytes] of files) {
    const path = join(root, name);
    if (!existsSync(path)) found.push("missing " + name);
    else if (!readFileSync(path).equals(bytes)) found.push("changed " + name);
  }
  return found;
}

if (import.meta.main) {
  if (!existsSync(SOURCE)) {
    console.error("assets: " + SOURCE + " is missing (sh tools/setup.sh); assets/ is not checked");
    process.exit(0);
  }
  const files = assetFiles();
  if (process.argv.includes("--write")) {
    if (existsSync(ASSETS))
      for (const entry of readdirSync(ASSETS)) if (entry !== KEPT) rmSync(join(ASSETS, entry), { recursive: true, force: true });
    for (const [name, bytes] of files) {
      mkdirSync(dirname(join(ASSETS, name)), { recursive: true });
      writeFileSync(join(ASSETS, name), bytes);
    }
    console.error("assets: wrote " + files.size + " files");
  } else {
    const found = differences(files);
    for (const line of found) console.error(line);
    if (found.length) {
      console.error("assets/ is out of date: run node tools/assets/convert.ts --write");
      process.exit(1);
    }
    console.error("assets: " + files.size + " files match " + SOURCE);
  }
}
