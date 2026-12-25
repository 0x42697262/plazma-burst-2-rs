use crate::desktop::game::draws::Draws;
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

/// Campaign level 25 loads on `pb2_game`; over 90 ticks of 50
/// milliseconds the player falls to the floor, then walks right while D
/// is held from tick 40. (A bot shoots the player dead near tick 99.)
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
    for tick_index in 0..90 {
        if tick_index == 40 {
            let mut events = pb2_game::contact::Events::default();
            pb2_game::key_handlers::key_down(
                &mut game.state,
                &mut game.world,
                &mut game.level,
                &mut events,
                68,
                &mut || time,
            )
            .ok_or("key D")?;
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
    assert_eq!(stop, None, "the game stopped");
    let player = game.world.mens.first().ok_or("no player")?;
    let last = (player.position_horizontal, player.position_vertical);
    assert!(last.1 > first.1, "the player fell: {first:?} to {last:?}");
    assert!(last.0 > first.0, "the player walked: {first:?} to {last:?}");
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

/// At 20 ticks per second, a frame 10 milliseconds after a tick runs
/// none, one at 50 milliseconds runs the next.
#[test]
fn schedule_follows_the_page() {
    let mut schedule = Schedule::default();
    assert!(schedule.poll(START));
    assert!(!schedule.poll(START + 10.0));
    assert!(schedule.poll(START + STEP));
}

/// Campaign level 25 and every test map run the scripted input
/// ([`crate::desktop::game::long_run`]) for 2,000 ticks with no stop; a
/// stop fails with its map, tick, callee and line.
#[test]
fn every_map_runs_long() -> Result<(), String> {
    use crate::desktop::game::long_run::{Outcome, maps, run};
    let mut stops = Vec::new();
    for path in maps() {
        let text = std::fs::read_to_string(&path).map_err(|error| error.to_string())?;
        match run(text) {
            Outcome::Finished {
                frames,
                effects,
                retries,
            } => eprintln!(
                "{}: {frames} frames, {effects} effects, {retries} retries",
                path.display()
            ),
            Outcome::Stopped(tick_index, stop) => {
                stops.push(format!("{} at tick {tick_index}: {stop}", path.display()));
            }
        }
    }
    assert!(stops.is_empty(), "{}", stops.join("\n"));
    Ok(())
}

/// Every campaign level runs the scripted input
/// ([`crate::desktop::game::long_run`]) for 2,000 ticks; prints each
/// level's first stop, or its frames. A report, not a check: run with
/// `cargo test -p pb2_desktop campaign_maps_run_long -- --ignored
/// --nocapture`.
#[test]
#[ignore = "a report of the campaign's first stops, about three minutes"]
fn campaign_maps_run_long() -> Result<(), String> {
    use crate::desktop::game::long_run::{Outcome, campaign_maps, run};
    for path in campaign_maps() {
        let text = std::fs::read_to_string(&path).map_err(|error| error.to_string())?;
        let name = path
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default();
        match run(text) {
            Outcome::Finished {
                frames,
                effects,
                retries,
            } => eprintln!("{name}: {frames} frames, {effects} effects, {retries} retries"),
            Outcome::Stopped(tick_index, stop) => {
                eprintln!("{name}: tick {tick_index}: {stop}");
            }
        }
    }
    Ok(())
}

/// The loader's frame change of a decoration on a gravitator frame puts
/// it in the set `gravitator_decors`, where the capture of the gravitator
/// test map finds it at the first tick (target/frame-whole-gravitator2);
/// the stone does not join.
#[test]
fn a_gravitator_decoration_joins_its_set() -> Result<(), String> {
    let text = map("test/gravitator.xml")?;
    let mut draws = Draws::from_seed(SEED.0, SEED.1);
    let game = load(text, &mut || START, &mut |state| draws.fill(state))
        .map_err(|stop| stop.to_string())?;
    assert_eq!(game.level.gravitator_decors, vec![0]);
    Ok(())
}

/// The window's path: a test map loads, runs ten ticks and is drawn with the
/// textures of `assets/`, and the drawn frame is not blank.
#[test]
fn a_map_runs_and_draws_with_the_assets() -> Result<(), String> {
    let assets = crate::desktop::media::Assets::load(&crate::desktop::settings::default_assets())?;
    let mut draws = Draws::from_seed(SEED.0, SEED.1);
    let mut time = START;
    let mut game = load(map("test/floor.xml")?, &mut || time, &mut |state| {
        draws.fill(state);
    })
    .map_err(|stop| stop.to_string())?;
    for _ in 0..10 {
        time += STEP;
        draws.fill(&mut game.state);
        let input = FrameInput {
            stage_mouse: (0.0, 0.0),
        };
        tick(&mut game, input, &mut || time).map_err(|stop| stop.to_string())?;
    }
    let mut frame = tiny_skia::Pixmap::new(800, 400).ok_or("no frame")?;
    crate::desktop::game::draw::draw(&mut frame, &assets, &game);
    assert!(frame.pixels().iter().any(|pixel| pixel.alpha() > 0));
    Ok(())
}
