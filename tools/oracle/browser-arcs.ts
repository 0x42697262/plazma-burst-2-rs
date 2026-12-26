/**
 * Record `Math.asin` and `Math.acos` in the pinned Chrome on a blank page,
 * for the inputs of crates/js_number/tests/fixtures/node-asin-acos.txt, and
 * write crates/js_number/tests/fixtures/browser-asin-acos.txt in the same
 * schema. Each function is called once per input from a page function that
 * first ran 20,000 times on one half, so the recorded results come from the
 * optimized code the game's hot loops run.
 *
 * Usage: PB2_CHROMIUM=<chrome-headless-shell> node tools/oracle/browser-arcs.ts
 */
import { readFile, writeFile } from "node:fs/promises";
import { launch } from "#oracle/browser";

const source = "crates/js_number/tests/fixtures/node-asin-acos.txt";
const output = "crates/js_number/tests/fixtures/browser-asin-acos.txt";
const header = "schema_version 1";

const rows = (await readFile(source, "utf8")).trim().split("\n");
if (rows[0] !== header) throw Error("Unknown schema");
const inputs = rows.slice(1).map(row => {
  const [kind, input] = row.split(" ");
  if (kind !== "asin" && kind !== "acos") throw Error("Unknown row " + row);
  return [kind, input];
});

const browser = await launch();
try {
  const page = await browser.newPage();
  const results = await page.evaluate((list) => {
    const view = new DataView(new ArrayBuffer(8));
    const fromHex = (text) => {
      view.setBigUint64(0, BigInt("0x" + text));
      return view.getFloat64(0);
    };
    const toHex = (value) => {
      view.setFloat64(0, value);
      return view.getBigUint64(0).toString(16).padStart(16, "0");
    };
    const arcSine = (value) => Math.asin(value);
    const arcCosine = (value) => Math.acos(value);
    for (let index = 0; index < 20000; index++) {
      arcSine(0.5);
      arcCosine(0.5);
    }
    return list.map(([kind, input]) => {
      const value = fromHex(input);
      const result = kind === "asin" ? arcSine(value) : arcCosine(value);
      return [kind, input, toHex(result)].join(" ");
    });
  }, inputs);
  await writeFile(output, [header, ...results].join("\n") + "\n", { flag: "w" });
  console.log("Wrote " + results.length + " rows to " + output);
} finally {
  await browser.close();
}
