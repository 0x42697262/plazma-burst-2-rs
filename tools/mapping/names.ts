import { rustName } from "#naming/rust";
import { OBFUSCATED, isObfuscated } from "#mapping/prose";
import type { DocBlock } from "#mapping/outline";
import type { Citation } from "#mapping/citations";

/**
 * Readable names for the obfuscated identifiers of the HTML5 build, gathered
 * from what the repository already says about each one, in this order of
 * trust:
 *
 * 1. `names/map.jsonl` (structural alignment with Flash, or a manual name
 *    with evidence), and the observer's `tools/oracle/names.json`.
 * 2. A name the Rust prose gives right before it: `` `vtr_i2` (`$pAе0e`) ``.
 * 3. The Rust item a doc comment cites as that identifier alone
 *    (`Original: `$Т0leo`, …` on `fn atom_hash_key`), or a field or constant
 *    whose doc starts with it (`` `$Ap0АА`. `` on `bottom_offset`).
 * 4. The Flash name the prose gives: `` `$Нс1lOI` (Flash `target_was_alive`) ``.
 * 5. A test harness arm that stores the identifier's value into a named
 *    Rust field: `"$ОMррe" => Slot::Number(&mut player.holding_vehicle)`.
 *
 * A string constant of `game/_strings.js` (`$1leеTO.$0OрТ=''`) is named by
 * its value, quoted: `""`. It comes right after the names map.
 *
 * A name found by a later source never replaces an earlier one; each
 * disagreement is kept so a person can look at it.
 */

export interface NameEntry {
  name: string;
  source: string;
}

export interface NameTable {
  names: Map<string, NameEntry>;
  disagreements: { obfuscated: string; kept: NameEntry; other: NameEntry }[];
}

const IDENTIFIER = /^[A-Za-z_][A-Za-z0-9_]*$/u;
const NAME_LIST = String.raw`(?:\x60[A-Za-z_][A-Za-z0-9_.]*\x60(?:,\s*|\s+and\s+|\s+or\s+|,\s+and\s+))*\x60[A-Za-z_][A-Za-z0-9_.]*\x60`;
const IDENTIFIER_LIST = String.raw`(?:\x60\$[^\x60\s]+\x60(?:,\s*|\s+and\s+|\s+or\s+|,\s+and\s+))*\x60\$[^\x60\s]+\x60`;
const PROSE_ALIAS = new RegExp("(" + NAME_LIST + "),?\\s+\\((" + IDENTIFIER_LIST + ")(?=[),;:]|\\s)", "gu");
const FLASH_ALIAS = /((?:`\$[^`\s]+`(?:,\s*|\s+and\s+)?)+)\s*\((?:the\s+)?Flash(?:\s+names?)?\s+((?:`[^`]+`(?:,\s*|\s+and\s+)?)+)/gu;
const LEADING_NAME = /^`(\$[A-Za-z0-9_\u0400-\u04FF]+)`(?:[.:,]|\s+\(|$)/u;
const WHOLE_SPAN = /`(\$[A-Za-z0-9_\u0400-\u04FF]+)`/gu;
const HARNESS_ARM = /"(\$[^"]+)"(?:\s*\|\s*"([A-Za-z_][A-Za-z0-9_]*)")?\s*=>[^\n]*?&mut\s+[A-Za-z_][\w.]*\.([A-Za-z_][A-Za-z0-9_]*)\)?[,)]/gu;
const HARNESS_ALIAS = /"(\$[^"]+)"\s*\|\s*"([A-Za-z_][A-Za-z0-9_]*)"\s*=>/gu;
const HARNESS_TEST = /key\s*==\s*"(\$[^"]+)"\s*\{\s*\n\s*[A-Za-z_][\w.]*\.([A-Za-z_][A-Za-z0-9_]*)\s*=/gu;

export function emptyTable(): NameTable {
  return { names: new Map(), disagreements: [] };
}

/** Adds a name unless the identifier already has one; records a disagreement. */
export function offer(table: NameTable, obfuscated: string, name: string, source: string) {
  if (!isObfuscated(obfuscated) || !(IDENTIFIER.test(name) || name.startsWith('"'))) return;
  const known = table.names.get(obfuscated);
  if (!known) {
    table.names.set(obfuscated, { name, source });
    return;
  }
  if (known.name !== name && !table.disagreements.some((entry) => entry.obfuscated === obfuscated && entry.other.name === name))
    table.disagreements.push({ obfuscated, kept: known, other: { name, source } });
}

/** The last identifier of a dotted path such as `HUD.$1TTeсМ`. */
function lastSegment(text: string) {
  const parts = text.split(".");
  return parts[parts.length - 1];
}

/**
 * Source 2: `` `name` (`$obfuscated` `` in prose, or lists of the same length
 * paired in order: `` `dangerx`, `dangery` and `surf` (`$a`, `$b`, `$c`) ``.
 * Lists of different lengths, or joined by "or", are left out.
 */
export function proseAliases(text: string): [string, string][] {
  const found: [string, string][] = [];
  for (const match of text.matchAll(PROSE_ALIAS)) {
    if (/\sor\s/u.test(match[1]) || /\sor\s/u.test(match[2])) continue;
    const names = [...match[1].matchAll(/`([^`]+)`/gu)].map((entry) => lastSegment(entry[1]));
    const obfuscated = [...match[2].matchAll(/`([^`]+)`/gu)].map((entry) => lastSegment(entry[1]));
    if (names.length !== obfuscated.length) continue;
    names.forEach((name, index) => {
      if (!name.startsWith("$")) found.push([obfuscated[index], name]);
    });
  }
  return found;
}

/** Source 4: `` `$a`, `$b` (Flash `x`, `y`) `` in prose, paired by position. */
export function flashAliases(text: string): [string, string][] {
  const found: [string, string][] = [];
  for (const match of text.matchAll(FLASH_ALIAS)) {
    const obfuscated = [...match[1].matchAll(/`(\$[^`\s]+)`/gu)].map((entry) => lastSegment(entry[1]).match(/^\$[A-Za-z0-9_\u0400-\u04FF]+/u)?.[0] ?? "");
    const names = [...match[2].matchAll(/`([^`]+)`/gu)].map((entry) => entry[1]);
    if (obfuscated.length !== names.length) continue;
    obfuscated.forEach((identifier, index) => {
      const name = rustName(names[index]);
      if (name) found.push([identifier, name]);
    });
  }
  return found;
}

/**
 * Source 3: the item a doc block documents, when it cites one identifier as
 * the item (`` `$Т0leo` `` or `` `$HOoНМ` in `$ееААT` ``), when its doc starts
 * with one, or when the doc of a field, constant or static names exactly one.
 * A constant's name is written in lower case, as the original's variable.
 */
export function itemNames(block: DocBlock, citations: Citation[], prose: string[]): [string, string][] {
  const leaf = block.item.split("::").pop()?.replace(/#\d+$/u, "") ?? "";
  if (!IDENTIFIER.test(leaf) || block.marker === "//!") return [];
  let name = leaf;
  if (/^[A-Z0-9_]+$/u.test(leaf) && /[A-Z]/u.test(leaf)) name = leaf.toLowerCase();
  const found: [string, string][] = [];
  for (const citation of citations) {
    const whole = citation.description.match(/^`((?:[\w.]*\.)?\$[A-Za-z0-9_\u0400-\u04FF]+)`(?:\s+(?:in|of)\s+`[^`]+`)?$/u);
    if (whole) found.push([lastSegment(whole[1]), name]);
  }
  const isValue = block.kind === "field" || block.kind === "const" || block.kind === "static";
  const first = prose[0]?.match(LEADING_NAME);
  if (first && isValue) found.push([lastSegment(first[1]), name]);
  const text = prose.join("\n");
  const named = new Set(identifiers(text));
  const whole = new Set([...text.matchAll(WHOLE_SPAN)].map((match) => match[1]));
  if (isValue && named.size === 1 && whole.size === 1 && named.has([...whole][0])) found.push([[...named][0], name]);
  return found;
}

/** Source 5: test harness arms that store an identifier's value into a named field, or accept a plain alias. */
export function harnessNames(code: string): [string, string][] {
  const found: [string, string][] = [];
  for (const match of code.matchAll(HARNESS_ALIAS)) found.push([match[1], match[2]]);
  for (const match of code.matchAll(HARNESS_ARM)) found.push([match[1], match[3]]);
  for (const match of code.matchAll(HARNESS_TEST)) found.push([match[1], match[2]]);
  return found;
}

/** Every obfuscated identifier in a text. */
export function identifiers(text: string) {
  return [...text.matchAll(OBFUSCATED)].map((match) => match[0]).filter(isObfuscated);
}

const STRING_CONSTANT = /\$1leеTO\.(\$[^=;]+)=("(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*');/gu;
const ESCAPES: Record<string, string> = { n: "\n", t: "\t", r: "\r", b: "\b", f: "\f", v: "\v", "0": "\0" };

/** The value of a JavaScript string literal, quoted or double-quoted, without running it. */
export function stringValue(literal: string) {
  const body = literal.slice(1, -1);
  return body.replace(/\\(u\{[0-9a-fA-F]+\}|u[0-9a-fA-F]{4}|x[0-9a-fA-F]{2}|.)/gu, (_match, escape: string) => {
    if (escape.startsWith("u{")) return String.fromCodePoint(Number.parseInt(escape.slice(2, -1), 16));
    if (escape.length > 1 && (escape[0] === "u" || escape[0] === "x")) return String.fromCharCode(Number.parseInt(escape.slice(1), 16));
    return ESCAPES[escape] ?? escape;
  });
}

/** The string constants of `game/_strings.js`, each named by its value in double quotes. */
export function stringNames(text: string): [string, string][] {
  return [...text.matchAll(STRING_CONSTANT)].map((match) => [match[1], JSON.stringify(stringValue(match[2]))]);
}

/**
 * The names made unique, as the replays read a capture's keys by them: in the
 * order of the identifiers, a name already taken gets `#2`, `#3`, … (several
 * string constants hold the same text, and two identifiers may read alike).
 */
export function uniqueNames(names: [string, { name: string; source: string }][]) {
  const taken = new Map<string, number>();
  return [...names]
    .sort(([left], [right]) => (left < right ? -1 : 1))
    .map(([identifier, entry]): [string, { name: string; source: string }] => {
      const count = (taken.get(entry.name) ?? 0) + 1;
      taken.set(entry.name, count);
      if (count === 1) return [identifier, entry];
      return [identifier, { ...entry, name: entry.name + "#" + count }];
    });
}
