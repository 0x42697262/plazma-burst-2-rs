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
/**
 * The page's local time zone, which `new Date(year, month, day)` reads:
 * pinned to UTC, or the IANA name in `PB2_TIME_ZONE`. Chrome reads it from
 * `TZ`; each sample records the zone the page reports
 * (sample-values.ts `timeZone`), and the replay gives the Rust code that
 * zone (crates/game/src/local_time.rs).
 */
export const timeZone = process.env.PB2_TIME_ZONE ?? "UTC";
/**
 * Start Chrome. `controlFrames` adds begin-frame control and the V8 random
 * seed; `seedOnly` gives the seed alone, for a page whose frames the
 * browser produces itself. `extraArgs` are further Chrome switches (the
 * lobby capture's host mapping, lobby.ts).
 */
export async function launch(controlFrames = false, seed = captureSeed, seedOnly = false, extraArgs: string[] = []) {
  const executablePath = process.env.PB2_CHROMIUM;
  if (!executablePath) throw Error("Set PB2_CHROMIUM");
  const args = ["--enable-unsafe-swiftshader", ...extraArgs];
  if (controlFrames)
    args.push(
      "--run-all-compositor-stages-before-draw",
      "--enable-begin-frame-control",
      "--js-flags=--random-seed=" + seed,
    );
  else if (seedOnly) args.push("--js-flags=--random-seed=" + seed);
  const browser = await chromium.launch({
    executablePath,
    timeout: 30000,
    args,
    env: { ...process.env, TZ: timeZone },
  });
  if (browser.version() !== version) {
    await browser.close();
    throw Error("Expected Chrome " + version);
  }
  return browser;
}
/**
 * Serve the pinned game files over loopback HTTPS. `folder` is a path the
 * files are served under (`/h5/`, as the game's own site serves them:
 * main.js:946 and frame2.js:27723 read whether the page's address holds
 * `/h5/`); by default they are served at the root.
 */
export async function serve(folder = "/") {
  await verify(resolve("game"));
  const server = createServer(
    {
      key: await readFile("target/localhost.key"),
      cert: await readFile("target/localhost.crt"),
    },
    async (request, response) => {
      try {
        const url = new URL(request.url ?? "/", "http://localhost");
        if (!url.pathname.startsWith(folder)) throw Error("Outside the folder");
        const name = decodeURIComponent(url.pathname.slice(folder.length)) || "index.html";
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
