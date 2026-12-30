/**
 * Draws text fields in the pinned browser as the page draws a
 * character's name label (HUD.CreateGUI, screens/HUD.js:401–407: a
 * `TextField` of `30px EuropeExt` centered, scaled to a third, with the
 * filters `DropShadowFilter(0, 0, 3, '#0000007f')` and
 * `DropShadowFilter(1.5, 1.5, 0, '#000000')`; its `UpdateGraphics` and
 * the precached `Graphics` of flash.js:1838–2260 and 2600–3290), for the
 * desktop app's text drawing to compare with:
 *
 * - `metrics.json`: `measureText` of each text of `TEXTS` (width and
 *   `actualBoundingBox*`, centered);
 * - `plain-<index>.png`: the field's precached canvas without filters
 *   (the canvas of its floored and ceiled bounds, the text at the moved
 *   origin), in the color of `COLORS`;
 * - `label-<index>.png`: the same with the label's two drop shadows, the
 *   canvas widened by their outline of 4.5 on each side;
 * - `blur-<index>.png` and `offset-<index>.png`: the same canvas through
 *   the first shadow alone, then the second alone.
 *
 * - `case-<index>.png` and `cases.json`: each field of `CASES` (a font of
 *   the page, a size, a text, a color and a chain of drop shadows, given
 *   as `DropShadowFilter.toString` writes them, flash.js:505), drawn the
 *   same way, with its `measureText` in `cases.json`: the small blurs
 *   (deviations under 2), the two TrueType fonts and the sizes the
 *   decorations' text frames (spritesheets.js:1031–1060) and the HUD use,
 *   and the hex colors with alpha the HUD gives its texts, short forms,
 *   black and a text that is no color.
 *
 * The fonts are the game's `fonts/`, loaded as web fonts (`FontFace`), as
 * the page's `@font-face` rules load them.
 *
 *     PB2_CHROMIUM=<headless shell> node tools/oracle/text-draw.ts target/screens/text
 */
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { launch } from "#oracle/browser";

/** The texts drawn. */
export const TEXTS = ["Observer", "Proxy", "AV To Te", "Wyvern Lily", "Ok"];
/** The color each text is drawn in (the label colors of spawn.rs). */
export const COLORS = ["#AAFFAA", "#FFFF22", "#FF8888", "#ffffff", "#AAFFAA"];
/** The label's filters as `getMergedCSSFilter` writes them, and their outline. */
export const FILTER = "drop-shadow(0px 0px 3px #0000007f) drop-shadow(1.5px 1.5px 0px #000000)";
export const OUTLINE = 4.5;
/** Each of the label's shadows alone. */
export const SINGLE_FILTERS = ["drop-shadow(0px 0px 3px #0000007f)", "drop-shadow(1.5px 1.5px 0px #000000)"];

/** A drop shadow: its offset, blur and `#RRGGBBAA` color. */
export type CaseShadow = [number, number, number, string];
/** A field of `CASES`. */
export type Case = {
  family: string;
  file: string;
  size: number;
  text: string;
  color: string;
  shadows: CaseShadow[];
  /** `ctx.letterSpacing` in pixels where not 0 (`writeText`, flash.js:3205). */
  letterSpacing?: number;
};

const LABEL_FONT = { family: "EuropeExt", file: "EuropeExtNonBold.otf" };
const MONO_FONT = { family: "DejaVuSansMono", file: "DejaVuSansMono.ttf" };
const ROBOTO_FONT = { family: "Roboto", file: "Roboto.ttf" };
const BLACK = "#000000ff";
/** The fields compared beyond the labels. */
export const CASES: Case[] = [
  { ...LABEL_FONT, size: 30, text: "Observer", color: "#ffffff", shadows: [[0, 0, 0.5, BLACK]] },
  { ...LABEL_FONT, size: 30, text: "Observer", color: "#ffffff", shadows: [[0, 0, 1, BLACK]] },
  { ...LABEL_FONT, size: 30, text: "Wyvern Lily", color: "#ffff22", shadows: [[0, 0, 1.5, BLACK]] },
  { ...LABEL_FONT, size: 30, text: "Proxy", color: "#aaffaa", shadows: [[0, 0, 1.9, "#0000007f"]] },
  {
    ...LABEL_FONT,
    size: 30,
    text: "AV To Te",
    color: "#ff8888",
    shadows: [
      [0, 0, 1, "#0000007f"],
      [1.5, 1.5, 0, BLACK],
    ],
  },
  { ...LABEL_FONT, size: 33, text: "Sector 7: the gate", color: "#ffffff", shadows: [] },
  { ...LABEL_FONT, size: 24, text: "Health 100%", color: "#ffffff", shadows: [] },
  { ...MONO_FONT, size: 33, text: "Sphinx @ 0&Q quartz", color: "#ffffff", shadows: [] },
  { ...MONO_FONT, size: 30, text: "Observer", color: "#aaffaa", shadows: [[0, 0, 3, "#0000007f"]] },
  { ...MONO_FONT, size: 21, text: "gold: 1,234 (ok)", color: "#ffffff", shadows: [] },
  { ...MONO_FONT, size: 36, text: "%$#@ WM bdpq", color: "#eef9ff", shadows: [] },
  { ...ROBOTO_FONT, size: 33, text: "Sphinx @ 0&Q quartz", color: "#ffffff", shadows: [] },
  { ...ROBOTO_FONT, size: 33, text: "AV To Te ffi", color: "#ffff22", shadows: [] },
  { ...ROBOTO_FONT, size: 30, text: "Observer", color: "#aaffaa", shadows: [[1.5, 1.5, 0, BLACK]] },
  { ...LABEL_FONT, size: 27, text: "Press Esc to close", color: "#EEF9FF7F", shadows: [] },
  { ...LABEL_FONT, size: 24, text: "Respawn", color: "#ffffff66", shadows: [[0, 0, 3, "#0000007f"]] },
  { ...MONO_FONT, size: 21, text: "short #fa0", color: "#fa0", shadows: [] },
  { ...MONO_FONT, size: 21, text: "short #0f08", color: "#0f08", shadows: [] },
  { ...LABEL_FONT, size: 30, text: "Black", color: "#000000", shadows: [] },
  { ...LABEL_FONT, size: 30, text: "Not a color", color: "#12345", shadows: [] },
  { ...LABEL_FONT, size: 27, text: "Health", color: "#FF0000", shadows: [], letterSpacing: 3 },
  { ...LABEL_FONT, size: 24, text: "100", color: "#FF0000", shadows: [], letterSpacing: 3 },
  { ...LABEL_FONT, size: 27, text: "Energy AV To", color: "#99CAFF", shadows: [], letterSpacing: 3 },
  { ...ROBOTO_FONT, size: 33, text: "ffi spaced", color: "#ffffff", shadows: [], letterSpacing: 3 },
  { ...MONO_FONT, size: 21, text: "Menu", color: "#FFFFFF99", shadows: [], letterSpacing: 1 },
  { ...LABEL_FONT, size: 24, text: "Wide", color: "#ffffff", shadows: [[0, 0, 3, "#0000007f"]], letterSpacing: 2.5 },
];

const [output] = process.argv.slice(2);
if (output === undefined) throw Error("Supply an output folder");
mkdirSync(output, { recursive: true });

const font = readFileSync("game/fonts/EuropeExtNonBold.otf").toString("base64");
const fonts = [LABEL_FONT, MONO_FONT, ROBOTO_FONT].map(({ family, file }) => ({
  family,
  data: readFileSync(join("game/fonts", file)).toString("base64"),
}));
const save = (name: string, written: string) =>
  writeFileSync(join(output, name), Buffer.from(written.slice(written.indexOf(",") + 1), "base64"));

const browser = await launch(false, 0, true);
try {
  const page = await browser.newPage();
  const result = await page.evaluate(
    async ([data, texts, colors, filter, outline, singles]) => {
      const bytes = Uint8Array.from(atob(data), (character) => character.charCodeAt(0));
      const face = new FontFace("EuropeExt", bytes.buffer);
      await face.load();
      document.fonts.add(face);
      const measuring = (document.createElement("canvas").getContext("2d") as CanvasRenderingContext2D);
      const metrics: number[][] = [];
      const drawn: { name: string; data: string }[] = [];
      texts.forEach((text, index) => {
        measuring.font = "30px EuropeExt";
        measuring.textAlign = "center";
        const measured = measuring.measureText(text);
        metrics.push([
          measured.width,
          measured.actualBoundingBoxLeft,
          measured.actualBoundingBoxRight,
          measured.actualBoundingBoxAscent,
          measured.actualBoundingBoxDescent,
        ]);
        const kinds: [string, number, string][] = [
          ["plain", 0, "none"],
          ["label", outline, filter],
          ["blur", outline, singles[0]],
          ["offset", outline, singles[1]],
        ];
        for (const [kind, extension, chosen] of kinds) {
          let x1 = Math.min(0, -measured.actualBoundingBoxLeft);
          let y1 = Math.min(0, -measured.actualBoundingBoxAscent);
          let x2 = Math.max(0, measured.actualBoundingBoxRight);
          let y2 = Math.max(0, measured.actualBoundingBoxDescent);
          x1 = Math.floor(x1);
          y1 = Math.floor(y1);
          x2 = Math.ceil(x2);
          y2 = Math.ceil(y2);
          const canvas = document.createElement("canvas");
          canvas.width = Math.max(1, x2 - x1 + extension * 2);
          canvas.height = Math.max(1, y2 - y1 + extension * 2);
          const context = canvas.getContext("2d") as CanvasRenderingContext2D;
          context.clearRect(0, 0, canvas.width, canvas.height);
          context.save();
          context.translate(-x1 + extension, -y1 + extension);
          if (chosen !== "none") context.filter = chosen;
          context.save();
          context.font = "30px EuropeExt";
          context.textAlign = "center";
          context.fillStyle = colors[index];
          context.fillText(text, 0, 0);
          context.restore();
          context.restore();
          drawn.push({ name: kind + "-" + index + ".png", data: canvas.toDataURL("image/png") });
        }
      });
      return { metrics, drawn };
    },
    [font, TEXTS, COLORS, FILTER, OUTLINE, SINGLE_FILTERS] as const,
  );
  for (const { name, data } of result.drawn) save(name, data);
  writeFileSync(join(output, "metrics.json"), JSON.stringify(result.metrics) + "\n");
  const cases = await page.evaluate(
    async ([faces, chosen]) => {
      for (const { family, data } of faces) {
        const bytes = Uint8Array.from(atob(data), (character) => character.charCodeAt(0));
        const face = new FontFace(family, bytes.buffer);
        await face.load();
        document.fonts.add(face);
      }
      return chosen.map((field) => {
        const font = field.size + "px " + field.family;
        const measuring = document.createElement("canvas").getContext("2d") as CanvasRenderingContext2D;
        measuring.font = font;
        measuring.textAlign = "center";
        if (field.letterSpacing) measuring.letterSpacing = field.letterSpacing + "px";
        const measured = measuring.measureText(field.text);
        let extension = 0;
        for (const [x, y, blur] of field.shadows) extension += Math.max(Math.abs(x), Math.abs(y)) + blur;
        const filter = field.shadows
          .map(([x, y, blur, color]) => `drop-shadow(${x}px ${y}px ${blur}px ${color})`)
          .join(" ");
        const x1 = Math.floor(Math.min(0, -measured.actualBoundingBoxLeft));
        const y1 = Math.floor(Math.min(0, -measured.actualBoundingBoxAscent));
        const x2 = Math.ceil(Math.max(0, measured.actualBoundingBoxRight));
        const y2 = Math.ceil(Math.max(0, measured.actualBoundingBoxDescent));
        const canvas = document.createElement("canvas");
        canvas.width = Math.max(1, x2 - x1 + extension * 2);
        canvas.height = Math.max(1, y2 - y1 + extension * 2);
        const context = canvas.getContext("2d") as CanvasRenderingContext2D;
        context.save();
        context.translate(-x1 + extension, -y1 + extension);
        if (filter !== "") context.filter = filter;
        context.save();
        context.font = font;
        context.textAlign = "center";
        context.fillStyle = field.color;
        if (field.letterSpacing) context.letterSpacing = field.letterSpacing + "px";
        context.fillText(field.text, 0, 0);
        context.restore();
        context.restore();
        return {
          ...field,
          metrics: [
            measured.width,
            measured.actualBoundingBoxLeft,
            measured.actualBoundingBoxRight,
            measured.actualBoundingBoxAscent,
            measured.actualBoundingBoxDescent,
          ],
          data: canvas.toDataURL("image/png"),
        };
      });
    },
    [fonts, CASES] as const,
  );
  cases.forEach(({ data }, index) => save("case-" + index + ".png", data));
  writeFileSync(
    join(output, "cases.json"),
    JSON.stringify(cases.map(({ data: _, ...field }) => field), null, 1) + "\n",
  );
  console.log(JSON.stringify({ output, drawings: result.drawn.length, cases: cases.length }));
} finally {
  await browser.close();
}
