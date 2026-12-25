import { test } from "node:test";
import { deepStrictEqual, strictEqual, throws } from "node:assert";
import { declaration, implementedType, outline } from "#mapping/outline";
import { lineRanges, parseFlash, parseOriginal, splitCitations } from "#mapping/citations";
import { isObfuscated, rewriteLines, rewriteText, units, wrap, type ProseContext } from "#mapping/prose";
import { emptyTable, flashAliases, harnessNames, itemNames, offer, proseAliases, stringNames, stringValue, uniqueNames } from "#mapping/names";
import { canonicalLines, incompleteLines, rangesText } from "#mapping/mapping";
import { addSite, referencedSites, siteProblems, type SitesTable } from "#mapping/sites";
import { place, placeOf, placeProblems } from "#mapping/places";

const NAMES = new Map([
  ["$0Мpеol", "player_logic"],
  ["$pAе0e", "vtr_i2"],
  ["$ооМHHc", "gameplay_song"],
  ["$ММ", "multiplayer"],
  ["$eA0рc", "connection"],
]);
const CONTEXT: ProseContext = {
  readable: (name) => NAMES.get(name),
  functionAt: (script, line) => {
    if (script === "frame2.js" && line >= 33269 && line <= 37846) return "player_logic";
    return undefined;
  },
};
const rewrite = (text: string) => rewriteText(text, CONTEXT, new Set());

test("an impl block is named by its type, a trait impl by type and trait", () => {
  strictEqual(implementedType("impl<'world> Foo<'world> {"), "Foo");
  strictEqual(implementedType("impl From<&'static str> for LastShot {"), "<LastShot as From<&'static str>>");
});

test("a declaration line gives its kind and name", () => {
  deepStrictEqual(declaration("    pub(crate) const fn speed(x: f64) -> f64 {"), { kind: "fn", name: "speed" });
  deepStrictEqual(declaration("pub const LIMIT: f64 = 1.0;"), { kind: "const", name: "LIMIT" });
  strictEqual(declaration("    let speed = 1.0;"), null);
});

test("doc blocks are keyed by the path of their item", () => {
  const source = [
    "//! Crate.",
    "/// A.",
    "pub struct Body {",
    "    /// Field.",
    "    pub mass: f64,",
    "}",
    "impl Body {",
    "    /// Method.",
    "    #[must_use]",
    "    pub fn weight(&self) -> f64 {",
    "        self.mass",
    "    }",
    "}",
    "/// Kinds.",
    "pub enum Kind {",
    "    /// Plain.",
    "    Plain,",
    "    /// Struct-like.",
    "    Pusher {",
    "        /// Its index.",
    "        index: f64,",
    "    },",
    "}",
    "/// Twice.",
    "fn twice() {}",
    "/// Twice again.",
    "fn twice() {}",
  ].join("\n");
  deepStrictEqual(outline(source).map((block) => block.item + " " + block.kind), [
    " module",
    "Body struct",
    "Body::mass field",
    "Body::weight fn",
    "Kind enum",
    "Kind::Plain variant",
    "Kind::Pusher variant",
    "Kind::Pusher::index field",
    "twice fn",
    "twice#2 fn",
  ]);
});

test("a line list gives its ranges", () => {
  deepStrictEqual(lineRanges("10–12, 30 and 41"), [[10, 12], [30, 30], [41, 41]]);
  strictEqual(canonicalLines("10–12, 30 and 41–41"), "10–12, 30, 41");
  strictEqual(rangesText([1, 2, 3, 5, 7, 8]), "1–3, 5, 7–8");
});

test("an Original citation names the file, the lines and what they are", () => {
  deepStrictEqual(parseOriginal("Original: block in `$0Мpеol`, game/scripts/frame2.js:10–20, 31 and 40–41"), {
    description: "block in `$0Мpеol`", file: "game/scripts/frame2.js", lines: "10–20, 31 and 40–41", note: "",
  });
  deepStrictEqual(parseOriginal("Original: `$TAHо`, game/_strings.js."), { description: "`$TAHо`", file: "game/_strings.js", lines: "", note: "" });
  deepStrictEqual(parseOriginal("Original: frames of `Rifle`, `game/flash_export/guns.js:5`"), {
    description: "frames of `Rifle`", file: "game/flash_export/guns.js", lines: "5", note: "",
  });
  strictEqual(parseOriginal("Original: literal, game/scripts/frame2.js:36497 (`0.5*3`)")?.note, "(`0.5*3`)");
  strictEqual(parseOriginal("Original: V8 `Smi::kMaxValue`, src/objects/smi.h"), null);
});

test("a Flash citation keeps its name and place", () => {
  deepStrictEqual(parseFlash("Flash: `PAlert`, `flash/pb2_re34_fla/MainTimeline.as:17097`"), {
    name: "`PAlert`", file: "flash/pb2_re34_fla/MainTimeline.as", lines: "17097",
  });
  deepStrictEqual(parseFlash("Flash: `limit`"), { name: "`limit`", file: "", lines: "" });
});

test("citations leave the doc, continuation lines included, and other lines stay", () => {
  const split = splitCitations([
    "Speed.",
    "",
    "Original: block in `$0Мpеol`, game/scripts/frame2.js:35196–35200 and",
    "35216–35220",
    "Flash: `Speed`",
    "Original: V8 `Smi`, src/objects/smi.h",
  ]);
  deepStrictEqual(split.kept, ["Speed.", "", "Original: V8 `Smi`, src/objects/smi.h"]);
  strictEqual(split.citations[0].lines, "35196–35200 and 35216–35220");
  strictEqual(split.flash[0].name, "`Speed`");
});

test("obfuscated identifiers are told from plain dollar words", () => {
  strictEqual(isObfuscated("$lOMO1I"), true);
  strictEqual(isObfuscated("$ММ"), true);
  strictEqual(isObfuscated("$crate"), false);
});

test("a parenthesis of references alone is removed", () => {
  strictEqual(rewrite("The chat line (frame2.js:19832): display"), "The chat line: display");
  strictEqual(rewrite("`vtr_i2` (`$pAе0e`), the loop variable."), "`vtr_i2`, the loop variable.");
  strictEqual(rewrite("One entry (`$pAе0e`, frame2.js:2192): a gun."), "One entry: a gun.");
  strictEqual(rewrite("The doors (12957–12991) move."), "The doors move.");
  strictEqual(rewrite("Saved (1074) at last."), "Saved at last.");
  strictEqual(rewrite("`vtr_i2` (`$pAе0e`, 4911) ends."), "`vtr_i2` ends.");
  strictEqual(rewrite("A value (`var x`, 4911) ends."), "A value (`var x`, 4911) ends.");
  strictEqual(rewrite("The login (157) or the name (158), `$pAе0e`."), "The login (157) or the name (158), `vtr_i2`.");
  strictEqual(rewrite("Screen width (800)."), "Screen width (800).");
  strictEqual(rewrite("Kept (`$pAе0e`, Flash `puls_spx`)."), "Kept (`vtr_i2`, Flash `puls_spx`).");
  strictEqual(rewrite("Its flag holds (set by game/scripts/spritesheets.js:1426, 1453), each part"), "Its flag holds, each part");
  strictEqual(rewrite("`$pAе0e` (Flash `vtr_i2`): the loop."), "`vtr_i2`: the loop.");
  strictEqual(rewrite("`i7` (`i7`, declared at frame2.js:1090): the index"), "`i7` (declared): the index");
});

test("a parenthesis keeps its words without the references", () => {
  strictEqual(rewrite("Screen height (400 at frame2.js:2162)."), "Screen height (400).");
  strictEqual(rewrite("A value (declared without a value at frame2.js:4730), passed"), "A value (declared without a value), passed");
  strictEqual(rewrite("A frame (7) holds."), "A frame (7) holds.");
  strictEqual(rewrite("The regions (frame2.js:5391, 23854; numbers declared at 4797–4800)."), "The regions (numbers declared).");
});

test("a reference outside parentheses is dropped or named by its function", () => {
  strictEqual(rewrite("The sound, sounds.js:15."), "The sound.");
  strictEqual(rewrite("Set to `[-1,-1]` at frame2.js:10522; triggers write it."), "Set to `[-1,-1]`; triggers write it.");
  strictEqual(rewrite("Until frame2.js:34946 first sets it."), "Until `player_logic` first sets it.");
  strictEqual(rewrite("Port of game/scripts/spritesheets.js:2542–2595 for exports."), "Port of the original for exports.");
  strictEqual(rewrite("Tag names from `game/scripts/frame2.js:10633–14566` and `flash/x_fla/MainTimeline.as:12396`."), "Tag names.");
  strictEqual(rewrite("The sound `s_team`, Flash MainTimeline.as:31307."), "The sound `s_team`.");
  strictEqual(rewrite("Read tags. `game/scripts/libs/xml.js:8–145`, `game/scripts/frame2.js:10612` and `flash/x_fla/MainTimeline.as:12389`."), "Read tags.");
  strictEqual(rewrite("Until frame2.js:34946, 34950 or 34960 writes it."), "Until `player_logic` writes it.");
});

test("obfuscated identifiers become their readable names", () => {
  strictEqual(rewrite("The music `$ооМHHc` on `musch`."), "The music `gameplay_song` on `musch`.");
  strictEqual(rewrite("`$ММ.$eA0рc` is `null`"), "`multiplayer.connection` is `null`");
  const unresolved = new Set<string>();
  rewriteText("The local `$HOoНМ`.", CONTEXT, unresolved);
  deepStrictEqual([...unresolved], ["$HOoНМ"]);
});

test("paragraphs, list items and headings are told apart", () => {
  deepStrictEqual(units(["# Quirk", "First line", "second line", "", "- item", "  more", "```", "code", "```"]).map((unit) => unit.lines.length), [
    1, 2, 1, 2, 1, 1, 1,
  ]);
});

test("wrapping keeps code spans whole", () => {
  deepStrictEqual(wrap("one two `three four` five", 12, "", ""), ["one two", "`three four`", "five"]);
  deepStrictEqual(wrap("one two three", 9, "- ", "  "), ["- one two", "  three"]);
});

test("a paragraph that names nothing of the original is left alone", () => {
  deepStrictEqual(rewriteLines(["Screen width (800)."], CONTEXT).lines, ["Screen width (800)."]);
});

test("only changed paragraphs are rewritten, and each keeps its old text", () => {
  const result = rewriteLines(["Plain text.", "", "The sound (frame2.js:5),", "then more."], CONTEXT);
  deepStrictEqual(result.lines, ["Plain text.", "", "The sound, then more."]);
  deepStrictEqual(result.changed, ["The sound (frame2.js:5),\nthen more."]);
});

test("prose aliases pair names in order and skip lists of other lengths", () => {
  deepStrictEqual(proseAliases("the loop `vtr_i2` (`$pAе0e`) and"), [["$pAе0e", "vtr_i2"]]);
  deepStrictEqual(proseAliases("`dangerx`, `dangery` and `surf` (`$АIНМp`, `$МеeНe`, `$ТсMНT`)"), [
    ["$АIНМp", "dangerx"], ["$МеeНe", "dangery"], ["$ТсMНT", "surf"],
  ]);
  deepStrictEqual(proseAliases("the `switch` (`$ОIo1o` or `$сp0pН`)"), []);
  deepStrictEqual(proseAliases("`a` and `b` (`$ОIo1o`)"), []);
});

test("Flash aliases give snake case names in order", () => {
  deepStrictEqual(flashAliases("`$MMeссА`, `$еТcpОА` (Flash `puls_spx`, `pulsSpy`)"), [["$MMeссА", "puls_spx"], ["$еТcpОА", "puls_spy"]]);
});

test("an item names the identifier it cites alone, or the only one its doc names", () => {
  const block = { item: "Atoms::ALPHA_NUMERATOR", kind: "const", start: 1, end: 2, text: [], indent: "", marker: "///" as const };
  const citation = { description: "`$HOoНМ` in `$ееААT`", file: "game/scripts/frame2.js", lines: "14009", note: "" };
  deepStrictEqual(itemNames(block, [citation], []), [["$HOoНМ", "alpha_numerator"]]);
  deepStrictEqual(itemNames({ ...block, item: "Body::offset", kind: "field" }, [], ["The offset, `$Ap0АА`."]), [["$Ap0АА", "offset"]]);
  deepStrictEqual(itemNames({ ...block, item: "Body::offset", kind: "field" }, [], ["`$Ap0АА`: the offset."]), [["$Ap0АА", "offset"], ["$Ap0АА", "offset"]]);
  deepStrictEqual(itemNames({ ...block, item: "Body::offset", kind: "field" }, [], ["`$Ap0АА` and `$pAе0e`."]), []);
  deepStrictEqual(itemNames({ ...block, item: "Body::offset", kind: "field" }, [], ["`$Ap0АА.length` of it."]), []);
});

test("a harness arm names the identifier by the field it stores into", () => {
  deepStrictEqual(harnessNames('"$ОMррe" => Slot::Number(&mut player.holding_vehicle),'), [["$ОMррe", "holding_vehicle"]]);
  deepStrictEqual(harnessNames('"$cррсО" | "cmpg_money" => vec![],'), [["$cррсО", "cmpg_money"]]);
  deepStrictEqual(harnessNames('"$Аp0ре0"\n | "scale_x"\n | "scale_y"'), []);
});

test("string constants are named by their quoted value", () => {
  strictEqual(stringValue("'it\\'s'"), "it's");
  deepStrictEqual(stringNames("$1leеTO.$0OрТ='';$1leеTO.$соOO=\"failed\";"), [["$0OрТ", '""'], ["$соOO", '"failed"']]);
});

test("a later source never replaces a name, and the disagreement is kept", () => {
  const table = emptyTable();
  offer(table, "$pAе0e", "vtr_i2", "names/map.jsonl");
  offer(table, "$pAе0e", "loop", "prose");
  offer(table, "plain", "ignored", "prose");
  strictEqual(table.names.get("$pAе0e")?.name, "vtr_i2");
  strictEqual(table.disagreements.length, 1);
  strictEqual(table.names.has("plain"), false);
});

test("an Incomplete section declares the lines of its function that no citation covers", () => {
  const rows = [{ file: "frame2.js", start: 100, end: 200, original: "$0Мpеol" }];
  const citation = { description: "`$0Мpеol`", file: "game/scripts/frame2.js", lines: "100", note: "" };
  const block = "Text.\n\n# Incomplete\nThe lag display, 150–152, and 16 ms (actions.js:120).\nTranslated: 101–110.\n\n# Quirk\n180.";
  deepStrictEqual(incompleteLines(block, [citation], rows), [{ file: "game/scripts/frame2.js", lines: "150–152" }]);
});

test("cited ranges keep the game scripts' lines and leave other game files out", async () => {
  const { citedRanges } = await import("#mapping/mapping");
  const module = {
    schema_version: 1,
    file: "crates/game/src/physics.rs",
    items: [{
      item: "math_abs", kind: "fn", flash: [], incomplete: [], notes: [],
      original: [
        { description: "`$сTpНО`", file: "game/scripts/frame2.js", lines: "10–12, 20", note: "" },
        { description: "`$TAHо`", file: "game/_strings.js", lines: "", note: "" },
      ],
    }],
  };
  deepStrictEqual(citedRanges([module]).map((range) => [range.script, range.start, range.end, range.item]), [
    ["frame2.js", 10, 12, "math_abs"], ["frame2.js", 20, 20, "math_abs"],
  ]);
  deepStrictEqual(citedRanges([module], "apps/"), []);
});

test("the check finds mapped items the Rust file no longer documents", async () => {
  const { problems } = await import("#mapping/check");
  const module = { schema_version: 1, file: "a.rs", items: [{ item: "kept", kind: "fn", original: [], flash: [], incomplete: [], notes: [] },
    { item: "renamed", kind: "fn", original: [], flash: [], incomplete: [], notes: [] }] };
  deepStrictEqual(problems(module, "/// Kept.\nfn kept() {}\n"), ['a.rs: no documented item "renamed" (renamed or removed?)']);
  strictEqual(problems(module, null).length, 1);
});

test("cite adds a citation to a documented item in file order", async () => {
  const { cite } = await import("#mapping/check");
  const source = "/// First.\nfn first() {}\n/// Second.\nfn second() {}\n";
  const empty = { schema_version: 1, file: "a.rs", items: [] };
  const once = cite(empty, source, "second", "block in `$0Мpеol`, game/scripts/frame2.js:120–130 and 140");
  const twice = cite(once, source, "first", "`$pAе0e`, game/scripts/frame2.js:10");
  deepStrictEqual(twice.items.map((item) => [item.item, item.original.map((citation) => citation.lines)]), [["first", ["10"]], ["second", ["120–130, 140"]]]);
});

test("a sample root is found by its stable name, a line stays a line", async () => {
  const { resolveRoot } = await import("#mapping/mapping");
  const roots = { effect: "frame2.js:6101", exec_trigger: "actions.js:47" };
  strictEqual(resolveRoot("effect", roots), 6101);
  strictEqual(resolveRoot("exec_trigger", roots), "actions.js:47");
  strictEqual(resolveRoot("6101", roots), 6101);
  strictEqual(resolveRoot("actions.js:47", roots), "actions.js:47");
  throws(() => resolveRoot("missing", roots));
});

test("names are made unique in the order of their identifiers", () => {
  const entry = (name: string) => ({ name, source: "prose" });
  deepStrictEqual(uniqueNames([["$b", entry("x")], ["$a", entry("x")], ["$c", entry("y")], ["$d", entry("x")]]).map(([key, value]) => key + "=" + value.name), [
    "$a=x", "$b=x#2", "$c=y", "$d=x#3",
  ]);
});

test("a new build pairs functions by name, then by signature, and tells what changed", async () => {
  const { align, functionsOf, identifierPairs, signatureOf } = await import("#mapping/new-build");
  deepStrictEqual(signatureOf("{if(a.$x)return $y(\"t\",1)}"), ["p:$x", "$y", "s:t"].map((token) => token.replace("p:$x", "$x")));
  const oldText = [
    "function $kept(a){return a.$x+$y('one');}",
    "function $moved(b){$y(b.size);}",
    "function $edited(c){return c.$x;}",
    "function $removed(d){return d.$z.$w.$v;}",
    "function $renamed(e){return e.$q+e.$r+'two';}",
  ].join("\n");
  const newText = [
    "function $added(z){return z.$n.$m;}",
    "function $kept(z){return z.$x+$y(\"one\")}",
    "function $moved(z){$y(z.size)}",
    "function $edited(z){return z.$x+z.$extra}",
    "function $other(z){return z.$q2+z.$r2+'two'}",
  ].join("\n");
  const result = align(functionsOf("frame2.js", oldText), functionsOf("main.js", newText));
  deepStrictEqual(result.pairs.map((pair) => pair.old.name + ">" + pair.new.name + ":" + pair.status), [
    "$kept>$kept:moved", "$moved>$moved:moved", "$edited>$edited:changed", "$renamed>$other:changed",
  ]);
  deepStrictEqual(result.gone.map((entry) => entry.name), ["$removed"]);
  deepStrictEqual(result.added.map((entry) => entry.name), ["$added"]);
  const identifiers = identifierPairs(result.pairs);
  strictEqual(identifiers.get("$renamed"), "$other");
  strictEqual(identifiers.get("$q"), "$q2");
  strictEqual(identifiers.get("$x"), "$x");
});

const TABLE: SitesTable = {
  schema_version: 1,
  build: "v0",
  note: "",
  sites: { ThirdPass1: { script: "game", line: 12694, rust: "crates/game/src/map_load/third_pass.rs", description: "" } },
  cases: { "50": 1413 },
};

test("a Rust file names its sites by Site::<Name>", () => {
  deepStrictEqual([...referencedSites("Err(LoadError::Thrown(Site::ThirdPass1)); crate::site::Site::Case50")], ["ThirdPass1"]);
});

test("the sites table and the Rust sources name the same sites", () => {
  const scripts = { game: "frame2.js", triggers: "actions.js" };
  deepStrictEqual(siteProblems(TABLE, new Map([["a.rs", "Site::ThirdPass1 Site::Case50"]]), scripts), []);
  strictEqual(siteProblems(TABLE, new Map([["a.rs", "Site::Case50"]]), scripts).length, 1);
  strictEqual(siteProblems(TABLE, new Map([["a.rs", "Site::ThirdPass1 Site::Missing"]]), scripts).length, 1);
  strictEqual(siteProblems(TABLE, new Map([["a.rs", "Site::ThirdPass1"]]), { triggers: "actions.js" }).length, 1);
});

test("a site is added by name, place and Rust file", () => {
  const added = addSite(TABLE, "Read1", "triggers:2571", "crates/game/src/trigger/target.rs", "A read.");
  deepStrictEqual(added.sites.Read1, { script: "triggers", line: 2571, rust: "crates/game/src/trigger/target.rs", description: "A read." });
  throws(() => addSite(TABLE, "ThirdPass1", "game:1", "a.rs", ""));
  throws(() => addSite(TABLE, "Case50", "game:1", "a.rs", ""));
  throws(() => addSite(TABLE, "bad", "game:1", "a.rs", ""));
});

test("the oracle names its lines and the mapping gives them", () => {
  strictEqual(place("on_enter_frame"), Number(placeOf("on_enter_frame")));
  strictEqual(typeof placeOf("exec_trigger"), "string");
  throws(() => place("exec_trigger"));
  throws(() => place("no_such_place"));
  deepStrictEqual(placeProblems({ "update_death.after": "frame2.js:35415" }, { effect: "frame2.js:6101" }), []);
  strictEqual(placeProblems({ effect: "frame2.js:6101" }, { effect: "frame2.js:6101" }).length, 1);
  strictEqual(placeProblems({ "bad name": "frame2.js:1" }, {}).length, 1);
  strictEqual(placeProblems({ fine: "frame2.js" }, {}).length, 1);
});
