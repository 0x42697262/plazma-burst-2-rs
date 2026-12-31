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
 * kind of character, the texts of `IGNORABLE_TEXTS`, and in the fonts of
 * `RIGHT_TO_LEFT_FONTS` the texts of `RIGHT_TO_LEFT_TEXTS`.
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

/**
 * Names and chat lines with the characters the canvas's text preparation
 * and `HarfBuzz` treat apart, measured in every font: zero width joiners
 * and non-joiners between a kerned pair, a zero width space, a soft
 * hyphen, a byte order mark, marks of direction, a word joiner, a
 * combining grapheme joiner, bidi isolates and a line tabulation.
 */
export const IGNORABLE_TEXTS = [
  "A\u200dV To", "A\u200cV To", "A\u200bV To", "A\u2060V Ob\u00adserver", "\ufeffProxy\u200e \u200fWyvern",
  "Sni\u034fper \u2066Lily\u2069", "Ob\u000bserver", "f\u200di f\u200ci fi", "chat\u200d: hi\u200b!",
];

/** The fonts that hold Arabic letters, where right to left text is measured. */
export const RIGHT_TO_LEFT_FONTS = ["30px Roboto", "33px DejaVuSansMono"];

/**
 * Right to left text: words of Arabic letters that join only to the
 * right (no joining form applies) and words whose letters join, with zero
 * width joiners and non-joiners, in right to left runs among left to
 * right text, with brackets the runs mirror, European and Arabic-Indic
 * digits and a right to left override.
 */
export const RIGHT_TO_LEFT_TEXTS = [
  "دار", "Ali (ورد) 12", "رز 123 [دار]!", "AV ورد To ١٢٣", "Proxy: دار زر (ok)", "«ورد» <زر>", "\u202eAV To\u202c ok",
  "مرحبا سلام", "Ali علي محمد (لا)", "chat: مرحبا علي!", "ب\u200cب ب\u200dا بب",
];

const [output] = process.argv.slice(2);
if (output === undefined) throw Error("Supply an output file");

const faces = FACES.map(({ family, file }) => ({ family, data: readFileSync(join("game/fonts", file)).toString("base64") }));

const browser = await launch(false, 0, true);
try {
  const page = await browser.newPage();
  const measures = await page.evaluate(
    async ([loaded, fonts, aligns, texts, extraFonts, extraTexts]) => {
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
      const pairs = [
        ...fonts.flatMap((font) => texts.map((text) => [font, text])),
        ...extraFonts.flatMap((font) => extraTexts.map((text) => [font, text])),
      ];
      for (const [font, text] of pairs)
        for (const align of aligns) {
            context.font = font;
            context.textAlign = align as CanvasTextAlign;
            const measured = context.measureText(text);
            rows.push([font, align, text, hex(measured.width), hex(measured.actualBoundingBoxLeft),
              hex(measured.actualBoundingBoxRight), hex(measured.actualBoundingBoxAscent), hex(measured.actualBoundingBoxDescent)]);
          }
      return rows;
    },
    [faces, FONTS, ALIGNS, [...TEXTS, ...IGNORABLE_TEXTS], RIGHT_TO_LEFT_FONTS, RIGHT_TO_LEFT_TEXTS] as const,
  );
  writeFileSync(output, JSON.stringify(measures) + "\n");
} finally {
  await browser.close();
}
