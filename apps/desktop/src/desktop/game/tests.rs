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
    let mut assets =
        crate::desktop::media::Assets::load(&crate::desktop::settings::default_assets())?;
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
        sky: host.sky,
    };
    crate::desktop::game::draw::draw(&mut frame, &mut assets, &page.game, &view);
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

/// The screenshot's window, in page pixels, of the oracle (whole.ts
/// with `PB2_SCREENSHOT`), with the stage's 800 by 400 units shown at
/// scale 1 from this top.
const SCREENSHOT_WINDOW: (u32, u32, f32) = (800, 600, 100.0);

/// The sky's rows in the screenshot of the floor map that only the sky
/// covers: below the HUD and its counters and above the floor of the map.
const SKY_ROWS: (u32, u32) = (160, 395);

/// The rows only the sky covers after the screenshot's 61 dispatches, the
/// camera following the fallen player: below the HUD and above the floor's
/// grass, which starts at row 295.
const SETTLED_SKY_ROWS: (u32, u32) = (160, 290);

/// The columns of the screenshot the floor map's player, its label and
/// the cursor cover, left out of the comparison.
const PLAYER_COLUMNS: (u32, u32) = (350, 480);

/// The largest difference of a channel between the app's sky and the
/// oracle's. The pictures are JPEG files, which `ffmpeg` decodes with
/// another IDCT and chroma upsampling than Chrome's libjpeg-turbo, and
/// both pipelines resample twice (to the sheets' resolution, then the
/// canvas to the window), each rounding to 8 bits. Measured on the floor
/// map's 157,450 channel samples: 8% equal, 74% off by 1, 15% by 2, 2.7%
/// by 3, 0.02% by 4, none more.
const SKY_TOLERANCE: u8 = 4;

/// [`SKY_TOLERANCE`] through a color transform: the tint multiplies the
/// decoders' differences by its largest multiplier, here up to 1.506,
/// before the window's resampling rounds again: `ceil(4 * 1.506) + 1`.
const TINTED_SKY_TOLERANCE: u8 = 8;

/// Each channel's largest and mean difference between `app` and
/// `original` over `rows` outside `PLAYER_COLUMNS`.
fn sky_difference(
    app: &tiny_skia::Pixmap,
    original: &tiny_skia::Pixmap,
    rows: (u32, u32),
) -> (u8, f64) {
    let mut largest = 0_u8;
    let mut total = 0_u64;
    let mut count = 0_u64;
    for row in rows.0..rows.1 {
        for column in 0..SCREENSHOT_WINDOW.0 {
            if (PLAYER_COLUMNS.0..PLAYER_COLUMNS.1).contains(&column) {
                continue;
            }
            let (Some(left), Some(right)) = (app.pixel(column, row), original.pixel(column, row))
            else {
                continue;
            };
            for (one, other) in [
                (left.red(), right.red()),
                (left.green(), right.green()),
                (left.blue(), right.blue()),
            ] {
                let difference = one.abs_diff(other);
                largest = largest.max(difference);
                total += u64::from(difference);
                count += 1;
            }
        }
    }
    let mean = num_traits::ToPrimitive::to_f64(&total).unwrap_or_default()
        / num_traits::ToPrimitive::to_f64(&count.max(1)).unwrap_or(1.0);
    (largest, mean)
}

/// The animation frames the oracle's screenshot follows: 61 dispatches
/// of the game loop, the first at the level start, 50 ms apart at 20 FPS.
const SCREENSHOT_FRAMES: u32 = 60;

/// The stage the app draws for test map `name` after `frames` animation
/// frames, and the oracle's screenshot of the map under
/// `target/<folder>/original.png`, its largest and mean difference over
/// the sky's rows; the stage alone is drawn, written beside it as
/// `app.png`.
fn sky_against_screenshot(name: &str, folder: &str, frames: u32) -> Result<(u8, f64), String> {
    let rows = if frames == 0 {
        SKY_ROWS
    } else {
        SETTLED_SKY_ROWS
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .join(folder);
    let original = tiny_skia::Pixmap::load_png(root.join("original.png"))
        .map_err(|error| error.to_string())?;
    let mut assets =
        crate::desktop::media::Assets::load(&crate::desktop::settings::default_assets())?;
    let time = Cell::new(START);
    let mut host = Host::new(|| time.get(), Draws::from_seed(SEED.0, SEED.1));
    let mut page = load(
        map(&format!("test/{name}.xml"))?,
        SaveData::new(),
        WINDOW,
        &mut host,
    )
    .map_err(|stop| stop.to_string())?;
    for _ in 0..frames {
        time.set(time.get() + STEP);
        animation_frame(&mut page, &mut host)?;
    }
    let mut frame =
        tiny_skia::Pixmap::new(SCREENSHOT_WINDOW.0, SCREENSHOT_WINDOW.1).ok_or("no frame")?;
    frame.fill(tiny_skia::Color::BLACK);
    assets.stage.draw(
        &mut frame,
        tiny_skia::Transform::from_translate(0.0, SCREENSHOT_WINDOW.2),
        (page.game.level.sky_frame, &host.sky),
    );
    frame
        .save_png(root.join("app.png"))
        .map_err(|error| error.to_string())?;
    let (largest, mean) = sky_difference(&frame, &original, rows);
    eprintln!("{name}: largest difference {largest}, mean {mean:.3}");
    Ok((largest, mean))
}

/// The sky the stage draws from `assets/sky` at the floor map's sky
/// frame matches the oracle's screenshot of the map
/// (target/c4later/floor/original.png) over the rows only the sky
/// covers, within [`SKY_TOLERANCE`]. Ignored: it needs the local
/// screenshot.
#[test]
#[ignore = "needs the oracle's screenshot under target/"]
fn the_sky_matches_the_oracle_screenshot() -> Result<(), String> {
    let (largest, _) = sky_against_screenshot("floor", "c4later/floor", 0)?;
    assert!(largest <= SKY_TOLERANCE, "largest difference {largest}");
    Ok(())
}

/// The sky tinted by case 193 (`#4080c0`, multipliers 0.502, 1.004 and
/// 1.506) matches the oracle's screenshot of the `sky_tint` map
/// (`target/screens/sky_tint`, whole.ts with `PB2_SCREENSHOT`) within
/// [`TINTED_SKY_TOLERANCE`]. Ignored: it needs the local screenshot.
#[test]
#[ignore = "needs the oracle's screenshot under target/"]
fn the_tinted_sky_matches_the_oracle_screenshot() -> Result<(), String> {
    let (largest, _) = sky_against_screenshot("sky_tint", "screens/sky_tint", SCREENSHOT_FRAMES)?;
    assert!(
        largest <= TINTED_SKY_TOLERANCE,
        "largest difference {largest}"
    );
    Ok(())
}

/// The sky tinted by case 196 with a level variable holding the text
/// `0.25`, which the filter reads as a number, matches the oracle's
/// screenshot of the `sky_tint_text` map within [`TINTED_SKY_TOLERANCE`].
/// Ignored: it needs the local screenshot.
#[test]
#[ignore = "needs the oracle's screenshot under target/"]
fn the_sky_tinted_by_a_text_matches_the_oracle_screenshot() -> Result<(), String> {
    let (largest, _) =
        sky_against_screenshot("sky_tint_text", "screens/sky_tint_text", SCREENSHOT_FRAMES)?;
    assert!(
        largest <= TINTED_SKY_TOLERANCE,
        "largest difference {largest}"
    );
    Ok(())
}
