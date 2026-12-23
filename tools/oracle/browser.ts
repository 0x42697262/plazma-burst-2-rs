import { chromium } from "playwright-core";
import { readFile } from "node:fs/promises";
import { createServer } from "node:https";
import { once } from "node:events";
import { extname, resolve } from "node:path";
import { digest, files, verify } from "#oracle/source";

export const version = "156.0.8078.4";
export const captureSeed = 1769098419;
const types = new Map(
  Object.entries({
    ".js": "text/javascript",
    ".html": "text/html",
    ".css": "text/css",
    ".png": "image/png",
    ".jpg": "image/jpeg",
    ".mp3": "audio/mpeg",
    ".ogg": "audio/ogg",
    ".json": "application/json",
  }),
);
export async function launch(controlFrames = false, seed = captureSeed) {
  const executablePath = process.env.PB2_CHROMIUM;
  if (!executablePath) throw Error("Set PB2_CHROMIUM");
  const args = ["--enable-unsafe-swiftshader"];
  if (controlFrames)
    args.push(
      "--run-all-compositor-stages-before-draw",
      "--enable-begin-frame-control",
      "--js-flags=--random-seed=" + seed,
    );
  const browser = await chromium.launch({
    executablePath,
    timeout: 30000,
    args,
  });
  if (browser.version() !== version) {
    await browser.close();
    throw Error("Expected Chrome " + version);
  }
  return browser;
}
export async function serve() {
  await verify(resolve("game"));
  const server = createServer(
    {
      key: await readFile("target/localhost.key"),
      cert: await readFile("target/localhost.crt"),
    },
    async (request, response) => {
      try {
        const url = new URL(request.url ?? "/", "http://localhost");
        const name = decodeURIComponent(url.pathname.slice(1)) || "index.html";
        if (!files.has(name)) throw Error("Unknown asset");
        const bytes = await readFile("game/" + name);
        if (digest(bytes) !== files.get(name)) throw Error("Changed asset");
        response.setHeader(
          "Content-Type",
          types.get(extname(name)) ?? "application/octet-stream",
        );
        response.end(bytes);
      } catch {
        response.writeHead(404).end();
      }
    },
  );
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  const address = server.address();
  if (!address || typeof address === "string")
    throw Error("No loopback address");
  return { server, origin: "https://127.0.0.1:" + address.port };
}
