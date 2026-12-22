use crate::desktop::game::draws::Draws;
use crate::desktop::game::input::{key_down, key_up};
use crate::desktop::game::schedule::Schedule;
use crate::desktop::game::start::load;
use crate::desktop::game::stop::Stop;
use crate::desktop::game::tick::tick;
use pb2_game::frame::FrameInput;
use pb2_game::main_timeline::start_game::StartError;
use pb2_game::map_load::LoadError;
use std::path::Path;

const SEED: (u64, u64) = (0x1234_5678, 0x9abc_def0);
const START: f64 = 1_700_000_000_000.0;
const STEP: f64 = 50.0;

fn map(name: &str) -> Result<String, String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../maps")
        .join(name);
    std::fs::read_to_string(path).map_err(|error| error.to_string())
}

/// Campaign level 25 loads on `pb2_game`; over 200 ticks of 50
/// milliseconds the player falls to the floor, then walks right while D
/// is held, or the tick that stops names an original line.
#[test]
fn campaign_level_runs() -> Result<(), String> {
    let mut draws = Draws::from_seed(SEED.0, SEED.1);
    let mut time = START;
    let mut game = load(map("campaign/c24a.map")?, &mut || time, &mut |state| {
        draws.fill(state);
    })
    .map_err(|stop| stop.to_string())?;
    let player = game.world.mens.first().ok_or("no player")?;
    let first = (player.position_horizontal, player.position_vertical);
    let mut stop = None;
    for tick_index in 0..200 {
        if tick_index == 100 {
            key_down(&mut game.state, &game.world, 68);
        }
        time += STEP;
        draws.fill(&mut game.state);
        let input = FrameInput {
            stage_mouse: (400.0, 200.0),
        };
        if let Err(found) = tick(&mut game, input, &mut || time) {
            stop = Some(found);
            break;
        }
    }
    match stop {
        None => {
            let player = game.world.mens.first().ok_or("no player")?;
            let last = (player.position_horizontal, player.position_vertical);
            assert!(last.1 > first.1, "the player fell: {first:?} to {last:?}");
            assert!(last.0 > first.0, "the player walked: {first:?} to {last:?}");
        }
        Some(found) => assert!(matches!(found, Stop::Frame { .. }), "{found}"),
    }
    Ok(())
}

/// Every test map either starts, with the frame handler on, or stops at
/// a line of `LoadMap`.
#[test]
fn test_maps_load_or_stop() -> Result<(), String> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../maps/test");
    let mut loaded = 0;
    for entry in std::fs::read_dir(folder).map_err(|error| error.to_string())? {
        let path = entry.map_err(|error| error.to_string())?.path();
        if path.extension().is_none_or(|extension| extension != "xml") {
            continue;
        }
        let mut draws = Draws::from_seed(SEED.0, SEED.1);
        let text = std::fs::read_to_string(&path).map_err(|error| error.to_string())?;
        match load(text, &mut || START, &mut |state| draws.fill(state)) {
            Ok(game) => {
                assert!(game.state.main_timeline.listeners.enter_frame);
                loaded += 1;
            }
            Err(stop) => assert!(
                matches!(
                    stop,
                    Stop::Start(StartError::Load(
                        LoadError::Untranslated(_) | LoadError::Unrepresentable(_)
                    ))
                ),
                "{}: {stop}",
                path.display()
            ),
        }
    }
    assert!(loaded > 0);
    Ok(())
}

/// A and Left share the movement flag and a release of either clears it,
/// as `k_up` does; Space sets the jump and its pending press.
#[test]
fn keys_write_the_original_globals() {
    let mut state = pb2_game::contact::State::default();
    let world = pb2_game::atom::World::default();
    key_down(&mut state, &world, 65);
    key_down(&mut state, &world, 37);
    key_up(&mut state, 65);
    assert!(!state.key_left);
    key_down(&mut state, &world, 32);
    assert!(state.key_up && state.key_up_pending);
    key_down(&mut state, &world, 88);
    assert!(state.key_fall);
    key_up(&mut state, 88);
    assert!(!state.key_fall);
}

/// At 20 ticks per second, a frame 10 milliseconds after a tick runs
/// none, one at 50 milliseconds runs the next.
#[test]
fn schedule_follows_the_page() {
    let mut schedule = Schedule::default();
    assert!(schedule.poll(START));
    assert!(!schedule.poll(START + 10.0));
    assert!(schedule.poll(START + STEP));
}
