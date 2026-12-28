/**
 * Print what the pinned browser's V8 keeps of a NaN stored into objects
 * of one object literal, as the voice case 198 makes them
 * (`{pitch:1,volume:1,voice:"English",rate:1}`) and the voice cases store
 * into them (`o.volume=v`):
 *
 *     PB2_CHROMIUM=<headless shell> node tools/oracle/literal-maps.ts
 *
 * Every object a literal makes shares the literal's maps (`sameMapBefore`,
 * `sameMapAfter`), and a field's representation and constness belong to
 * the map: once a store made the field a double one written twice, a NaN
 * a store site that saw the first object stores into a second keeps its
 * bits, whether that object was made after (`objectMadeAfterDoubleConst`,
 * `objectMadeAfterDoubleMutable`) or before the first store
 * (`objectMadeBeforeFirstStore`: V8 moves an object on a deprecated map to
 * the current one and the site's handler takes the store). A fresh
 * object's first store of a NaN into a small integer field, and a store
 * site's first store, give the canonical NaN (`freshLiteralFirstStore`,
 * `literalOtherSiteThenNew`). `level_variables::PlainObject::literal`
 * and `store_object_property` model it; `nan-stores.ts` describes the
 * natives call the store sites take their feedback vectors with.
 */
import { version } from "#oracle/browser";
import { chromium } from "playwright-core";
const browser = await chromium.launch({ executablePath: process.env.PB2_CHROMIUM, args: ["--js-flags=--allow-natives-syntax"] });
try {
  if (browser.version() !== version) throw Error("Expected Chrome " + version);
  const page = await browser.newPage();
  const found = await page.evaluate(`(() => {
    const view = new Float64Array(1);
    const words = new Uint32Array(view.buffer);
    const bits = value => { view[0] = value; return words[1].toString(16).padStart(8, "0") + words[0].toString(16).padStart(8, "0"); };
    const holder = {};
    const missing = holder.missing;
    const makeNaN = () => 1 - missing;
    let made = 0;
    const newSite = () => { made++; const store = new Function("o", "v", "o.volume=v;//" + made); %EnsureFeedbackVectorForFunction(store); return store; };
    const newMaker = () => { made++; const make = new Function("return {pitch" + made + ":1,volume:1,voice:'English',rate:1};//" + made); %EnsureFeedbackVectorForFunction(make); return make; };
    const found = { computed: bits(makeNaN()) };
    { const make = newMaker(); const store = newSite(); const a = make(); store(a, 0.5); store(a, 0.25); const b = make(); found.sameMapAfter = String(%HaveSameMap(a, b)); store(b, makeNaN()); found.objectMadeAfterDoubleMutable = bits(b.volume); }
    { const make = newMaker(); const store = newSite(); const a = make(); const b = make(); found.sameMapBefore = String(%HaveSameMap(a, b)); store(a, 0.5); store(a, 0.25); store(b, makeNaN()); found.objectOnDeprecatedMap = bits(b.volume); store(b, makeNaN()); found.objectOnDeprecatedMapSecondStore = bits(b.volume); }
    { const one = newMaker(); const key = made; const store = newSite(); const a = one(); store(a, 0.5); store(a, 0.25); const sameKeys = new Function("return {pitch" + key + ":1,volume:1,voice:'English',rate:1};//other" + made); %EnsureFeedbackVectorForFunction(sameKeys); const b = sameKeys(); found.otherLiteralSameKeysSameMap = String(%HaveSameMap(a, b)); store(b, makeNaN()); found.otherLiteralSameKeys = bits(b.volume); }
    { const make = newMaker(); const store = newSite(); const a = make(); store(a, 0.5); const b = make(); store(b, makeNaN()); found.objectMadeAfterDoubleConst = bits(b.volume); }
    { const make = newMaker(); const other = newSite(); const store = newSite(); const a = make(); other(a, 0.5); other(a, 0.25); const b = make(); store(b, 0.75); store(b, makeNaN()); found.otherSiteMadeMutable = bits(b.volume); }
    { const make = newMaker(); const store = newSite(); const a = make(); store(a, 0.5); store(a, 0.25); const b = make(); store(b, 0.75); store(b, makeNaN()); found.madeAfterSecondStore = bits(b.volume); }
    { const make = newMaker(); const store = newSite(); const a = make(); store(a, makeNaN()); found.freshLiteralFirstStore = bits(a.volume); }
    { const make = newMaker(); const store = newSite(); const a = make(); store(a, 0.5); store(a, makeNaN()); found.literalAfterOneDouble = bits(a.volume); }
    { const store = newSite(); const a = {}; a.pitch = 1; a.volume = 1; store(a, 0.5); store(a, makeNaN()); found.plainAfterOneDouble = bits(a.volume); }
    { const store = newSite(); const a = {}; a.pitch = 1; a.volume = 1; store(a, makeNaN()); found.plainFirstStore = bits(a.volume); }
    { const make = newMaker(); const store = newSite(); const a = make(); const other = newSite(); other(a, 0.5); store(a, makeNaN()); found.literalOtherSiteThenNew = bits(a.volume); }
    { const make = newMaker(); const a = make(); const keyed = new Function("o","k","v","o[k]=v;//" + (++made)); %EnsureFeedbackVectorForFunction(keyed); keyed(a, "volume", makeNaN()); found.literalKeyedFirst = bits(a.volume); }
    return found;
  })()`);
  console.log(JSON.stringify(found, null, 1));
} finally { await browser.close(); }
