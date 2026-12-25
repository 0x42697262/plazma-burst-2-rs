import { existsSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { BUILD_ROOT } from "#mapping/mapping";

/**
 * The places of the original the Rust code names by a stable `Site`
 * (`pb2_game::site::Site`): `mapping/<build>/sites.json` gives each its
 * script (by its name in `scripts.json`), line, Rust file and what it is,
 * and each case label of the trigger runner's `switch` its first line. The
 * build script of `pb2_game` writes the enum from it.
 *
 * - `node tools/mapping/sites.ts` fails where a site no Rust file names is
 *   left in the table, a Rust file names a site the table lacks, or a site
 *   names a script `scripts.json` lacks (run by `node tools/mapping/check.ts`);
 * - `node tools/mapping/sites.ts add <Name> <script>:<line> <file.rs> "<what>"`
 *   adds a site;
 * - `node tools/mapping/sites.ts where <Name>` prints its script, file and line.
 */

export const SITES = join(BUILD_ROOT, "sites.json");
export const SCRIPTS = join(BUILD_ROOT, "scripts.json");

export interface Site {
  /** The script by its stable name, such as `game` or `triggers`. */
  script: string;
  line: number;
  /** The Rust file that first names it. */
  rust: string;
  description: string;
}

export interface SitesTable {
  schema_version: number;
  build: string;
  note: string;
  sites: Record<string, Site>;
  /** The first line of each case label of the trigger runner, by label. */
  cases: Record<string, number>;
}

export function readSites(path = SITES): SitesTable {
  return JSON.parse(readFileSync(path, "utf8"));
}

export function serializeSites(table: SitesTable) {
  const sites = Object.fromEntries(Object.entries(table.sites).sort(([left], [right]) => (left < right ? -1 : left > right ? 1 : 0)));
  return JSON.stringify({ ...table, sites }, null, 2) + "\n";
}

/** The stable names `Site::<Name>` a Rust source refers to. */
export function referencedSites(source: string): Set<string> {
  return new Set([...source.matchAll(/(?<![\w:])Site::([A-Z]\w*)/gu)].map((match) => match[1]));
}

/** The variants a table defines: its sites and `Case<label>` of each case. */
export function variants(table: SitesTable): Set<string> {
  return new Set([...Object.keys(table.sites), ...Object.keys(table.cases).map((label) => "Case" + label)]);
}

/** What is wrong with the table against the Rust sources and the scripts table. */
export function siteProblems(table: SitesTable, sources: Map<string, string>, scripts: Record<string, string>): string[] {
  const problems: string[] = [];
  const named = new Set<string>();
  const defined = variants(table);
  for (const [file, source] of sources)
    for (const name of referencedSites(source)) {
      named.add(name);
      if (!defined.has(name)) problems.push(file + ": Site::" + name + " is not in " + SITES);
    }
  for (const [name, site] of Object.entries(table.sites)) {
    if (!named.has(name)) problems.push(SITES + ": no Rust file names the site " + name + "; remove it");
    if (!(site.script in scripts)) problems.push(SITES + ": site " + name + " names the script " + site.script + ", which " + SCRIPTS + " lacks");
    if (!Number.isInteger(site.line) || site.line < 1) problems.push(SITES + ": site " + name + " has no line");
  }
  return problems;
}

/** The table with one more site. */
export function addSite(table: SitesTable, name: string, place: string, rust: string, description: string): SitesTable {
  if (!/^[A-Z][A-Za-z0-9]*$/u.test(name)) throw Error("A site's name is a Rust variant name: " + name);
  if (variants(table).has(name)) throw Error("The table has a site named " + name);
  const match = /^(\w+):(\d+)$/u.exec(place);
  if (!match) throw Error("A place is <script>:<line>, such as game:12694: " + place);
  return { ...table, sites: { ...table.sites, [name]: { script: match[1], line: Number(match[2]), rust, description } } };
}

/** Every Rust file of the game crate and the desktop app. */
function rustSources(): Map<string, string> {
  const sources = new Map<string, string>();
  const walk = (folder: string) => {
    for (const entry of readdirSync(folder, { withFileTypes: true })) {
      const path = join(folder, entry.name);
      if (entry.isDirectory()) walk(path);
      else if (entry.name.endsWith(".rs")) sources.set(path, readFileSync(path, "utf8"));
    }
  };
  for (const root of ["crates/game", "apps/desktop"]) if (existsSync(root)) walk(root);
  return sources;
}

export function checkSites(): string[] {
  const scripts: Record<string, string> = JSON.parse(readFileSync(SCRIPTS, "utf8")).scripts;
  return siteProblems(readSites(), rustSources(), scripts);
}

if (import.meta.main) {
  const [command, ...rest] = process.argv.slice(2);
  if (command === "add") {
    const [name, place, rust, description] = rest;
    if (!name || !place || !rust || !description) throw Error('Usage: node tools/mapping/sites.ts add <Name> <script>:<line> <file.rs> "<what>"');
    writeFileSync(SITES, serializeSites(addSite(readSites(), name, place, rust, description)));
  } else if (command === "where") {
    const table = readSites();
    const scripts: Record<string, string> = JSON.parse(readFileSync(SCRIPTS, "utf8")).scripts;
    const label = /^Case(\d+)$/u.exec(rest[0] ?? "");
    const site = label ? { script: "triggers", line: table.cases[label[1]] } : table.sites[rest[0] ?? ""];
    if (!site || site.line === undefined) throw Error("No site named " + rest[0]);
    console.log(site.script + " " + scripts[site.script] + ":" + site.line);
  } else {
    const found = checkSites();
    for (const problem of found) console.error(problem);
    if (found.length) process.exit(1);
    console.error("sites: every site is named in the Rust sources and every named site is mapped");
  }
}
