/**
 * Measures texts in the pinned browser as the page's canvas measures
 * them (`measureText`, which the page's `writeText` reads into a
 * graphics' bounds, flash.js:3190–3240), for `pb2_text` to compare with:
 * each text of `TEXTS` in each font of `FONTS` and each alignment of
 * `ALIGNS`, its width and its four `actualBoundingBox` fields, written as
 * `measures.json` (an array of `[font, align, text, width, left, right,
 * ascent, descent]`, the numbers as the hex of their bits).
 *
 * The fonts are the game's `fonts/`, loaded as web fonts (`FontFace`), as
 * the page's `@font-face` rules load them. The texts hold the HUD's team
 * captions (screens/GameScene.js:1114, HUD.js:793–808: a team's short
 * name and `:` in `27px EuropeExt`, right aligned), and texts of every
 * kind of character.
 *
 *     PB2_CHROMIUM=<headless shell> node tools/oracle/text-measure.ts <output.json>
 */
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { launch } from "#oracle/browser";

/** The fonts of the page and its files. */
const FACES = [
  { family: "EuropeExt", file: "EuropeExtNonBold.otf" },
  { family: "DejaVuSansMono", file: "DejaVuSansMono.ttf" },
  { family: "Roboto", file: "Roboto.ttf" },
];

/** The canvas fonts measured: the HUD's buttons and captions at the text quality scale 3, and others. */
export const FONTS = ["27px EuropeExt", "36px EuropeExt", "30px EuropeExt", "12px EuropeExt", "33px DejaVuSansMono", "30px Roboto"];

/** The alignments measured. */
export const ALIGNS = ["left", "center", "right"];

/** The texts measured. */
export const TEXTS = [
  "Alpha:", "Beta:", "Gamma:", "Delta:", "Zeta:", "Lambda:", "Sigma:", "Omega:",
  "Counter-Terrorists:", "Terrorists:", "Usurpation:", "Civil Security:", "Red Team:", "Blue Team:",
  "Green Team:", "White Team:", "Black Team:", "Spectator:", "Pending...:", "Team 18:",
  "0", "1", "12", "Observer", "AV To Te", "Wyvern Lily", "Sphinx @ 0&Q quartz", "  spaced  out  ", "", " ", "   ",
];

const [output] = process.argv.slice(2);
if (output === undefined) throw Error("Supply an output file");

const faces = FACES.map(({ family, file }) => ({ family, data: readFileSync(join("game/fonts", file)).toString("base64") }));

const browser = await launch(false, 0, true);
try {
  const page = await browser.newPage();
  const measures = await page.evaluate(
    async ([loaded, fonts, aligns, texts]) => {
      for (const { family, data } of loaded) {
        const bytes = Uint8Array.from(atob(data), (character) => character.charCodeAt(0));
        const face = new FontFace(family, bytes.buffer);
        await face.load();
        document.fonts.add(face);
      }
      const hex = (number: number) => {
        const view = new DataView(new ArrayBuffer(8));
        view.setFloat64(0, number);
        let text = "";
        for (let index = 0; index < 8; index++) text += view.getUint8(index).toString(16).padStart(2, "0");
        return text;
      };
      const context = document.createElement("canvas").getContext("2d") as CanvasRenderingContext2D;
      const rows: string[][] = [];
      for (const font of fonts)
        for (const align of aligns)
          for (const text of texts) {
            context.font = font;
            context.textAlign = align as CanvasTextAlign;
            const measured = context.measureText(text);
            rows.push([font, align, text, hex(measured.width), hex(measured.actualBoundingBoxLeft),
              hex(measured.actualBoundingBoxRight), hex(measured.actualBoundingBoxAscent), hex(measured.actualBoundingBoxDescent)]);
          }
      return rows;
    },
    [faces, FONTS, ALIGNS, TEXTS] as const,
  );
  writeFileSync(output, JSON.stringify(measures) + "\n");
} finally {
  await browser.close();
}
