import test from "node:test";
import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { frameFunctions, frameScripts, onmadeReferences } from "#oracle/gun-scripts";

const hasSource = existsSync("game/scripts/guns.js") && existsSync("game/_strings.js");

test("gun_script.rs translates every CanShoot script of guns.js", { skip: !hasSource }, () => {
  const scripts = frameFunctions().filter(entry => entry.name === "$lOMO1I");
  const rust = readFileSync("crates/game/src/gun_script.rs", "utf8");
  const cited = [...rust.matchAll(/Original: `\$lOMO1I` of `([^`]+)`, game\/scripts\/guns\.js:(\d+)–(\d+)/g)]
    .map(match => [match[1], Number(match[2]), Number(match[3])]);
  assert.deepEqual(cited, scripts.map(entry => [entry.gun, entry.line, entry.end]));
  for (const entry of scripts)
    assert.equal(entry.body.replace(/\s+/g, ""), "{return(this.$ААMlМI>0);}", entry.gun);
});

test("gun_script.rs translates every ThinkNow script of guns.js", { skip: !hasSource }, () => {
  const scripts = frameFunctions().filter(entry => entry.name === "$clО0Aр");
  const rust = readFileSync("crates/game/src/gun_script.rs", "utf8");
  const cited = [...rust.matchAll(/Original: `\$clО0Aр` of `([^`]+)`, game\/scripts\/guns\.js:(\d+)–(\d+)/g)]
    .map(match => [match[1], Number(match[2]), Number(match[3])]);
  assert.deepEqual(cited, scripts.map(entry => [entry.gun, entry.line, entry.end]));
});

test("gun_frame_script.rs translates every frame script of guns.js", { skip: !hasSource }, () => {
  const rust = readFileSync("crates/game/src/gun_frame_script.rs", "utf8");
  const table = rust.slice(rust.indexOf("const SCRIPTS"), rust.indexOf("];", rust.indexOf("const SCRIPTS")));
  const listed = [...table.matchAll(/\(\s*"([^"]+)",\s*(\d+),\s*\w+,?\s*\)/g)].map(match => match[1] + " " + match[2]);
  const cited = [...rust.matchAll(/Original: frame (\d+) of `([^`]+)`, game\/scripts\/guns\.js:(\d+)–/g)]
    .map(match => match[2] + " " + match[1] + " " + match[3]);
  const looped = [...readFileSync("crates/game/src/gun_frame.rs", "utf8")
    .matchAll(/Original: `looped` of `([^`]+)`, game\/scripts\/guns\.js:(\d+)–/g)]
    .map(match => match[1] + " looped " + match[2]);
  const scripts = frameScripts();
  const framed = scripts.filter(entry => entry.frame !== "looped");
  assert.deepEqual(listed, framed.map(entry => entry.gun + " " + entry.frame));
  assert.deepEqual(cited, framed.map(entry => entry.gun + " " + entry.frame + " " + entry.line));
  assert.deepEqual(looped, scripts.filter(entry => entry.frame === "looped").map(entry => entry.gun + " looped " + entry.line));
});

test("map_load/gun.rs runs every first frame script with statements", { skip: !hasSource }, () => {
  const rust = readFileSync("crates/game/src/map_load/gun.rs", "utf8");
  const cited = [...rust.matchAll(/Original: frame 1 of `([^`]+)`, game\/scripts\/guns\.js:(\d+)–/g)]
    .map(match => match[1]);
  const first = frameScripts().filter(entry => entry.frame === "1").map(entry => entry.gun);
  assert.deepEqual([...new Set(cited)], first);
});

test("the onmade scripts write only properties of their own clip", { skip: !hasSource }, () => {
  const { properties, computed } = onmadeReferences();
  assert.ok(properties.includes("riflestatus") && properties.includes("ray"));
  assert.ok(!properties.includes("addChild") && !properties.includes("gotoAndStop"));
  assert.equal(computed.length, 1);
});
