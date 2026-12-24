import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { collectVotes, pairFunctions, type FunctionPair, type Vote } from "#naming/align";
import { readManual } from "#naming/manual";
import { rustName } from "#naming/rust";
import { FLASH_PATH, SCRIPT, SCRIPT_PATH, flashSource, scriptSource } from "#naming/sources";

/**
 * Generate the names map. Every row maps one obfuscated HTML5 identifier to a
 * Rust name, with the Flash name and the evidence for it. Rows come from the
 * structural alignment (automatic) or from `names/manual/` (reviewed by
 * hand, one file per name: `#naming/manual`). `names/proposals.jsonl` keeps every automatic candidate, accepted or
 * not, so rejected ones can be reviewed.
 *
 * Run with `--write` to regenerate both files, without it to compare.
 */
export type NameKind = "global" | "property" | "function";

export interface NameRow {
  kind: NameKind;
  obfuscated: string;
  rust: string;
  flash: string;
  script_line: number | null;
  flash_line: number | null;
  source: "automatic" | "manual";
  evidence: string;
}

interface Proposal extends NameRow {
  accepted: boolean;
  reason: string;
}

export const PROPOSALS = "names/proposals.jsonl";
export const MAP = "names/map.jsonl";
const MINIMUM_VOTES = 2;
const MINIMUM_SHARE = 0.8;
const PAIR_ACCEPTANCE = 0.7;
const EXAMPLES = 3;
const SOLE_CLAIM = 1;
const SHARE_DIGITS = 2;

function location(pair: FunctionPair) {
  return SCRIPT + ":" + pair.script.line + "↔MainTimeline.as:" + pair.flash.line;
}

function tally(votes: Vote[]) {
  const groups = new Map<string, Map<string, Vote[]>>();
  for (const vote of votes) {
    const key = vote.kind + "\t" + vote.obfuscated;
    const byFlash = groups.get(key) ?? new Map<string, Vote[]>();
    const list = byFlash.get(vote.flash) ?? [];
    list.push(vote);
    byFlash.set(vote.flash, list);
    groups.set(key, byFlash);
  }
  return groups;
}

function ranked(byFlash: Map<string, Vote[]>) {
  return [...byFlash].sort(
    ([firstName, first], [secondName, second]) =>
      second.length - first.length || compareText(firstName, secondName),
  );
}

export function compareText(first: string, second: string) {
  return Buffer.compare(Buffer.from(first), Buffer.from(second));
}

function examples(votes: Vote[]) {
  const places = [...new Set(votes.map((vote) => location(vote.pair)))].sort(compareText);
  return places.slice(0, EXAMPLES).join(", ");
}

function voteProposal(
  kind: "global" | "property",
  obfuscated: string,
  byFlash: Map<string, Vote[]>,
  lines: { globals: Map<string, number>; fields: Map<string, number> },
): Proposal {
  const order = ranked(byFlash);
  const [flash, winning] = order[0];
  const total = order.reduce((sum, [, list]) => sum + list.length, 0);
  const share = winning.length / total;
  const accepted = winning.length >= MINIMUM_VOTES && share >= MINIMUM_SHARE;
  let reason = "accepted";
  if (!accepted) reason = "too few or split votes";
  let scriptLine = null;
  let flashLine = null;
  if (kind === "global") {
    scriptLine = lines.globals.get(obfuscated) ?? null;
    flashLine = lines.fields.get(flash) ?? null;
  }
  return {
    kind,
    obfuscated,
    rust: rustName(flash),
    flash,
    script_line: scriptLine,
    flash_line: flashLine,
    source: "automatic",
    evidence:
      winning.length + " of " + total + " statement pairs (share " +
      share.toFixed(SHARE_DIGITS) + "), e.g. " + examples(winning),
    accepted,
    reason,
  };
}

interface CallSummary {
  name: string;
  votes: number;
  share: number;
  decisive: boolean;
}

function summarizeCalls(calls: Map<string, Vote[]> | undefined): CallSummary | undefined {
  if (!calls) return undefined;
  const order = ranked(calls);
  const [name, list] = order[0];
  const total = order.reduce((sum, [, entries]) => sum + entries.length, 0);
  const share = list.length / total;
  const decisive = list.length >= MINIMUM_VOTES && share >= MINIMUM_SHARE;
  return { name, votes: list.length, share, decisive };
}

/**
 * A paired function is accepted when its shapes are similar enough and no
 * decisive call vote names another function, or when decisive call votes
 * confirm the pairing despite lower similarity.
 */
function functionProposals(pairs: FunctionPair[], callVotes: Map<string, Map<string, Vote[]>>) {
  return pairs.map((pair): Proposal => {
    const calls = summarizeCalls(callVotes.get("call\t" + pair.script.name));
    let callNote = "no call votes";
    if (calls) callNote = calls.votes + " call votes for " + calls.name;
    const contradicted = calls?.decisive === true && calls.name !== pair.flash.name;
    const confirmed = calls?.decisive === true && calls.name === pair.flash.name;
    const similar = pair.similarity >= PAIR_ACCEPTANCE;
    const accepted = !contradicted && (similar || confirmed);
    let reason = "accepted";
    if (contradicted) reason = "call votes name another function";
    else if (!accepted) reason = "low structural similarity";
    return {
      kind: "function",
      obfuscated: pair.script.name,
      rust: rustName(pair.flash.name),
      flash: pair.flash.name,
      script_line: pair.script.line,
      flash_line: pair.flash.line,
      source: "automatic",
      evidence:
        "statement-shape similarity " + pair.similarity.toFixed(SHARE_DIGITS) + ", " + callNote +
        ", " + location(pair),
      accepted,
      reason,
    };
  });
}

/** Functions without a structural pair, named by the calls that reach them. */
function callProposals(
  pairs: FunctionPair[],
  groups: Map<string, Map<string, Vote[]>>,
  scriptLines: Map<string, number>,
  flashLines: Map<string, number>,
) {
  const paired = new Set(pairs.map((pair) => pair.script.name));
  const proposals: Proposal[] = [];
  for (const [key, calls] of groups) {
    const [kind, obfuscated] = key.split("\t");
    if (kind !== "call" || paired.has(obfuscated) || !scriptLines.has(obfuscated)) continue;
    const summary = summarizeCalls(calls);
    if (!summary) continue;
    let reason = "accepted";
    if (!summary.decisive) reason = "too few or split call votes";
    proposals.push({
      kind: "function",
      obfuscated,
      rust: rustName(summary.name),
      flash: summary.name,
      script_line: scriptLines.get(obfuscated) ?? null,
      flash_line: flashLines.get(summary.name) ?? null,
      source: "automatic",
      evidence:
        summary.votes + " call votes (share " + summary.share.toFixed(SHARE_DIGITS) +
        "), e.g. " + examples(calls.get(summary.name) ?? []),
      accepted: summary.decisive,
      reason,
    });
  }
  return proposals;
}

/** Two accepted rows of one namespace may not claim the same Rust name. */
function rejectCollisions(proposals: Proposal[]) {
  const claims = new Map<string, Proposal[]>();
  for (const proposal of proposals) {
    if (!proposal.accepted) continue;
    let namespace = "value";
    if (proposal.kind === "property") namespace = "property";
    const key = namespace + "\t" + proposal.rust;
    claims.set(key, [...(claims.get(key) ?? []), proposal]);
  }
  for (const claimants of claims.values()) {
    if (claimants.length === SOLE_CLAIM) continue;
    for (const proposal of claimants) {
      proposal.accepted = false;
      proposal.reason = "Rust name claimed by " + claimants.length + " identifiers";
    }
  }
}

function rejectUnnamed(proposals: Proposal[]) {
  for (const proposal of proposals) {
    if (!proposal.accepted || proposal.rust) continue;
    proposal.accepted = false;
    proposal.reason = "single-character Flash name needs a reviewed name";
  }
}

const RUST_IDENTIFIER = /^(?:r#)?[a-z][a-z0-9_]+$/u;

function namespaceOf(row: NameRow) {
  if (row.kind === "property") return "property";
  return "value";
}

/**
 * Every row needs a valid snake_case Rust name of two or more characters and
 * evidence; no two rows of one namespace share a Rust name or an obfuscated
 * identifier.
 */
export function validateMap(rows: NameRow[]) {
  const problems: string[] = [];
  const rustNames = new Map<string, string>();
  const identifiers = new Set<string>();
  for (const row of rows) {
    const label = row.kind + " " + row.obfuscated;
    if (!RUST_IDENTIFIER.test(row.rust)) problems.push(label + ": invalid Rust name " + row.rust);
    if (!row.evidence) problems.push(label + ": no evidence");
    const identifierKey = row.kind + "\t" + row.obfuscated;
    if (identifiers.has(identifierKey)) problems.push(label + ": listed twice");
    identifiers.add(identifierKey);
    const rustKey = namespaceOf(row) + "\t" + row.rust;
    const owner = rustNames.get(rustKey);
    if (owner) problems.push(label + ": Rust name " + row.rust + " already used by " + owner);
    rustNames.set(rustKey, label);
  }
  if (problems.length) throw Error("Invalid names map:\n" + problems.join("\n"));
}

export function readRows<Row>(path: string): Row[] {
  if (!existsSync(path)) return [];
  return readFileSync(path, "utf8")
    .split("\n")
    .filter(Boolean)
    .map((line) => JSON.parse(line));
}

function serialize(rows: object[]) {
  return rows.map((row) => JSON.stringify(row)).join("\n") + "\n";
}

function byKindAndName(first: NameRow, second: NameRow) {
  return compareText(first.kind, second.kind) || compareText(first.obfuscated, second.obfuscated);
}

export function propose() {
  const script = scriptSource();
  const flash = flashSource();
  const pairs = pairFunctions(script.functions, flash.functions);
  const groups = tally(collectVotes(pairs, script.globals));
  const scriptLines = new Map(script.functions.map((entry) => [entry.name, entry.line]));
  const proposals: Proposal[] = [
    ...functionProposals(pairs, groups),
    ...callProposals(pairs, groups, scriptLines, flash.methods),
  ];
  const lines = { globals: script.globals, fields: flash.fields };
  for (const [key, byFlash] of groups) {
    const [kind, obfuscated] = key.split("\t");
    if (kind === "global" || kind === "property")
      proposals.push(voteProposal(kind, obfuscated, byFlash, lines));
  }
  rejectUnnamed(proposals);
  rejectCollisions(proposals);
  proposals.sort(byKindAndName);
  const manual = readManual();
  const manualKeys = new Set(manual.map((row) => row.kind + "\t" + row.obfuscated));
  const automatic = proposals
    .filter((proposal) => proposal.accepted)
    .filter((proposal) => !manualKeys.has(proposal.kind + "\t" + proposal.obfuscated))
    .map(({ accepted: _accepted, reason: _reason, ...row }) => row);
  const map = [...automatic, ...manual.map((row) => ({ ...row, source: "manual" as const }))];
  map.sort(byKindAndName);
  validateMap(map);
  return { proposals: serialize(proposals), map: serialize(map) };
}

if (import.meta.main) {
  if (!existsSync(SCRIPT_PATH) || !existsSync(FLASH_PATH))
    throw Error("Run tools/fetch_game first: the names map is generated from game/ and flash/");
  const { proposals, map } = propose();
  if (process.argv.includes("--write")) {
    writeFileSync(PROPOSALS, proposals);
    writeFileSync(MAP, map);
  } else if (readFileSync(PROPOSALS, "utf8") !== proposals || readFileSync(MAP, "utf8") !== map)
    throw Error("names/ is out of date: run node tools/naming/propose.ts --write");
}
