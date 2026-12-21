import test from "node:test";
import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { frameFunctions } from "#oracle/gun-scripts";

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
