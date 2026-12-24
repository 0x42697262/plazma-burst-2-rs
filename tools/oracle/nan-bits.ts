/**
 * Print the bits of the NaNs the pinned browser's V8 makes: `Number(undefined)`,
 * arithmetic on `undefined`, the sum of ten `undefined` properties and the
 * gun checksum's hash of it (frame2.js:37893, 38124–38141), interpreted and
 * after optimization, and a NaN stored into a double array.
 *
 *     PB2_CHROMIUM=<headless shell> node tools/oracle/nan-bits.ts
 *
 * A script cannot tell NaNs apart, but the whole-frame samples read every
 * number's bits through a `Float64Array` (sample-values.ts `encode`), so
 * crates/game keeps the engine's: `UNDEFINED_NUMBER` in
 * crates/game/src/script_value.rs.
 */
import { launch } from "#oracle/browser";

const browser = await launch(false, 0, true);
try {
  const page = await browser.newPage();
  const result = await page.evaluate(() => {
    const view = new Float64Array(1);
    const words = new Uint32Array(view.buffer);
    const bits = (value: number) => {
      view[0] = value;
      return (words[1] ?? 0).toString(16).padStart(8, "0") + (words[0] ?? 0).toString(16).padStart(8, "0");
    };
    type Plain = Record<string, number>;
    const tenSum = (gun: Plain) =>
      gun.onshot + gun.onreload + gun.speed + gun.recoil + gun.knockback + gun.idd + gun.command + gun.power + gun.frame + gun.picken_by;
    const hash = (value: number, index: number) => value * (1.223 + Math.sin(index * 0.775)) + index * 31.101;
    const plain = new Object() as Plain;
    plain.io = 0;
    const undefinedValue = plain.missing as number;
    const interpreted = {
      numberOfUndefined: bits(Number(undefinedValue)),
      undefinedPlusOne: bits(undefinedValue + 1),
      undefinedTimesTwo: bits(undefinedValue * 2),
      tenUndefined: bits(tenSum(plain)),
      hashOfTen: bits(hash(tenSum(plain), 107)),
      literal: bits(NaN),
      squareRootOfMinusOne: bits(Math.sqrt(-1)),
    };
    for (let round = 0; round < 300000; round++) hash(tenSum(plain), 107);
    const optimized = { tenUndefined: bits(tenSum(plain)), hashOfTen: bits(hash(tenSum(plain), 107)) };
    const doubles = [1.5, 2.5];
    doubles[0] = hash(tenSum(plain), 107);
    return { interpreted, optimized, storedInDoubleArray: bits(doubles[0] ?? 0) };
  });
  console.log(JSON.stringify(result, null, 1));
} finally {
  await browser.close();
}
