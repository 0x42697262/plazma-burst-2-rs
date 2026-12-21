import { readFileSync } from "node:fs";
export const kinds = [
  "actions",
  "branches",
  "elements",
  "functions",
  "initialization",
  "inputs",
  "random",
  "settings",
];
export function entries(kind) {
  return readFileSync("inventory/" + kind + ".jsonl", "utf8")
    .trimEnd()
    .split("\n")
    .map(JSON.parse);
}
export function inventory() {
  return kinds.flatMap(entries);
}
