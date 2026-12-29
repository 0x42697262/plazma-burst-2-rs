/**
 * Write the drawable the pinned browser makes of a sprite sheet's picture
 * as the page makes it (spritesheets.js:2285–2298, 2401–2407: the picture,
 * made at scale 4, drawn with `drawImage(image, 0, 0, width, height)` into
 * a canvas of `round(width * 2 / 4)` by `round(height * 2 / 4)`, the
 * sheets' resolution 2 of the default sprite details), as a PNG under the
 * output folder with the picture's name. The desktop app's drawable of the
 * same picture (apps/desktop/src/desktop/game/display/sheets) is compared
 * with it by `the_sheet_drawables_match_the_browsers`.
 *
 *     PB2_CHROMIUM=<headless shell> node tools/oracle/sheet-drawable.ts <output folder> assets/decorations.png …
 */
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";
import { launch } from "#oracle/browser";

const [output, ...files] = process.argv.slice(2);
if (output === undefined || files.length === 0) throw Error("Supply an output folder and sheet pictures");
mkdirSync(output, { recursive: true });

const SHEET_SCALE = 4;
const RESOLUTION = 2;

const browser = await launch(false, 0, true);
try {
  const page = await browser.newPage();
  for (const file of files) {
    const url = "data:image/png;base64," + readFileSync(file).toString("base64");
    const drawn = await page.evaluate(async ([source, ratio]) => {
      const image = new Image();
      image.src = source;
      await image.decode();
      const drawable = document.createElement("canvas");
      drawable.width = Math.round(image.width * ratio);
      drawable.height = Math.round(image.height * ratio);
      const context = drawable.getContext("2d") as CanvasRenderingContext2D;
      context.drawImage(image, 0, 0, drawable.width, drawable.height);
      return { width: drawable.width, height: drawable.height, url: drawable.toDataURL("image/png") };
    }, [url, RESOLUTION / SHEET_SCALE] as const);
    const target = join(output, basename(file));
    writeFileSync(target, Buffer.from(drawn.url.slice(drawn.url.indexOf(",") + 1), "base64"));
    console.log(JSON.stringify({ file, width: drawn.width, height: drawn.height, written: target }));
  }
} finally {
  await browser.close();
}
