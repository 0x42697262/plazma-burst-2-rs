/**
 * Tokens and statement shapes shared by the HTML5 and Flash sources.
 *
 * Both sources come from the same game code: the HTML5 build was converted
 * from the Flash build and then obfuscated, so statements keep their order and
 * operators. A statement's shape is its token sequence with every identifier
 * replaced by `ID`; two statements with the same shape pair their identifiers
 * position by position.
 */
export type TokenKind = "string" | "identifier" | "number" | "punctuation";

export interface Token {
  kind: TokenKind;
  value: string;
  original?: string;
  property?: boolean;
}

export interface Statement {
  tokens: Token[];
  shape: string;
}

const PATTERN =
  /\s+|\/\/[^\n]*|("(?:[^"\\\n]|\\.)*"|'(?:[^'\\\n]|\\.)*'|`(?:[^`\\]|\\.)*`)|([\p{L}$_][\p{L}\p{N}$_]*)|(0x[0-9a-fA-F]+|\d+\.?\d*(?:e[+-]?\d+)?|\.\d+)|(>>>=|===|!==|>>>|<<=|>>=|\*\*|==|!=|<=|>=|&&|\|\||\+\+|--|\+=|-=|\*=|\/=|%=|&=|\|=|\^=|=>|\.<|[{}()[\];,.?:~!<>=+\-*/%&|^@])|([^])/guy;

export const KEYWORDS = new Set(
  (
    "if else for while do return break continue switch case default new var let const " +
    "function true false null undefined typeof instanceof in delete void throw try catch finally"
  ).split(" "),
);

const BLOCK_OPENERS = ["if", "while", "for"];
const DECLARATIONS = ["var", "let", "const"];
const STRICT_EQUALITY = new Map([
  ["===", "=="],
  ["!==", "!="],
]);
const PLAIN_PROPERTY = /^[A-Za-z_]\w*$/u;
const SHAPE_IDENTIFIER = "ID";

export function tokenize(text: string) {
  const tokens: Token[] = [];
  PATTERN.lastIndex = 0;
  while (PATTERN.lastIndex < text.length) {
    const match = PATTERN.exec(text);
    if (!match) throw Error("Untokenizable text at offset " + PATTERN.lastIndex);
    const [, literal, identifier, number, punctuation, other] = match;
    if (literal) tokens.push({ kind: "string", value: unquote(literal) });
    else if (identifier) tokens.push({ kind: "identifier", value: identifier });
    else if (number) tokens.push({ kind: "number", value: String(Number(number)) });
    else if (punctuation) tokens.push({ kind: "punctuation", value: punctuation });
    else if (other) tokens.push({ kind: "punctuation", value: other });
  }
  return tokens;
}

function unquote(literal: string) {
  return '"' + literal.slice(1, -1) + '"';
}

function equality(token: Token): Token {
  const loose = STRICT_EQUALITY.get(token.value);
  if (token.kind === "punctuation" && loose) return { kind: "punctuation", value: loose };
  return token;
}

/**
 * HTML5 tokens: drop declaration keywords, turn `object[$key]` into
 * `object.name` when `_strings.js` maps `$key` to a plain property name, and
 * inline other `_strings.js` keys as string literals. The original key is
 * kept on the token so votes name the obfuscated identifier.
 */
export function normalizeScript(tokens: Token[], strings: Map<string, string>) {
  const normalized: Token[] = [];
  for (let index = 0; index < tokens.length; index++) {
    const token = tokens[index];
    if (token.kind === "identifier" && DECLARATIONS.includes(token.value)) continue;
    const key = tokens[index + 1];
    const closing = tokens[index + 2];
    const isLookup =
      token.value === "[" && key?.kind === "identifier" && closing?.value === "]";
    const literal = key && strings.get(key.value);
    if (isLookup && literal !== undefined && PLAIN_PROPERTY.test(literal)) {
      normalized.push(
        { kind: "punctuation", value: "." },
        { kind: "identifier", value: literal, original: key.value, property: true },
      );
      index += 2;
      continue;
    }
    const inlined = token.kind === "identifier" && strings.get(token.value);
    if (inlined !== undefined && inlined !== false) {
      normalized.push({ kind: "string", value: '"' + inlined + '"', original: token.value });
      continue;
    }
    normalized.push(equality(token));
  }
  return normalized;
}

/**
 * Flash tokens: drop `this.` and declaration type annotations so the shape
 * matches the HTML5 statement.
 */
export function normalizeFlash(tokens: Token[]) {
  const normalized: Token[] = [];
  for (let index = 0; index < tokens.length; index++) {
    const token = tokens[index];
    if (token.value === "this" && tokens[index + 1]?.value === ".") {
      index++;
      continue;
    }
    if (token.kind === "identifier" && DECLARATIONS.includes(token.value)) {
      normalized.push(tokens[index + 1]);
      index++;
      if (tokens[index + 1]?.value === ":") index = skipType(tokens, index + 2);
      continue;
    }
    normalized.push(equality(token));
  }
  return normalized;
}

function skipType(tokens: Token[], typeIndex: number) {
  let index = typeIndex;
  while (tokens[index + 1]?.value === ".<" || tokens[index + 1]?.value === ">") index++;
  return index;
}

export function statements(tokens: Token[]) {
  const result: Statement[] = [];
  let current: Token[] = [];
  let depth = 0;
  const flush = () => {
    if (current.length) result.push({ tokens: current, shape: shapeOf(current) });
    current = [];
  };
  for (const token of tokens) {
    const isBrace = token.value === "{" || token.value === "}";
    if (token.kind === "punctuation" && isBrace && depth === 0) {
      flush();
      continue;
    }
    if (token.kind === "punctuation" && token.value === ";" && depth === 0) {
      flush();
      continue;
    }
    if (token.kind === "identifier" && token.value === "else" && depth === 0) {
      flush();
      current.push(token);
      flush();
      continue;
    }
    current.push(token);
    if (token.value === "(") depth++;
    if (token.value === ")") {
      depth--;
      const opensBlock = BLOCK_OPENERS.includes(current[0]?.value);
      if (depth === 0 && opensBlock) flush();
    }
  }
  flush();
  return result;
}

function shapeOf(tokens: Token[]) {
  return tokens
    .map((token) => {
      const isName = token.kind === "identifier" && !KEYWORDS.has(token.value);
      if (isName) return SHAPE_IDENTIFIER;
      return token.value;
    })
    .join(" ");
}
