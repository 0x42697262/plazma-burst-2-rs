# Plazma Burst 2, in Rust

The goal is to match Plazma Burst 2 physics tick for tick from one
codebase for desktop browsers, Windows, macOS, Linux, Android and iOS.

The game is translated one original function at a time and each translation is checked
against the running original. See [docs/progress.md](docs/progress.md) for how far it is,
and [AGENTS.md](AGENTS.md) for the method.

## Build and run on desktop

Run from the workspace root with an absolute path to the local HTML5
`flash_export` directory. Install FFmpeg for the sky JPEG and MP3 assets.
On Linux, install the ALSA development headers (`libasound2-dev` on Ubuntu).

```sh
export PB2_ASSETS="$PWD/game/flash_export"
cargo build --locked --release -p pb2_desktop --features play
cargo run --locked --release -p pb2_desktop --features play -- "$PB2_ASSETS"
```

The `play` feature loads campaign level 25. Use `desktop` in place of
`play` to start the movement test scene with a floor and two walls.
A/D or the arrows move, W or Space jumps, S crouches and the pointer aims.
Left click swings the blades. Hold X to go limp or C to use the kinetic arm.
Z toggles slow motion. Page Up enables it and Page Down cancels it.
R resets and Escape exits. F1–F3 select 20, 30 and 60 Hz. F4 switches physics
quality and restarts. Losing focus releases held inputs and pauses the clock.

### On the translated game

The `game` feature runs the window on `pb2_game`, the statement-by-statement
translation, instead of the fitted `pb2_sim`. `PB2_MAP` names a map file;
without it, campaign level 25 (`maps/campaign/c24a.map`) loads.

```sh
cargo run --locked --release -p pb2_desktop --features game -- "$PB2_ASSETS"
PB2_MAP=maps/test/barrel.xml cargo run --locked --release -p pb2_desktop --features game -- "$PB2_ASSETS"
```

Walls, doors, water, every atom and constraint (characters, barrels,
vehicles) and the guns are drawn from the game's state. The keys are the
original's: A/D or the arrows walk, W, Up or Space jump, S or Down crouch,
X goes limp, Z toggles slow motion (Page Up and Page Down start and end
it), C takes a kinetic target, E picks up, V grabs, Shift and the left
button fire at the pointer. Ticks run at the page's tick times, 20 per
second as declared; F1–F3 choose 20, 30 or 60. Where a tick reaches code
that is not translated yet, the game stops and the window shows
"stopped at <file>:<line>". Escape exits.

The desktop adapter presents sprites with winit and pixels and uses Kira
for footsteps and blade sounds. Movement remains available if audio
initialization fails. Use the local asset test to exercise motion and
rendering without a window or sound device.

```sh
cargo test --locked --release -p pb2_desktop --features desktop -- --ignored
```

## Verify

```sh
cargo test --locked --workspace --all-features
npm ci --ignore-scripts
rustup target add wasm32-wasip1
sh tools/ci.sh
```

Full CI requires Node 26 and Wasmtime 51.0.0 on PATH. It checks Rust style,
the [function checklist](checklist/README.md) and tests on native and WASI.
See the [oracle README](tools/oracle/README.md) for browser recordings and
the frozen replay commands.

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

### Inspect an original skin

The optional `spawn-preview` feature composites an intact character at the
initial right-facing pose using the supplied atlas. Use a new output filename.
The tool will not overwrite an existing file.

```sh
cargo run --release -p pb2_asset_import_cli --features spawn-preview -- "$EXPORT" skins --spawn 1 "$PWD/target/spawn.png"
```

Use `--spawn-psi` for the empty-handed player with PSI enabled. These images
show the base skin before physics, weapon placement, team colors or lighting.
They use the original full-resolution sheet. The game can resample that sheet
at load time, so the preview is not a browser pixel baseline.
