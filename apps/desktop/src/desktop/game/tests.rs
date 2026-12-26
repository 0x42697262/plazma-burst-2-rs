use crate::desktop::game::draws::Draws;
use crate::desktop::game::host::Host;
use crate::desktop::game::start::load;
use crate::desktop::game::stop::Stop;
use pb2_game::main_timeline::start_game::StartError;
use pb2_game::map_load::LoadError;
use pb2_game::page::settings::SaveData;
use pb2_game::page::{Page, PageHost};
use std::cell::Cell;
use std::path::Path;

const SEED: (u64, u64) = (0x1234_5678, 0x9abc_def0);
const START: f64 = 1_700_000_000_000.0;
const STEP: f64 = 50.0;

/// The window's default size in page pixels.
const WINDOW: (f64, f64) = (1600.0, 800.0);

/// One animation frame of the page.
fn animation_frame(page: &mut Page, host: &mut impl PageHost) -> Result<(), String> {
    pb2_game::page::main_loop::tick_frame(page, host).map_err(|stop| format!("{stop:?}"))?;
    pb2_game::page::main_loop::render_frame(page, host).map_err(|stop| format!("{stop:?}"))
}

fn map(name: &str) -> Result<String, String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../maps")
        .join(name);
    std::fs::read_to_string(path).map_err(|error| error.to_string())
}

/// Campaign level 25 loads on `pb2_game`; over 90 animation frames 50
/// milliseconds apart the player falls to the floor, then walks right
/// while D is held from frame 40. (A bot shoots the player dead near
/// frame 99.)
#[test]
fn campaign_level_runs() -> Result<(), String> {
    let time = Cell::new(START);
    let mut host = Host::new(|| time.get(), Draws::from_seed(SEED.0, SEED.1));
    let mut page = load(
        map("campaign/c24a.map")?,
        SaveData::new(),
        WINDOW,
        &mut host,
    )
    .map_err(|stop| stop.to_string())?;
    let player = page.game.world.mens.first().ok_or("no player")?;
    let first = (player.position_horizontal, player.position_vertical);
    for frame_index in 0..90 {
        if frame_index == 40 {
            pb2_game::page::input::key_down(&mut page, &mut host, 68)
                .map_err(|stop| format!("{stop:?}"))?;
        }
        time.set(time.get() + STEP);
        animation_frame(&mut page, &mut host)?;
    }
    let player = page.game.world.mens.first().ok_or("no player")?;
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
        let mut host = Host::new(|| START, Draws::from_seed(SEED.0, SEED.1));
        let text = std::fs::read_to_string(&path).map_err(|error| error.to_string())?;
        match load(text, SaveData::new(), WINDOW, &mut host) {
            Ok(page) => {
                assert!(page.game.state.main_timeline.listeners.enter_frame);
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
    let mut host = Host::new(|| START, Draws::from_seed(SEED.0, SEED.1));
    let page = load(text, SaveData::new(), WINDOW, &mut host).map_err(|stop| stop.to_string())?;
    assert_eq!(page.game.level.gravitator_decors, vec![0]);
    Ok(())
}

/// The window's path: a test map loads, runs ten animation frames and
/// is drawn where the page asked, with the textures of `assets/`; the
/// drawn frame is not blank.
#[test]
fn a_map_runs_and_draws_with_the_assets() -> Result<(), String> {
    let assets = crate::desktop::media::Assets::load(&crate::desktop::settings::default_assets())?;
    let time = Cell::new(START);
    let mut host = Host::new(|| time.get(), Draws::from_seed(SEED.0, SEED.1));
    let mut page = load(map("test/floor.xml")?, SaveData::new(), WINDOW, &mut host)
        .map_err(|stop| stop.to_string())?;
    for _ in 0..10 {
        time.set(time.get() + STEP);
        animation_frame(&mut page, &mut host)?;
    }
    let drawn = host.drawn_at.ok_or("the page did not draw")?;
    let mut frame = tiny_skia::Pixmap::new(800, 400).ok_or("no frame")?;
    let view = crate::desktop::game::draw::View {
        stage: tiny_skia::Transform::identity(),
        time: drawn,
        camera: host.layers.position(&page.game.state, drawn),
        cursor: page.pointer.stage_mouse,
    };
    crate::desktop::game::draw::draw(&mut frame, &assets, &page.game, &view);
    assert!(frame.pixels().iter().any(|pixel| pixel.alpha() > 0));
    Ok(())
}

/// The game's own keys reach its handler with the browser's key codes,
/// with or without Ctrl: F1 to F4 (screenshots), F5 and F9 (quick save
/// and load) and Escape (the menu); the window's buttons take only
/// Ctrl+1 to Ctrl+5 and Ctrl+Q, which a browser keeps for itself.
#[test]
fn the_games_keys_reach_its_handler() {
    use crate::desktop::game::input::key_code;
    use crate::desktop::game::{Shortcut, shortcut};
    use winit::keyboard::KeyCode;
    let game_keys = [
        (KeyCode::F1, 112),
        (KeyCode::F2, 113),
        (KeyCode::F3, 114),
        (KeyCode::F4, 115),
        (KeyCode::F5, 116),
        (KeyCode::F9, 120),
        (KeyCode::Escape, 27),
        (KeyCode::Tab, 9),
    ];
    for (key, code) in game_keys {
        assert_eq!(key_code(key), Some(code), "{key:?}");
        assert_eq!(shortcut(key, false), None, "{key:?}");
        assert_eq!(shortcut(key, true), None, "{key:?} with Ctrl");
    }
    assert_eq!(shortcut(KeyCode::Digit1, false), None);
    assert_eq!(
        shortcut(KeyCode::Digit2, true),
        Some(Shortcut::Framerate(2.0))
    );
    assert_eq!(shortcut(KeyCode::Digit4, true), Some(Shortcut::Physics));
    assert_eq!(shortcut(KeyCode::Digit5, true), Some(Shortcut::Refresh));
    assert_eq!(shortcut(KeyCode::KeyQ, true), Some(Shortcut::Quit));
}
