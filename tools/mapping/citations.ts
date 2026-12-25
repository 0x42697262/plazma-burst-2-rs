/**
 * The `Original:` and `Flash:` lines of a doc block: where each Rust item
 * comes from in the game's scripts and in the Flash decompile.
 *
 * An `Original:` citation is `Original: [<description>, ]<file>[:<lines>]`:
 * the file is a game script (`game/scripts/frame2.js`, `game/_strings.js`, or
 * a sprite sheet script such as `` `game/flash_export/guns.js:5` ``), and the
 * lines are a list of ranges `N–M` and single lines `N` separated by commas
 * and `and`. A citation may continue on the next doc lines. A `Flash:` line
 * is `Flash: <name>[, <file>:<lines>]`. Citations of anything but the game
 * (V8, ECMA-262, libm) are not the game's and stay where they are.
 */

export interface Citation {
  /** What the cited lines are, such as `` block in `$0Мpеol` ``; may be empty. */
  description: string;
  /** The game file, such as `game/scripts/frame2.js`. */
  file: string;
  /** The cited lines as written, such as `10–20, 31 and 40–41`; empty for a whole file. */
  lines: string;
  /** Text after the lines, such as `` (`0.5*3`) ``; usually empty. */
  note: string;
}

export interface FlashCitation {
  /** The Flash name or names, as written. */
  name: string;
  /** The Flash file, such as `flash/pb2_re34_fla/MainTimeline.as`; empty when none is given. */
  file: string;
  /** The cited lines; empty when none are given. */
  lines: string;
}

export interface Split {
  /** The doc lines that are not part of a game citation. */
  kept: string[];
  citations: Citation[];
  flash: FlashCitation[];
}

const ORIGINAL = /^Original:\s*/u;
const FLASH = /^Flash:\s*/u;
const LIST = String.raw`\d+(?:\s*[–-]\s*\d+)?(?:(?:\s*,\s*(?:and\s+)?|\s+and\s+)\d+(?:\s*[–-]\s*\d+)?)*`;
const GAME_FILE = new RegExp(String.raw`(\x60?)(game\/[^\s\x60:,]*[^\s\x60:,.])(?::(${LIST}))?\1(?=[\s.,;]|$)(.*)$`, "u");
const FLASH_FILE = /^(.*?),\s*`?(flash\/[^\s`:]+)(?::([^`]*))?`?\s*$/u;
const CONTINUED_END = /(?:,|\band)\s*$/u;
const CONTINUATION_START = /^(?:and\s+)?\d|^`?game\//u;

/** Ranges of a line list: `10–12, 30 and 41` gives `[[10, 12], [30, 30], [41, 41]]`. */
export function lineRanges(list: string): [number, number][] {
  const ranges: [number, number][] = [];
  for (const match of list.matchAll(/(\d+)(?:\s*[–-]\s*(\d+))?/gu)) {
    const start = Number(match[1]);
    ranges.push([start, Number(match[2] ?? start)]);
  }
  return ranges;
}

/** Parses one `Original:` citation joined into one line, or `null` when it cites no game file. */
export function parseOriginal(text: string): Citation | null {
  const body = text.replace(ORIGINAL, "").trim();
  const file = body.match(GAME_FILE);
  if (!file || file.index === undefined) return null;
  const description = body.slice(0, file.index).replace(/,\s*$/u, "").trim();
  const lines = (file[3] ?? "").replace(/\s+/gu, " ").trim();
  const note = file[4].replace(/^[.,;\s]+|[.\s]+$/gu, "");
  return { description, file: file[2], lines, note };
}

/** Parses one `Flash:` line. */
export function parseFlash(text: string): FlashCitation {
  const body = text.replace(FLASH, "").trim();
  const located = body.match(FLASH_FILE);
  if (!located) return { name: body, file: "", lines: "" };
  return { name: located[1].trim(), file: located[2], lines: (located[3] ?? "").trim() };
}

/** Separates the game citations of a doc block from the rest of its lines. */
export function splitCitations(lines: string[]): Split {
  const kept: string[] = [];
  const citations: Citation[] = [];
  const flash: FlashCitation[] = [];
  let index = 0;
  while (index < lines.length) {
    const line = lines[index];
    if (ORIGINAL.test(line)) {
      const parts = [line];
      let next = index + 1;
      while (next < lines.length && lines[next] !== "" && !ORIGINAL.test(lines[next]) && !FLASH.test(lines[next]) &&
        (CONTINUED_END.test(parts[parts.length - 1]) || CONTINUATION_START.test(lines[next]))) {
        parts.push(lines[next]);
        next++;
      }
      const citation = parseOriginal(parts.join(" "));
      if (citation) {
        citations.push(citation);
        index = next;
        continue;
      }
    }
    if (FLASH.test(line)) {
      flash.push(parseFlash(line));
      index++;
      continue;
    }
    kept.push(line);
    index++;
  }
  return { kept: tidy(kept), citations, flash };
}

/** Drops blank lines at the end and doubled blank lines left where citations were. */
export function tidy(lines: string[]) {
  const result: string[] = [];
  for (const line of lines) {
    if (line === "" && (result.length === 0 || result[result.length - 1] === "")) continue;
    result.push(line);
  }
  while (result.length && result[result.length - 1] === "") result.pop();
  return result;
}
