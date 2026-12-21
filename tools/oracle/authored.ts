import type { Page } from "playwright-core";
import { readFile } from "node:fs/promises";
import { digest } from "#oracle/source";

export const maps = [
  "blade",
  "clock",
  "tap",
  "aliases",
  "limp",
  "slow",
  "kinetic",
  "floor",
  "corridor",
  "wall",
  "ceiling",
  "edge",
  "corner",
  "deep",
  "tie",
  "lip",
  "pointer",
  "strike",
  "headhit",
  "pinch",
  "squeeze",
  "overlap",
  "shelves",
  "stagger",
  "rebound",
];

export async function authored(name: string) {
  if (/^c(?:[0-9]|[123][0-9]|4[01])a$/.test(name)) {
    const body = await readFile("maps/campaign/" + name + ".map");
    return { name, body, boxes: [], hash: digest(body), requestId: "observer-" + name };
  }
  if (!maps.includes(name)) throw Error("Unknown test map");
  const body = await readFile("maps/test/" + name + ".xml");
  const boxes = Array.from(
    body
      .toString()
      .matchAll(
        /<box x="(-?\d+)" y="(-?\d+)" w="(\d+)" h="(\d+)" m="(\d+)" \/>/g,
      ),
    (match) => match.slice(1).map(Number),
  );
  if (!boxes.length || body.toString().split("<player ").length !== 2)
    throw Error("Invalid test geometry");
  return {
    name,
    body,
    boxes,
    hash: digest(body),
    requestId: "observer-" + name,
  };
}

/** frame2.js:20072,10737–10778 and MainTimeline.as:12443–12478. */
export async function verifyParsed(
  page: Page,
  map: Awaited<ReturnType<typeof authored>>,
) {
  const parsed = await page.evaluate(() => ({
    source: root.$НМcрТр,
    players: $eсАeA,
    boxes: Array.from({ length: $T0МММ }, (unused, index) => [
      $сАоОo[index],
      $o1О00[index],
      $с0МAр[index],
      $MМрTТ[index],
      $I10Ор[index],
    ]),
  }));
  const hash = digest(Buffer.from(parsed.source));
  if (
    hash !== map.hash ||
    parsed.players !== 1 ||
    JSON.stringify(parsed.boxes) !== JSON.stringify(map.boxes)
  )
    throw Error("Loaded map differs from served map");
  return {
    name: map.name,
    hash,
    players: parsed.players,
    boxCount: parsed.boxes.length,
    boxes: parsed.boxes,
  };
}
