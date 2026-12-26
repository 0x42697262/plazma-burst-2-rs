# Plazma Burst 2, in Rust

The goal is to match Plazma Burst 2 physics tick for tick from one
codebase for desktop browsers, Windows, macOS, Linux, Android and iOS.

The game is translated one original function at a time and each translation is checked
against the running original. See [docs/progress.md](docs/progress.md) for how far it is,
and [AGENTS.md](AGENTS.md) for the method. New here? `sh tools/setup.sh` sets up a
checkout, and [CONTRIBUTING.md](CONTRIBUTING.md) walks through translating one function.

## Build and run on desktop

The desktop window runs `pb2_game`, the statement-by-statement
translation. It reads the game's media from [assets/](assets), which the
repository holds, so it needs no download and takes no argument; FFmpeg
decodes the wall and door textures. `PB2_MAP` names a map file; without it,
campaign level 25 (`maps/campaign/c24a.map`) loads.

```sh
cargo run --locked --release -p pb2_desktop
PB2_MAP=maps/test/barrel.xml cargo run --locked --release -p pb2_desktop
```

The window runs the page around the game (`pb2_game::page`) as the browser
runs it: the settings come from the save, each redraw is one animation
frame of the browser whose two callbacks run a tick when its time has come
and draw the stage at the moment the page chooses (between the last two
ticks with an unlimited refresh rate), the pointer reaches the game when a
tick or a drawing starts, and keys and every mouse button reach the
game's handlers at once, between ticks. The save is
`~/.config/pb2_desktop/plazma_burst2.json` (`PB2_SAVE` names another): a
copy of the browser's `localStorage` item `plazma_burst2` plays with that
player's settings. A new save plays as a new player of the original does:
60 ticks a second, high physics, unlimited refresh rate.

The level starts as the page starts it: the page's declarations, then the
level start `StartGame` with `LoadMap`. Walls, doors, water, every atom and
constraint (characters, barrels, vehicles) and the guns are drawn from the
game's state. The keys are the original's: A/D or the arrows walk, W, Up
or Space jump, S or Down crouch, X goes limp, Z toggles slow motion (Page
Up and Page Down start and end it), C takes a kinetic target, E picks up,
V grabs, G throws a grenade, Q switches back, 0 to 9 choose a weapon slot,
P pauses, and any mouse button fires at the pointer. The window has no
settings screen: Ctrl+1, Ctrl+2 and Ctrl+3 press its frame rate buttons
(20, 30 or 60 ticks a second), Ctrl+4 its physics button (high or low) and
Ctrl+5 its screen refresh button; each change is written to the save.
Every other key reaches the game as in the browser, F1 to F4
(screenshots), F5 and F9 (quick save and load) and Escape (the menu)
among them; a browser keeps the Ctrl combinations above for its tabs, so
the game never sees them. Escape pauses single player and opens the menu,
which the window does not draw yet (its status line says "menu open");
Escape again resumes. F5 keeps a quick save (up to five), F9 loads the
last one half a second later, F9 again within that goes one save back. Where the game reaches
code that is not translated yet, it stops and the
window shows "stopped at <script>:<line>", the script by its stable name
(`mapping/v1769098419/scripts.json`). Ctrl+Q closes the window.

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

## Assets

`assets/` holds the media of the pinned game's `flash_export` folder (the sprite sheets'
pictures, `images/`, `sky/`, `sounds/`) and each sprite sheet's frame data as JSON
(`assets/sheets/<sheet>.json`: the picture and, per symbol in order, its frames and the line
that declared it); no script or page is copied. `node tools/assets/convert.ts --write` builds it
from `game/flash_export`, deterministically, and writes `assets/manifest.json` with every file's
SHA-256; `node tools/assets/convert.ts` (run by `tools/ci.sh`) checks it against `game/` when
`game/` is there.

`cargo run --release -p pb2_asset_import_cli` validates all eleven sheets of `assets/`. To
inspect a single frame, give the sheet name, original symbol, one-based frame number and a new
absolute PNG path.

```sh
cargo run --release -p pb2_asset_import_cli -- skins head_instance_1 1 "$PWD/target/head-preview.png"
```

