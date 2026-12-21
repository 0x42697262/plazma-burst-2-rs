import { test } from "node:test";
import { deepStrictEqual, strictEqual, throws } from "node:assert";
import { matchStatements } from "#naming/align";
import { validateMap, type NameRow } from "#naming/propose";
import { rustName } from "#naming/rust";
import { normalizeFlash, normalizeScript, statements, tokenize } from "#naming/tokens";

const STRINGS = new Map([
  ["$horizontalKey", "x"],
  ["$label", "hello world"],
]);

function shapes(text: string, flash: boolean) {
  let tokens = normalizeScript(tokenize(text), STRINGS);
  if (flash) tokens = normalizeFlash(tokenize(text));
  return statements(tokens).map((statement) => statement.shape);
}

test("a converted statement and its Flash source share one shape", () => {
  const script = "if(mc[$horizontalKey]>=cx+1)\nif(mc.$sit!=0)\n$hit=true;";
  const flash = "if(this.mc.x >= param3 + 1)\n{\nif(param1.sit != 0)\n{\nthis.hup = true;\n}\n}";
  deepStrictEqual(shapes(script, false), shapes(flash, true));
});

test("a _strings.js key used as a property becomes that property", () => {
  const tokens = normalizeScript(tokenize("mc[$horizontalKey]"), STRINGS);
  deepStrictEqual(
    tokens.map((token) => token.value),
    ["mc", ".", "x"],
  );
  strictEqual(tokens[2].original, "$horizontalKey");
});

test("strict and loose equality share one shape", () => {
  deepStrictEqual(shapes("$speed===1", false), shapes("speed == 1", true));
});

test("Flash type annotations are dropped from declarations", () => {
  deepStrictEqual(shapes("let $count=0;", false), shapes("var count:int = 0;", true));
});

test("statement matching keeps order and skips unmatched statements", () => {
  const first = statements(normalizeScript(tokenize("a=1;b=2;c(3);"), STRINGS));
  const second = statements(normalizeFlash(tokenize("a=1;extra(9,9);b=2;c(3);")));
  deepStrictEqual(matchStatements(first, second), [
    [0, 0],
    [1, 2],
    [2, 3],
  ]);
});

test("Flash names become snake_case Rust names", () => {
  deepStrictEqual(
    ["PlayerLogic", "MP_myid", "GSPEED2", "atox", "LITE_PHYS", "PhysHit", "_x", "i", "type"].map(rustName),
    ["player_logic", "mp_myid", "gspeed2", "atox", "lite_phys", "phys_hit", "", "", "r#type"],
  );
});

function row(kind: NameRow["kind"], obfuscated: string, rust: string): NameRow {
  return {
    kind,
    obfuscated,
    rust,
    flash: "",
    script_line: null,
    flash_line: null,
    source: "manual",
    evidence: "test",
  };
}

test("the map refuses duplicate and invalid Rust names", () => {
  throws(() => validateMap([row("global", "$first", "speed"), row("function", "$second", "speed")]));
  throws(() => validateMap([row("global", "$first", "x")]));
  throws(() => validateMap([row("global", "$first", "Speed")]));
  validateMap([row("global", "$first", "speed"), row("property", "$second", "speed")]);
});
