/**
 * Capture oracle screenshots of all ten menu/non-gameplay screens in one
 * deterministic virtual-time Chrome run:
 *   name_prompt, menu, settings, campaign, equipment, difficulty,
 *   achievements, custom_map, loading, credits.
 *
 * Usage: node tools/oracle/menu-screenshots.ts <new output directory>
 */
import { mkdir, writeFile } from "node:fs/promises";
import { launch, serve } from "#oracle/browser";
import { observe, advance } from "#oracle/sample";
import { checkNames } from "#oracle/names";
import { build } from "#oracle/source";

const output = process.argv[2];
if (!output) throw Error("Supply new output directory");
await checkNames();
await mkdir(output, { recursive: true });

const browser = await launch(true);
const { server, origin } = await serve();
const captured: Array<{ name: string; label: string }> = [];

try {
  const context = await browser.newContext({
    ignoreHTTPSErrors: true,
    viewport: { width: 800, height: 600 },
    serviceWorkers: "block",
  });
  let holdMapResolve: (() => void) | null = null;
  await context.route("**/*", async (route) => {
    const url = new URL(route.request().url());
    if (route.request().method() === "POST" && url.pathname === "/pb2/server.php") {
      await new Promise<void>((resolve) => {
        holdMapResolve = resolve;
      });
      return route.abort();
    }
    if (url.origin === origin) return route.continue();
    await route.abort();
  });
  const page = await context.newPage();
  const session = await context.newCDPSession(page);
  await observe(page);

  let policy: "pauseIfNetworkFetchesPending" | "advance" = "pauseIfNetworkFetchesPending";
  const delay = (budget: number) => advance(session, budget, policy, true);

  const mouse = async (params: {
    type: "mouseMoved" | "mousePressed" | "mouseReleased";
    x: number;
    y: number;
    button?: "left";
    clickCount?: number;
  }) => {
    const sent = session.send("Input.dispatchMouseEvent", params);
    await delay(1);
    await sent;
  };

  const click = async (x: number, y: number) => {
    await mouse({ type: "mouseMoved", x, y });
    await delay(130);
    await mouse({ type: "mousePressed", button: "left", clickCount: 1, x, y });
    await delay(17);
    await mouse({ type: "mouseReleased", button: "left", clickCount: 1, x, y });
    for (let frame = 0; frame < 6; frame++) await delay(100);
  };

  const shoot = async (name: string, settleMs = 100) => {
    const dir = output + "/" + name;
    await mkdir(dir, { recursive: true });
    // Move pointer to neutral top-left corner so no button stays hovered
    await mouse({ type: "mouseMoved", x: 1, y: 1 });
    await delay(settleMs);
    const frame = await session.send("HeadlessExperimental.beginFrame", {
      screenshot: { format: "png" },
    });
    const label = await page.evaluate(() => String(globalThis.currentLabel ?? ""));
    const canvas = await page.evaluate(() =>
      (document.getElementById("game_canvas") as HTMLCanvasElement)?.toDataURL("image/png") ?? null,
    );
    await writeFile(dir + "/original.png", Buffer.from(frame.screenshotData, "base64"));
    if (canvas) {
      await writeFile(dir + "/canvas.png", Buffer.from(canvas.split(",")[1], "base64"));
    }
    const extra = await page.evaluate(() => {
      const bg = globalThis.$HOHOIТ;
      return {
        now: Date.now(),
        menuBg: bg
          ? {
              x: bg.x ?? 400,
              y: bg.y ?? 200,
              scaleX: bg.scaleX ?? 1,
              rotation: bg.rotation ?? 0,
              hue: globalThis.menu_hue ?? 0,
            }
          : null,
      };
    });
    await writeFile(dir + "/state.json", JSON.stringify({ name, label, ...extra }, null, 2) + "\n");
    captured.push({ name, label });
    console.log("captured", name, "label=" + label);
  };

  await session.send("Emulation.setVirtualTimePolicy", {
    policy: "pause",
    initialVirtualTime: 1800000000,
  });
  await page.goto(origin, { timeout: 30000, waitUntil: "commit" });
  await delay(5000);
  for (let attempt = 0; attempt < 100; attempt++) {
    if (await page.evaluate(() => globalThis.currentLabel === "name_prompt")) break;
    await delay(250);
  }
  await delay(1000);
  for (let frame = 0; frame < 10; frame++) await delay(40);

  // 1. Name prompt
  await shoot("name_prompt");

  // Type name and confirm -> Main menu
  await click(370, 280);
  await session.send("Input.insertText", { text: "Observer" });
  await click(300, 320);
  for (let frame = 0; frame < 10; frame++) await delay(100);

  // 2. Main menu
  await shoot("menu");

  // 3. Settings
  await click(102, 339);
  await shoot("settings");
  await click(104, 475);

  // 4. Campaign
  await click(94, 290);
  await shoot("campaign");

  // 5. Equipment (hero 0 button at stage (152, 311, w=180, h=20) -> window (242, 421))
  await click(242, 421);
  await shoot("equipment");
  await click(104, 475);

  // 6. Achievements (stage (605, 143, w=180, h=20) -> window (695, 253))
  await click(695, 253);
  await shoot("achievements");
  await click(104, 475);

  // 7. Difficulty (Level 1 button at window (42, 188))
  await click(42, 188);
  await shoot("difficulty");
  await click(104, 475);

  // 8. Custom map (stage (413, 365, w=180, h=20) -> window (500, 475))
  await click(500, 475);
  await shoot("custom_map");
  // Cancel back to campaign (stage (405, 225, w=180, h=20) -> window (495, 335))
  await click(495, 335);
  // Cancel back to main menu
  await click(104, 475);

  // 9. Credits (Main menu 5th visible button: CAMPAIGN, FAQ, SETTINGS, MULTIPLAYER, CREDITS)
  await click(108, 389);
  for (let step = 0; step < 30; step++) await delay(400);
  await shoot("credits");
  // Credits "Skip" text is at stage (790, 385) align right -> window (760, 485)
  await click(760, 485);

  // 10. Loading: enter Campaign -> Level 1 -> Normal, then capture during the 40ms loading screen
  await click(94, 290);
  await click(42, 188);
  await mouse({ type: "mouseMoved", x: 400, y: 320 });
  await delay(130);
  await mouse({ type: "mousePressed", button: "left", clickCount: 1, x: 400, y: 320 });
  await delay(17);
  await mouse({ type: "mouseReleased", button: "left", clickCount: 1, x: 400, y: 320 });
  await delay(5);
  await shoot("loading", 5);
  if (holdMapResolve) holdMapResolve();

  await writeFile(output + "/manifest.json", JSON.stringify({ build, captured }, null, 2) + "\n");
} finally {
  await browser.close();
  server.close();
}
