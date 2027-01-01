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
  "bot",
  "death",
  "gun",
  "pool",
  "barrel",
  "barrel_break",
  "fire",
  "fire_shotgun",
  "fire_gl",
  "fire_rl",
  "fire_plasma",
  "fire_heal",
  "flare",
  "bullet_rail",
  "bullet_water",
  "guns_upg0",
  "guns_upg1",
  "guns_upg2",
  "guns_upg3",
  "door",
  "snow",
  "grenade",
  "variables",
  "models",
  "properties",
  "positions",
  "gun_moves",
  "revive",
  "decors",
  "values",
  "looks",
  "arrays",
  "gravitator",
  "hits",
  "sight",
  "nans",
  "traits",
  "sounds",
  "controls",
  "held",
  "kinds",
  "spread",
  "jump_nan",
  "nan_moves",
  "stranded",
  "speeds",
  "binds",
  "nan_say",
  "part_models",
  "gun_values",
  "inputs",
  "nan_bullets",
  "rebuild",
  "gun_lengths",
  "parts",
  "heals",
  "teams",
  "follow",
  "plain",
  "team_variables",
  "camera",
  "assorted",
  "fighters",
  "levels",
  "revivals",
  "stretches",
  "views",
  "nudges",
  "recast",
  "chat",
  "page_values",
  "songs",
  "songs_none",
  "quicksave_vehicle",
  "next_map",
  "plain_rebuild",
  "starters",
  "lamps",
  "filters",
  "voices",
  "waters",
  "skills",
  "hands",
  "speakers",
  "attach",
  "darkness",
  "flags",
  "gun_stats",
  "carried",
  "maths",
  "reads",
  "sprites",
  "blends",
  "switches",
  "bodies",
  "statuses",
  "motions",
  "labels",
  "casual_ally",
  "barrels",
  "teleports",
  "loadout",
  "areas",
  "shots",
  "speech",
  "dates",
  "dangers",
  "seats",
  "places",
  "objects",
  "displays",
  "screens",
  "keys",
  "zones",
  "voiceless",
  "carried_arrays",
  "partless_guns",
  "vehicle_turns",
  "sky_tint",
  "sky_tint_text",
  "keyed",
  "plain_guns",
  "variable_shots",
  "variable_scales",
  "inherited_values",
  "sprite_prototype",
  "sprite_accessors",
  "voice_literals",
  "walls",
  "backgrounds",
  "background_attached",
  "background_far",
  "lights",
  "decorations",
  "decor_motion",
  "decor_filters",
  "decor_gun",
  "decor_texts",
  "characters",
  "character_states",
  "character_crouch",
  "prototype_values",
  "ground_guns",
  "hud_fade",
  "plasma_explosion",
  "gun_laser",
  "violence_off",
  "world_clips",
  "vehicles_view",
  "water_custom",
  "effects_view",
  "hud_overlays",
  "damage_edges",
  "custom_decor",
  "custom_bg",
];

/**
 * Elements besides boxes and the one player that an authored map may hold,
 * with the obfuscated counter LoadMap fills for each: playerstotal,
 * gunstotal, barrelstotal, watertotal and pushstotal, declared at
 * frame2.js:4712,4717,4720,4716,4718 (MainTimeline.as:12648–12699,
 * 12900–12937,13250–13346,13583–13745). An enemy is a player that is not
 * the local one. A lamp with a flare makes one flare (frame2.js:12201–12238,
 * 12887–12902), counted by flarestotal, declared at 4526; a lamp without
 * one (`flare="false"`) makes none, so only the lamps with `flare="true"`
 * are counted. A door and a
 * region are counted by doorstotal and regionstotal, declared at 4710 and
 * 4707 (frame2.js:11122–11264). An `inf` element is a map setting
 * (11949–12199), such as the `snow` mark (12051–12054); it has no counter,
 * and neither has a `bg` element, a background (10787–10946).
 * A trigger and a timer are counted by triggerstotal and timerstotal,
 * declared at 4708 and 4709 (11265–11322). A decoration is counted by
 * decorstotal, declared at 4721 (11683–11848). A `song` element registers
 * a song in the list `custom_songs` (11945, 721–872), which has no counter.
 * A `vehicle` element is not counted: some kinds add more than one vehicle
 * (seven elements of the vehicle_turns map make vehiclestotal, declared at
 * 4719, 11), and the loader adds hand holders at ledges (10299–10344).
 */
const counters = {
  enemy: "$eсАeA",
  gun: "$cс0Hс",
  barrel: "$ТeeAo",
  water: "$оTolТ",
  pushf: "$АТlHО",
  lamp: "$IАccH",
  door: "$сMelН",
  region: "$pТОHH",
  trigger: "$орeМo",
  timer: "$p0lIе",
  decor: "$OОоНo",
};
const elements = ["box", "player", "inf", "bg", "song", "vehicle", "image", ...Object.keys(counters)];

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
  const tags = Array.from(body.toString().matchAll(/<([a-z]+) /g), (match) => match[1]);
  if (
    !boxes.length ||
    tags.filter((tag) => tag === "player").length !== 1 ||
    tags.some((tag) => !elements.includes(tag))
  )
    throw Error("Invalid test geometry");
  const extra = Object.fromEntries(
    Object.keys(counters)
      .map((tag) => [tag, tag === "lamp"
        ? Array.from(body.toString().matchAll(/<lamp [^>]*flare="true"/g)).length
        : tags.filter((item) => item === tag).length])
      .filter(([, count]) => count),
  );
  return {
    name,
    body,
    boxes,
    extra,
    players: 1 + (extra.enemy ?? 0),
    hash: digest(body),
    requestId: "observer-" + name,
  };
}

/** frame2.js:20072,10737–10778 and MainTimeline.as:12443–12478. */
export async function verifyParsed(
  page: Page,
  map: Awaited<ReturnType<typeof authored>>,
) {
  const parsed = await page.evaluate((counters) => ({
    source: root.$НМcрТр,
    players: $eсАeA,
    extra: Object.fromEntries(
      Object.entries(counters).map(([tag, name]) => [tag, globalThis[name]]),
    ),
    boxes: Array.from({ length: $T0МММ }, (unused, index) => [
      $сАоОo[index],
      $o1О00[index],
      $с0МAр[index],
      $MМрTТ[index],
      $I10Ор[index],
    ]),
  }), counters);
  const hash = digest(Buffer.from(parsed.source));
  if (
    hash !== map.hash ||
    parsed.players !== map.players ||
    JSON.stringify(parsed.boxes) !== JSON.stringify(map.boxes) ||
    Object.entries(map.extra).some(
      ([tag, count]) => tag !== "enemy" && parsed.extra?.[tag] !== count,
    )
  )
    throw Error("Loaded map differs from served map: " + JSON.stringify({
      players: [parsed.players, map.players],
      extra: [parsed.extra, map.extra],
      boxes: [parsed.boxes.length, map.boxes.length],
      hash: hash === map.hash,
    }));
  const checked = {
    name: map.name,
    hash,
    players: parsed.players,
    boxCount: parsed.boxes.length,
    boxes: parsed.boxes,
  };
  if (Object.keys(map.extra).length) Object.assign(checked, { extra: map.extra });
  return checked;
}
