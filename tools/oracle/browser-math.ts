/**
 * Record the `Math` functions the game calls, and the number conversions the
 * Rust port carries (`value | 0`, `parseInt`, `parseFloat`), in the pinned
 * Chrome on a blank page, and write them as hexadecimal binary64 words:
 * `<function> <input> [<second input>] <result>` after a schema line.
 *
 * The inputs are the same on every run: signed zeros, infinities, two NaN
 * patterns (`7ff8…` and the x64 default `fff8…`), subnormals, the
 * bounds of each implementation's branches, the ranges the game passes
 * (angles, distances, positions, speed factors) and log-uniform draws of a
 * fixed xorshift generator. Each function is called from a page function
 * that V8 compiled with the tier `--tier` names before each call
 * (`turbofan` by default, the code the game's hot loops run; `maglev` or
 * `interpreter` for a comparison), with natives syntax and without
 * concurrent compilation, so the results do not depend on timing.
 *
 * Usage:
 *   PB2_CHROMIUM=<chrome-headless-shell> node tools/oracle/browser-math.ts
 *     [--scale <n>] [--tier interpreter|maglev|turbofan] [--pairs <file>]
 *     [--output <file>]
 *
 * By default it writes crates/js_number/tests/fixtures/browser-math.txt;
 * `--scale 100` multiplies the random draws for an audit kept in `target/`.
 * `--pairs <file>` records `Math.pow` instead for the base and exponent
 * words of each line of the file.
 */
import { readFile, writeFile } from "node:fs/promises";
import { parseArgs } from "node:util";
import { chromium } from "playwright-core";
import { version } from "#oracle/browser";

const header = "schema_version 1";
const { values: options } = parseArgs({
  options: {
    scale: { type: "string", default: "1" },
    tier: { type: "string", default: "turbofan" },
    pairs: { type: "string" },
    output: { type: "string", default: "crates/js_number/tests/fixtures/browser-math.txt" },
  },
});
const scale = Number(options.scale);
if (!["interpreter", "maglev", "turbofan"].includes(options.tier)) throw Error("--tier takes interpreter, maglev or turbofan");
if (!Number.isInteger(scale) || scale < 1) throw Error("--scale takes a positive integer");

const view = new DataView(new ArrayBuffer(8));
const toHex = (value: number) => {
  view.setFloat64(0, value);
  return view.getBigUint64(0).toString(16).padStart(16, "0");
};

let state = 0x9e3779b97f4a7c15n;
const mask = (1n << 64n) - 1n;
const nextWord = () => {
  state ^= (state << 13n) & mask;
  state ^= state >> 7n;
  state ^= (state << 17n) & mask;
  return state;
};
const uniform = () => Number(nextWord() >> 11n) / 2 ** 53;
const between = (low: number, high: number) => low + (high - low) * uniform();
const logUniform = (lowExponent: number, highExponent: number) => {
  const magnitude = 2 ** between(lowExponent, highExponent);
  return uniform() < 0.5 ? -magnitude : magnitude;
};
const integerBetween = (low: number, high: number) => Math.floor(between(low, high + 1));
const neighbors = (value: number) => {
  view.setFloat64(0, value);
  const bits = view.getBigUint64(0);
  const result = [value];
  for (const step of [-2n, -1n, 1n, 2n]) {
    const moved = bits + step;
    if (moved < 0n || moved > mask) continue;
    view.setBigUint64(0, moved);
    const neighbor = view.getFloat64(0);
    if (!Number.isNaN(neighbor)) result.push(neighbor);
  }
  return result;
};

const nanPatterns = ["7ff8000000000000", "fff8000000000000"];
const fromHex = (text: string) => {
  view.setBigUint64(0, BigInt("0x" + text));
  return view.getFloat64(0);
};
const specialValues = [
  0,
  -0,
  Infinity,
  -Infinity,
  5e-324,
  -5e-324,
  2.2250738585072009e-308,
  -2.2250738585072009e-308,
  2.2250738585072014e-308,
  -2.2250738585072014e-308,
  Number.MAX_VALUE,
  -Number.MAX_VALUE,
  1,
  -1,
  0.5,
  -0.5,
  2 ** -26,
  2 ** -27,
  2 ** 30,
  -(2 ** 30),
  2 ** 31,
  -(2 ** 31),
  2 ** 32,
  2 ** 52,
  -(2 ** 52),
  2 ** 53,
  2 ** 1023,
  1e21,
  1e-6,
  1e-7,
].flatMap(neighbors);
const special = () => [...nanPatterns, ...specialValues.map(toHex)];

const unary = new Map<string, string[]>();
const binary = new Map<string, [string, string][]>();
const addUnary = (name: string, values: number[]) => {
  const list = unary.get(name) ?? special();
  unary.set(name, [...list, ...values.map(toHex)]);
};
const repeat = (count: number, draw: () => number) => Array.from({ length: count * scale }, draw);

const quarterTurns = Array.from({ length: 257 }, (_, index) => ((index - 128) * Math.PI) / 4).flatMap(neighbors);
const degrees = Array.from({ length: 1441 }, (_, index) => ((index - 720) * Math.PI) / 180);
const tinyNormals = () => repeat(100, () => logUniform(-1022, -1017));
for (const name of ["sin", "cos"]) {
  addUnary(name, [
    ...tinyNormals(),
    ...[2 ** -26, 2 ** -27, 2 ** -26.5].flatMap(neighbors),
    ...quarterTurns,
    ...degrees.filter((_, index) => index % 3 === (name === "sin" ? 0 : 1)),
    ...[2 ** 30, 2 ** 31, 1e6, 1e9, 1e15, 1e300].flatMap(neighbors),
    ...repeat(300, () => between(-2 * Math.PI, 2 * Math.PI)),
    ...repeat(200, () => between(-1000, 1000)),
    ...repeat(100, () => integerBetween(0, 1000000) * 0.25),
    ...repeat(100, () => integerBetween(-100000, 100000) * 0.775),
    ...repeat(300, () => logUniform(-40, 70)),
    ...repeat(60, () => logUniform(-1074, 1023)),
  ]);
}
for (const name of ["asin", "acos"]) {
  addUnary(name, [
    ...tinyNormals(),
    ...repeat(600, () => between(-1, 1)),
    ...repeat(300, () => logUniform(-60, 0)),
    ...repeat(100, () => 1 - Math.abs(logUniform(-53, -10))),
  ]);
}
addUnary("sqrt", [
  ...Array.from({ length: 200 }, (_, index) => index * index).flatMap(neighbors),
  ...repeat(600, () => integerBetween(0, 100000000)),
  ...repeat(600, () => between(0, 4000000)),
  ...repeat(400, () => Math.abs(logUniform(-1074, 1023))),
  ...repeat(100, () => -Math.abs(logUniform(-60, 60))),
]);
for (const name of ["floor", "ceil", "round"]) {
  addUnary(name, [
    ...Array.from({ length: 81 }, (_, index) => (index - 40) * 0.5).flatMap(neighbors),
    ...repeat(500, () => between(-10000, 10000)),
    ...repeat(500, () => integerBetween(-20000, 20000) * 0.5),
    ...repeat(400, () => logUniform(-60, 60)),
    ...repeat(100, () => logUniform(-1074, 1023)),
  ]);
}
for (const name of ["abs", "sign", "int32", "parseInt", "parseFloat"]) {
  addUnary(name, [
    ...repeat(500, () => between(-10000, 10000)),
    ...repeat(500, () => logUniform(-30, 80)),
    ...repeat(300, () => logUniform(-1074, 1023)),
    ...repeat(100, () => integerBetween(-(2 ** 40), 2 ** 40) + 0.5),
  ]);
}

const specialPairs = () => {
  const list = [...nanPatterns, ...[0, -0, Infinity, -Infinity, 1, -1, 0.5, -0.5, 5e-324, 2, -2, 3].map(toHex)];
  return list.flatMap(left => list.map(right => [left, right] as [string, string]));
};
const addBinary = (name: string, pairs: [number, number][]) => {
  const list = binary.get(name) ?? specialPairs();
  binary.set(name, [...list, ...pairs.map(([left, right]) => [toHex(left), toHex(right)] as [string, string])]);
};
const pairs = (count: number, draw: () => [number, number]) => Array.from({ length: count * scale }, draw);
addBinary("atan2", [
  ...pairs(600, () => [integerBetween(-2000, 2000), integerBetween(-2000, 2000)]),
  ...pairs(600, () => [between(-2000, 2000), between(-2000, 2000)]),
  ...pairs(200, () => [between(-1, 1), between(-1, 1)]),
  ...pairs(200, () => {
    const large = logUniform(-10, 40);
    return [large * logUniform(-80, -50), large];
  }),
  ...pairs(200, () => {
    const large = logUniform(-10, 40);
    return [large, large * logUniform(-80, -50)];
  }),
  ...pairs(200, () => [logUniform(-1074, 1023), logUniform(-1074, 1023)]),
  ...pairs(200, () => {
    const large = between(-2, 2);
    return [large * 2 ** between(-1023, -1017) * (uniform() < 0.5 ? -1 : 1), large];
  }),
]);
for (const name of ["min", "max"]) {
  addBinary(name, [
    ...pairs(800, () => [between(-1000, 1000), between(-1000, 1000)]),
    ...pairs(200, () => {
      const value = between(-1000, 1000);
      return [value, value];
    }),
  ]);
}
addBinary("pow", [
  ...pairs(400, () => [0.95, between(0, 10)]),
  ...pairs(200, () => [[0.9, 0.98, 0.99, 0.8, 0.5][integerBetween(0, 4)] ?? 0.9, between(-30, 30)]),
  ...pairs(600, () => [between(0, 2), between(-20, 20)]),
  ...pairs(300, () => [between(-100, 100), integerBetween(-12, 12)]),
  ...pairs(200, () => [Math.abs(logUniform(-200, 200)), between(-5, 5)]),
  ...pairs(100, () => [between(-1000, 1000), 2]),
  ...pairs(100, () => [between(0, 1e6), 0.5]),
  ...nanPatterns.flatMap(nan => [
    [fromHex(nan), 2],
    [fromHex(nan), 0.5],
    [fromHex(nan), 0],
  ] as [number, number][]),
]);

const listed = options.pairs
  ? (await readFile(options.pairs, "utf8"))
      .trim()
      .split("\n")
      .map(row => ["pow", row.split(" ")] as [string, string[]])
  : undefined;
const requests: [string, string[]][] = listed ?? [
  ...[...unary].flatMap(([name, list]) => list.map(input => [name, [input]] as [string, string[]])),
  ...[...binary].flatMap(([name, list]) => list.map(([left, right]) => [name, [left, right]] as [string, string[]])),
];

const executablePath = process.env.PB2_CHROMIUM;
if (!executablePath) throw Error("Set PB2_CHROMIUM");
const flags = "--js-flags=--allow-natives-syntax --no-concurrent-recompilation";
const browser = await chromium.launch({ executablePath, timeout: 30000, args: ["--enable-unsafe-swiftshader", flags] });
try {
  if (browser.version() !== version) throw Error("Expected Chrome " + version);
  const page = await browser.newPage();
  const results = await page.evaluate(
    ([list, tier]) => {
      const dataView = new DataView(new ArrayBuffer(8));
      const read = (text: string) => {
        dataView.setBigUint64(0, BigInt("0x" + text));
        return dataView.getFloat64(0);
      };
      const write = (value: number) => {
        dataView.setFloat64(0, value);
        return dataView.getBigUint64(0).toString(16).padStart(16, "0");
      };
      const bodies: Record<string, string> = {
        sin: "return Math.sin(first)",
        cos: "return Math.cos(first)",
        asin: "return Math.asin(first)",
        acos: "return Math.acos(first)",
        sqrt: "return Math.sqrt(first)",
        floor: "return Math.floor(first)",
        ceil: "return Math.ceil(first)",
        round: "return Math.round(first)",
        abs: "return Math.abs(first)",
        sign: "return Math.sign(first)",
        int32: "return first | 0",
        parseInt: "return parseInt(first)",
        parseFloat: "return parseFloat(first)",
        atan2: "return Math.atan2(first, second)",
        min: "return Math.min(first, second)",
        max: "return Math.max(first, second)",
        pow: "return Math.pow(first, second)",
      };
      const prepare = new Function("call", "%PrepareFunctionForOptimization(call)");
      const status = new Function("call", "return %GetOptimizationStatus(call)") as (call: unknown) => number;
      const optimize = new Function(
        "call",
        tier === "maglev" ? "%OptimizeMaglevOnNextCall(call)" : "%OptimizeFunctionOnNextCall(call)",
      );
      const tierBit = tier === "maglev" ? 16 : 32;
      const functions = new Map<string, (first: number, second: number) => number>();
      for (const [name, body] of Object.entries(bodies)) {
        const call = new Function("first", "second", body) as (first: number, second: number) => number;
        prepare(call);
        for (let round = 0; round < 50; round++) call(0.5 + (round % 7), 1.5);
        functions.set(name, call);
      }
      let reoptimized = 0;
      const rows = list.map(([name, inputs]) => {
        const call = functions.get(name);
        if (!call) throw Error("Unknown function " + name);
        if (tier !== "interpreter" && (status(call) & tierBit) === 0) {
          prepare(call);
          optimize(call);
          reoptimized++;
        }
        const result = call(read(inputs[0] ?? ""), read(inputs[1] ?? "0000000000000000"));
        return [name, ...inputs, write(result)].join(" ");
      });
      return { rows, reoptimized };
    },
    [requests, options.tier] as const,
  );
  await writeFile(options.output, [header, ...results.rows].join("\n") + "\n", { flag: "w" });
  console.log(
    "Wrote " + results.rows.length + " rows to " + options.output + " (" + options.tier + ", " +
      results.reoptimized + " optimizations)",
  );
} finally {
  await browser.close();
}
