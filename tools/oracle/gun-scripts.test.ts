import test from "node:test";
import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { frameFunctions, frameScripts, frameTexts, onmadeReferences } from "#oracle/gun-scripts";
import { readModule } from "#mapping/mapping";

/** The citations of `game/scripts/guns.js` the mapping gives a Rust file, as `description lines`. */
function citations(file: string) {
  return readModule(file).items.flatMap((item) => item.original)
    .filter((citation) => citation.file === "game/scripts/guns.js")
    .map((citation) => citation.description + ", " + citation.lines);
}

const hasSource = existsSync("game/scripts/guns.js") && existsSync("game/_strings.js");

test("gun_script.rs translates every CanShoot script of guns.js", { skip: !hasSource }, () => {
  const scripts = frameFunctions().filter(entry => entry.name === "$lOMO1I");
  const cited = citations("crates/game/src/gun_script.rs").map(text => text.match(/^`\$lOMO1I` of `([^`]+)`, (\d+)–(\d+)$/))
    .filter(match => match !== null).map(match => [match[1], Number(match[2]), Number(match[3])]);
  assert.deepEqual(cited, scripts.map(entry => [entry.gun, entry.line, entry.end]));
  for (const entry of scripts)
    assert.equal(entry.body.replace(/\s+/g, ""), "{return(this.$ААMlМI>0);}", entry.gun);
});

test("gun_script.rs translates every ThinkNow script of guns.js", { skip: !hasSource }, () => {
  const scripts = frameFunctions().filter(entry => entry.name === "$clО0Aр");
  const cited = citations("crates/game/src/gun_script.rs").map(text => text.match(/^`\$clО0Aр` of `([^`]+)`, (\d+)–(\d+)$/))
    .filter(match => match !== null).map(match => [match[1], Number(match[2]), Number(match[3])]);
  assert.deepEqual(cited, scripts.map(entry => [entry.gun, entry.line, entry.end]));
});

test("gun_frame_script.rs translates every frame script of guns.js", { skip: !hasSource }, () => {
  const rust = readFileSync("crates/game/src/gun_frame_script.rs", "utf8");
  const table = rust.slice(rust.indexOf("const SCRIPTS"), rust.indexOf("];", rust.indexOf("const SCRIPTS")));
  const listed = [...table.matchAll(/\(\s*"([^"]+)",\s*(\d+),\s*\w+,?\s*\)/g)].map(match => match[1] + " " + match[2]);
  const cited = citations("crates/game/src/gun_frame_script.rs").map(text => text.match(/^frame (\d+) of `([^`]+)`, (\d+)/))
    .filter(match => match !== null).map(match => match[2] + " " + match[1] + " " + match[3]);
  const looped = citations("crates/game/src/gun_frame.rs").map(text => text.match(/^`looped` of `([^`]+)`, (\d+)/))
    .filter(match => match !== null).map(match => match[1] + " looped " + match[2]);
  const scripts = frameScripts();
  const framed = scripts.filter(entry => entry.frame !== "looped");
  assert.deepEqual(listed, framed.map(entry => entry.gun + " " + entry.frame));
  assert.deepEqual(cited, framed.map(entry => entry.gun + " " + entry.frame + " " + entry.line));
  assert.deepEqual(looped, scripts.filter(entry => entry.frame === "looped").map(entry => entry.gun + " looped " + entry.line));
});

test("map_load/gun.rs runs every first frame script with statements", { skip: !hasSource }, () => {
  const cited = citations("crates/game/src/map_load/gun.rs").map(text => text.match(/^frame 1 of `([^`]+)`, \d+/))
    .filter(match => match !== null).map(match => match[1]);
  const first = frameScripts().filter(entry => entry.frame === "1").map(entry => entry.gun);
  assert.deepEqual([...new Set(cited)], first);
});

test("the onmade scripts write only properties of their own clip", { skip: !hasSource }, () => {
  const { properties, computed } = onmadeReferences();
  assert.ok(properties.includes("riflestatus") && properties.includes("ray"));
  assert.ok(!properties.includes("addChild") && !properties.includes("gotoAndStop"));
  assert.equal(computed.length, 1);
});

test("no frame text is empty, so the compiler's fallback for one never runs", { skip: !hasSource }, () => {
  const texts = frameTexts();
  assert.ok(texts.length > 100);
  assert.deepEqual(texts.filter(entry => entry.text.length === 0).map(entry => entry.gun + " " + entry.frame), []);
});

test("the frame texts declare only the three functions the compiler makes methods", { skip: !hasSource }, () => {
  const names = new Set(frameFunctions().map(entry => entry.name));
  assert.deepEqual([...names].sort(), ["$clО0Aр", "$lOMO1I", "$ATрIeО"].sort());
});
