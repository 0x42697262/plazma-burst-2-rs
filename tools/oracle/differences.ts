import { readFileSync, readdirSync } from "node:fs";
import { join, isAbsolute } from "node:path";

function firstField(
  left: unknown,
  right: unknown,
  path: string,
): string | undefined {
  if (Object.is(left, right)) return;
  if (
    left === null ||
    right === null ||
    typeof left !== "object" ||
    typeof right !== "object" ||
    Array.isArray(left) !== Array.isArray(right)
  )
    return path;
  for (const key of new Set([...Object.keys(left), ...Object.keys(right)])) {
    const child =
      path === "trace.ticks" ? "tick " + (Number(key) + 1) : path + "." + key;
    const field = firstField(
      Object.hasOwn(left, key) ? Reflect.get(left, key) : undefined,
      Object.hasOwn(right, key) ? Reflect.get(right, key) : undefined,
      child,
    );
    if (field) return field;
  }
}

/** Raw byte equality decides success. Parse only to explain a failure. */
export function difference(left: Buffer, right: Buffer) {
  if (left.equals(right)) return;
  try {
    return (
      firstField(
        JSON.parse(left.toString()),
        JSON.parse(right.toString()),
        "trace",
      ) ?? "different encoding or field order"
    );
  } catch {
    return "invalid JSON";
  }
}

function files(root: string) {
  if (!root || !isAbsolute(root))
    throw Error("Supply two absolute capture directories");
  return new Set(
    readdirSync(root, { recursive: true, encoding: "utf8" }).filter((name) =>
      name.endsWith(".pb2trace"),
    ),
  );
}

if (import.meta.main) {
  const [, , first, second] = process.argv;
  const left = files(first);
  const right = files(second);
  const paths = [...new Set([...left, ...right])].sort();
  if (!paths.length) throw Error("No capture pairs");
  let failed = 0;
  for (const name of paths) {
    let field;
    if (!left.has(name)) field = "missing first capture";
    else if (!right.has(name)) field = "missing second capture";
    else
      field = difference(
        readFileSync(join(first, name)),
        readFileSync(join(second, name)),
      );
    if (field) {
      failed++;
      console.error(name, field);
    }
  }
  console.log(paths.length - failed, "of", paths.length, "raw traces matched");
  if (failed) process.exitCode = 1;
}
