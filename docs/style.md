# Code style

Every rule here is enforced by a tool, listed in §12. A rule no tool can check is marked
**(review)**. When idiomatic Rust and a rule of this repository disagree, the rule wins and the
conflict is listed in §13.

## 1. Names

- **No single-character identifiers (hard rule).** Variables, parameters, closure parameters,
  fields, functions, modules, generic parameters and lifetimes. `index`, not `i`;
  `position.horizontal`, not `p.x`; `|entry| …`, not `|e| …`; `Item`, not `T`; `'world`, not
  `'a`. `_` alone is allowed for an ignored value.
- **No abbreviations** **(review)**: `velocity`, not `vel`; `character`, not `char_`;
  `projectile`, not `proj`. Accepted short words are the `cargo xtask lint` allow list
  (`id`, `hp`, `ui`, `xml`, `gpu`, `url`, `fps`).
- Types and modules are nouns; functions are verbs (`apply_gravity`, `parse_map`); booleans read as
  questions (`is_grounded`, `has_line_of_sight`).
- No module named `utils`, `helpers`, `common`, `misc` or `shared` **(review)**. A helper lives in
  the module of the thing it works on and is named for what it does.
- Names follow the original game's terms where players know them (`gun`, `grenade`, `region`,
  `trigger`), and the names of the decompiled Flash game where they exist.

## 2. Imports and paths

- **No relative paths (hard rule).** Never `super::` or `self::` at the start of a path, in a
  `use` or in an expression. Use `crate::…` inside a crate and `pb2_<crate>::…` across crates.
  `self` inside a `use` group is allowed: `use crate::physics::{self, Collision};`.
- No `#[path = …]`.
- No glob imports (`use crate::physics::*`), including in tests. Enum variants are written with
  their type (`Team::Alpha`) or imported by name.
- Group imports by crate root manually, using one `use` per root. Stable rustfmt 1.96 sorts
  imports within groups. Its `group_imports` and `imports_granularity` options require nightly.

## 3. Choosing a value

- **No `if` expression inside another expression (hard rule).** An `if` that yields a value is
  the whole right side of a `let` or the whole tail of a function, never an argument, an operand,
  a field initializer or a branch of another `if`.
- **No nested value `if` (hard rule).** A value chosen among more than two cases is a `match`, or
  a small named function.
- **A value `if` always spans lines.** rustfmt sets `single_line_if_else_max_width = 0`.
- **No `bool::then_some(…).unwrap_or(…)`** or similar chains standing in for a conditional.
- **Explaining variables:** a condition that needs a moment to read gets a name:
  `let is_falling_fast = velocity.vertical > tuning::FALL_DAMAGE_SPEED;`.
- Prefer `match` on enums over `if` chains; no `_ =>` arm on enums the crate owns, so a new
  variant fails to compile where it is not handled.

Allowed:

```rust
let facing = if aim.horizontal < 0.0 {
    Facing::Left
} else {
    Facing::Right
};
```

Not allowed:

```rust
draw(if is_dead { dead_sprite } else { alive_sprite });
let speed = if crouching { CROUCH } else if running { RUN } else { WALK };
```

## 4. Comments

- **No `//` or `/* */` comments (hard rule).** Doc comments `///` and `//!` are the only comments.
  No `/** */` or `/*! */`.
- **Every crate has a `//!`**: its job, what it may depend on, how it works. It replaces a design
  page in `docs/`.
- **Every public item has a `///`** (`missing_docs`). Private items get one when the *why* is not
  obvious from the name **(review)**.
- A doc comment says what the name cannot: why, units, invariants, the original it ports, the
  errors it returns (`# Errors`). It never restates the name ("Returns the speed" on `speed()`)
  **(review)**.
- A ported function or constant names its origin in `mapping/<build>/`, never in the Rust: no
  obfuscated identifier, script or Flash file name or original line in any `.rs` file
  (`cargo xtask lint` refuses the identifiers, the file names and the citations). Every `const` in a `tuning.rs` has a citation there
  (`cargo xtask lint`). A place of the original is a `Site` whose line `mapping/<build>/sites.json`
  holds, never a number: `cargo xtask lint` refuses a mapped line given as an error's place,
  at a parameter named for a line or site, or as the value of a `const`, `let`, field or
  function so named.
- A kept quirk of the original says so under `# Quirk`, with the test that pins it.
- Links between items are intra-doc links (`[`World::tick`]`), checked by rustdoc.
- Examples in doc comments are doctests and must pass; they follow every rule here.
- A lint is silenced only with `#[expect(lint, reason = "…")]`. `#[allow]` is not used.

## 5. Numbers and conversions

- **No `as` casts (hard rule).** Conversions go through `From`/`TryFrom` or a named function in
  `pb2_js_number` (`to_int32`, `to_uint32`, `to_index`). Rust's `f64 as i32` saturates; JavaScript
  wraps, so `as` is wrong for the port.
- In `pb2_game`, floats follow JavaScript: every operation beyond `+ - * / %` comes from
  `pb2_js_number` (`js_round`, `js_floor`, `js_sqrt`, `js_sin`, `js_atan2`, `js_pow`).
- Exact float comparison is allowed in `pb2_game`, because the original compares exactly.
  Elsewhere `clippy::float_cmp` applies.
- Integer arithmetic that can overflow uses an explicit `wrapping_`, `checked_` or `saturating_`
  method **(review)**.

## 6. Errors and panics

- Library crates return `Result` with an error enum per failure family (`thiserror`).
  Binaries (`apps/*`, `tools/*`) map errors to a text line and an exit code.
- **No panics in non-test code (hard rule):** no `unwrap`, `expect`, `panic!`, `todo!`,
  `unimplemented!`, `unreachable!` or slice indexing that can fail. Use `get`, `?` and typed
  errors.
- Tests may `unwrap` and `expect`.

## 7. Modules and files

- One module per file. A module with children or tests is a folder with `mod.rs`; a leaf is
  `name.rs` (`clippy::self_named_module_files`).
- A file holds one main type or one group of functions on the same thing. Soft limit 300 lines
  **(review)**.
- Each module that needs them has its own `constants.rs`, `tuning.rs`, `text.rs`, `events.rs`,
  `keys.rs` and `paths.rs`.
- Visibility is the smallest that works: private, then `pub(crate)`, then `pub`. A crate's public
  API is what `lib.rs` re-exports (`unreachable_pub`).
- No `unsafe` (`#![forbid(unsafe_code)]` in every crate).

## 8. Functions

- **Review prompts, not limits:** above 40 lines or 5 parameters, check whether the function has
  one clear job. Keep related steps together when extraction would hide order or ownership.
- Extract a helper for a named operation, invariant or repeated behavior, not to meet a line count.
  Pass only what it needs. Group parameters when they describe a real concept, not a bag of context.
- Pure where possible: take what is needed, return a value. `&mut` only on the thing being
  changed.
- No `bool` parameters that switch behavior (`clippy::fn_params_excessive_bools`); use an enum.
- Constructors are `new` or `from_<source>`; conversions are `to_`/`as_`/`into_` by Rust's naming
  rules.

## 9. Types

- Newtypes for ids and units that must not mix (`CharacterId`, `TickCount`, `Ticks` vs `Seconds`).
- Structs with public fields only for plain data (`Vector`, `Rect`); anything with an invariant has
  private fields and a constructor that checks it.
- `#[derive(Debug)]` on every type (`missing_debug_implementations`).
- Use a trait when a caller relies on a clear behavior independent of implementation. One
  implementation is fine. Prefer a concrete type or function when there is no distinct contract.

## 10. Performance

- No allocation inside a simulation tick (covered by allocation tests).
- No `HashMap`/`HashSet` iteration where order matters; `BTreeMap` or `Vec` instead.
- No `clone()` of large values on a hot path **(review)**; benchmarks show the cost.
- `#[inline]` only with a benchmark that shows it helps.
- Hot paths are measured with instruction counts, so a regression is a number, not a feeling.

## 11. Dependencies

- The translated game permits only `pb2_js_number` → `pb2_game`.

- Document consequential dependencies in the owning crate or tool.
- `cargo deny` checks licenses, advisories and duplicates.
- Versions live once, in the workspace `Cargo.toml` (`[workspace.dependencies]`).
- The toolchain is pinned in `rust-toolchain.toml`.

## 12. Enforcement

| Rule | Tool |
|---|---|
| Single-character names (variables, fields, closures, functions) | `clippy::min_ident_chars` with `allowed-idents-below-min-chars = []` (verified 2026-12-18, clippy 0.1.96: flags fields `x`, closure `v`, parameters `a`) |
| Single-character generics and lifetimes | `cargo xtask lint` (`min_ident_chars` does not flag `T`, verified as above) |
| `super::` / `self::` paths, `#[path]`, glob imports | `cargo xtask lint` (no clippy lint covers relative paths); globs also `clippy::wildcard_imports` |
| Value `if` inside an expression, nested value `if` | `cargo xtask lint` |
| Value `if` on one line | rustfmt `single_line_if_else_max_width = 0` (verified: rustfmt 1.9.0 splits `if flag { a } else { b }`) |
| `//` and block comments; a `tuning.rs` const without its origin in `mapping/` | `cargo xtask lint` (lexes every file) |
| References to the original: `Original:`/`Flash:` citations, script and Flash file names, obfuscated identifiers | `cargo xtask lint` (`tools/xtask/src/lint/original.rs` shows what it refuses) |
| Missing docs, broken doc links | `missing_docs`, `rustdoc::broken_intra_doc_links`, `rustdoc::private_intra_doc_links`, `cargo doc` with `-D warnings` |
| `# Errors` sections | `clippy::missing_errors_doc` (pedantic) |
| Literals outside the catalog files | `cargo xtask lint` |
| `as` casts | `clippy::as_conversions` |
| No `std` float math in the simulation | `#![no_std]` (verified: `f64::sin`, `round`, `floor`, `sqrt` do not compile; `abs` and `%` do) |
| Panics | `clippy::unwrap_used`, `expect_used`, `panic`, `todo`, `unimplemented`, `unreachable`, `indexing_slicing` |
| `#[allow]` | `clippy::allow_attributes`, `allow_attributes_without_reason` |
| Module files | `clippy::self_named_module_files` |
| Function length and argument count | Review only. Exclude `too_many_lines` and `too_many_arguments` from blocking lint groups in the workspace policy. |
| Boolean switches | Review, assisted by `clippy::fn_params_excessive_bools` |
| Visibility, Debug, unsafe | `unreachable_pub`, `missing_debug_implementations`, `unsafe_code = "forbid"` |
| Everything else in clippy | `clippy::pedantic` as warnings, `-D warnings` in verify |

`cargo xtask lint` is one binary in `tools/xtask`, built on `syn` and a lexer, with one test file
per rule showing what it accepts and refuses.

## 13. Where Rust's usual way is overruled

| Rust's usual way | Here | Why |
|---|---|---|
| `#[cfg(test)] mod tests { use super::*; }` | Tests in `<module>/tests.rs`, importing with `crate::…` paths | No relative paths. A child module still sees its parent's private items through `crate::` paths. |
| `T`, `'a` | `Item`, `'world` | No single-character names |
| `x`, `y` fields | `horizontal`, `vertical` | No single-character names |
| `f64::round` and friends | `pb2_js_number::js_round` | JavaScript semantics, determinism |
| `if c { a } else { b }` inline | Multi-line `let`, or `match` | No ternaries |
| `#[allow(…)]` | `#[expect(…, reason = …)]` | A silenced lint must explain itself and fail when no longer needed |
