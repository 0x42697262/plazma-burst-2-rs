/**
 * Show a game canvas the desktop app drew (`app-canvas.png`, 1600 by 800
 * at the render resolution 2, written by its screenshot tests) the way
 * the page shows its own (main.js:859–883: a canvas of that size, scaled
 * by `transform: scale(0.5)` from its top left corner, its left and top
 * placing it in the middle of the 800 by 600 window), and write the
 * pinned browser's screenshot of the window as `canvas-scaled.png` beside
 * it. The app's own window (`app.png`) against it measures how the two
 * shrink the canvas, apart from what was drawn into it.
 *
 *     PB2_CHROMIUM=<headless shell> node tools/oracle/canvas-scale.ts target/screens/decorations
 */
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { launch } from "#oracle/browser";

const [folder] = process.argv.slice(2);
if (folder === undefined) throw Error("Supply the folder of app-canvas.png");

const WINDOW = { width: 800, height: 600 };
const CANVAS = { width: 1600, height: 800 };
const SCALE = Math.min(WINDOW.width / CANVAS.width, WINDOW.height / CANVAS.height);
const LEFT = WINDOW.width / 2 - (CANVAS.width * SCALE) / 2;
const TOP = WINDOW.height / 2 - (CANVAS.height * SCALE) / 2;

const browser = await launch(false, 0, true);
try {
  const context = await browser.newContext({ viewport: WINDOW });
  const page = await context.newPage();
  await page.setContent("<html><body style=\"margin:0;background:#000\"></body></html>");
  const url = "data:image/png;base64," + readFileSync(join(folder, "app-canvas.png")).toString("base64");
  await page.evaluate(async ([source, canvasSize, scale, left, top]) => {
    const image = new Image();
    image.src = source;
    await image.decode();
    const canvas = document.createElement("canvas");
    canvas.width = canvasSize.width;
    canvas.height = canvasSize.height;
    (canvas.getContext("2d") as CanvasRenderingContext2D).drawImage(image, 0, 0);
    canvas.style.transform = `scale(${scale},${scale})`;
    canvas.style.transformOrigin = "top left";
    canvas.style.position = "absolute";
    canvas.style.left = `${left}px`;
    canvas.style.top = `${top}px`;
    document.body.appendChild(canvas);
  }, [url, CANVAS, SCALE, LEFT, TOP] as const);
  writeFileSync(join(folder, "canvas-scaled.png"), await page.screenshot({ type: "png" }));
  console.log(JSON.stringify({ folder, written: join(folder, "canvas-scaled.png") }));
} finally {
  await browser.close();
}
