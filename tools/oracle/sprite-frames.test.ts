import test from "node:test";
import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { mappingFile, partFrames, resourceParts, rustFile } from "#oracle/sprite-frames";
import { mappingPath } from "#mapping/mapping";

const hasSource = existsSync("game/scripts/spritesheets.js") && existsSync("assets/sheets/effects.json")
  && existsSync("game/_strings.js");

test("sprite_sheet/frames.rs is generated from assets/sheets and the sheet loader", { skip: !hasSource }, () => {
  assert.equal(readFileSync("crates/game/src/sprite_sheet/frames.rs", "utf8"), rustFile());
  assert.equal(readFileSync(mappingPath("crates/game/src/sprite_sheet/frames.rs"), "utf8"), mappingFile());
});

test("every effect class and the cursor have a loaded part", { skip: !hasSource }, () => {
  const frames = new Map(partFrames().map(part => [part.name, part.frames]));
  const parts = new Map(resourceParts().map(entry => [entry.resource, entry.part]));
  const effect = readFileSync("crates/game/src/effect.rs", "utf8");
  const resources = [...effect.matchAll(/EffectClass::\w+ => "([^"]+)",/g)].map(match => match[1]);
  assert.equal(resources.length, 19);
  for (const resource of [...resources, "explosion_fire", "explosion_underwater"]) {
    const part = parts.get(resource);
    if (resource.startsWith("explosion_") && resource !== "explosion_underwater" && resource !== "explosion_fire") continue;
    assert.ok(part !== undefined && frames.has(part), resource);
  }
  assert.equal(frames.get("blood bkp"), 90);
  assert.equal(frames.get("blood sprite"), 36);
  assert.equal(frames.get("iskra"), 24);
  assert.equal(frames.get("myCursor"), 9);
  assert.ok(!frames.has("curr v2") && !frames.has("curr"));
  assert.equal(frames.get("lazer copy"), 55);
  assert.equal(frames.get("sky"), 18);
});

test("gun_class.rs gives each gun class its part's frame count", { skip: !hasSource }, () => {
  const frames = new Map(partFrames().map(part => [part.name, part.frames]));
  const parts = new Map(resourceParts().map(entry => [entry.resource, entry.part]));
  const rust = readFileSync("crates/game/src/map_load/gun_class.rs", "utf8");
  const listed = [...rust.matchAll(/^ {4}\("([^"]+)", (\d+)\.0\),$/gm)].map(match => [match[1], Number(match[2])]);
  assert.equal(listed.length, 100);
  for (const [gun, count] of listed) assert.equal(frames.get(parts.get(gun)), count, gun);
});
