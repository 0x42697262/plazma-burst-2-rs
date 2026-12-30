/**
 * Draws a character's health bar in the pinned browser as the page draws
 * it (HUD.CreateGUI, screens/HUD.js:272–418, with the Graphics of
 * flash.js:2587–3540), for the desktop app's path drawing to compare
 * with:
 *
 * - `outline.png`: the bar's frame, the precached graphics of the `gui`
 *   clip: a canvas of 62 by 6 (its bounds floored and ceiled, widened by
 *   the outline of 1, UpdateBitmapIfNeeded), moved by (31, 2), a black
 *   trapezoid filled (`closePath`, `fill`) and stroked one pixel wide;
 * - `bar-<index>.png`: the fill of the bar, a graphics that does not
 *   precache, drawn into a canvas of the game canvas's size (1600 by 800)
 *   under each transform of `TRANSFORMS` at each share of `SHARES`: the
 *   context clipped to the trapezoid (`startMask`), a vertical gradient
 *   from y -1 to 7 of the two colors, the rectangle of the share
 *   (`drawRect(-w, y, w*2*share, h)`), `closePath` and `fill`; above a
 *   share of 1 three black dots of one unit, red at a share that is not
 *   a number, as one path (`drawRect(w-5-2*i, y+1.5, 1, 1)`);
 * - `gui-<index>.png`: both as the page draws the clip: the frame's
 *   canvas at (-31, -2), then the fill.
 *
 * The desktop app draws the same in `the_health_bars_match_the_browsers`.
 *
 *     PB2_CHROMIUM=<headless shell> node tools/oracle/path-draw.ts target/screens/paths
 */
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { launch } from "#oracle/browser";

/** `[a, b, c, d, e, f]` of each drawing. */
export const TRANSFORMS = [
  [2, 0, 0, 2, 100.37, 50.81],
  [2, 0, 0, 2, 300.5, 120.25],
  [1.7, 0, 0, 1.7, 500.13, 200.6],
  [1.9, 0.6, -0.6, 1.9, 700.3, 300.45],
  [-2, 0, 0, 2, 1000.81, 400.33],
];
/** The fill's share of each drawing, `gui.h.scaleX`. */
export const SHARES = [1, 0.537, 0.12, 1.1, NaN];
/** The gradient's colors of a character's bar. */
export const COLORS = ["#FF0000", "#990000"];

const [output] = process.argv.slice(2);
if (output === undefined) throw Error("Supply an output folder");
mkdirSync(output, { recursive: true });

const save = (name: string, written: string) =>
  writeFileSync(join(output, name), Buffer.from(written.slice(written.indexOf(",") + 1), "base64"));

const browser = await launch(false, 0, true);
try {
  const page = await browser.newPage();
  const drawings = await page.evaluate(
    ([transforms, shares, colors]) => {
      const w = 29.25;
      const h = 4;
      const y = -1;
      const corners = [-w, y, w, y, w - h, y + h, -w + h, y + h];
      const outline = document.createElement("canvas");
      outline.width = 62;
      outline.height = 6;
      const frame = outline.getContext("2d") as CanvasRenderingContext2D;
      frame.clearRect(0, 0, 62, 6);
      frame.save();
      frame.translate(30 + 1, 1 + 1);
      frame.lineWidth = 1;
      frame.strokeStyle = "#000000";
      frame.fillStyle = "#000000";
      frame.beginPath();
      frame.moveTo(-w, y);
      frame.lineTo(w, y);
      frame.lineTo(w - h, y + h);
      frame.lineTo(-w + h, y + h);
      frame.closePath();
      frame.fill();
      frame.stroke();
      frame.restore();
      const fill = (context: CanvasRenderingContext2D, share: number) => {
        context.save();
        context.beginPath();
        for (let index = 0; index < corners.length; index += 2)
          context[index === 0 ? "moveTo" : "lineTo"](corners[index], corners[index + 1]);
        context.clip();
        const gradient = context.createLinearGradient(0, -1, 0, 7);
        gradient.addColorStop(0, colors[0]);
        gradient.addColorStop(1, colors[1]);
        context.fillStyle = gradient;
        context.beginPath();
        context.rect(-w, y, w * 2 * share, h);
        context.closePath();
        context.fill();
        context.restore();
        if (Number.isNaN(share) || share > 1) {
          context.fillStyle = Number.isNaN(share) ? "#ff0000" : "#000000";
          context.beginPath();
          for (const step of [0, 1, 2]) context.rect(w - 5 - 2 * step, y + 1.5, 1, 1);
          context.closePath();
          context.fill();
        }
      };
      const drawn: { name: string; data: string }[] = [
        { name: "outline.png", data: outline.toDataURL("image/png") },
      ];
      let index = 0;
      for (const matrix of transforms)
        for (const share of shares) {
          for (const kind of ["bar", "gui"]) {
            const canvas = document.createElement("canvas");
            canvas.width = 1600;
            canvas.height = 800;
            const context = canvas.getContext("2d") as CanvasRenderingContext2D;
            const [a, b, c, d, e, f] = matrix;
            context.setTransform(a, b, c, d, e, f);
            if (kind === "gui") context.drawImage(outline, -31, -2);
            fill(context, share);
            drawn.push({ name: kind + "-" + index + ".png", data: canvas.toDataURL("image/png") });
          }
          index++;
        }
      return drawn;
    },
    [TRANSFORMS, SHARES, COLORS] as const,
  );
  for (const { name, data } of drawings) save(name, data);
  console.log(JSON.stringify({ output, drawings: drawings.length }));
} finally {
  await browser.close();
}
