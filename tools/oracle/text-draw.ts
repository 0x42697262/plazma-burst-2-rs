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
 * The font is the game's `fonts/EuropeExtNonBold.otf`, loaded as a web
 * font (`FontFace`), as the page's `@font-face` loads it.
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

const [output] = process.argv.slice(2);
if (output === undefined) throw Error("Supply an output folder");
mkdirSync(output, { recursive: true });

const font = readFileSync("game/fonts/EuropeExtNonBold.otf").toString("base64");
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
  console.log(JSON.stringify({ output, drawings: result.drawn.length }));
} finally {
  await browser.close();
}
