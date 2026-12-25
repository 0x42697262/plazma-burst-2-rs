/**
 * Rewrites doc comment prose so that it no longer points into the original
 * game: script and Flash file references (`frame2.js:120–130`,
 * `game/scripts/actions.js`, `MainTimeline.as:9766`) are removed, and the
 * obfuscated identifiers of the HTML5 build (`` `$0Мpеol` ``) are replaced
 * by their readable names. The mapping keeps the text as it was.
 *
 * The rules, applied to each paragraph or list item with its code spans kept
 * whole:
 *
 * 1. A parenthesis that holds only references, obfuscated names, `Flash`
 *    names and line numbers is removed, with the space before it.
 * 2. In a parenthesis that holds more, each reference is removed with the
 *    word that joins it (`at`, `in`, `see`, a comma) and the line numbers
 *    that follow it.
 * 3. Outside parentheses, `, <reference>` at the end of a clause and
 *    `at <reference>` (or `in`, `see`, `from`, `on`, `near`) are removed;
 *    any other reference becomes the readable name of the function its first
 *    line is in, or "the original" where that function has none.
 * 4. Every obfuscated identifier left becomes its readable name. One without
 *    a name is reported and left as it is.
 *
 * A paragraph that changed is wrapped again at its former width.
 */

export interface ProseContext {
  /** The readable name of an obfuscated identifier, or `undefined`. */
  readable(obfuscated: string): string | undefined;
  /** The readable name of the function a script line is in, or `undefined`. */
  functionAt(script: string, line: number): string | undefined;
}

export interface Rewritten {
  lines: string[];
  /** Obfuscated identifiers without a readable name. */
  unresolved: string[];
  /** Paragraphs as they were, for each one that changed. */
  changed: string[];
}

/** One identifier of the obfuscated build: a `$` and letters of its alphabet, or any Cyrillic letter. */
export const OBFUSCATED = /\$[A-Za-z0-9_\u0400-\u04FF]+/gu;
const CYRILLIC = /[\u0400-\u04FF]/u;
const OBFUSCATED_ALPHABET = /^\$[01AHIMOTcelopАМНОТсеор]{3,}$/u;
const NUMBER_ITEM = String.raw`\d+(?:\s*[–-]\s*\d+)?`;
const NUMBER_LIST = String.raw`${NUMBER_ITEM}(?:(?:\s*,\s*(?:and\s+|or\s+)?|\s+(?:and|or)\s+)\d{3,}(?:\s*[–-]\s*\d+)?(?![\d.]*\s*(?:ms|px|ticks?|frames?|units?|times|calls?|values?|%)))*`;
const SCRIPT_PATH = String.raw`(?:game\/scripts\/|game\/|flash\/[\w.-]+\/)?(?:[\w.-]+\/)*[\w-]+(?:\.[\w-]+)*\.(?:js|as)\b`;
const SCRIPT_REFERENCE = new RegExp(String.raw`${SCRIPT_PATH}(?::${NUMBER_LIST})?`, "gu");
const WHOLE_REFERENCE = new RegExp(String.raw`^${SCRIPT_PATH}(?::${NUMBER_LIST})?[.,]?$`, "u");
const CODE_SPAN = /`[^`]+`/gu;
const MASK_START = "\u0001";
const MASK_END = "\u0002";
const MASKED = /\u0001(\d+)\u0002/gu;
/**
 * A parenthesis of bare line numbers: a range of two numbers of three digits
 * or more, or a number of four digits or more, then more of either. A single
 * number of three digits stays: it may be a value or a case (`(157)`).
 */
const BARE_ITEM = String.raw`(?:\d{3,}\s*[–-]\s*\d{3,}|\d{4,})`;
const BARE_LIST = new RegExp(String.raw`^\s*(?:lines?\s+)?${BARE_ITEM}(?:(?:\s*,\s*(?:and\s+)?|\s+and\s+)(?:${BARE_ITEM}|\d{3}))*\s*$`, "u");
const JOINING = String.raw`(?:\s*[,;]\s*|\s+)(?:(?:at|in|see|from|on|near|by|cf\.|and)\s+)?`;
const LEADING_JOINING = /^(?:\s*[,;:]\s*|\s*(?:at|in|see|from|on|near|and)\s+)+/u;
const TRAILING_JOINING = /(?:\s*[,;:]\s*|\s+(?:at|in|see|from|on|near|and))+\s*$/u;
const LINE_RANGE_AFTER = /(?:\s*[,;]\s*|\s+)(?:(?:at|in|see|from|on|near)\s+)?(?:lines?\s+)?\d{3,}\s*[–-]\s*\d{3,}(?:(?:\s*,\s*(?:and\s+)?|\s+and\s+)\d{3,}(?:\s*[–-]\s*\d+)?)*/gu;
const PREPOSITION_REFERENCE = /(?:\s+|^)(?:at|in|see|from|on|near|Flash)\s+(?:lines?\s+)?$/u;
const LIST_JOINER = /^\s*(?:,\s*(?:and\s+|or\s+)?|\s+(?:and|or)\s+)$/u;
const CLAUSE_END = /^\s*(?:[.;:)]|,(?!\s*(?:and|or)\b)|$)/u;

interface Masked {
  text: string;
  spans: string[];
}

function mask(text: string): Masked {
  const spans: string[] = [];
  const masked = text.replace(CODE_SPAN, (span) => {
    spans.push(span);
    return MASK_START + (spans.length - 1) + MASK_END;
  });
  return { text: masked, spans };
}

function unmask(text: string, spans: string[]) {
  return text.replace(MASKED, (_match, index) => spans[Number(index)]);
}

/** Whether a token is an identifier of the obfuscated build rather than a plain `$` word. */
export function isObfuscated(token: string) {
  return CYRILLIC.test(token) || OBFUSCATED_ALPHABET.test(token);
}

/** Whether a code span is only a reference into a script, such as `` `game/flash_export/guns.js:5` ``. */
function isReferenceSpan(span: string) {
  return WHOLE_REFERENCE.test(span.slice(1, -1));
}

/** Whether a code span holds an obfuscated identifier and nothing but names, dots and indexes. */
function isNameSpan(span: string) {
  const inner = span.slice(1, -1);
  const names = [...inner.matchAll(OBFUSCATED)].filter((match) => isObfuscated(match[0]));
  return names.length > 0;
}

/** The script and first line of a reference, such as `["frame2.js", 120]`. */
function referenceTarget(reference: string): [string, number] | null {
  const located = reference.match(/([\w.-]+\.(?:js|as))(?::(\d+))?/u);
  if (!located || !located[2]) return null;
  const path = reference.match(new RegExp("^" + SCRIPT_PATH, "u"))?.[0] ?? located[1];
  const script = path.replace(/^game\/scripts\//u, "").replace(/^game\//u, "");
  return [script, Number(located[2])];
}

/** Removes the spans and words that only name or point into the original from a parenthesis's content. */
function strippedContent(content: string, spans: string[]) {
  return content
    .replace(SCRIPT_REFERENCE, "")
    .replace(MASKED, (match, index) => {
      const span = spans[Number(index)];
      if (isReferenceSpan(span) || isNameSpan(span)) return "";
      return match;
    })
    .replace(/\bFlash(?:'s)?\b/gu, "")
    .replace(new RegExp(BARE_ITEM, "gu"), "")
    .replace(/\b(?:the\s+)?(?:globals?|locals?|properties|property|names?|lines?|and|at|in|see|from|on|near|cf\.)\b/gu, "")
    .replace(/[\s,;:.–-]+/gu, "");
}

/** Removes references from inside a parenthesis that holds more than references. */
function cleanContent(content: string, spans: string[]) {
  let hadReference = false;
  let cleaned = content.replace(new RegExp(JOINING + "(?:" + SCRIPT_REFERENCE.source + ")", "gu"), () => {
    hadReference = true;
    return "";
  });
  cleaned = cleaned.replace(SCRIPT_REFERENCE, () => {
    hadReference = true;
    return "";
  });
  cleaned = cleaned.replace(new RegExp(JOINING.replace("(?:(?:at", "(?:(?:Flash|at") + MASK_START + "(\\d+)" + MASK_END, "gu"), (match, index) => {
    if (isReferenceSpan(spans[Number(index)])) {
      hadReference = true;
      return "";
    }
    return match;
  });
  if (hadReference) cleaned = cleaned.replace(LINE_RANGE_AFTER, "");
  cleaned = cleaned.replace(new RegExp(String.raw`(?:\s*[,;]\s*|\s+(?:at|in|see|from|on|near|and)\s+)${BARE_ITEM}(?:(?:\s*,\s*(?:and\s+)?|\s+and\s+)(?:${BARE_ITEM}|\d{3}))*`, "gu"), "");
  return cleaned.replace(LEADING_JOINING, "").replace(TRAILING_JOINING, "").trim();
}

/** Applies rules 1 and 2 to every innermost parenthesis, from the inside out. */
function rewriteParentheses(text: string, spans: string[]) {
  let current = text;
  for (;;) {
    let changed = false;
    current = current.replace(/(\s*)\(([^()]*)\)/gu, (match, space: string, content: string) => {
      changed = true;
      if (content.includes("\u0003")) return space + "\u0003" + content + "\u0004";
      const holdsReference = SCRIPT_REFERENCE.test(content) || [...content.matchAll(MASKED)].some((found) => {
        const span = spans[Number(found[1])];
        return isReferenceSpan(span) || isNameSpan(span);
      }) || BARE_LIST.test(content) || /\bFlash\b/u.test(content);
      SCRIPT_REFERENCE.lastIndex = 0;
      if (!holdsReference) return space + "\u0003" + content + "\u0004";
      if (BARE_LIST.test(content) || strippedContent(content, spans) === "") return "";
      const cleaned = cleanContent(content, spans);
      if (cleaned === "" || /^[A-Za-z]+$/u.test(cleaned)) return "";
      return space + "\u0003" + cleaned + "\u0004";
    });
    if (!changed) break;
  }
  return current.replaceAll("\u0003", "(").replaceAll("\u0004", ")");
}

/** Applies rule 3 to the references left outside parentheses. */
function rewriteInline(text: string, spans: string[], context: ProseContext) {
  const pattern = new RegExp(String.raw`(\s*,\s*)?(` + SCRIPT_REFERENCE.source + "|" + MASK_START + String.raw`\d+` + MASK_END + ")", "gu");
  let result = "";
  let last = 0;
  let removedAt = -1;
  for (const match of text.matchAll(pattern)) {
    const [whole, comma, reference] = match;
    const start = match.index ?? 0;
    let target = reference;
    const span = reference.match(/^\u0001(\d+)\u0002$/u);
    if (span) {
      const spanText = spans[Number(span[1])];
      if (!isReferenceSpan(spanText)) continue;
      target = spanText.slice(1, -1);
    }
    let before = text.slice(last, start);
    const after = text.slice(start + whole.length);
    const preposition = before.match(PREPOSITION_REFERENCE);
    const continuesRemoved = removedAt === last && LIST_JOINER.test(before + (comma ?? ""));
    if (continuesRemoved) {
      removedAt = start + whole.length;
    } else if (comma && CLAUSE_END.test(after)) {
      result += before;
      removedAt = start + whole.length;
    } else if (preposition) {
      before = before.slice(0, before.length - preposition[0].length);
      result += before + (comma ?? "");
      removedAt = start + whole.length;
    } else {
      const found = referenceTarget(target);
      let name: string | undefined;
      if (found) name = context.functionAt(found[0], found[1]);
      let replacement = "the original";
      if (name) replacement = "`" + name + "`";
      result += before + (comma ?? "") + replacement;
    }
    last = start + whole.length;
  }
  return result + text.slice(last);
}

/** Applies rule 4: obfuscated identifiers become readable names. */
function renameIdentifiers(text: string, context: ProseContext, unresolved: Set<string>) {
  return text.replace(OBFUSCATED, (token) => {
    if (!isObfuscated(token)) return token;
    const name = context.readable(token);
    if (name === undefined) {
      unresolved.add(token);
      return token;
    }
    return name;
  });
}

function tidyText(text: string) {
  return text
    .replace(/[ \t]{2,}/gu, " ")
    .replace(/\s+([,.;:)])/gu, "$1")
    .replace(/\(\s+/gu, "(")
    .replace(/,\s*([.;:)])/gu, "$1")
    .replace(/;\s*([.:)])/gu, "$1")
    .replace(/,\s*,/gu, ",")
    .replace(/\(\)/gu, "")
    .replace(/^\s*[,;:]\s*/u, "")
    .trim();
}

/** Rule 0: a sentence made of references alone, such as `` `a.js:1–2` and `b.as:3`. ``, is removed. */
function dropReferenceSentences(text: string, spans: string[]) {
  return text
    .split(/(?<=\.)\s+/u)
    .filter((sentence) => {
      const rest = sentence
        .replace(SCRIPT_REFERENCE, "")
        .replace(MASKED, (match, index) => {
          if (isReferenceSpan(spans[Number(index)])) return "";
          return match;
        })
        .replace(/\b(?:and|or)\b/gu, "")
        .replace(/[\s,;.]+/gu, "");
      return rest !== "" || sentence.trim() === "";
    })
    .join(" ");
}

/** Rewrites one paragraph's text. */
export function rewriteText(text: string, context: ProseContext, unresolved: Set<string>) {
  const masked = mask(text);
  let current = dropReferenceSentences(masked.text, masked.spans);
  current = rewriteParentheses(current, masked.spans);
  current = rewriteInline(current, masked.spans, context);
  current = tidyText(current);
  const spans = masked.spans.map((span) => renameIdentifiers(span, context, unresolved));
  current = renameIdentifiers(current, context, unresolved);
  return dropRepeatedNames(unmask(current, spans));
}

/** A name repeated in the parenthesis after it, as renaming leaves `` `a` (`a`) `` or `` `a` (Flash `a`) ``, is said once. */
export function dropRepeatedNames(text: string) {
  return text
    .replace(/(`[^`]+`) \((?:Flash )?\1\)/gu, "$1")
    .replace(/(`[^`]+`) \((?:Flash )?\1(?:,|;) /gu, "$1 (");
}

interface Unit {
  /** Lines of the unit. */
  lines: string[];
  /** Prefix of the first line (`- `, `1. `) and of the others (its indentation). */
  first: string;
  rest: string;
  /** Whether the unit is kept as it is apart from renaming (headings, tables, code). */
  verbatim: boolean;
}

const LIST_ITEM = /^(\s*(?:[-*]|\d+\.)\s+)/u;

/** Splits doc lines into paragraphs, list items and verbatim lines. */
export function units(lines: string[]) {
  const found: Unit[] = [];
  let inCode = false;
  let current: Unit | null = null;
  const close = () => {
    if (current) found.push(current);
    current = null;
  };
  for (const line of lines) {
    if (/^\s*```/u.test(line)) {
      close();
      inCode = !inCode;
      found.push({ lines: [line], first: "", rest: "", verbatim: true });
      continue;
    }
    if (inCode || line.trim() === "" || /^\s*#/u.test(line) || /^\s*\|/u.test(line)) {
      close();
      found.push({ lines: [line], first: "", rest: "", verbatim: true });
      continue;
    }
    const item = line.match(LIST_ITEM);
    if (item) {
      close();
      current = { lines: [line], first: item[1], rest: " ".repeat(item[1].length), verbatim: false };
      continue;
    }
    const indent = line.match(/^\s*/u)?.[0] ?? "";
    if (current && (current as Unit).first !== "" && indent.length < (current as Unit).rest.length) close();
    if (!current) current = { lines: [], first: indent, rest: indent, verbatim: false };
    (current as Unit).lines.push(line);
  }
  close();
  return found;
}

/** Wraps words to `width` columns, keeping code spans whole. */
export function wrap(text: string, width: number, first: string, rest: string) {
  const masked = mask(text);
  const words = masked.text.split(/\s+/u).filter(Boolean).map((word) => unmask(word, masked.spans));
  const lines: string[] = [];
  let line = first;
  let empty = true;
  for (const word of words) {
    if (!empty && line.length + 1 + word.length > width) {
      lines.push(line);
      line = rest + word;
      continue;
    }
    if (empty) line += word;
    else line += " " + word;
    empty = false;
  }
  if (!empty) lines.push(line);
  return lines;
}

const MINIMUM_WIDTH = 60;

/**
 * Whether a text names a script or Flash file, an obfuscated identifier or
 * holds a parenthesis of bare line numbers: only such text is rewritten.
 */
export function refersToOriginal(text: string) {
  SCRIPT_REFERENCE.lastIndex = 0;
  const named = SCRIPT_REFERENCE.test(text);
  SCRIPT_REFERENCE.lastIndex = 0;
  const bare = [...text.matchAll(/\(([^()]*)\)/gu)].some((match) => BARE_LIST.test(match[1]));
  return named || bare || [...text.matchAll(OBFUSCATED)].some((match) => isObfuscated(match[0]));
}

/** Rewrites the prose lines of one doc block. */
export function rewriteLines(lines: string[], context: ProseContext): Rewritten {
  const unresolved = new Set<string>();
  const output: string[] = [];
  const changed: string[] = [];
  for (const unit of units(lines)) {
    if (unit.verbatim) {
      const renamed = unit.lines.map((line) => {
        if (/^\s*```/u.test(line)) return line;
        const masked = mask(line);
        const spans = masked.spans.map((span) => renameIdentifiers(span, context, unresolved));
        return unmask(renameIdentifiers(masked.text, context, unresolved), spans);
      });
      if (renamed.join("\n") !== unit.lines.join("\n")) changed.push(unit.lines.join("\n"));
      output.push(...renamed);
      continue;
    }
    const joined = unit.lines.map((line, index) => {
      if (index === 0) return line.slice(unit.first.length);
      return line.trim();
    }).join(" ");
    if (!refersToOriginal(joined)) {
      output.push(...unit.lines);
      continue;
    }
    const rewritten = rewriteText(joined, context, unresolved);
    if (rewritten === joined.trim()) {
      output.push(...unit.lines);
      continue;
    }
    changed.push(unit.lines.join("\n"));
    if (rewritten === "") continue;
    const width = Math.max(MINIMUM_WIDTH, ...unit.lines.map((line) => line.length));
    output.push(...wrap(rewritten, width, unit.first, unit.rest));
  }
  return { lines: output, unresolved: [...unresolved].sort(), changed };
}
