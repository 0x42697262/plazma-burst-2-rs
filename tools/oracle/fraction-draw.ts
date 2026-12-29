/**
 * Measure how the pinned browser's canvas filters an image drawn a
 * fraction of a pixel off the pixel grid, as the page's sprite frames
 * are (a frame's source and its registration point are halved from the
 * sheets' scale 4, spritesheets.js:2586–2595): the sheet drawable the
 * browser makes (tools/oracle/sheet-drawable.ts), copied into a canvas as
 * the page's drawables are canvases, is drawn with
 * `drawImage(image, sx, sy, 700, 700, dx, dy, 700, 700)` into a canvas
 * of the game canvas's size, 1600 by 800, in the document, at each
 * offset of `OFFSETS`, and each canvas is written as
 * `fraction-<index>.png` in the output folder; then a square of 300 is
 * drawn under each transform of `TRANSFORMS` (`setTransform`, then
 * `drawImage(image, 200.5, 300.5, 300, 300, 10.25, 20.5, 300, 300)`), as
 * `transform-<index>.png`. The desktop app draws the same with its
 * drawable in `the_fractional_draws_match_the_browsers` and
 * `the_transformed_draws_match_the_browsers`.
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

/** `[a, b, c, d, e, f]` of each transformed drawing. */
export const TRANSFORMS = [
  [1.5, 0, 0, 1.5, 100.3, 50.6],
  [-1.5, 0, 0, 1.5, 700.3, 50.6],
  [0.8, 0, 0, 0.8, 100.7, 50.2],
  [2, 0, 0, 2, 20, 30],
  [0.5, 0, 0, 0.5, 30.4, 60.9],
  [0.866, 0.5, -0.5, 0.866, 400.2, 40.7],
  [1, 0, 0, 1.25, 50.5, 70.25],
  [1.996074, -0.125254, 0.125254, 1.996074, 100.3, 60.7],
  [-1.996074, 0.125254, 0.125254, 1.996074, 900.3, 60.7],
];
const SQUARE = [200.5, 300.5, 300, 300, 10.25, 20.5, 300, 300];

const [drawable, output] = process.argv.slice(2);
if (drawable === undefined || output === undefined) throw Error("Supply a drawable and an output folder");
mkdirSync(output, { recursive: true });

const browser = await launch(false, 0, true);
try {
  const page = await browser.newPage();
  const url = "data:image/png;base64," + readFileSync(drawable).toString("base64");
  for (const [index, offset] of OFFSETS.entries()) {
    const written = await page.evaluate(async ([source, [sx, sy, dx, dy], size]) => {
      const picture = new Image();
      picture.src = source;
      await picture.decode();
      const image = document.createElement("canvas");
      image.width = picture.width;
      image.height = picture.height;
      (image.getContext("2d") as CanvasRenderingContext2D).drawImage(picture, 0, 0);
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
  for (const [index, transform] of TRANSFORMS.entries()) {
    const written = await page.evaluate(async ([source, matrix, square]) => {
      const picture = new Image();
      picture.src = source;
      await picture.decode();
      const image = document.createElement("canvas");
      image.width = picture.width;
      image.height = picture.height;
      (image.getContext("2d") as CanvasRenderingContext2D).drawImage(picture, 0, 0);
      document.body.textContent = "";
      const canvas = document.createElement("canvas");
      canvas.width = 1600;
      canvas.height = 800;
      document.body.appendChild(canvas);
      const context = canvas.getContext("2d") as CanvasRenderingContext2D;
      const [a, b, c, d, e, f] = matrix;
      context.setTransform(a, b, c, d, e, f);
      const [sx, sy, sw, sh, dx, dy, dw, dh] = square;
      context.drawImage(image, sx, sy, sw, sh, dx, dy, dw, dh);
      return canvas.toDataURL("image/png");
    }, [url, transform, SQUARE] as const);
    writeFileSync(join(output, "transform-" + index + ".png"), Buffer.from(written.slice(written.indexOf(",") + 1), "base64"));
  }
  console.log(JSON.stringify({ drawable, output, drawings: OFFSETS.length + TRANSFORMS.length }));
} finally {
  await browser.close();
}
