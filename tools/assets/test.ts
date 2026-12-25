import { test } from "node:test";
import { deepStrictEqual, strictEqual, throws } from "node:assert";
import { serializeSheet, sheetData, sheetText } from "#assets/convert";

const SCRIPT = [
  "(function(window) {",
  "Gun_instance_1 = function() {",
  "\tthis.initialize();",
  "}",
  "Gun_instance_1._SpriteSheet = new SpriteSheet({images: [\"guns.png\"], frames: [[1,1,178,76,0,53.4,33.8],[0,0,0,0,0,0,0]]});",
  "Hand._SpriteSheet = new SpriteSheet({images: [\"guns.png\"], frames: [[2,3,4,5,0,-0.25,1]]});",
  "}(window));",
].join("\n");

test("a sheet script gives its picture and each symbol's frames and line, in order", () => {
  deepStrictEqual(sheetData(SCRIPT), {
    schema_version: 1,
    image: "guns.png",
    parts: [
      { symbol: "Gun_instance_1", line: 5, frames: [[1, 1, 178, 76, 0, 53.4, 33.8], [0, 0, 0, 0, 0, 0, 0]] },
      { symbol: "Hand", line: 6, frames: [[2, 3, 4, 5, 0, -0.25, 1]] },
    ],
  });
});

test("a sheet script stored in every second character reads as the page reads it", () => {
  const wide = "\ufffd\ufffd" + [..."(abc"].map((character) => character + "\u0000").join("");
  strictEqual(sheetText(wide), "(abc");
  throws(() => sheetText("xyz"));
});

test("two pictures in one sheet, or none of its declarations, are refused", () => {
  throws(() => sheetData(SCRIPT.replace("[\"guns.png\"], frames: [[2", "[\"other.png\"], frames: [[2")));
  throws(() => sheetData("(function(window) {}(window));"));
});

test("the sheet data is written one symbol per line and reads back the same numbers", () => {
  const text = serializeSheet(sheetData(SCRIPT));
  strictEqual(text.split("\n").filter((line) => line.includes("\"symbol\"")).length, 2);
  deepStrictEqual(JSON.parse(text), sheetData(SCRIPT));
});
