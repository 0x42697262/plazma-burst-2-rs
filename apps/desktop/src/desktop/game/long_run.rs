//! The desktop game path run long without a window: each map loads as
//! [`load`] starts it, and for [`TICKS`] animation frames 50 milliseconds
//! apart the page's timers, its two frame callbacks and its key and mouse
//! handlers run as [`crate::desktop::game`]'s session runs them, with a scripted
//! input of [`SCRIPT`] repeated every [`CYCLE`] ticks: a quick save, the
//! menu, Tab, a quick load, walking both ways, jumps, crouching, X, Z, C,
//! firing and a grenade. A run ends at the
//! first [`Stop`], which names the original callee and line.
use crate::desktop::game::draws::Draws;
use crate::desktop::game::host::Host;
use crate::desktop::game::start::{is_failed, load, retry, stop_of};
use crate::desktop::game::stop::Stop;
use pb2_game::frame::FrameInput;
use pb2_game::page::settings::SaveData;
use pb2_game::page::{Page, PageStop};
use std::cell::Cell;
use std::path::{Path, PathBuf};

const SEED: (u64, u64) = (0x1234_5678, 0x9abc_def0);
const START: f64 = 1_700_000_000_000.0;
const STEP: f64 = 50.0;

/// Ticks each map runs.
pub(crate) const TICKS: u32 = 2000;

/// Ticks after which [`SCRIPT`] starts again.
const CYCLE: u32 = 200;

/// One input of the script.
#[derive(Debug, Clone, Copy)]
enum Input {
    /// A key went down: its browser `keyCode`.
    Down(u32),
    /// A key went up.
    Up(u32),
    /// The fire button went down.
    Press,
    /// The fire button went up.
    Release,
}

/// The inputs of one cycle by tick within it: F5 (a quick save), Escape
/// twice (the menu opens, then closes), Tab, F9 (the quick load, ten
/// ticks later), D, A, W, Space, S, X, Z, C, digit 2, the fire button, G.
const SCRIPT: [(u32, Input); 34] = [
    (10, Input::Down(116)),
    (11, Input::Up(116)),
    (14, Input::Down(27)),
    (15, Input::Up(27)),
    (20, Input::Down(27)),
    (21, Input::Up(27)),
    (24, Input::Down(9)),
    (25, Input::Up(9)),
    (28, Input::Down(120)),
    (29, Input::Up(120)),
    (40, Input::Down(68)),
    (70, Input::Up(68)),
    (72, Input::Down(65)),
    (100, Input::Up(65)),
    (102, Input::Down(87)),
    (106, Input::Up(87)),
    (110, Input::Down(32)),
    (113, Input::Up(32)),
    (116, Input::Down(83)),
    (126, Input::Up(83)),
    (128, Input::Down(88)),
    (140, Input::Up(88)),
    (142, Input::Down(90)),
    (145, Input::Up(90)),
    (147, Input::Down(67)),
    (150, Input::Up(67)),
    (152, Input::Down(50)),
    (154, Input::Up(50)),
    (156, Input::Press),
    (176, Input::Release),
    (180, Input::Down(71)),
    (184, Input::Up(71)),
    (186, Input::Down(68)),
    (198, Input::Up(68)),
];

/// The cursor the frames read, right of the screen's middle.
const CURSOR: (f64, f64) = (500.0, 280.0);

/// The window's size in page pixels: the stage at twice its size, so a
/// page position is twice the stage position.
const WINDOW: (f64, f64) = (1600.0, 800.0);

/// Page pixels per stage unit in [`WINDOW`].
const WINDOW_SCALE: f64 = 2.0;

/// How a run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// Every tick ran: the ticks the frame handler was on for, the
    /// effects they made, and the clicks on the mission failed screen's
    /// retry button.
    Finished {
        frames: u32,
        effects: usize,
        retries: u32,
    },
    /// The level start, a tick, a timeout or a handler stopped at this
    /// tick.
    Stopped(u32, Stop),
}

/// Apply one scripted input through the page's handlers.
fn apply(
    page: &mut Page,
    host: &mut Host<impl FnMut() -> f64>,
    input: Input,
) -> Result<(), PageStop> {
    match input {
        Input::Down(code) => pb2_game::page::input::key_down(page, host, code),
        Input::Up(code) => pb2_game::page::input::key_up(page, host, code),
        Input::Press => pb2_game::page::input::mouse_down(page),
        Input::Release => {
            pb2_game::page::input::mouse_up(page);
            Ok(())
        }
    }
}

/// One animation frame after the page's due timers.
fn frame(page: &mut Page, host: &mut Host<impl FnMut() -> f64>, now: f64) -> Result<(), PageStop> {
    page.run_page_timeouts(now, host)?;
    pb2_game::page::main_loop::tick_frame(page, host)?;
    pb2_game::page::main_loop::render_frame(page, host)
}

/// Run `map_text` for [`TICKS`] animation frames; on the mission failed
/// screen the retry button is clicked.
pub(crate) fn run(map_text: String) -> Outcome {
    let time = Cell::new(START);
    let mut host = Host::new(|| time.get(), Draws::from_seed(SEED.0, SEED.1));
    let mut page = match load(map_text, SaveData::new(), WINDOW, &mut host) {
        Ok(page) => page,
        Err(stop) => return Outcome::Stopped(0, stop),
    };
    pb2_game::page::input::pointer_move(
        &mut page,
        CURSOR.0 * WINDOW_SCALE,
        CURSOR.1 * WINDOW_SCALE,
    );
    let input = FrameInput {
        stage_mouse: CURSOR,
    };
    let mut retries = 0;
    for tick_index in 0..TICKS {
        let within = tick_index % CYCLE;
        for (_, scripted) in SCRIPT.iter().filter(|(at, _)| *at == within) {
            if let Err(stop) = apply(&mut page, &mut host, *scripted) {
                return Outcome::Stopped(tick_index, stop_of(stop, &mut host, input));
            }
        }
        time.set(time.get() + STEP);
        if is_failed(&page) && !page.game.state.main_timeline.listeners.enter_frame {
            retries += 1;
            if let Err(stop) = retry(&mut page, &mut host) {
                return Outcome::Stopped(tick_index, stop);
            }
            continue;
        }
        if let Err(stop) = frame(&mut page, &mut host, time.get()) {
            return Outcome::Stopped(tick_index, stop_of(stop, &mut host, input));
        }
    }
    Outcome::Finished {
        frames: host.frames,
        effects: host.effects,
        retries,
    }
}

/// Campaign level 25 and every test map, by path.
pub(crate) fn maps() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../maps");
    let mut found = vec![root.join("campaign/c24a.map")];
    let mut tests: Vec<PathBuf> = std::fs::read_dir(root.join("test"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "xml"))
        .collect();
    tests.sort();
    found.extend(tests);
    found
}

/// Every campaign level, `c0a` to `c41a`, by path.
pub(crate) fn campaign_maps() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../maps/campaign");
    (0..CAMPAIGN_LEVELS)
        .map(|level| root.join(format!("c{level}a.map")))
        .collect()
}

/// The campaign's levels.
const CAMPAIGN_LEVELS: u32 = 42;
