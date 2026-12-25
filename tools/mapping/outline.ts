/**
 * The doc comments of a Rust file and the item each one documents, found by
 * indentation alone: the workspace is formatted by rustfmt, so an item inside
 * an `impl`, a `struct`, an `enum`, a `trait`, a `mod` or a `fn` is indented
 * deeper than the line that opens it.
 *
 * An item is named by its path inside the file: `Type::method`, `Type::field`,
 * `Enum::Variant`, `module::function`, a bare `NAME` at the top level, and the
 * empty path for the file's own `//!` comment. A path that comes twice gets
 * `#2`, `#3`, … in the order of the file, so every doc block has one key.
 */

export interface DocBlock {
  /** Path of the documented item inside its file; `""` for the file's `//!`. */
  item: string;
  /** What the item is: `fn`, `const`, `struct`, `impl`, `field`, `variant`, `module`, … */
  kind: string;
  /** First line of the block, 1-based. */
  start: number;
  /** Last line of the block, 1-based. */
  end: number;
  /** Text of each line after `///` or `//!` and one space. */
  text: string[];
  /** The whitespace before `///` or `//!`. */
  indent: string;
  /** `//!` for an inner comment, `///` for an outer one. */
  marker: "///" | "//!";
}

const DOC_LINE = /^(\s*)(\/\/[/!])(?: ?)(.*)$/u;
const VISIBILITY = /^(?:pub(?:\([^)]*\))?\s+)?(?:default\s+)?(?:const\s+(?=(?:unsafe\s+|async\s+|extern\s+"[^"]*"\s+)*fn\b))?(?:async\s+)?(?:unsafe\s+)?(?:extern\s+"[^"]*"\s+)?/u;
const NAMED_ITEM = /^(fn|const|static|struct|enum|union|trait|type|mod)\s+(?:mut\s+)?(r#)?([A-Za-z_][A-Za-z0-9_]*)/u;
const MACRO_RULES = /^macro_rules!\s+([A-Za-z_][A-Za-z0-9_]*)/u;
const IMPLEMENTATION = /^impl\b/u;
const FIELD = /^(r#)?([A-Za-z_][A-Za-z0-9_]*)\s*:(?!:)/u;
const VARIANT = /^([A-Z][A-Za-z0-9_]*)\s*(?:[({,=]|$)/u;
const ATTRIBUTE = /^#!?\[/u;

interface Scope {
  indent: number;
  name: string;
  kind: string;
}

function indentation(line: string) {
  return line.length - line.trimStart().length;
}

/**
 * The name of an `impl` block: `impl<'a> Type<'a> {` gives `Type`, and
 * `impl<'a> Trait for Type<'a> {` gives `<Type as Trait>`.
 */
export function implementedType(header: string) {
  let text = header.replace(/^impl\s*/u, "");
  if (text.startsWith("<")) {
    let depth = 0;
    let index = 0;
    for (; index < text.length; index++) {
      if (text[index] === "<") depth++;
      if (text[index] === ">") depth--;
      if (depth === 0) break;
    }
    text = text.slice(index + 1).trimStart();
  }
  const forIndex = text.search(/\sfor\s/u);
  let implemented = "";
  if (forIndex >= 0) {
    implemented = text.slice(0, forIndex).replace(/\s+/gu, " ").trim();
    text = text.slice(forIndex + " for ".length).trimStart();
  }
  const name = text.match(/^(?:&(?:'[A-Za-z_]+\s+)?(?:mut\s+)?)?(?:[A-Za-z_][A-Za-z0-9_]*::)*([A-Za-z_][A-Za-z0-9_]*)/u);
  const type = name?.[1] ?? "impl";
  if (implemented) return "<" + type + " as " + implemented + ">";
  return type;
}

/** What a line that starts an item declares: its kind and name, or `null`. */
export function declaration(line: string): { kind: string; name: string } | null {
  const text = line.trim().replace(VISIBILITY, "");
  const named = text.match(NAMED_ITEM);
  if (named) return { kind: named[1], name: named[3] };
  const macro = text.match(MACRO_RULES);
  if (macro) return { kind: "macro", name: macro[1] };
  if (IMPLEMENTATION.test(text)) return { kind: "impl", name: implementedType(text) };
  return null;
}

/** The name of a field or variant line inside a `struct` or `enum`. */
function member(line: string, parent: Scope | undefined) {
  const text = line.trim().replace(VISIBILITY, "");
  if (parent?.kind === "enum") return text.match(VARIANT)?.[1] ?? null;
  const field = text.match(FIELD);
  if (field) return field[2];
  return text.match(VARIANT)?.[1] ?? null;
}

/** Skips attributes (also those over several lines) and blank lines from `index`. */
function itemLine(lines: string[], index: number) {
  let depth = 0;
  for (let current = index; current < lines.length; current++) {
    const text = lines[current].trim();
    if (depth > 0 || ATTRIBUTE.test(text)) {
      for (const character of text) {
        if (character === "[" || character === "(") depth++;
        if (character === "]" || character === ")") depth--;
      }
      continue;
    }
    if (text === "") continue;
    return current;
  }
  return -1;
}

/** Every doc block of `source` with the path of the item it documents. */
export function outline(source: string): DocBlock[] {
  const lines = source.split("\n");
  const blocks: DocBlock[] = [];
  const scopes: Scope[] = [];
  const seen = new Map<string, number>();
  const key = (path: string) => {
    const count = (seen.get(path) ?? 0) + 1;
    seen.set(path, count);
    if (count === 1) return path;
    return path + "#" + count;
  };
  let index = 0;
  while (index < lines.length) {
    const line = lines[index];
    const doc = line.match(DOC_LINE);
    const depth = indentation(line);
    if (line.trim() !== "") while (scopes.length && scopes[scopes.length - 1].indent >= depth) scopes.pop();
    if (doc) {
      const marker = doc[2] as "///" | "//!";
      const start = index;
      const text: string[] = [];
      while (index < lines.length) {
        const next = lines[index].match(DOC_LINE);
        if (!next || next[2] !== marker || next[1] !== doc[1]) break;
        text.push(next[3]);
        index++;
      }
      let path: string;
      let kind = "module";
      if (marker === "//!") path = scopes.map((scope) => scope.name).join("::");
      else {
        const target = itemLine(lines, index);
        const parent = scopes[scopes.length - 1];
        let leaf = "?";
        kind = "?";
        if (target >= 0) {
          const declared = declaration(lines[target]);
          if (declared) {
            leaf = declared.name;
            kind = declared.kind;
          } else {
            leaf = member(lines[target], parent) ?? "?";
            kind = "field";
            if (parent?.kind === "enum") kind = "variant";
          }
        }
        path = [...scopes.map((scope) => scope.name), leaf].join("::");
      }
      blocks.push({ item: key(path), kind, start: start + 1, end: index, text, indent: doc[1], marker });
      continue;
    }
    const declared = declaration(line);
    const opens = !/;\s*$/u.test(line);
    if (declared && opens) scopes.push({ indent: depth, name: declared.name, kind: declared.kind });
    else if (!declared && /\{\s*$/u.test(line) && scopes[scopes.length - 1]?.kind === "enum") {
      const variant = member(line, scopes[scopes.length - 1]);
      if (variant) scopes.push({ indent: depth, name: variant, kind: "variant" });
    }
    index++;
  }
  return blocks;
}
