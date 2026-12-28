/**
 * Measure how the pinned browser's canvas filters an image drawn a
 * fraction of a pixel off the pixel grid, as the page's sprite frames
 * are (a frame's source and its registration point are halved from the
 * sheets' scale 4, spritesheets.js:2586–2595): the sheet drawable the
 * browser makes (tools/oracle/sheet-drawable.ts) is drawn with
 * `drawImage(image, sx, sy, 700, 700, dx, dy, 700, 700)` into a canvas
 * of the game canvas's size, 1600 by 800, in the document, at each
 * offset of `OFFSETS`, and each canvas is written as
 * `fraction-<index>.png` in the output folder. The desktop app draws the
 * same with its drawable in `the_fractional_draws_match_the_browsers`.
 *
 *     PB2_CHROMIUM=<headless shell> node tools/oracle/fraction-draw.ts target/screens/sheets/decorations.png target/screens/fraction
 */
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { launch } from "#oracle/browser";

/** `[sx, sy, dx, dy]` of each drawing. */
export const OFFSETS = [
  [0.5, 0.5, 10.5, 20.5],
  [0.5, 0, 10.25, 20.75],
  [1, 0.5, 10.9, 20.1],
  [800.5, 800.5, 3.6, 7.3],
];
const SIZE = 700;

const [drawable, output] = process.argv.slice(2);
if (drawable === undefined || output === undefined) throw Error("Supply a drawable and an output folder");
mkdirSync(output, { recursive: true });

const browser = await launch(false, 0, true);
try {
  const page = await browser.newPage();
  const url = "data:image/png;base64," + readFileSync(drawable).toString("base64");
  for (const [index, offset] of OFFSETS.entries()) {
    const written = await page.evaluate(async ([source, [sx, sy, dx, dy], size]) => {
      const image = new Image();
      image.src = source;
      await image.decode();
      document.body.textContent = "";
      const canvas = document.createElement("canvas");
      canvas.width = 1600;
      canvas.height = 800;
      document.body.appendChild(canvas);
      const context = canvas.getContext("2d") as CanvasRenderingContext2D;
      context.drawImage(image, sx, sy, size, size, dx, dy, size, size);
      return canvas.toDataURL("image/png");
    }, [url, offset, SIZE] as const);
    writeFileSync(join(output, "fraction-" + index + ".png"), Buffer.from(written.slice(written.indexOf(",") + 1), "base64"));
  }
  console.log(JSON.stringify({ drawable, output, drawings: OFFSETS.length }));
} finally {
  await browser.close();
}
