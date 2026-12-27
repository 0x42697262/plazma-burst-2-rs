/**
 * Print what the pinned browser's canvas makes of the color transform the
 * page applies to a sprite sheet image (game/scripts/spritesheets.js:213–271,
 * flash.js:318–399): the image is drawn into a canvas of its size with
 * `ctx.filter` set to the page's SVG filter (`#svg_filter`, an
 * `feColorMatrix` with `color-interpolation-filters="sRGB"`, game/index.html)
 * whose `values` are `toSVGFilter()`'s
 * `[r,0,0,0,ar, 0,g,0,0,ag, 0,0,b,0,ab, 0,0,0,a,aa].join(' ')`.
 *
 *     PB2_CHROMIUM=<headless shell> node tools/oracle/color-filter.ts
 *
 * For each multiplier set it prints the channel each 8-bit input value
 * 0 to 255 of an opaque pixel gives (red, green and blue alike), and the
 * result of a half transparent pixel, so the desktop app's
 * color transform (apps/desktop/src/desktop/game/display/color.rs) can be
 * checked value by value. The multipliers are given as the page would join
 * them: numbers, and texts and `undefined` as a trigger's level variables
 * can hold them (actions.js cases 195 to 197).
 */
import { launch } from "#oracle/browser";

const cases: { name: string; multipliers: (number | string | undefined)[] }[] = [
  { name: "identity", multipliers: [1, 1, 1] },
  { name: "half", multipliers: [0.5, 0.5, 0.5] },
  { name: "mixed", multipliers: [0.3, 1.7, 0.85] },
  { name: "dark", multipliers: [0.1, 0.2, 0.05] },
  { name: "bright", multipliers: [2, 3, 1.25] },
  { name: "negative", multipliers: [-1, 0, 0.5] },
  { name: "text", multipliers: ["0.5", "abc", 1] },
  { name: "undefined", multipliers: [undefined, 1, 1] },
  { name: "nan", multipliers: [Number.NaN, 1, 1] },
  { name: "trailing point", multipliers: ["0.5", "1.", 1] },
  { name: "bare exponent", multipliers: ["0.5", "1e", 1] },
  { name: "exponent", multipliers: [".5e0", "+.5", "5E-1"] },
  { name: "infinity", multipliers: [Number.POSITIVE_INFINITY, 1, 1] },
];

const browser = await launch(false, 0, true);
try {
  const page = await browser.newPage();
  await page.setContent(
    '<svg style="position:fixed;right:0;bottom:0;width:1px;height:1px"><filter id="svg_filter" ' +
      'color-interpolation-filters="sRGB"><feColorMatrix type="matrix" ' +
      'values="0.5 0.5 0.5 0 0   0.3 0.3 0.3 0 0  0.3 0.3 0.3 0 0  0 0 0 1 0"/></filter></svg>',
  );
  const result = await page.evaluate((listed) => {
    const filter = document.querySelector("#svg_filter feColorMatrix") as Element;
    const source = document.createElement("canvas");
    source.width = 256;
    source.height = 2;
    const sourceContext = source.getContext("2d") as CanvasRenderingContext2D;
    const input = sourceContext.createImageData(256, 2);
    for (let value = 0; value < 256; value++) {
      input.data.set([value, value, value, 255], value * 4);
      input.data.set([value, 255 - value, 128, 128], (256 + value) * 4);
    }
    sourceContext.putImageData(input, 0, 0);
    return listed.map(({ name, multipliers }) => {
      const [r, g, b] = multipliers;
      const values = [r, 0, 0, 0, 0, 0, g, 0, 0, 0, 0, 0, b, 0, 0, 0, 0, 0, 1, 0].join(" ");
      filter.setAttribute("values", values);
      const target = document.createElement("canvas");
      target.width = 256;
      target.height = 2;
      const context = target.getContext("2d") as CanvasRenderingContext2D;
      context.filter = "url(#svg_filter)";
      context.drawImage(source, 0, 0);
      const pixels = context.getImageData(0, 0, 256, 2).data;
      const opaque = [0, 1, 2].map((channel) =>
        Array.from({ length: 256 }, (unused, value) => pixels[value * 4 + channel]));
      const translucent = Array.from({ length: 256 }, (unused, value) =>
        Array.from(pixels.slice((256 + value) * 4, (256 + value) * 4 + 4)));
      return { name, values, opaque, translucent };
    });
  }, cases);
  console.log(JSON.stringify(result));
} finally {
  await browser.close();
}
