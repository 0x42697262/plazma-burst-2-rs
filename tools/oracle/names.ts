import { readFile } from "node:fs/promises";
import { timeline, checkFlash } from "#oracle/source";
import entries from "#names" with { type: "json" };

export function identifier(name: string) {
  const entry = entries.find((item) => item.name === name);
  if (!entry) throw Error("Unknown name " + name);
  return entry.identifier;
}

export async function checkNames() {
  await checkFlash("flash");
  const lines = (await readFile("game/scripts/frame2.js", "utf8")).split("\n");
  const main = (await readFile("game/scripts/main.js", "utf8")).split("\n");
  const literals = await readFile("game/_strings.js", "utf8");
  const reference = (await readFile("flash/" + timeline, "utf8")).split("\n");
  const seen = new Set<string>();
  for (const entry of entries) {
    const { kind, name, line, flash, identifier: token } = entry;
    let marker = "." + token + "=";
    if (kind === "function") marker = "function " + token + "(";
    if (kind === "global") marker = "var " + token + "=";
    let source = lines;
    let counterpart = name;
    if ("key" in entry && entry.key) {
      marker = "[" + token + "]=";
      counterpart = "." + entry.key + " ";
      if (!literals.includes("." + token + "='" + entry.key + "';"))
        throw Error("Unknown field " + token);
    }
    if ("script" in entry && entry.script === "main.js") {
      source = main;
      marker = "let " + token + "=";
    }
    if (
      seen.has(name) ||
      !source[line - 1]?.includes(marker) ||
      (flash !== null && !reference[flash - 1]?.includes(counterpart)) ||
      !entry.evidence
    )
      throw Error(
        "Check " +
          name +
          " at frame2.js:" +
          line +
          " and MainTimeline.as:" +
          flash,
      );
    seen.add(name);
  }
  return seen.size;
}
if (import.meta.main)
  console.log(await checkNames(), "source mappings verified");
