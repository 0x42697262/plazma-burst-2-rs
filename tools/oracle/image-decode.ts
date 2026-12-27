/**
 * Compare how the pinned browser decodes an image of `assets/` with how
 * `ffmpeg` (the desktop app's decoder, apps/desktop/src/desktop/media.rs)
 * decodes it: the browser draws the file, given as a data URL, into a
 * canvas of its size and reads the pixels back; `ffmpeg` writes them as
 * RGBA. It prints, per file, the size, the largest channel difference and
 * how many channel values differ by more than 0, 2, 4 and 8.
 *
 *     PB2_CHROMIUM=<headless shell> node tools/oracle/image-decode.ts assets/images/panel_bottom.jpg …
 */
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { launch } from "#oracle/browser";

const files = process.argv.slice(2);
if (files.length === 0) throw Error("Supply image files");

const browser = await launch(false, 0, true);
try {
  const page = await browser.newPage();
  for (const file of files) {
    const type = file.endsWith(".png") ? "image/png" : "image/jpeg";
    const url = "data:" + type + ";base64," + readFileSync(file).toString("base64");
    const decoded = await page.evaluate(async (source) => {
      const image = new Image();
      image.src = source;
      await image.decode();
      const canvas = document.createElement("canvas");
      canvas.width = image.naturalWidth;
      canvas.height = image.naturalHeight;
      const context = canvas.getContext("2d") as CanvasRenderingContext2D;
      context.drawImage(image, 0, 0);
      const pixels = context.getImageData(0, 0, canvas.width, canvas.height).data;
      return { width: canvas.width, height: canvas.height, pixels: Array.from(pixels) };
    }, url);
    const reference = execFileSync("ffmpeg", [
      "-nostdin", "-v", "error", "-i", file, "-frames:v", "1", "-f", "rawvideo", "-pix_fmt", "rgba", "pipe:1",
    ], { maxBuffer: 1 << 28 });
    if (reference.length !== decoded.pixels.length) throw Error(file + ": sizes differ");
    let largest = 0;
    const above = [0, 0, 0, 0];
    decoded.pixels.forEach((value, index) => {
      if (index % 4 === 3) return;
      const difference = Math.abs(value - (reference[index] ?? 0));
      largest = Math.max(largest, difference);
      [0, 2, 4, 8].forEach((limit, slot) => {
        if (difference > limit) above[slot] = (above[slot] ?? 0) + 1;
      });
    });
    console.log(JSON.stringify({ file, width: decoded.width, height: decoded.height, largest, above }));
  }
} finally {
  await browser.close();
}
