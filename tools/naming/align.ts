import { KEYWORDS, type Statement } from "#naming/tokens";
import type { SourceFunction } from "#naming/sources";

/**
 * Pair HTML5 functions with Flash functions, then pair identifiers inside
 * statements of equal shape. Both steps are monotonic alignments: the
 * converter kept the order of functions and statements.
 */
export interface FunctionPair {
  script: SourceFunction;
  flash: SourceFunction;
  similarity: number;
}

export type VoteKind = "global" | "property" | "call";

export interface Vote {
  kind: VoteKind;
  obfuscated: string;
  flash: string;
  pair: FunctionPair;
}

const PAIR_THRESHOLD = 0.3;
const SAME_NAME_SCORE = 2;
const KEEP = 0;
const SKIP_SCRIPT = 1;
const SKIP_FLASH = 2;

function shapeCounts(entry: SourceFunction) {
  const counts = new Map<string, number>();
  for (const statement of entry.statements)
    counts.set(statement.shape, (counts.get(statement.shape) ?? 0) + 1);
  return counts;
}

/** Dice similarity of the two functions' statement-shape multisets. */
function similarity(first: Map<string, number>, second: Map<string, number>) {
  let shared = 0;
  let total = 0;
  for (const [shape, count] of first) {
    shared += Math.min(count, second.get(shape) ?? 0);
    total += count;
  }
  for (const count of second.values()) total += count;
  if (total === 0) return 0;
  return (2 * shared) / total;
}

export function pairFunctions(script: SourceFunction[], flash: SourceFunction[]) {
  const scriptCounts = script.map(shapeCounts);
  const flashCounts = flash.map(shapeCounts);
  const score = (scriptIndex: number, flashIndex: number) => {
    if (script[scriptIndex].name === flash[flashIndex].name) return SAME_NAME_SCORE;
    return similarity(scriptCounts[scriptIndex], flashCounts[flashIndex]);
  };
  const rows = script.length + 1;
  const columns = flash.length + 1;
  const best = Array.from({ length: rows }, () => new Float64Array(columns));
  const step = Array.from({ length: rows }, () => new Uint8Array(columns));
  for (let row = 1; row < rows; row++) {
    for (let column = 1; column < columns; column++) {
      const together = best[row - 1][column - 1] + score(row - 1, column - 1) - PAIR_THRESHOLD;
      const withoutScript = best[row - 1][column];
      const withoutFlash = best[row][column - 1];
      best[row][column] = Math.max(together, withoutScript, withoutFlash);
      if (best[row][column] === together) step[row][column] = KEEP;
      else if (best[row][column] === withoutScript) step[row][column] = SKIP_SCRIPT;
      else step[row][column] = SKIP_FLASH;
    }
  }
  const pairs: FunctionPair[] = [];
  let row = script.length;
  let column = flash.length;
  while (row > 0 && column > 0) {
    const move = step[row][column];
    if (move === KEEP) {
      const value = score(row - 1, column - 1);
      if (value > PAIR_THRESHOLD)
        pairs.push({ script: script[row - 1], flash: flash[column - 1], similarity: value });
      row--;
      column--;
    } else if (move === SKIP_SCRIPT) row--;
    else column--;
  }
  return pairs.reverse();
}

/** Longest common subsequence of statement shapes, as index pairs. */
export function matchStatements(first: Statement[], second: Statement[]) {
  const rows = first.length;
  const columns = second.length;
  const lengths = Array.from({ length: rows + 1 }, () => new Uint32Array(columns + 1));
  for (let row = rows - 1; row >= 0; row--) {
    for (let column = columns - 1; column >= 0; column--) {
      if (first[row].shape === second[column].shape)
        lengths[row][column] = lengths[row + 1][column + 1] + 1;
      else lengths[row][column] = Math.max(lengths[row + 1][column], lengths[row][column + 1]);
    }
  }
  const matches: [number, number][] = [];
  let row = 0;
  let column = 0;
  while (row < rows && column < columns) {
    if (first[row].shape === second[column].shape) {
      matches.push([row, column]);
      row++;
      column++;
    } else if (lengths[row + 1][column] >= lengths[row][column + 1]) row++;
    else column++;
  }
  return matches;
}

function voteKind(
  statement: Statement,
  index: number,
  globals: Map<string, number>,
  locals: Set<string>,
) {
  const token = statement.tokens[index];
  const isProperty = token.property || statement.tokens[index - 1]?.value === ".";
  if (isProperty) return "property";
  if (locals.has(token.value)) return undefined;
  if (globals.has(token.value)) return "global";
  if (statement.tokens[index + 1]?.value === "(") return "call";
  return undefined;
}

export function collectVotes(pairs: FunctionPair[], globals: Map<string, number>) {
  const votes: Vote[] = [];
  for (const pair of pairs) {
    const matches = matchStatements(pair.script.statements, pair.flash.statements);
    for (const [scriptIndex, flashIndex] of matches) {
      const scriptStatement = pair.script.statements[scriptIndex];
      const flashStatement = pair.flash.statements[flashIndex];
      scriptStatement.tokens.forEach((token, index) => {
        if (token.kind !== "identifier" || KEYWORDS.has(token.value)) return;
        const kind = voteKind(scriptStatement, index, globals, pair.script.locals);
        if (!kind) return;
        votes.push({
          kind,
          obfuscated: token.original ?? token.value,
          flash: flashStatement.tokens[index].value,
          pair,
        });
      });
    }
  }
  return votes;
}
