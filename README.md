# Plazma Burst 2, in Rust

The goal is to match Plazma Burst 2 physics tick for tick from one
codebase for desktop browsers, Windows, macOS, Linux, Android and iOS.

The game is translated one original function at a time and each translation is checked
against the running original. See [docs/progress.md](docs/progress.md) for how far it is,
and [AGENTS.md](AGENTS.md) for the method. New here? `sh tools/setup.sh` sets up a
checkout, and [CONTRIBUTING.md](CONTRIBUTING.md) walks through translating one function.

## Build and run on desktop

The desktop window runs `pb2_game`, the statement-by-statement
translation. Run it from the workspace root with an absolute path to the
local HTML5 `flash_export` directory; FFmpeg decodes the wall and door
textures. `PB2_MAP` names a map file; without it, campaign level 25
(`maps/campaign/c24a.map`) loads.

```sh
export PB2_ASSETS="$PWD/game/flash_export"
cargo run --locked --release -p pb2_desktop -- "$PB2_ASSETS"
PB2_MAP=maps/test/barrel.xml cargo run --locked --release -p pb2_desktop -- "$PB2_ASSETS"
```

The level starts as the page starts it: the page's declarations, then the
level start `StartGame` with `LoadMap`. Walls, doors, water, every atom and
constraint (characters, barrels, vehicles) and the guns are drawn from the
game's state. The keys are the original's: A/D or the arrows walk, W, Up
or Space jump, S or Down crouch, X goes limp, Z toggles slow motion (Page
Up and Page Down start and end it), C takes a kinetic target, E picks up,
V grabs, G throws a grenade, Q switches back, 0 to 9 choose a weapon slot,
P pauses, and the left button fires at the pointer. Ticks run at the
page's tick times, 20 per second as declared; F1–F3 choose 20, 30 or 60.
Where the game reaches code that is not translated yet, it stops and the
window shows "stopped at <file>:<line>". Escape exits.

## Verify

```sh
cargo test --locked --workspace --all-features
npm ci --ignore-scripts
rustup target add wasm32-wasip1
sh tools/ci.sh
```

Full CI requires Node 26 and Wasmtime 51.0.0 on PATH. It checks Rust style,
the [function checklist](checklist/README.md) and tests on native and WASI.
See the [oracle README](tools/oracle/README.md) for browser recordings.

## Original sprite sheets

Run `cargo run --release -p pb2_asset_import_cli -- "$EXPORT"` with
`EXPORT` set to the absolute path of the original game's `flash_export` folder.
The tool validates all eleven PNG and metadata pairs locally. To inspect a
single frame, append the sheet name, original symbol, one-based frame number
and a new absolute PNG path.

```sh
cargo run --release -p pb2_asset_import_cli -- "$EXPORT" skins head_instance_1 1 "$PWD/target/head-preview.png"
```

Extracted sprites are local game data. Keep them outside version control.

