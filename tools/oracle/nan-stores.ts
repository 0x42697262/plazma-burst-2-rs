/**
 * Print what the pinned browser's V8 keeps of a NaN a store writes: the
 * bits of `1-undefined` (`fffefffffff6ffff`, tools/oracle/nan-bits.ts)
 * read back after each kind of store the game makes.
 *
 *     PB2_CHROMIUM=<headless shell> node tools/oracle/nan-stores.ts
 *
 * V8 (b976f35da835, the revision Chrome 156.0.8078.4 pins in its DEPS)
 * writes a NaN as the canonical `7ff8000000000000` where its runtime
 * stores a number into a field it keeps as a double: adding the property
 * (`TryFastAddDataProperty`, src/objects/js-objects.cc:3736–3741),
 * preparing the store (`LookupIterator::PrepareForDataProperty`,
 * src/objects/lookup.cc:483–487) and writing it
 * (`LookupIterator::WriteDataValue`, lookup.cc:1198–1203), and where it
 * writes an element of an array of doubles (`FixedDoubleArray::set`,
 * src/objects/fixed-primitive-array-inl.h:187–193): the patterns
 * `kHoleNanInt64` and `kUndefinedNanInt64` mark a hole and `undefined`
 * there, so no other NaN may keep its bits. The store handlers of the
 * inline caches write the number as it is or silenced
 * (`Float64SilenceNaN`, src/ic/accessor-assembler.cc:1956–1967 and
 * 2004–2006; on x64 `x-0`, src/compiler/backend/x64/code-generator-x64.cc:
 * 3311–3314), which keeps a quiet NaN's bits. A store reaches the runtime
 * where no handler takes it: a property no object has added there yet, a
 * field still constant (written once: the handlers leave a constant field
 * to the runtime, accessor-assembler.cc:1964, 2028, 2037), a value the
 * field's representation does not hold (a small integer field given a
 * NaN), or a store site whose cache does not hold the object's map and
 * name yet. A dictionary-mode object, a field that holds any value and
 * an array of other values keep the bits.
 *
 * A keyed store (`object[key]=value`, the level variables' stores) makes
 * the object a dictionary when it adds a property past 19 fields
 * (`Map::TooManyFastProperties`, src/objects/map-inl.h:319–328: 4 fields
 * in the object, 15 in its property array), printed as `fastAfter`.
 *
 * A function gets its feedback vector, and its store sites their caches,
 * only after it has run a while (lazy feedback allocation): the game's
 * trigger runner gets it in its first call, as its loop is long. The
 * cases under `sites` give a fresh store site its vector with
 * `%EnsureFeedbackVectorForFunction`, a natives call this probe's own
 * script makes; Chrome starts with `--allow-natives-syntax` for it, which
 * no capture uses. Each site has a source text of its own: closures of one
 * text share their feedback. A double field written twice keeps a NaN's bits
 * unless the store is the site's first (`firstRunOfSite`); a site whose store
 * moved a small integer field to doubles caches the object's new map, so
 * its next store keeps the bits (`smallIntegerThenDouble`). An array of
 * doubles takes the canonical NaN at a site's first store and keeps the
 * bits at its next (`doubleArraySecondRunOfSite`), whatever the first
 * stored (`doubleArrayDefaultNaNAfterNumber`: `Infinity*0` and
 * `Infinity-Infinity` give x64's default NaN `fff8000000000000`,
 * `defaultNaN`); a property of an object that became a dictionary keeps
 * them at a site's first store (`dictionaryFieldDefaultNaN`), as the
 * characters' `hea`, `hmax` and `x` do in the game
 * (target/custom-trigger26).
 */
import { chromium } from "playwright-core";
import { launch, version } from "#oracle/browser";

const sites = await chromium.launch({
  executablePath: process.env.PB2_CHROMIUM,
  args: ["--js-flags=--allow-natives-syntax"],
});
try {
  if (sites.version() !== version) throw Error("Expected Chrome " + version);
  const page = await sites.newPage();
  const found = await page.evaluate(`(() => {
    const view = new Float64Array(1);
    const words = new Uint32Array(view.buffer);
    const bits = value => { view[0] = value; return words[1].toString(16).padStart(8, "0") + words[0].toString(16).padStart(8, "0"); };
    const holder = {};
    const missing = holder.missing;
    const makeNaN = () => 1 - missing;
    let made = 0;
    const newSite = () => { made++; const store = new Function("object", "key", "value", "object[key]=value;//" + made); %EnsureFeedbackVectorForFunction(store); return store; };
    const twice = () => { const object = {}; object.field = 1.5; object.field = 2.5; return object; };
    const found = {};
    { const store = newSite(); const object = twice(); store(object, "field", makeNaN()); found.firstRunOfSite = bits(object.field); }
    { const store = newSite(); const object = twice(); store(object, "field", 3.5); store(object, "field", makeNaN()); found.sameNameAndMap = bits(object.field); }
    { const store = newSite(); const object = twice(); object.other = 1; store(object, "other", 2); store(object, "field", makeNaN()); found.otherName = bits(object.field); }
    { const store = newSite(); const object = twice(); const other = twice(); other.more = 1; store(other, "field", 3.5); store(object, "field", makeNaN()); found.otherMap = bits(object.field); }
    { const store = newSite(); const object = {}; store(object, "first", 1); store(object, "added", makeNaN()); found.newPropertyAtSiteThatRan = bits(object.added); }
    { const store = newSite(); const object = {}; store(object, "field", 1); store(object, "field", 3); store(object, "field", 0.5); store(object, "field", makeNaN()); found.smallIntegerThenDouble = bits(object.field); }
    { const store = newSite(); const array = [1.5, 2.5]; store(array, 0, makeNaN()); found.doubleArrayFirstRunOfSite = bits(array[0]); }
    { const store = newSite(); const array = [1.5, 2.5]; store(array, 0, makeNaN()); store(array, 1, makeNaN()); found.doubleArraySecondRunOfSite = bits(array[1]); }
    { const store = newSite(); const array = [1.5, 2.5]; store(array, 0, 3.5); store(array, 1, Infinity - Infinity * Math.max(1, array.length)); found.doubleArrayDefaultNaNAfterNumber = bits(array[1]); }
    { const store = newSite(); const object = { hea: 1.5, other: 2.5 }; const many = {}; for (let index = 0; index < 40; index++) store(many, "p" + index, index + 0.5); store(many, "hea", 1.5); store(many, "hea", 2.5); store(many, "hea", Infinity * (array => array.length - 1)([0])); found.dictionaryFieldDefaultNaN = bits(many.hea); found.defaultNaN = bits(Infinity * (array => array.length - 1)([0])); }
    return found;
  })()`);
  console.log(JSON.stringify({ sites: found }, null, 1));
} finally {
  await sites.close();
}

const browser = await launch(false, 0, true);
try {
  const page = await browser.newPage();
  const result = await page.evaluate(() => {
    const view = new Float64Array(1);
    const words = new Uint32Array(view.buffer);
    const bits = (value: unknown) => {
      if (typeof value !== "number") return typeof value;
      view[0] = value;
      return (words[1] ?? 0).toString(16).padStart(8, "0") + (words[0] ?? 0).toString(16).padStart(8, "0");
    };
    const holder: Record<string, unknown> = {};
    const missing = holder.missing as number;
    const makeNaN = () => 1 - missing;
    type Store = (object: Record<string, unknown>, key: string, value: unknown) => void;
    let made = 0;
    const newSite = () => {
      made++;
      return new Function("object", "key", "value", "object[key]=value;//" + made) as Store;
    };
    const warmSite = () => {
      const store = newSite();
      const scratch: Record<string, unknown> = {};
      for (let round = 0; round < 20; round++) store(scratch, "w" + round, round);
      return store;
    };
    const found: Record<string, string> = { computed: bits(makeNaN()) };
    {
      const store = newSite();
      const object: Record<string, unknown> = {};
      store(object, "added", makeNaN());
      found.newProperty = bits(object.added);
      store(object, "constant", 1.5);
      store(object, "constant", makeNaN());
      found.constantDoubleField = bits(object.constant);
      store(object, "small", 1);
      store(object, "small", makeNaN());
      found.smallIntegerField = bits(object.small);
      store(object, "text", "abc");
      store(object, "text", makeNaN());
      found.textField = bits(object.text);
      store(object, "nothing", undefined);
      store(object, "nothing", makeNaN());
      found.undefinedField = bits(object.nothing);
      store(object, "5", makeNaN());
      found.indexName = bits(object["5"]);
    }
    {
      const store = newSite();
      const object: Record<string, unknown> = {};
      store(object, "mutable", 1.5);
      store(object, "mutable", 2.5);
      store(object, "mutable", makeNaN());
      found.mutableDoubleFieldGenericStore = bits(object.mutable);
      const warm = warmSite();
      const other: Record<string, unknown> = {};
      warm(other, "mutable", 1.5);
      warm(other, "mutable", 2.5);
      warm(other, "mutable", makeNaN());
      found.mutableDoubleFieldMegamorphicSite = bits(other.mutable);
      const fresh = newSite();
      for (let round = 0; round < 10; round++) fresh({}, "x", round);
      const third: Record<string, unknown> = {};
      warm(third, "late", 1.5);
      warm(third, "late", 2.5);
      fresh(third, "late", makeNaN());
      found.mutableDoubleFieldFirstStoreAtSite = bits(third.late);
    }
    {
      const store = newSite();
      const object: Record<string, unknown> = {};
      let fastAfter = 0;
      for (let index = 0; index < 19; index++) store(object, "p" + index, index + 0.5);
      fastAfter = Object.keys(object).length;
      store(object, "p19", makeNaN());
      found.twentiethProperty = bits(object.p19);
      store(object, "p20", makeNaN());
      found.dictionaryProperty = bits(object.p20);
      found.fastAfter = String(fastAfter);
    }
    {
      const smallIntegers: unknown[] = [1, 2];
      smallIntegers[0] = makeNaN();
      found.smallIntegerArray = bits(smallIntegers[0]);
      const doubles: unknown[] = [1.5, 2.5];
      doubles[0] = makeNaN();
      found.doubleArray = bits(doubles[0]);
      const texts: unknown[] = ["a", "b"];
      texts[0] = makeNaN();
      found.textArray = bits(texts[0]);
      const empty: unknown[] = [];
      empty.push(makeNaN());
      found.emptyArrayPush = bits(empty[0]);
      const typed = new Float64Array(1);
      typed[0] = makeNaN();
      found.float64Array = bits(typed[0]);
    }
    return found;
  });
  console.log(JSON.stringify(result, null, 1));
} finally {
  await browser.close();
}
