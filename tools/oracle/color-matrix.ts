/**
 * Write what the pinned browser's canvas makes of a color matrix filter
 * the page puts on a clip (trigger cases 403 and 408, actions.js:4573–4580
 * and 4796–4797; flash.js:512–540 and spritesheets.js:187–212, 232–271):
 * the image is drawn into a canvas of its size with `ctx.filter` set to the
 * page's SVG filter (`#svg_filter`, an `feColorMatrix` with
 * `color-interpolation-filters="sRGB"`, game/index.html) whose `values` are
 * `matrix.join(' ')`. The source holds every 8-bit value 0 to 255 in each
 * channel of an opaque row, and of a row at alpha 128 and one at 37.
 *
 *     PB2_CHROMIUM=<headless shell> node tools/oracle/color-matrix.ts target/screens/color-matrix.json
 *
 * The desktop app's filter (apps/desktop/src/desktop/game/display/color)
 * is compared with it value by value by `the_color_matrices_match_the_browsers`.
 *
 * `chains` holds the same source drawn through the explosions' filters
 * (spritesheets.js:509–531): a `ColorTransform(2,2,2)` as the SVG filter,
 * followed by its `extra_filter`, `ctx.filter` being
 * `url(#svg_filter)` and that text, as `toCSSFilter` joins them
 * (flash.js:398).
 */
import { writeFileSync } from "node:fs";
import { launch } from "#oracle/browser";

/** The matrices, as the page joins them. */
export const MATRICES: string[] = [
  [1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0].join(" "),
  [0.3, 0.59, 0.11, 0, 0, 0.3, 0.59, 0.11, 0, 0, 0.3, 0.59, 0.11, 0, 0, 0, 0, 0, 1, 0].join(" "),
  [1.2, 0.1, -0.3, 0, 0.1, 0, 0.8, 0.4, 0, -0.05, 0.25, 0.25, 0.5, 0, 0.2, 0, 0, 0, 0.6, 0.1].join(" "),
  [0, 0, 0, 0, 1, 0, 0, 0, 0, 0.5, 0, 0, 0, 0, 0.25, 0, 0, 0, 1, 0].join(" "),
  [-1, 0, 0, 0, 1, 0, -1, 0, 0, 1, 0, 0, -1, 0, 1, 0, 0, 0, 1, 0].join(" "),
  ["0.5", "x", 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0].join(" "),
  [1, 0, 0].join(" "),
];

/** The explosions' transform, as `toSVGFilter` joins it. */
const EXPLOSION_TRANSFORM = [2, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 1, 0].join(" ");

/** The explosions' extra filters (`explosion_plasma_bar`, `explosion_plasma`, `explosion_bfg`). */
export const EXTRA_FILTERS: string[] = [
  "saturate(1)hue-rotate(164deg)",
  "saturate(0.5)hue-rotate(-178deg)",
  "hue-rotate(100deg)",
];

const [output] = process.argv.slice(2);
if (output === undefined) throw Error("Supply an output file");

const browser = await launch(false, 0, true);
try {
  const page = await browser.newPage();
  await page.setContent(
    '<svg style="position:fixed;right:0;bottom:0;width:1px;height:1px"><filter id="svg_filter" ' +
      'color-interpolation-filters="sRGB"><feColorMatrix type="matrix" ' +
      'values="0.5 0.5 0.5 0 0   0.3 0.3 0.3 0 0  0.3 0.3 0.3 0 0  0 0 0 1 0"/></filter></svg>',
  );
  const result = await page.evaluate(([listed, transform, extras]) => {
    const filter = document.querySelector("#svg_filter feColorMatrix") as Element;
    const source = document.createElement("canvas");
    source.width = 256;
    source.height = 3;
    const sourceContext = source.getContext("2d") as CanvasRenderingContext2D;
    const input = sourceContext.createImageData(256, 3);
    for (let value = 0; value < 256; value++) {
      input.data.set([value, 255 - value, (value * 7) % 256, 255], value * 4);
      input.data.set([value, 255 - value, (value * 7) % 256, 128], (256 + value) * 4);
      input.data.set([value, 255 - value, (value * 7) % 256, 37], (512 + value) * 4);
    }
    sourceContext.putImageData(input, 0, 0);
    const sourcePixels = Array.from(sourceContext.getImageData(0, 0, 256, 3).data);
    const drawn = listed.map((values) => {
      filter.setAttribute("values", values);
      const target = document.createElement("canvas");
      target.width = 256;
      target.height = 3;
      const context = target.getContext("2d") as CanvasRenderingContext2D;
      context.filter = "url(#svg_filter)";
      context.drawImage(source, 0, 0);
      return { values, pixels: Array.from(context.getImageData(0, 0, 256, 3).data) };
    });
    const chains = extras.map((extra) => {
      filter.setAttribute("values", transform);
      const target = document.createElement("canvas");
      target.width = 256;
      target.height = 3;
      const context = target.getContext("2d") as CanvasRenderingContext2D;
      context.filter = "url(#svg_filter)" + extra;
      context.drawImage(source, 0, 0);
      return { values: transform, extra, pixels: Array.from(context.getImageData(0, 0, 256, 3).data) };
    });
    return { source: sourcePixels, drawn, chains };
  }, [MATRICES, EXPLOSION_TRANSFORM, EXTRA_FILTERS] as const);
  writeFileSync(output, JSON.stringify(result));
  console.log(JSON.stringify({ output, matrices: MATRICES.length }));
} finally {
  await browser.close();
}
