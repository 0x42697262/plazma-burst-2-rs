//! The desktop game path run long without a window: each map loads as
//! [`load`] starts it, and for [`TICKS`] ticks of 50 milliseconds the
//! page's timeouts, the tick and the original's key and mouse handlers
//! run as [`crate::desktop::game`]'s session runs them, with a scripted
//! input of [`SCRIPT`] repeated every [`CYCLE`] ticks: walking both ways,
//! jumps, crouching, X, Z, C, firing and a grenade. A run ends at the
//! first [`Stop`], which names the original callee and line.
use crate::desktop::game::draws::Draws;
use crate::desktop::game::start::{Game, load};
use crate::desktop::game::stop::Stop;
use crate::desktop::game::tick::{run_timeouts, tick};
use pb2_game::contact::Events;
use pb2_game::frame::FrameInput;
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

/// The inputs of one cycle by tick within it: D, A, W, Space, S, X, Z,
/// C, digit 2, the fire button, G.
const SCRIPT: [(u32, Input); 24] = [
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

/// Where a key handler stopped: in a trigger it ran, or in the handler.
fn key_stop(events: &Events, code: u32) -> Stop {
    match pb2_game::trigger::stop_of(events) {
        Some((case, line)) => Stop::Trigger(case, line),
        None => Stop::KeyHandler(code),
    }
}

/// Apply one scripted input through the original's handlers.
fn apply(game: &mut Game, input: Input, clock: &mut impl FnMut() -> f64) -> Result<(), Stop> {
    match input {
        Input::Down(code) => {
            let mut events = Events::default();
            pb2_game::key_handlers::key_down(
                &mut game.state,
                &mut game.world,
                &mut game.level,
                &mut events,
                code,
                clock,
            )
            .ok_or_else(|| key_stop(&events, code))
        }
        Input::Up(code) => {
            let mut events = Events::default();
            pb2_game::key_handlers::key_up(
                &mut game.state,
                &mut game.world,
                &mut game.level,
                &mut events,
                code,
                clock,
            )
            .ok_or_else(|| key_stop(&events, code))
        }
        Input::Press => {
            pb2_game::key_handlers::mouse_down(&mut game.state);
            Ok(())
        }
        Input::Release => {
            pb2_game::key_handlers::mouse_up(&mut game.state);
            Ok(())
        }
    }
}

/// Click the mission failed screen's retry button.
fn retry(game: &mut Game, clock: &mut impl FnMut() -> f64) -> Result<(), Stop> {
    let mut events = Events::default();
    pb2_game::main_timeline::screens::retry_mission(
        &mut game.state,
        &mut game.world,
        &mut game.level,
        &mut events,
        clock,
    )
    .ok_or(Stop::FrameChange)?;
    game.take_timeouts(clock());
    Ok(())
}

/// Run `map_text` for [`TICKS`] ticks; on the mission failed screen the
/// retry button is clicked.
pub(crate) fn run(map_text: String) -> Outcome {
    let time = Cell::new(START);
    let mut clock = || time.get();
    let mut draws = Draws::from_seed(SEED.0, SEED.1);
    let mut game = match load(map_text, &mut clock, &mut |state| draws.fill(state)) {
        Ok(game) => game,
        Err(stop) => return Outcome::Stopped(0, stop),
    };
    pb2_game::key_handlers::mouse_move(&mut game.state);
    let (mut frames, mut effects, mut retries) = (0, 0, 0);
    for tick_index in 0..TICKS {
        let within = tick_index % CYCLE;
        for (_, input) in SCRIPT.iter().filter(|(at, _)| *at == within) {
            if let Err(stop) = apply(&mut game, *input, &mut clock) {
                return Outcome::Stopped(tick_index, stop);
            }
        }
        time.set(time.get() + STEP);
        draws.fill(&mut game.state);
        if let Err(stop) = game.run_page_timeouts(time.get(), &mut clock) {
            return Outcome::Stopped(tick_index, stop);
        }
        draws.fill(&mut game.state);
        if let Err(stop) = run_timeouts(&mut game, &mut clock) {
            return Outcome::Stopped(tick_index, stop);
        }
        if !game.state.main_timeline.listeners.enter_frame {
            let is_failed =
                pb2_game::main_timeline::FrameLabel::from_frame(game.state.main_timeline_frame)
                    == Some(pb2_game::main_timeline::FrameLabel::Main);
            if is_failed {
                retries += 1;
                if let Err(stop) = retry(&mut game, &mut clock) {
                    return Outcome::Stopped(tick_index, stop);
                }
            }
            continue;
        }
        draws.fill(&mut game.state);
        let input = FrameInput {
            stage_mouse: CURSOR,
        };
        match tick(&mut game, input, &mut clock) {
            Ok(events) => {
                frames += 1;
                effects += events
                    .0
                    .iter()
                    .filter(|event| matches!(event, pb2_game::contact::Event::Effect(..)))
                    .count();
            }
            Err(stop) => return Outcome::Stopped(tick_index, stop),
        }
        game.take_timeouts(time.get());
    }
    Outcome::Finished {
        frames,
        effects,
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

/// The campaign's levels (frame2.js:2369).
const CAMPAIGN_LEVELS: u32 = 42;
