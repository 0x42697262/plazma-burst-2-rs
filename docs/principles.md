# Architecture and design principles

The rules this codebase follows, and why. Written for humans and coding agents. Rules marked
**(hard rule)** are non-negotiable; the rest is strong guidance. The code style rules are in
[style.md](style.md).

## 1. Core idea

The game is a set of plain rules (the simulation) surrounded by thin layers that talk to the
outside world: the window, the GPU, the speakers, the keyboard and touch screen, the network,
the file system and the browser. The rules know nothing of those. Data flows one way:

    input event -> entry (input mapping, console command, network message)
                -> service (one use case: start a match, apply a tick, load a map)
                -> simulation rules (pure, deterministic)
                -> adapters (renderer, audio, storage, sockets)

- Entry points receive input and validate it.
- Services run one use case and own its order of steps.
- Simulation rules decide. Same inputs, same outputs, bit for bit.
- Adapters talk to the outside world.

## 2. Layers

| Layer | Job | May depend on | Must not |
|---|---|---|---|
| Entry (input bindings, console commands, network message handlers, app shells) | Parse and validate input, call one service, shape the output | Services, text catalog | Contain game rules, touch the GPU or the network directly |
| Services | Run one use case: load a map, step the world, save settings | Simulation, adapters through traits | Know about winit, wgpu, the DOM or sockets |
| Simulation (`pb2_game`) | The game rules: movement, collision, guns, damage, triggers, bots | `pb2_js_number`, its own types | Do I/O, read the clock, allocate inside a tick, use `std` |
| Adapters | Renderer, audio, storage, transports. Translate to and from plain types | Vendor crates (wgpu, kira, web-sys) | Make game decisions |
| Protocol helpers | Pure encode and decode of one wire format or file format | Keys and constants | Do I/O |
| Config | Typed, validated settings loaded once at boot | The environment, read only in the app shell | Be read ad hoc deep in the code |
| Text | Every user-facing string, error message and log message | Nothing | Be inlined in logic |

Rules of thumb:

- **Thin entry points.** A console command or message handler is about 5 to 15 lines.
- **Pure rules.** Elapsed time, random draws, settings and IDs are passed in. The simulation never
  asks the platform for anything.
- **Adapters hide vendors.** Code depends on a `Renderer` trait or a plain `DrawList`, never on
  wgpu types. Swapping a vendor touches one crate.
- **One wiring place per app.** Each app crate (`apps/*`) builds the object graph once and passes
  it down. Nothing else constructs infrastructure.

## 3. Hard rules

### 3.1 Doc comments only (hard rule)

No `//` or `/* */` in code. Names, small functions and small types say *what*. Doc comments
(`///`, `//!`) say *why*: the reason, the original function a port follows, the invariants, the
units. They are the documentation, built by `cargo doc`; `docs/` keeps only what belongs to no
single item. A silenced lint gives its reason in the
attribute: `#[expect(clippy::float_cmp, reason = "the original compares exactly")]`.
See [style.md §4](style.md#4-comments).

### 3.2 No magic values (hard rule)

Every number, duration, limit, key, path and string lives in exactly one named place:

| Kind | Where |
|---|---|
| Values a player or operator may tune (volume, key binds, server address, feature flags) | Typed config |
| Game tuning taken from the original game (gravity, speeds, damage, reload times) | `tuning.rs` of the simulation module that owns it, each with a doc comment naming the original file and line |
| Fixed internal constants (buffer sizes, tick rate, schema versions) | `constants.rs` per module |
| Kinds, states, teams | Enums |
| User-facing text | `text.rs` per module, later an i18n catalog |
| Log event names | `events.rs` per module |
| Protocol strings, storage keys, CLI flags, env var names | `keys.rs` per module |
| File locations | `paths.rs` per module |

Plain `0`, `1`, `0.0`, `1.0`, `true`, `false` and `""` are fine where obvious.

### 3.3 Config is validated at boot (hard rule)

- Each app shell reads its environment (env vars, command line, URL query, `localStorage`, the
  mobile app's settings) in one place and turns it into one typed, immutable `Settings` value.
- Invalid settings stop the start with one line per problem.
- Derived settings resolve there once.
- A cap or interval of 0 means "off" or "no limit"; each such setting documents which.

### 3.4 Everything that persists is versioned (hard rule)

Settings, saves, credentials, replays, traces and caches carry `schema_version`. Readers accept
old versions or migrate them on read. An unknown newer version or a malformed file is a clear
error that says what to do.

### 3.5 Every feature is behind a flag (hard rule)

Every optional feature has a catalog entry and a flag. The game
itself (simulation, renderer, input, menus) is one locked feature that cannot be turned off.
An edition leaves features out at build time through Cargo features, so their code is not in
the binary.

### 3.6 The simulation is deterministic (hard rule)

- Given identical initial state, settings, inputs, elapsed times and ordered random draws, all
  targets must agree bit for bit. Check compatibility separately against [independent browser recordings](../tools/oracle/README.md#replay-committed-archives). Report the scenarios, fields and targets actually verified.
- The simulation crate is `no_std`, so `f64::sin`, `f64::round` and friends do not exist there.
  Every float operation beyond `+ - * / %` goes through `pb2_js_number`.
- No `HashMap` or `HashSet` iteration in the simulation; collections keep the original game's
  order.

## 4. DDIA principles, applied

### 4.1 Reliability

- **Validate at every boundary:** map files, network messages, mods, saved files. Nothing from
  outside the process is trusted.
- **Timeouts on every outbound call.** No connect or request waits forever.
- **Retries with exponential backoff, jitter and a cap**, only for idempotent operations
  (downloads, listing servers).
- **The game never panics on bad input.** A bad map is refused with a message; a bad network
  message is dropped and logged.
- **Clean shutdown:** settings are flushed, sockets closed, the terminal restored.

### 4.2 Bounded work

- **Bound every buffer and queue:** entity counts, message sizes, chat length, replay length.
- **No allocation inside a simulation tick** after the world is built. A test proves it.
- **Rate limit** what a remote peer can make us do.

### 4.3 Maintainability

- **Operability:** structured logs with event names from `events.rs`; decisions logged with their
  inputs, secrets redacted.
- **Simplicity:** prefer concrete types. A trait can express a real behavioral contract even with
  one implementation. Do not add an interface solely for hypothetical future variants.
- **Evolvability:** new guns, map elements and trigger actions are added through data and
  dispatch tables, not new `if` chains.

### 4.4 One source of truth

- Each fact (a constant, a path, a default, a flag) is defined in exactly one module.
- The original game (`game/`, downloaded, never edited) is the reference for behavior comparisons.
  Every tuning value names its origin.
- Derived data (texture atlases, converted sounds, caches) has one documented way to rebuild it.

## 5. Client and server

- Network messages and map inputs are data validated at the boundary.
- **No received code runs (hard rule).** No JavaScript engine, no `eval` and
  no execution of code supplied by a server or a map.
- Keep serialization types at the boundary and use typed values internally.

## 6. Testing and documentation

- Use unit tests for pure rules and integration tests for adapters. Start a
  bug fix with a failing test that reproduces it.
- Compare frozen observations dispatch by dispatch. Execution coverage and
  replay results record which paths and fields were exercised.
- Run `sh tools/ci.sh` before committing. Build the crate reference with
  `cargo doc --workspace --document-private-items --open`.
- Use American English in code, UI text and documentation.
