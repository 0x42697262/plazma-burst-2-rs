import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { gunzipSync } from "node:zlib";

/**
 * The lines of one original function that ran in V8's block coverage of
 * the captures (`coverage.json.gz`, written by coverage.ts). A line ran
 * when the innermost covered range holding its first character has a
 * count above zero in at least one capture. Blank lines and lines of
 * braces alone are left out.
 *
 * Usage: `node tools/oracle/function-coverage.ts <script> <start line>
 * <end line> <capture directory>...`; prints the lines that ran, the
 * lines counted and each line that never ran.
 */
type Range = { startOffset: number; endOffset: number; count: number };

const BRACES_ONLY = /^[{}();,\s]*$/u;

function lineOffsets(text: string) {
  const offsets = [0];
  for (let index = 0; index < text.length; index++) if (text[index] === "\n") offsets.push(index + 1);
  return offsets;
}

/** The count of the innermost range holding `offset`, or `undefined` when none does. */
function countAt(ranges: Range[], offset: number) {
  let best: Range | undefined;
  for (const range of ranges) {
    if (range.startOffset > offset || range.endOffset <= offset) continue;
    if (!best || range.endOffset - range.startOffset <= best.endOffset - best.startOffset) best = range;
  }
  return best?.count;
}

export function functionCoverage(script: string, start: number, end: number, directories: string[]) {
  const text = readFileSync(join("game/scripts", script), "utf8");
  const offsets = lineOffsets(text);
  const lines = text.split("\n");
  const counted: number[] = [];
  for (let line = start; line <= end; line++) if (!BRACES_ONLY.test(lines[line - 1])) counted.push(line);
  const ran = new Set<number>();
  for (const directory of directories) {
    const path = join(directory, "coverage.json.gz");
    if (!existsSync(path)) throw Error("No coverage in " + directory);
    const scripts = JSON.parse(gunzipSync(readFileSync(path)).toString());
    const found = scripts.find(entry => entry.file === script);
    if (!found) continue;
    const ranges: Range[] = found.functions.flatMap(entry => entry.ranges);
    for (const line of counted) {
      const indent = lines[line - 1].length - lines[line - 1].trimStart().length;
      const count = countAt(ranges, offsets[line - 1] + indent);
      if (count !== undefined && count > 0) ran.add(line);
    }
  }
  return { counted, ran: counted.filter(line => ran.has(line)), missed: counted.filter(line => !ran.has(line)) };
}

if (import.meta.main) {
  const [script, start, end, ...directories] = process.argv.slice(2);
  const { counted, ran, missed } = functionCoverage(script, Number(start), Number(end), directories);
  console.log(`${script}:${start}–${end}: ${ran.length} of ${counted.length} lines ran in ${directories.length} captures`);
  console.log("never ran: " + missed.join(", "));
}
