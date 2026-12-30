/**
 * Fills paths with curves that cross the edges of their canvas in the
 * pinned browser, for the desktop app's edge clipper (`SkEdgeClipper`) to
 * compare with:
 *
 * - `shapes.json`: each path of `SHAPES` as its commands (`M`, `L`, `Q`,
 *   `C` with their points, `Z`);
 * - `curve-<index>.png`: the path filled black (`fill()`, nonzero) on a
 *   transparent canvas of `WIDTH` by `HEIGHT`, which it crosses; the last
 *   path is the first one's clipped parts as the desktop app's clipper
 *   writes them, within the canvas, which the browser fills alike.
 *
 * The desktop app fills the same in `the_clipped_curves_match_the_browsers`.
 *
 *     PB2_CHROMIUM=<headless shell> node tools/oracle/curve-draw.ts target/screens/curves
 */
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { launch } from "#oracle/browser";

/** A path command: its letter and points. */
export type Command = [string, ...number[]];

/** The canvas's size. */
export const WIDTH = 64;
export const HEIGHT = 48;

/** The paths filled, each but the last crossing at least one edge. */
export const SHAPES: Command[][] = [
  [["M", -10, 20], ["Q", 10, -30, 40, 10], ["L", 30, 40], ["Z"]],
  [["M", 20, 20], ["C", 90, 0, 80, 70, 30, 60], ["Z"]],
  [["M", -5, -5], ["C", 80, 10, -20, 40, 70, 55], ["L", 10, 50], ["Q", 50, 20, -8, 30], ["Z"]],
  [
    ["M", 80, 24],
    ["C", 80, 35.05, 71.05, 44, 60, 44],
    ["C", 48.95, 44, 40, 35.05, 40, 24],
    ["C", 40, 12.95, 48.95, 4, 60, 4],
    ["C", 71.05, 4, 80, 12.95, 80, 24],
    ["Z"],
  ],
  [["M", -30, -10], ["C", -5, 10, -40, 30, -12, 70], ["L", 20.5, 30.25], ["Z"]],
  [["M", 10.3, -20.7], ["Q", 120.1, 24.6, 10.3, 70.2], ["Q", 30.4, 24.6, 10.3, -20.7], ["Z"]],
  [["M", 5, 5], ["Q", 60, -40, 59, 30], ["C", 59, 80, -30, 60, 5, 5], ["Z"]],
  [
    ["M", 0, 20],
    ["L", 0, 1.4087319],
    ["Q", 0.57053804, 0.6750698, 1.1475863, 0],
    ["L", 31.198095, 0],
    ["Q", 35.48584, 3.9811172, 40, 10],
    ["L", 30, 40],
    ["L", 0, 25],
    ["Z"],
  ],
];

const [output] = process.argv.slice(2);
if (output === undefined) throw Error("Supply an output folder");
mkdirSync(output, { recursive: true });

const browser = await launch(false, 0, true);
try {
  const page = await browser.newPage();
  const drawings = await page.evaluate(
    ([shapes, width, height]) =>
      shapes.map((shape) => {
        const canvas = document.createElement("canvas");
        canvas.width = width;
        canvas.height = height;
        const context = canvas.getContext("2d") as CanvasRenderingContext2D;
        context.beginPath();
        for (const [letter, ...values] of shape) {
          if (letter === "M") context.moveTo(values[0], values[1]);
          if (letter === "L") context.lineTo(values[0], values[1]);
          if (letter === "Q") context.quadraticCurveTo(values[0], values[1], values[2], values[3]);
          if (letter === "C")
            context.bezierCurveTo(values[0], values[1], values[2], values[3], values[4], values[5]);
          if (letter === "Z") context.closePath();
        }
        context.fillStyle = "#000000";
        context.fill();
        return canvas.toDataURL("image/png");
      }),
    [SHAPES, WIDTH, HEIGHT] as const,
  );
  drawings.forEach((written, index) =>
    writeFileSync(
      join(output, "curve-" + index + ".png"),
      Buffer.from(written.slice(written.indexOf(",") + 1), "base64"),
    ),
  );
  writeFileSync(join(output, "shapes.json"), JSON.stringify(SHAPES) + "\n");
  console.log(JSON.stringify({ output, drawings: drawings.length }));
} finally {
  await browser.close();
}
