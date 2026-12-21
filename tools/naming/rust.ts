/**
 * Rust names from Flash names: `PlayerLogic` → `player_logic`,
 * `MP_myid` → `mp_myid`, `GSPEED2` → `gspeed2`, `atox` → `atox`.
 * A Flash name of one character has no readable Rust form; it is left empty
 * so a person names it with evidence.
 */
const MINIMUM_LENGTH = 2;
const WORD_BOUNDARY = /([a-z0-9])([A-Z])|([A-Z]+)([A-Z][a-z])/gu;
const RUST_KEYWORDS = new Set(
  (
    "as break const continue crate else enum extern false fn for if impl in let loop " +
    "match mod move mut pub ref return self static struct super trait true type unsafe use where while " +
    "abstract become box do final macro override priv typeof unsized virtual yield async await dyn try"
  ).split(" "),
);
const RAW_PREFIX = "r#";

export function rustName(flash: string) {
  const snake = flash
    .replace(WORD_BOUNDARY, (_match, lower, upper, run, next) => {
      if (lower) return lower + "_" + upper;
      return run + "_" + next;
    })
    .replace(/__+/gu, "_")
    .replace(/^_|_$/gu, "")
    .toLowerCase();
  if (snake.length < MINIMUM_LENGTH) return "";
  if (RUST_KEYWORDS.has(snake)) return RAW_PREFIX + snake;
  return snake;
}
