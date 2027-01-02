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
                assert!(
                    page.game.state.main_timeline.listeners.enter_frame,
                    "{}: enter_frame is false (frame {})",
                    path.display(),
                    page.game.state.main_timeline_frame
                );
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
        clock: host.drawn_clock,
        camera: host.layers.position(&page.game.state, drawn),
        cursor: page.pointer.stage_mouse,
        sky: host.sky.clone(),
        backgrounds: host.backgrounds.clone(),
        lights: &host.lights,
        decors: &host.decors,
        characters: &host.characters,
        hud: &host.hud,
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

/// Where the oracle's last click before the level (whole.ts, `400,320`)
/// leaves the pointer, in page pixels.
const SCREENSHOT_POINTER: (f64, f64) = (400.0, 320.0);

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

/// JPEG uses the browser's integer transform and fancy upsampling. The
/// two resampling steps (sheet resolution and window) still round to
/// bytes. Measured 2 on the sky-only rows, 1 on the far background.
const SKY_TOLERANCE: u8 = 2;

/// The tint runs between the resampling steps. Both the color and the
/// numeric-text transform measured 2 after shrinking to the window.
const TINTED_SKY_TOLERANCE: u8 = 2;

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

/// The animation frames the app runs before its screenshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Frames {
    /// None: the stage as the level start leaves it.
    None,
    /// The oracle's: one animation frame per dispatch of the game loop
    /// its screenshot followed (61 at 20 FPS), each after the time the
    /// game measured since the one before (`elapsed.txt`, `fps_delta` at
    /// each dispatch). The first dispatch comes when the next animation
    /// frame after the level start's timer arrives, 10 ms after it in
    /// the test maps' captures; the game's speeds `gspeed`, `gspeed2` and
    /// `WSPEED` average that time over the next ticks.
    Recorded,
}

/// The fills of the game's draws the page's declarations take before
/// the level starts: the page drew those values when it loaded, before
/// the oracle recorded any.
const DECLARATION_FILLS: usize = 1;

/// The `Math.random()` values the oracle's page drew from the click that
/// played the map to the screenshot (`draws.json`, whole.ts), in order;
/// `None` without the file.
fn recorded_draws(root: &Path) -> Result<Option<Vec<f64>>, String> {
    let Ok(text) = std::fs::read_to_string(root.join("draws.json")) else {
        return Ok(None);
    };
    let chunks: Vec<Vec<serde_json::Value>> =
        serde_json::from_str(&text).map_err(|error| error.to_string())?;
    chunks
        .iter()
        .flatten()
        .map(|draw| {
            draw.get("value")
                .and_then(serde_json::Value::as_f64)
                .ok_or_else(|| String::from("draws.json: a draw without a value"))
        })
        .collect::<Result<Vec<f64>, String>>()
        .map(Some)
}

/// An input event the oracle's page got before a dispatch of its
/// screenshot (`inputs.json`, whole.ts with `PB2_SCREENSHOT_INPUT`).
#[derive(Debug, Clone, PartialEq)]
struct PageInput {
    /// `keydown`, `keyup`, `mousedown`, `mouseup` or `pointermove`.
    kind: String,
    /// `event.keyCode` of a key event.
    key_code: u32,
    /// `event.key` of a key event.
    key: String,
    /// `event.ctrlKey`.
    ctrl: bool,
    /// `event.pageX` and `event.pageY` of a mouse event.
    page: (f64, f64),
    /// The dispatches of the level before it.
    dispatch: usize,
    /// The time from the end of that dispatch to it, in milliseconds.
    after: f64,
}

/// The input events of `inputs.json` under `root`, in the order the page
/// got them; none without the file.
fn recorded_inputs(root: &Path) -> Result<Vec<PageInput>, String> {
    let Ok(text) = std::fs::read_to_string(root.join("inputs.json")) else {
        return Ok(Vec::new());
    };
    let entries: Vec<serde_json::Value> =
        serde_json::from_str(&text).map_err(|error| error.to_string())?;
    entries
        .iter()
        .map(|entry| {
            let number = |field: &str| {
                entry
                    .get(field)
                    .and_then(serde_json::Value::as_f64)
                    .ok_or_else(|| format!("inputs.json: no number {field}"))
            };
            let whole = |field: &str| {
                entry
                    .get(field)
                    .and_then(serde_json::Value::as_u64)
                    .ok_or_else(|| format!("inputs.json: no whole number {field}"))
            };
            let text = |field: &str| {
                entry
                    .get(field)
                    .and_then(serde_json::Value::as_str)
                    .map(String::from)
                    .ok_or_else(|| format!("inputs.json: no text {field}"))
            };
            Ok(PageInput {
                kind: text("type")?,
                key_code: u32::try_from(whole("keyCode")?).map_err(|error| error.to_string())?,
                key: text("key")?,
                ctrl: entry
                    .get("ctrlKey")
                    .and_then(serde_json::Value::as_bool)
                    .ok_or("inputs.json: no ctrlKey")?,
                page: (number("pageX")?, number("pageY")?),
                dispatch: usize::try_from(whole("dispatch")?).map_err(|error| error.to_string())?,
                after: number("after")?,
            })
        })
        .collect()
}

/// The page's handler of `input`, as the window runs it.
fn give_input(page: &mut Page, host: &mut impl PageHost, input: &PageInput) -> Result<(), String> {
    let stopped = |stop: pb2_game::page::PageStop| format!("{stop:?}");
    match input.kind.as_str() {
        "keydown" => {
            let press = pb2_game::chat_input::KeyPress {
                code: input.key_code,
                key: Some(input.key.clone()),
                ctrl: input.ctrl,
            };
            pb2_game::page::input::key_press(page, host, &press).map_err(stopped)
        }
        "keyup" => pb2_game::page::input::key_up(page, host, input.key_code).map_err(stopped),
        "mousedown" => pb2_game::page::input::mouse_down(page).map_err(stopped),
        "mouseup" => {
            pb2_game::page::input::mouse_up(page);
            Ok(())
        }
        "pointermove" => {
            pb2_game::page::input::pointer_move(page, input.page.0, input.page.1);
            Ok(())
        }
        other => Err(format!("inputs.json: an event {other}")),
    }
}

/// The time between the animation frames of `frames`, from the oracle's
/// `elapsed.txt` under `root`.
fn frame_steps(root: &Path, frames: Frames) -> Result<Vec<f64>, String> {
    match frames {
        Frames::None => Ok(Vec::new()),
        Frames::Recorded => std::fs::read_to_string(root.join("elapsed.txt"))
            .map_err(|error| error.to_string())?
            .lines()
            .map(|line| {
                line.trim()
                    .parse::<f64>()
                    .map_err(|error| error.to_string())
            })
            .collect(),
    }
}

/// The stage the app draws for test map `name` after the animation
/// frames `frames`, onto a black window of the screenshot's size, and the
/// oracle's screenshot of the map under `target/<folder>/original.png`;
/// the stage alone is drawn, written beside it as `app.png`.
fn stage_and_screenshot(
    name: &str,
    folder: &str,
    frames: Frames,
) -> Result<(tiny_skia::Pixmap, tiny_skia::Pixmap), String> {
    stage_and_screenshot_of(&format!("test/{name}.xml"), folder, frames)
}

/// [`stage_and_screenshot`] of the map file `path` under `maps/`.
fn stage_and_screenshot_of(
    path: &str,
    folder: &str,
    frames: Frames,
) -> Result<(tiny_skia::Pixmap, tiny_skia::Pixmap), String> {
    stage_and_screenshot_with_save(path, folder, frames, SaveData::new())
}

/// [`stage_and_screenshot_of`] started with `save`.
fn stage_and_screenshot_with_save(
    path: &str,
    folder: &str,
    frames: Frames,
    save: SaveData,
) -> Result<(tiny_skia::Pixmap, tiny_skia::Pixmap), String> {
    stage_and_screenshot_with_custom_images(path, folder, frames, save, &[])
}

/// [`stage_and_screenshot_with_save`] with optional local custom-image
/// files `(id, path_under_assets)` served over a loopback HTTP route
/// into an isolated cache folder under `target/`.
fn stage_and_screenshot_with_custom_images(
    path: &str,
    folder: &str,
    frames: Frames,
    save: SaveData,
    custom_files: &[(u64, &str)],
) -> Result<(tiny_skia::Pixmap, tiny_skia::Pixmap), String> {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::time::{Duration, Instant};

    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .join(folder);
    let original = tiny_skia::Pixmap::load_png(root.join("original.png"))
        .map_err(|error| error.to_string())?;
    let assets_root = crate::desktop::settings::default_assets();
    let mut assets = crate::desktop::media::Assets::load(&assets_root)?;
    let steps = frame_steps(&root, frames)?;
    let start_clock = recorded_start(&root, &steps).unwrap_or(START);
    let time = Cell::new(start_clock);
    let draws = match recorded_draws(&root)? {
        Some(values) if frames == Frames::Recorded => {
            Draws::recorded_after(SEED, DECLARATION_FILLS, values)
        }
        _ => Draws::from_seed(SEED.0, SEED.1),
    };
    let mut host = Host::new(|| time.get(), draws);
    let cache_dir = if custom_files.is_empty() {
        None
    } else {
        let dir = root.join("app-image-cache");
        let _ = std::fs::remove_dir_all(&dir);
        Some(dir)
    };
    let server_handle = if custom_files.is_empty() {
        None
    } else {
        let mut payloads = std::collections::BTreeMap::new();
        for (id, relative) in custom_files {
            let bytes = std::fs::read(assets_root.join(relative))
                .map_err(|error| format!("{relative}: {error}"))?;
            payloads.insert(*id, bytes);
        }
        let listener = TcpListener::bind("127.0.0.1:0").map_err(|error| error.to_string())?;
        let port = listener
            .local_addr()
            .map_err(|error| error.to_string())?
            .port();
        let expected_requests = payloads.len();
        let handle = std::thread::spawn(move || {
            for _ in 0..expected_requests {
                let Ok((mut stream, _)) = listener.accept() else {
                    break;
                };
                let mut buffer = [0_u8; 1024];
                let count = stream.read(&mut buffer).unwrap_or(0);
                let text = std::str::from_utf8(buffer.get(..count).unwrap_or_default())
                    .unwrap_or_default();
                let requested_id = text
                    .split("image_id=")
                    .nth(1)
                    .and_then(|rest| {
                        rest.split(|character: char| !character.is_ascii_digit())
                            .next()
                    })
                    .and_then(|digits| digits.parse::<u64>().ok());
                if let Some(bytes) = requested_id.and_then(|id| payloads.get(&id)) {
                    let header = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        bytes.len()
                    );
                    let _ = stream.write_all(header.as_bytes());
                    let _ = stream.write_all(bytes);
                } else {
                    let _ =
                        stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
                }
            }
        });
        host.decors
            .custom_images_mut()
            .configure(cache_dir.clone(), false);
        host.decors
            .custom_images_mut()
            .set_local_route_base(Some(format!("http://127.0.0.1:{port}")));
        Some(handle)
    };
    let mut page = crate::desktop::game::start::load_named(
        map(path)?,
        (save, ORACLE_NICKNAME),
        (
            f64::from(SCREENSHOT_WINDOW.0),
            f64::from(SCREENSHOT_WINDOW.1),
        ),
        &mut host,
    )
    .map_err(|stop| stop.to_string())?;
    if !custom_files.is_empty() {
        let deadline = Instant::now() + Duration::from_secs(5);
        while host.decors.custom_images().has_pending_fetches() && Instant::now() < deadline {
            host.decors.poll_custom_images();
            std::thread::yield_now();
        }
        host.decors.poll_custom_images();
        if let Some(handle) = server_handle {
            let _ = handle.join();
        }
    }
    pb2_game::page::input::pointer_move(&mut page, SCREENSHOT_POINTER.0, SCREENSHOT_POINTER.1);
    let inputs = recorded_inputs(&root)?;
    for (ended, step) in steps.into_iter().enumerate() {
        for input in inputs.iter().filter(|input| input.dispatch == ended) {
            let now = time.get();
            time.set(now + input.after);
            let given = give_input(&mut page, &mut host, input);
            time.set(now);
            given?;
        }
        time.set(time.get() + step);
        page.run_page_timeouts(time.get(), &mut host)
            .map_err(|stop| format!("{stop:?}"))?;
        animation_frame(&mut page, &mut host)?;
    }
    if let Some(dir) = cache_dir {
        let _ = std::fs::remove_dir_all(dir);
    }
    let mut frame =
        tiny_skia::Pixmap::new(SCREENSHOT_WINDOW.0, SCREENSHOT_WINDOW.1).ok_or("no frame")?;
    frame.fill(tiny_skia::Color::BLACK);
    let camera = recorded_layer(&root, page.game.state.system_non_stop)?
        .unwrap_or(host.layers.position(&page.game.state, time.get()));
    let view = crate::desktop::game::display::stage::StageView {
        game: &page.game,
        camera,
        sky: &host.sky,
        backgrounds: &host.backgrounds,
        lights: &host.lights,
        decors: &host.decors,
        characters: &host.characters,
        hud: &host.hud,
        time: host.drawn_clock,
        moment: host.drawn_at.unwrap_or(time.get()),
    };
    let _ = assets.stage.draw(
        &mut frame,
        tiny_skia::Transform::from_translate(0.0, SCREENSHOT_WINDOW.2),
        &view,
    );
    frame
        .save_png(root.join("app.png"))
        .map_err(|error| error.to_string())?;
    assets
        .stage
        .canvas()
        .save_png(root.join("app-canvas.png"))
        .map_err(|error| error.to_string())?;
    if let (Some(light_map), _) = host.lights.pixels() {
        light_map
            .save_png(root.join("app-lightmap.png"))
            .map_err(|error| error.to_string())?;
    }
    Ok((frame, original))
}

/// The oracle's starting `Date.now()` (`render.json`'s `lastTickEnd`
/// minus the sum of `steps`), so `getTimer()`-dependent effects (camera
/// shake, blinking lamps) stay in phase with Chrome's screenshot.
fn recorded_start(root: &Path, steps: &[f64]) -> Option<f64> {
    if steps.is_empty() {
        return None;
    }
    let text = std::fs::read_to_string(root.join("render.json")).ok()?;
    let moment: Vec<f64> = serde_json::from_str(&text).ok()?;
    let last_tick_end = *moment.first()?;
    Some(last_tick_end - steps.iter().sum::<f64>())
}

/// The name the oracle types in the name prompt before it plays a map
/// (`tools/oracle/whole.ts`).
const ORACLE_NICKNAME: &str = "Observer";

/// The longest morph of an interpolated clip, `MAX_INTERPOLATION_MORPH`.
const MAX_MORPH: f64 = 2.0;

/// How far past the last tick's end the drawing's moment may be.
const RENDER_LOOK_AHEAD: f64 = 64.0;

/// The `game` layer's place the oracle drew its screenshot at
/// (`layer.json`, whole.ts); `None` without the file. Where both its
/// interpolation samples hold the place it keeps, that place; where the
/// layer moves, the place between its two samples at the drawing's
/// moment (`render.json`: `min(lastTickEnd + 64, Date.now()) +
/// renderLead`), as `SetEnabledInterpolatedPosition` morphs it. The
/// screenshot's own place is drawn, so that the comparison measures the
/// drawing alone.
fn recorded_layer(root: &Path, is_running: bool) -> Result<Option<(f64, f64)>, String> {
    let Ok(text) = std::fs::read_to_string(root.join("layer.json")) else {
        return Ok(None);
    };
    let layer: serde_json::Value =
        serde_json::from_str(&text).map_err(|error| error.to_string())?;
    let read = |value: Option<&serde_json::Value>| {
        value
            .and_then(serde_json::Value::as_f64)
            .ok_or("layer.json: not a number")
    };
    let place = (read(layer.get("x"))?, read(layer.get("y"))?);
    let samples = layer
        .get("samples")
        .and_then(serde_json::Value::as_array)
        .ok_or("layer.json: no samples")?;
    let mut held = Vec::new();
    for sample in samples {
        held.push((
            read(sample.get(0))?,
            read(sample.get(1))?,
            read(sample.get(2))?,
        ));
    }
    if held
        .iter()
        .all(|(_, horizontal, vertical)| (*horizontal, *vertical) == place)
    {
        return Ok(Some(place));
    }
    let (Some(last), Some(previous)) = (held.first(), held.get(1)) else {
        return Err(format!(
            "layer.json: the layer moves from {place:?} with one sample"
        ));
    };
    let moment: Vec<f64> = serde_json::from_str(
        &std::fs::read_to_string(root.join("render.json")).map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())?;
    let [last_tick_end, render_lead, now] = moment.as_slice() else {
        return Err(String::from("render.json: not three numbers"));
    };
    if !is_running {
        return Ok(Some(place));
    }
    let time = (last_tick_end + RENDER_LOOK_AHEAD).min(*now) + render_lead;
    let mut morph = (time - last.0) / (last.0 - previous.0);
    if morph > MAX_MORPH {
        morph = MAX_MORPH;
    }
    let morph_inv = 1.0 - morph;
    Ok(Some((
        last.1 * morph + previous.1 * morph_inv,
        last.2 * morph + previous.2 * morph_inv,
    )))
}

/// [`stage_and_screenshot`], its largest and mean difference over the
/// sky's rows.
fn sky_against_screenshot(name: &str, folder: &str, frames: Frames) -> Result<(u8, f64), String> {
    let rows = if frames == Frames::None {
        SKY_ROWS
    } else {
        SETTLED_SKY_ROWS
    };
    let (frame, original) = stage_and_screenshot(name, folder, frames)?;
    let (largest, mean) = sky_difference(&frame, &original, rows);
    eprintln!("{name}: largest difference {largest}, mean {mean:.3}");
    Ok((largest, mean))
}

/// The sky the stage draws from `assets/sky` at the floor map's sky
/// frame matches the oracle's screenshot of the map
/// (`target/screens/floor`, after its 61 dispatches) over the rows only
/// the sky covers, within [`SKY_TOLERANCE`]. At the level start the death
/// screen still covers the stage (`darkness` at alpha 1, which fades as
/// the level begins), so the sky is compared after the recorded frames.
/// Ignored: it needs the local screenshot.
#[test]
#[ignore = "needs the oracle's screenshot under target/"]
fn the_sky_matches_the_oracle_screenshot() -> Result<(), String> {
    let (largest, _) = sky_against_screenshot("floor", "screens/floor", Frames::Recorded)?;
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
    let (largest, _) = sky_against_screenshot("sky_tint", "screens/sky_tint", Frames::Recorded)?;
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
        sky_against_screenshot("sky_tint_text", "screens/sky_tint_text", Frames::Recorded)?;
    assert!(
        largest <= TINTED_SKY_TOLERANCE,
        "largest difference {largest}"
    );
    Ok(())
}

/// A rectangle of the screenshot, `(left, top, right, bottom)` in
/// pixels, right and bottom excluded.
type Area = (u32, u32, u32, u32);

/// The achievement chat line (`chat_clip` line 0) at the bottom left:
/// drawn in the Linux system font matching `bold Tahoma`
/// (`NotoSans-Bold.ttf`), where every body pixel matches Chrome to 0–3
/// and the 1 px top/left border of tall ascenders (`h`, `l`, `d`, `k`)
/// differs by up to 30 from Chromium's system-font hinting.
const CHAT_LINE_AREA: [Area; 1] = [(0, 415, 300, 440)];

/// Largest channel difference allowed inside [`CHAT_LINE_AREA`]: 8
/// pixels on the top/left border of the system font measured 30; every
/// other pixel of the 41-character line measured 0–3.
const CHAT_LINE_TOLERANCE: u8 = 30;

/// What the screenshot shows that still differs beyond the scene
/// tolerance: only the 1 px system-font border inside [`CHAT_LINE_AREA`],
/// checked separately against [`CHAT_LINE_TOLERANCE`]. The HUD bars,
/// top-right buttons, weapon bar, grenades, crosshair, tooltips,
/// character labels and chat lines are all drawn.
const NOT_DRAWN: [Area; 1] = CHAT_LINE_AREA;

/// Each channel's difference between `app` and `original` outside
/// `excluded`: its largest, its mean and how many differ by more than
/// each of 0, 2, 4 and 8.
fn difference_outside(
    app: &tiny_skia::Pixmap,
    original: &tiny_skia::Pixmap,
    excluded: &[Area],
) -> (u8, f64, [u64; 4]) {
    difference_where(app, original, &|column, row| {
        !excluded.iter().any(|(left, top, right, bottom)| {
            (*left..*right).contains(&column) && (*top..*bottom).contains(&row)
        })
    })
}

/// Each channel's difference between `app` and `original` at the pixels
/// `is_compared` keeps: its largest, its mean and how many differ by more
/// than each of 0, 2, 4 and 8.
fn difference_where(
    app: &tiny_skia::Pixmap,
    original: &tiny_skia::Pixmap,
    is_compared: &dyn Fn(u32, u32) -> bool,
) -> (u8, f64, [u64; 4]) {
    let mut largest = 0_u8;
    let mut total = 0_u64;
    let mut count = 0_u64;
    let mut above = [0_u64; 4];
    for row in 0..SCREENSHOT_WINDOW.1 {
        for column in 0..SCREENSHOT_WINDOW.0 {
            if !is_compared(column, row) {
                continue;
            }
            let (Some(one), Some(other)) = (app.pixel(column, row), original.pixel(column, row))
            else {
                continue;
            };
            for difference in [
                one.red().abs_diff(other.red()),
                one.green().abs_diff(other.green()),
                one.blue().abs_diff(other.blue()),
            ] {
                largest = largest.max(difference);
                total += u64::from(difference);
                count += 1;
                for (limit, counted) in [0_u8, 2, 4, 8].iter().zip(above.iter_mut()) {
                    if difference > *limit {
                        *counted += 1;
                    }
                }
            }
        }
    }
    let mean = num_traits::ToPrimitive::to_f64(&total).unwrap_or_default()
        / num_traits::ToPrimitive::to_f64(&count.max(1)).unwrap_or(1.0);
    (largest, mean, above)
}

/// The JPEG panels now use the same transform as the browser. The edge
/// sprite is first precached, then enlarged and shrunk with the stage.
/// Both walls and floor measured 3 after those sampling steps.
const WALLS_TOLERANCE: u8 = 3;

/// The walls the stage draws (the boxes' black textures in
/// `graphics_3d`, the box edge sprite's precached fills of `grass2`,
/// `panel_top`, `panel_bottom`, `panel_top3`, `usurper_floor`,
/// `industrial`, `pbfttp_concrete` and their corners, the textures
/// around the map in `graphics_3d_front`, and the ledge hand holders)
/// over the sky match the oracle's screenshot of the walls map
/// (`target/screens/walls`, whole.ts with `PB2_SCREENSHOT`) outside
/// what the stage does not draw yet, within [`WALLS_TOLERANCE`].
/// Ignored: it needs the local screenshot.
#[test]
#[ignore = "needs the oracle's screenshot under target/"]
fn the_walls_match_the_oracle_screenshot() -> Result<(), String> {
    let (app, original) = stage_and_screenshot("walls", "screens/walls", Frames::Recorded)?;
    let (largest, mean, above) = difference_outside(&app, &original, &NOT_DRAWN);
    eprintln!("walls: largest difference {largest}, mean {mean:.3}, above 0, 2, 4, 8: {above:?}");
    assert!(largest <= WALLS_TOLERANCE, "largest difference {largest}");
    Ok(())
}

/// The background tiles use the same JPEG transform as the browser.
/// Both precached fills and door sprites, composited with the light map
/// and resampled to the window, measured 3.
const BACKGROUNDS_TOLERANCE: u8 = 3;

/// The backgrounds map's fills in the shared background sprites (twelve
/// library bitmaps, two tinted, one tiled from an offset, one in front),
/// precached at one pixel a unit, with the floor, the walls and the
/// shadows the light map casts under them match the
/// oracle's screenshot (`target/screens/backgrounds`) outside what the
/// stage does not draw yet, within [`BACKGROUNDS_TOLERANCE`]. Ignored: it
/// needs the local screenshot.
#[test]
#[ignore = "needs the oracle's screenshot under target/"]
fn the_backgrounds_match_the_oracle_screenshot() -> Result<(), String> {
    let (app, original) =
        stage_and_screenshot("backgrounds", "screens/backgrounds", Frames::Recorded)?;
    let (largest, mean, above) = difference_outside(&app, &original, &NOT_DRAWN);
    eprintln!(
        "backgrounds: largest difference {largest}, mean {mean:.3}, above 0, 2, 4, 8: {above:?}"
    );
    assert!(
        largest <= BACKGROUNDS_TOLERANCE,
        "largest difference {largest}"
    );
    Ok(())
}

/// The moving door's attached background crosses the top band
/// (`y = 120..151`, previously excluded with the HUD) at a fractional
/// vertical offset; its tile seam at row 135 measured 6 after window
/// resampling, while the rest of the frame measured 3.
const ATTACHED_BACKGROUND_TOLERANCE: u8 = 6;

/// The backgrounds attached to a moving door (one in front) follow it
/// to where it is after the screenshot's frames, beside a plain one, and
/// match the oracle's screenshot (`target/screens/background_attached`)
/// outside [`CHAT_LINE_AREA`], within [`ATTACHED_BACKGROUND_TOLERANCE`].
/// Ignored: it needs the local screenshot.
#[test]
#[ignore = "needs the oracle's screenshot under target/"]
fn the_attached_backgrounds_match_the_oracle_screenshot() -> Result<(), String> {
    let (app, original) = stage_and_screenshot(
        "background_attached",
        "screens/background_attached",
        Frames::Recorded,
    )?;
    let (largest, mean, above) = difference_outside(&app, &original, &NOT_DRAWN);
    eprintln!(
        "background_attached: largest difference {largest}, mean {mean:.3}, above 0, 2, 4, 8: {above:?}"
    );
    assert!(
        largest <= ATTACHED_BACKGROUND_TOLERANCE,
        "largest difference {largest}"
    );
    Ok(())
}

/// A far background of a library image throws in its sprite's callback
/// at every drawing: the oracle's screenshot of the `background_far` map
/// (`target/screens/background_far`) shows the sky and nothing after it,
/// HUD and player included, and so does the app's stage, within
/// [`SKY_TOLERANCE`] over the whole window. Ignored: it needs the local
/// screenshot.
#[test]
#[ignore = "needs the oracle's screenshot under target/"]
fn a_far_background_stops_the_drawing_as_in_the_oracle_screenshot() -> Result<(), String> {
    let (app, original) =
        stage_and_screenshot("background_far", "screens/background_far", Frames::Recorded)?;
    let (largest, mean, above) = difference_outside(&app, &original, &[]);
    eprintln!(
        "background_far: largest difference {largest}, mean {mean:.3}, above 0, 2, 4, 8: {above:?}"
    );
    assert!(largest <= SKY_TOLERANCE, "largest difference {largest}");
    Ok(())
}

/// The floor map's grass edge, black box and complete HUD (bars,
/// top-right buttons, weapon bar, grenades, crosshair and achievement
/// chat line) after the screenshot's frames match the oracle's
/// screenshot (`target/screens/floor`) within [`WALLS_TOLERANCE`]
/// outside [`CHAT_LINE_AREA`], and within [`CHAT_LINE_TOLERANCE`]
/// inside [`CHAT_LINE_AREA`].
#[test]
#[ignore = "needs the oracle's screenshot under target/"]
fn the_floor_matches_the_oracle_screenshot() -> Result<(), String> {
    let (app, original) = stage_and_screenshot("floor", "screens/floor", Frames::Recorded)?;
    let (largest, mean, above) = difference_outside(&app, &original, &NOT_DRAWN);
    eprintln!("floor: largest difference {largest}, mean {mean:.3}, above 0, 2, 4, 8: {above:?}");
    assert!(largest <= WALLS_TOLERANCE, "largest difference {largest}");
    let (chat_largest, chat_mean, chat_above) = difference_inside(&app, &original, &CHAT_LINE_AREA);
    eprintln!(
        "floor chat: largest difference {chat_largest}, mean {chat_mean:.3}, above 0, 2, 4, 8: {chat_above:?}"
    );
    assert!(
        chat_largest <= CHAT_LINE_TOLERANCE,
        "chat largest difference {chat_largest}"
    );
    Ok(())
}

/// The HUD's health and energy boxes in the screenshot, 296 by 20 each:
/// the translucent box over the stage, the captions and the values, the
/// bar's black frame and its colored bar, stroked.
const HUD_BOXES: [Area; 2] = [(0, 100, 296, 120), (297, 100, 593, 120)];

/// The same boxes from their bars' left to their values, without the
/// texts.
const HUD_BARS: [Area; 2] = [(52, 100, 262, 120), (353, 100, 559, 120)];

/// Each channel's difference between `app` and `original` inside
/// `included`: its largest, its mean and how many differ by more than
/// each of 0, 2, 4 and 8.
fn difference_inside(
    app: &tiny_skia::Pixmap,
    original: &tiny_skia::Pixmap,
    included: &[Area],
) -> (u8, f64, [u64; 4]) {
    difference_where(app, original, &|column, row| {
        included.iter().any(|(left, top, right, bottom)| {
            (*left..*right).contains(&column) && (*top..*bottom).contains(&row)
        })
    })
}

/// The largest difference of a channel between the app's HUD bars and
/// the oracle's: the boxes let 15% of the stage under them through
/// (`#000000d9`), whose sky is within [`SKY_TOLERANCE`]; the bars are
/// opaque and the canvas is resampled to the window as the stage is.
const HUD_TOLERANCE: u8 = 1;

/// The HUD's health and energy boxes on the floor map (full health and
/// energy: the boxes, their texts, the frames and the bars filled and
/// stroked) match
/// the oracle's screenshot (`target/screens/floor`) within
/// [`HUD_TOLERANCE`] outside the texts, and within [`LABELS_TOLERANCE`]
/// with them (their canvases drawn at two thirds of their size, as the
/// labels'; measured 2). Ignored: it needs the local screenshot.
#[test]
#[ignore = "needs the oracle's screenshot under target/"]
fn the_hud_bars_match_the_oracle_screenshot() -> Result<(), String> {
    let (app, original) = stage_and_screenshot("floor", "screens/floor", Frames::Recorded)?;
    let (largest, mean, above) = difference_inside(&app, &original, &HUD_BARS);
    eprintln!("hud: largest difference {largest}, mean {mean:.3}, above 0, 2, 4, 8: {above:?}");
    assert!(largest <= HUD_TOLERANCE, "largest difference {largest}");
    let (largest, mean, above) = difference_inside(&app, &original, &HUD_BOXES);
    eprintln!(
        "hud boxes: largest difference {largest}, mean {mean:.3}, above 0, 2, 4, 8: {above:?}"
    );
    assert!(largest <= LABELS_TOLERANCE, "largest difference {largest}");
    Ok(())
}

/// The opaque rows of the health and energy bars (their frames' and
/// bars' fills and strokes, from stage row 7.5 to 12.5), which no part of
/// the stage under them shows through.
const HUD_BAR_ROWS: [Area; 2] = [(57, 108, 260, 112), (354, 108, 557, 112)];

/// Campaign level 24's HUD bars, the player's health at 61% (the bar
/// ending in the box, its trailing bar under it): their opaque rows match
/// the oracle's screenshot (`target/screens/c24a`) within
/// [`HUD_TOLERANCE`]; the level's darkness, which the stage does not draw
/// yet, shows through the boxes elsewhere. Ignored: it needs the local
/// screenshot.
#[test]
#[ignore = "needs the oracle's screenshot under target/"]
fn the_partial_hud_bar_matches_the_oracle_screenshot() -> Result<(), String> {
    let (app, original) =
        stage_and_screenshot_of("campaign/c24a.map", "screens/c24a", Frames::Recorded)?;
    let (largest, mean, above) = difference_inside(&app, &original, &HUD_BAR_ROWS);
    eprintln!(
        "hud c24a: largest difference {largest}, mean {mean:.3}, above 0, 2, 4, 8: {above:?}"
    );
    assert!(largest <= HUD_TOLERANCE, "largest difference {largest}");
    Ok(())
}

/// The death map's fall: the player lands at 5 health, breaks apart and
/// bleeds. The broken body (its halves, the body's torn frame, the toe's
/// blood clip and the stumps in the blood color) and the blood drops
/// (`eff_blood` clips at the top of `game`), under the death screen,
/// match the oracle's screenshot (`target/screens/death`, 61 dispatches)
/// within [`HUD_TOLERANCE`] (measured 1). Ignored: it needs the local
/// screenshot.
#[test]
#[ignore = "needs the oracle's screenshot under target/"]
fn the_blood_matches_the_oracle_screenshot() -> Result<(), String> {
    let (app, original) = stage_and_screenshot("death", "screens/death", Frames::Recorded)?;
    let (largest, mean, above) = difference_inside(&app, &original, &BLOOD_AREA);
    eprintln!("blood: largest difference {largest}, mean {mean:.3}, above 0, 2, 4, 8: {above:?}");
    assert!(largest <= HUD_TOLERANCE, "largest difference {largest}");
    Ok(())
}

/// Where the death map's screenshot shows the broken body and the blood
/// drops, above the death message, which is not drawn yet.
const BLOOD_AREA: [Area; 1] = [(330, 340, 470, 410)];

/// The fire map after the blade sequence: the player has picked up the
/// pistol (`gun_pistol`, upgrade 3) and holds it, its clip placed from its
/// atoms at the drawing's moment; the player and the pistol match the
/// oracle's screenshot (`target/screens/fire`) within [`PROJECTILES_TOLERANCE`]
/// (measured 3). Ignored: it needs the local screenshot.
#[test]
#[ignore = "needs the oracle's screenshot under target/"]
fn the_held_gun_matches_the_oracle_screenshot() -> Result<(), String> {
    let (app, original) = stage_and_screenshot("fire", "screens/fire", Frames::Recorded)?;
    let (largest, mean, above) = difference_inside(&app, &original, &HELD_GUN_AREA);
    eprintln!(
        "held gun: largest difference {largest}, mean {mean:.3}, above 0, 2, 4, 8: {above:?}"
    );
    assert!(
        largest <= PROJECTILES_TOLERANCE,
        "largest difference {largest}"
    );
    Ok(())
}

/// Where the fire map's screenshot shows the player and the held pistol,
/// above the crosshair, which is not drawn yet.
const HELD_GUN_AREA: [Area; 1] = [(370, 250, 440, 298)];

/// What campaign level 24's screenshot shows over its boxes that differs
/// from an empty save: the shotgun's tooltip, the barrels standing on
/// the box to its right, the shotgun in the player's hands and the
/// campaign inventory's weapon bar slots.
const C24A_OBJECTS: [Area; 4] = [
    (395, 330, 485, 362),
    (515, 330, 625, 380),
    (370, 240, 405, 305),
    (0, 120, 300, 160),
];

/// The rows of the screenshot the stage covers.
const STAGE_ROWS: (u32, u32) = (100, 500);

/// Opaque black in the campaign composite, after lighting, occlusion
/// and window resampling. The largest remaining channel measured 4.
const BOX_BLACK_TOLERANCE: u8 = 4;

/// Campaign level 24's boxes: every pixel of the stage the app paints
/// opaque black (the boxes' `texture_front0` clips and the textures
/// around the map) is black in the oracle's screenshot
/// (`target/screens/c24a`) outside what the stage does not draw yet, to
/// [`BOX_BLACK_TOLERANCE`]. The level's backgrounds, lights and darkness are
/// not drawn yet, so its other pixels are not compared. Ignored: it
/// needs the local screenshot.
#[test]
#[ignore = "needs the oracle's screenshot under target/"]
fn the_boxes_of_campaign_level_24_match_the_oracle_screenshot() -> Result<(), String> {
    let (app, original) =
        stage_and_screenshot_of("campaign/c24a.map", "screens/c24a", Frames::Recorded)?;
    let mut largest = 0_u8;
    let mut count = 0_u64;
    for row in STAGE_ROWS.0..STAGE_ROWS.1 {
        for column in 0..SCREENSHOT_WINDOW.0 {
            let is_excluded =
                NOT_DRAWN
                    .iter()
                    .chain(C24A_OBJECTS.iter())
                    .any(|(left, top, right, bottom)| {
                        (*left..*right).contains(&column) && (*top..*bottom).contains(&row)
                    });
            let (Some(one), Some(other)) = (app.pixel(column, row), original.pixel(column, row))
            else {
                continue;
            };
            let is_black = one.red() == 0 && one.green() == 0 && one.blue() == 0;
            if is_excluded || !is_black {
                continue;
            }
            largest = largest.max(other.red().max(other.green()).max(other.blue()));
            count += 1;
        }
    }
    eprintln!("c24a: {count} black pixels, largest channel there {largest}");
    assert!(
        count > 0 && largest <= BOX_BLACK_TOLERANCE,
        "largest {largest}"
    );
    Ok(())
}

/// The largest difference of a light map's alpha between the app's and
/// the oracle's (`lightmap.png`, whole.ts): pixels on the outline of a
/// lamp's rays, which tiny-skia covers in sixteen steps a pixel and Skia
/// analytically. On the lights map 91% are equal, 99.3% within 1, three
/// pixels 9 to 11 apart.
const LIGHT_MAP_TOLERANCE: u8 = 11;

/// The largest difference of a channel between the app's stage and the
/// oracle's over the lights map: the light map's edge pixels
/// ([`LIGHT_MAP_TOLERANCE`]) enlarged twenty times over the darkened
/// textures. With matched JPEG transforms only five channel values
/// exceed 4; all five measured 5. The raw light map is unchanged.
const LIGHTS_TOLERANCE: u8 = 5;

/// The largest difference of the alpha of `app` and `original`, of the
/// same size.
fn alpha_difference(app: &tiny_skia::Pixmap, original: &tiny_skia::Pixmap) -> Result<u8, String> {
    if (app.width(), app.height()) != (original.width(), original.height()) {
        return Err(format!(
            "light maps of {}x{} and {}x{}",
            app.width(),
            app.height(),
            original.width(),
            original.height()
        ));
    }
    Ok(app
        .pixels()
        .iter()
        .zip(original.pixels())
        .map(|(one, other)| one.alpha().abs_diff(other.alpha()))
        .max()
        .unwrap_or_default())
}

/// The lights map's light map (`shadowbmp` in `graphics_3d_front`: the
/// shadow of a background over the view lit by two lamps whose rays the
/// boxes cut, and a third off the view) equals the oracle's light map
/// (`target/screens/lights/lightmap.png`) within [`LIGHT_MAP_TOLERANCE`],
/// and the stage with it over the walls and backgrounds matches the
/// oracle's screenshot outside what the stage does not draw yet, within
/// [`LIGHTS_TOLERANCE`]. Ignored: it needs the local screenshot.
#[test]
#[ignore = "needs the oracle's screenshot under target/"]
fn the_light_map_matches_the_oracle_screenshot() -> Result<(), String> {
    let (app, original) = stage_and_screenshot("lights", "screens/lights", Frames::Recorded)?;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/screens/lights");
    let load = |file: &str| {
        tiny_skia::Pixmap::load_png(root.join(file)).map_err(|error| error.to_string())
    };
    let light_map = alpha_difference(&load("app-lightmap.png")?, &load("lightmap.png")?)?;
    let (largest, mean, above) = difference_outside(&app, &original, &NOT_DRAWN);
    eprintln!(
        "lights: light map largest alpha difference {light_map}; stage largest difference {largest}, mean {mean:.3}, above 0, 2, 4, 8: {above:?}"
    );
    assert!(
        light_map <= LIGHT_MAP_TOLERANCE,
        "light map difference {light_map}"
    );
    assert!(largest <= LIGHTS_TOLERANCE, "largest difference {largest}");
    Ok(())
}

/// The sheet drawables and transformed draws agree to 1 individually.
/// Composited over the sky and shrunk to the window, all five decoration
/// maps and the character maps measured 3.
const DECORATIONS_TOLERANCE: u8 = 3;

/// The decorations map's decorations (fifteen models of `decor copy` at
/// depths 0, 1 and 2, turned, scaled and mirrored, one tinted by case 232
/// and one at half opacity by case 298, the rays of `antigravity` and
/// `antigravity_left`, the second rays of `teleport` and the additive glow
/// of `ray_left`, animated for the screenshot's frames) over the floor
/// match the oracle's screenshot (`target/screens/decorations`) outside
/// what the stage does not draw yet, within [`DECORATIONS_TOLERANCE`].
/// Ignored: it needs the local screenshot.
#[test]
#[ignore = "needs the oracle's screenshot under target/"]
fn the_decorations_match_the_oracle_screenshot() -> Result<(), String> {
    let (app, original) =
        stage_and_screenshot("decorations", "screens/decorations", Frames::Recorded)?;
    let (largest, mean, above) = difference_outside(&app, &original, &NOT_DRAWN);
    eprintln!(
        "decorations: largest difference {largest}, mean {mean:.3}, above 0, 2, 4, 8: {above:?}"
    );
    assert!(
        largest <= DECORATIONS_TOLERANCE,
        "largest difference {largest}"
    );
    Ok(())
}

/// The moving decorations: two `hakase` turning over and rising as the
/// game's listener moves them, and `ship_noir`, whose falkok ship flies
/// in and whose explosion sprite shows once the game exploded it, match
/// the oracle's screenshot (`target/screens/decor_motion`) outside what
/// the stage does not draw yet, within [`DECORATIONS_TOLERANCE`].
/// Ignored: it needs the local screenshot.
#[test]
#[ignore = "needs the oracle's screenshot under target/"]
fn the_moving_decorations_match_the_oracle_screenshot() -> Result<(), String> {
    let (app, original) =
        stage_and_screenshot("decor_motion", "screens/decor_motion", Frames::Recorded)?;
    let (largest, mean, above) = difference_outside(&app, &original, &NOT_DRAWN);
    eprintln!(
        "decor_motion: largest difference {largest}, mean {mean:.3}, above 0, 2, 4, 8: {above:?}"
    );
    assert!(
        largest <= DECORATIONS_TOLERANCE,
        "largest difference {largest}"
    );
    Ok(())
}

/// Decorations through the color matrix filters of case 408 (a gray
/// matrix, a matrix after a tint of case 232, a matrix of three values,
/// which is the identity, and the same filter on a second decoration)
/// match the oracle's screenshot (`target/screens/decor_filters`)
/// outside what the stage does not draw yet, within
/// [`DECORATIONS_TOLERANCE`]. Ignored: it needs the local screenshot.
#[test]
#[ignore = "needs the oracle's screenshot under target/"]
fn the_filtered_decorations_match_the_oracle_screenshot() -> Result<(), String> {
    let (app, original) =
        stage_and_screenshot("decor_filters", "screens/decor_filters", Frames::Recorded)?;
    let (largest, mean, above) = difference_outside(&app, &original, &NOT_DRAWN);
    eprintln!(
        "decor_filters: largest difference {largest}, mean {mean:.3}, above 0, 2, 4, 8: {above:?}"
    );
    assert!(
        largest <= DECORATIONS_TOLERANCE,
        "largest difference {largest}"
    );
    Ok(())
}

/// The laser sight of the decoration gun map's pistol, which the stage
/// does not draw yet: the gun itself lies under the stone.
const DECOR_GUN_SIGHT: Area = (650, 280, 680, 288);

/// The text decorations of the `decor_texts` map (the three text
/// frames' fonts, one turned and enlarged, one given its text by case
/// 231, two tinted by case 232, whose text color changes and whose tint
/// of the field does not) match the oracle's screenshot
/// (`target/screens/decor_texts`) outside what the stage does not draw
/// yet, within [`DECORATIONS_TOLERANCE`]. Ignored: it needs the local
/// screenshot.
#[test]
#[ignore = "needs the oracle's screenshot under target/"]
fn the_decoration_texts_match_the_oracle_screenshot() -> Result<(), String> {
    let (app, original) =
        stage_and_screenshot("decor_texts", "screens/decor_texts", Frames::Recorded)?;
    let (largest, mean, above) = difference_outside(&app, &original, &NOT_DRAWN);
    eprintln!(
        "decor_texts: largest difference {largest}, mean {mean:.3}, above 0, 2, 4, 8: {above:?}"
    );
    assert!(
        largest <= DECORATIONS_TOLERANCE,
        "largest difference {largest}"
    );
    Ok(())
}

/// A decoration case 300 puts on a falling pistol every tick (the stone
/// of the `decor_gun` map, drawn between its last two places at the
/// screenshot's moment) matches the oracle's screenshot
/// (`target/screens/decor_gun`) outside what the stage does not draw
/// yet, within [`DECORATIONS_TOLERANCE`]: the pistol bounced off the
/// floor and falls again, where the game's speeds from the first tick's
/// time on put it (with a first tick 50 ms after the level start instead
/// of 10, and one tick fewer, the stone was 3 units lower). Ignored: it
/// needs the local screenshot.
#[test]
#[ignore = "needs the oracle's screenshot under target/"]
fn the_decoration_on_a_falling_gun_matches_the_oracle_screenshot() -> Result<(), String> {
    let (app, original) = stage_and_screenshot("decor_gun", "screens/decor_gun", Frames::Recorded)?;
    let mut excluded = NOT_DRAWN.to_vec();
    excluded.push(DECOR_GUN_SIGHT);
    let (largest, mean, above) = difference_outside(&app, &original, &excluded);
    eprintln!(
        "decor_gun: largest difference {largest}, mean {mean:.3}, above 0, 2, 4, 8: {above:?}"
    );
    assert!(
        largest <= DECORATIONS_TOLERANCE,
        "largest difference {largest}"
    );
    Ok(())
}

/// The player's label, in [`NOT_DRAWN`].
const PLAYER_LABEL: Area = (365, 185, 440, 204);

/// The text canvases are drawn at two thirds of their size over the
/// scene, then shrunk with it. All character labels measured 3, and
/// the HUD with captions measured 2 at full opacity and 3 faded.
const LABELS_TOLERANCE: u8 = 3;

/// The largest difference of a channel between `app` and `original`
/// inside `areas` outside `excluded` (what the stage does not draw yet
/// over a label), printed as `name`'s, asserted within
/// [`LABELS_TOLERANCE`].
fn assert_labels(
    app: &tiny_skia::Pixmap,
    original: &tiny_skia::Pixmap,
    (name, areas, excluded): (&str, &[Area], &[Area]),
) {
    let mut largest = 0_u8;
    for (left, top, right, bottom) in areas {
        for row in *top..*bottom {
            for column in *left..*right {
                let is_excluded = excluded.iter().any(|(left, top, right, bottom)| {
                    (*left..*right).contains(&column) && (*top..*bottom).contains(&row)
                });
                if is_excluded {
                    continue;
                }
                let (Some(one), Some(other)) =
                    (app.pixel(column, row), original.pixel(column, row))
                else {
                    continue;
                };
                largest = largest
                    .max(one.red().abs_diff(other.red()))
                    .max(one.green().abs_diff(other.green()))
                    .max(one.blue().abs_diff(other.blue()));
            }
        }
    }
    eprintln!("{name}: labels' largest difference {largest}");
    assert!(largest <= LABELS_TOLERANCE, "{name}: labels {largest}");
}

/// The labels of the characters map's two teammates in view, compared
/// on their own ([`assert_labels`]); their health bars are drawn.
const CHARACTERS_GUI: [Area; 2] = [(535, 185, 610, 205), (665, 185, 740, 205)];

/// The characters map: the player and two teammates of characters 0 and
/// 3 facing left, one of them in a pusher of no stability, match the
/// oracle's screenshot (`target/screens/characters`) outside what the
/// stage does not draw yet, within [`DECORATIONS_TOLERANCE`]: character
/// 3 keeps its own head (frame 3) as a custom map's character does, where
/// a campaign level gives it the hero's (`skin_model[1]`, 60). A teammate
/// at (-320,-80) (character 5, which the game hides) and one dropped
/// from (-170,-700) (unseen, asleep) are hidden in both.
/// Ignored: it needs the local screenshot.
#[test]
#[ignore = "needs the oracle's screenshot under target/"]
fn the_characters_match_the_oracle_screenshot() -> Result<(), String> {
    let (app, original) =
        stage_and_screenshot("characters", "screens/characters", Frames::Recorded)?;
    let mut excluded = NOT_DRAWN.to_vec();
    excluded.extend(CHARACTERS_GUI);
    let mut labels = CHARACTERS_GUI.to_vec();
    labels.push(PLAYER_LABEL);
    assert_labels(&app, &original, ("characters", &labels, &[]));
    let (largest, mean, above) = difference_outside(&app, &original, &excluded);
    eprintln!(
        "characters: largest difference {largest}, mean {mean:.3}, above 0, 2, 4, 8: {above:?}"
    );
    assert!(
        largest <= DECORATIONS_TOLERANCE,
        "largest difference {largest}"
    );
    Ok(())
}

/// The labels of the character states map's teammates in view: the
/// escort's beside the player's, and the one walking; the one standing on
/// the small box has its label under the HUD's rows. Compared on their
/// own ([`assert_labels`]); their health bars are drawn.
const STATES_GUI: [Area; 2] = [(330, 185, 440, 204), (645, 185, 715, 204)];

/// The character states map, played on the oracle's random values
/// (`draws.json`): a teammate killed at once by a pusher of 500 damage
/// lying dead, one gone limp in a pusher of stability 100, a patroller
/// walking, an escort following the player and one standing on a small
/// box, beside the player, match the oracle's screenshot
/// (`target/screens/character_states`) outside what the stage does not
/// draw yet, within [`DECORATIONS_TOLERANCE`]. Ignored: it needs the local
/// screenshot.
#[test]
#[ignore = "needs the oracle's screenshot under target/"]
fn the_character_states_match_the_oracle_screenshot() -> Result<(), String> {
    let (app, original) = stage_and_screenshot(
        "character_states",
        "screens/character_states",
        Frames::Recorded,
    )?;
    let mut excluded = NOT_DRAWN.to_vec();
    excluded.extend(STATES_GUI);
    assert_labels(&app, &original, ("character_states", &STATES_GUI, &[]));
    let (largest, mean, above) = difference_outside(&app, &original, &excluded);
    eprintln!(
        "character_states: largest difference {largest}, mean {mean:.3}, above 0, 2, 4, 8: {above:?}"
    );
    assert!(
        largest <= DECORATIONS_TOLERANCE,
        "largest difference {largest}"
    );
    Ok(())
}

/// The labels of the crouching map's characters in view (compared on
/// their own, [`assert_labels`]); the health bars and ledge hand
/// holders are drawn.
const CROUCH_NOT_DRAWN: [Area; 1] = [(260, 175, 470, 207)];

/// The crouching map, played on the oracle's random values: at the
/// screenshot one teammate rises from a crouch (`sit` 0.536) after its
/// landing and the patroller jumps crouched (`sit` 1), beside the player
/// and a teammate standing, match the oracle's screenshot
/// (`target/screens/character_crouch`) outside what the stage does not
/// draw yet, within [`DECORATIONS_TOLERANCE`]. Ignored: it needs the
/// local screenshot.
#[test]
#[ignore = "needs the oracle's screenshot under target/"]
fn the_crouching_characters_match_the_oracle_screenshot() -> Result<(), String> {
    let (app, original) = stage_and_screenshot(
        "character_crouch",
        "screens/character_crouch",
        Frames::Recorded,
    )?;
    let mut excluded = NOT_DRAWN.to_vec();
    excluded.extend(CROUCH_NOT_DRAWN);
    assert_labels(
        &app,
        &original,
        (
            "character_crouch",
            &CROUCH_NOT_DRAWN[..1],
            &CROUCH_NOT_DRAWN[1..],
        ),
    );
    let (largest, mean, above) = difference_outside(&app, &original, &excluded);
    eprintln!(
        "character_crouch: largest difference {largest}, mean {mean:.3}, above 0, 2, 4, 8: {above:?}"
    );
    assert!(
        largest <= DECORATIONS_TOLERANCE,
        "largest difference {largest}"
    );
    Ok(())
}

/// The crouching map at the end of its 21st dispatch
/// (`PB2_SCREENSHOT_DISPATCHES=21`, `target/screens/character_crouch_under`),
/// played on the oracle's random values: the patroller walks crouched
/// under the long low box, a teammate stays crouched under the short one
/// (`hup`), and two teammates fall crouched, beside the player, plus
/// the full HUD, crosshair and cursor tooltip, match the entire oracle
/// screenshot with zero exclusions within [`DECORATIONS_TOLERANCE`].
/// Ignored: it needs the local screenshot.
#[test]
#[ignore = "needs the oracle's screenshot under target/"]
fn the_characters_crouching_under_boxes_match_the_oracle_screenshot() -> Result<(), String> {
    let (app, original) = stage_and_screenshot(
        "character_crouch",
        "screens/character_crouch_under",
        Frames::Recorded,
    )?;
    let (largest, mean, above) = difference_outside(&app, &original, &[]);
    eprintln!(
        "character_crouch_under: largest difference {largest}, mean {mean:.3}, above 0, 2, 4, 8: {above:?}"
    );
    assert!(
        largest <= DECORATIONS_TOLERANCE,
        "largest difference {largest}"
    );
    Ok(())
}

/// The largest difference of a channel between the app's projectiles in
/// flight and the oracle's: the sampled gun and effect layers over the
/// sky measured 3 on each fire, plasma and laser scene.
const PROJECTILES_TOLERANCE: u8 = 3;

/// Each fire map played with the input of
/// `tools/oracle/screens/fire_shots.json` (the pointer to the right of the
/// player at dispatch 40, the left button held from dispatch 50): the
/// player, its gun, the projectiles in flight and the full HUD
/// (weapon bar, grenades, top-right buttons and crosshair at (700,270))
/// at dispatch 61 match the oracle's screenshots
/// (`target/screens-input/<folder>`) outside [`CHAT_LINE_AREA`], within
/// [`PROJECTILES_TOLERANCE`]. Ignored: it needs the local screenshots.
#[test]
#[ignore = "needs the oracle's screenshots under target/"]
fn the_projectiles_in_flight_match_the_oracle_screenshots() -> Result<(), String> {
    let mut failed = Vec::new();
    for (map, folder) in [
        ("fire", "screens-input/fire_shots"),
        ("fire_rl", "screens-input/rl_shots"),
        ("fire_plasma", "screens-input/plasma_shots"),
        ("fire_shotgun", "screens-input/shotgun_shots"),
        ("fire_gl", "screens-input/gl_shots"),
    ] {
        let (app, original) = stage_and_screenshot(map, folder, Frames::Recorded)?;
        let (largest, mean, above) = difference_outside(&app, &original, &CHAT_LINE_AREA);
        eprintln!(
            "{map}: largest difference {largest}, mean {mean:.3}, above 0, 2, 4, 8: {above:?}"
        );
        if largest > PROJECTILES_TOLERANCE {
            failed.push(format!("{map} {largest}"));
        }
    }
    assert!(failed.is_empty(), "largest differences {failed:?}");
    Ok(())
}

/// The guns lying on the floor of the ground guns map (`gun_rifle`,
/// `gun_shotgun`, `gun_rl` and `gun_plasmagun` at upgrades 0 to 3, left
/// and right of the player) and the full HUD match the oracle's
/// screenshot (`target/screens-input/ground_guns`) outside
/// [`CHAT_LINE_AREA`], within [`PROJECTILES_TOLERANCE`]. Ignored: it
/// needs the local screenshot.
#[test]
#[ignore = "needs the oracle's screenshot under target/"]
fn the_guns_on_the_ground_match_the_oracle_screenshot() -> Result<(), String> {
    let (app, original) =
        stage_and_screenshot("ground_guns", "screens-input/ground_guns", Frames::Recorded)?;
    let (largest, mean, above) = difference_outside(&app, &original, &CHAT_LINE_AREA);
    eprintln!(
        "ground guns: largest difference {largest}, mean {mean:.3}, above 0, 2, 4, 8: {above:?}"
    );
    assert!(
        largest <= PROJECTILES_TOLERANCE,
        "largest difference {largest}"
    );
    Ok(())
}

/// The HUD's health, vehicle and energy boxes while the player sits in a
/// vehicle, 296 by 20 each.
const VEHICLE_HUD_BOXES: [Area; 3] = [(0, 100, 296, 120), (0, 120, 296, 140), (297, 100, 593, 120)];

/// The HUD's boxes with the vehicle's bar, at full opacity on the
/// `quicksave_vehicle` map (`target/screens-input/vehicle`) and faded to 0.4
/// by case 329 on the `hud_fade` map (`target/screens-input/hud_fade`),
/// match the oracle's screenshots within [`LABELS_TOLERANCE`]. Ignored:
/// it needs the local screenshots.
#[test]
#[ignore = "needs the oracle's screenshots under target/"]
fn the_vehicle_bar_and_the_faded_hud_match_the_oracle_screenshots() -> Result<(), String> {
    let mut failed = Vec::new();
    for (map, folder) in [
        ("quicksave_vehicle", "screens-input/vehicle"),
        ("hud_fade", "screens-input/hud_fade"),
    ] {
        let (app, original) = stage_and_screenshot(map, folder, Frames::Recorded)?;
        let (largest, mean, above) = difference_inside(&app, &original, &VEHICLE_HUD_BOXES);
        eprintln!(
            "{map} hud: largest difference {largest}, mean {mean:.3}, above 0, 2, 4, 8: {above:?}"
        );
        if largest > LABELS_TOLERANCE {
            failed.push(format!("{map} {largest}"));
        }
    }
    assert!(failed.is_empty(), "largest differences {failed:?}");
    Ok(())
}

/// The plasma explosion (`plasma_explosion`, `fire_shots.json`: plasma
/// bolt hitting the wall at x 160, drawn through `ColorTransform(2,2,2)`
/// and `saturate(0.5)hue-rotate(-178deg)`) and the sniper rifle's laser
/// ray and status lamp (`gun_laser`, `aim_right.json`: held `gun_sniper`
/// aiming at an enemy with its ray trimmed to it and its lamp blinking,
/// and a second `gun_sniper` on the floor with its ray hidden and lamp
/// off) match the oracle's screenshots
/// (`target/screens-input/plasma_explosion` and `gun_laser`) outside
/// what the stage does not draw yet, within [`PROJECTILES_TOLERANCE`].
/// Ignored: it needs the local screenshots.
#[test]
#[ignore = "needs the oracle's screenshots under target/"]
fn the_plasma_explosion_and_gun_laser_match_the_oracle_screenshots() -> Result<(), String> {
    let mut failed = Vec::new();
    for (map, folder) in [
        ("plasma_explosion", "screens-input/plasma_explosion"),
        ("gun_laser", "screens-input/gun_laser"),
    ] {
        let (app, original) = stage_and_screenshot(map, folder, Frames::Recorded)?;
        let (largest, mean, above) = difference_outside(&app, &original, &CHAT_LINE_AREA);
        eprintln!(
            "{map}: largest difference {largest}, mean {mean:.3}, above 0, 2, 4, 8: {above:?}"
        );
        if largest > PROJECTILES_TOLERANCE {
            failed.push(format!("{map} {largest}"));
        }
    }
    assert!(failed.is_empty(), "largest differences {failed:?}");
    Ok(())
}

/// The overlay flash changes the whole scene after composition. With
/// the matched JPEG decoder, the flashed scene measured 4.
const FLASH_TOLERANCE: u8 = 4;

/// With `violence` off in the save (`plays: 1`, `violence: false`), hits
/// on the enemy of `violence_off` (`fire_shots.json`) spawn `altblood`
/// crosses instead of blood and flash `whitness` (`Blending::Overlay`)
/// over the stage; the screenshot (`target/screens-input/violence_off`,
/// captured with `PB2_VIOLENCE=0`) matches the oracle outside what the
/// stage does not draw yet within [`FLASH_TOLERANCE`], and the
/// crosses over the black wall within 1. Ignored: it needs the local
/// screenshot.
#[test]
#[ignore = "needs the oracle's screenshot under target/"]
fn the_violence_off_cross_matches_the_oracle_screenshot() -> Result<(), String> {
    use pb2_game::page::settings::SaveValue;
    let mut save = SaveData::new();
    save.insert(String::from("plays"), SaveValue::Number(1.0));
    save.insert(String::from("violence"), SaveValue::Boolean(false));
    let (app, original) = stage_and_screenshot_with_save(
        "test/violence_off.xml",
        "screens-input/violence_off",
        Frames::Recorded,
        save,
    )?;
    let (largest, mean, above) = difference_outside(&app, &original, &CHAT_LINE_AREA);
    eprintln!(
        "violence_off: largest difference {largest}, mean {mean:.3}, above 0, 2, 4, 8: {above:?}"
    );
    assert!(largest <= FLASH_TOLERANCE, "largest difference {largest}");
    let (cross_largest, _, _) = difference_inside(&app, &original, &[(485, 240, 512, 320)]);
    eprintln!("violence_off cross on black wall: largest difference {cross_largest}");
    assert!(
        cross_largest <= HUD_TOLERANCE,
        "cross difference {cross_largest}"
    );
    Ok(())
}

/// Largest difference allowed on the world clips screenshots (barrels,
/// flares, switches, vehicles, water and moving door surface links):
/// the layered water blends measured 4 and the other views 3 after
/// matching the JPEG transform and rotation snapping.
const WORLD_CLIPS_TOLERANCE: u8 = 4;

/// Barrels (orange, blue, red, damaged and broken with halves and
/// debris), region switches (plain, red, blue), lens flares (plain and
/// tinted), acid/plain/recolored water, moving door surface links,
/// all eight vehicle kinds (`veh_jeep`, `veh_walker`, `veh_capsule`,
/// `veh_crate`, `veh_drone`, `veh_rope`, `veh_hh`, `veh_corvette`)
/// and the full HUD (bars, weapon bar, grenades, top-right buttons,
/// crosshair and vehicle tooltip) match the oracle's screenshots
/// (`target/screens-input/world_clips`, `vehicles_view`,
/// `water_custom` and `vehicle`) outside [`CHAT_LINE_AREA`], within
/// [`WORLD_CLIPS_TOLERANCE`]. Ignored: it needs the local screenshots.
#[test]
#[ignore = "needs the oracle's screenshots under target/"]
fn the_world_clips_match_the_oracle_screenshots() -> Result<(), String> {
    let mut failed = Vec::new();
    for (map, folder) in [
        ("world_clips", "screens-input/world_clips"),
        ("vehicles_view", "screens-input/vehicles_view"),
        ("water_custom", "screens-input/water_custom"),
        ("quicksave_vehicle", "screens-input/vehicle"),
    ] {
        let (app, original) = stage_and_screenshot(map, folder, Frames::Recorded)?;
        let (largest, mean, above) = difference_outside(&app, &original, &CHAT_LINE_AREA);
        eprintln!(
            "{map}: largest difference {largest}, mean {mean:.3}, above 0, 2, 4, 8: {above:?}"
        );
        if largest > WORLD_CLIPS_TOLERANCE {
            failed.push(format!("{map} {largest}"));
        }
    }
    assert!(failed.is_empty(), "largest differences {failed:?}");
    Ok(())
}

/// Snow drifts and 300 falling snow flakes, moving doors (visible and
/// hidden), pusher, water, barrels and full HUD match the oracle's
/// screenshot (`target/screens-input/effects_view`) outside
/// [`CHAT_LINE_AREA`] within [`WORLD_CLIPS_TOLERANCE`], and inside
/// [`CHAT_LINE_AREA`] within [`CHAT_LINE_TOLERANCE`]. Ignored: it needs
/// the local screenshot.
#[test]
#[ignore = "needs the oracle's screenshot under target/"]
fn the_effects_and_snow_match_the_oracle_screenshot() -> Result<(), String> {
    let (app, original) = stage_and_screenshot(
        "effects_view",
        "screens-input/effects_view",
        Frames::Recorded,
    )?;
    let (largest, mean, above) = difference_outside(&app, &original, &CHAT_LINE_AREA);
    eprintln!(
        "effects_view: largest difference {largest}, mean {mean:.3}, above 0, 2, 4, 8: {above:?}"
    );
    assert!(
        largest <= WORLD_CLIPS_TOLERANCE,
        "largest difference {largest}"
    );
    let (chat_largest, chat_mean, chat_above) = difference_inside(&app, &original, &CHAT_LINE_AREA);
    eprintln!(
        "effects_view chat: largest difference {chat_largest}, mean {chat_mean:.3}, above 0, 2, 4, 8: {chat_above:?}"
    );
    assert!(
        chat_largest <= CHAT_LINE_TOLERANCE,
        "chat largest difference {chat_largest}"
    );
    Ok(())
}

/// `SpawnText` bubbles (colored, plain and dead-dimmed), the hint bar
/// and the open chat input box (`Say: hello`) match the oracle's
/// screenshot (`target/screens-input/hud_overlays`). Ignored: it needs
/// the local screenshot.
#[test]
#[ignore = "needs the oracle's screenshot under target/"]
fn the_spawn_text_hint_and_chat_input_match_the_oracle_screenshot() -> Result<(), String> {
    let (app, original) = stage_and_screenshot(
        "hud_overlays",
        "screens-input/hud_overlays",
        Frames::Recorded,
    )?;
    let chat_and_input: [Area; 2] = [CHAT_LINE_AREA[0], (12, 468, 520, 493)];
    let (largest, mean, above) = difference_outside(&app, &original, &chat_and_input);
    eprintln!(
        "hud_overlays: largest difference {largest}, mean {mean:.3}, above 0, 2, 4, 8: {above:?}"
    );
    let (chat_largest, chat_mean, chat_above) = difference_inside(&app, &original, &chat_and_input);
    eprintln!(
        "hud_overlays chat/input: largest difference {chat_largest}, mean {chat_mean:.3}, above 0, 2, 4, 8: {chat_above:?}"
    );
    assert!(
        largest <= WORLD_CLIPS_TOLERANCE,
        "largest difference {largest}"
    );
    assert!(
        chat_largest <= CHAT_LINE_TOLERANCE,
        "chat/input largest difference {chat_largest}"
    );
    Ok(())
}

/// The pause overlay (`Game Paused`, opened with P on `floor`) matches
/// the oracle's screenshot (`target/screens-input/pause`). Ignored: it
/// needs the local screenshot.
#[test]
#[ignore = "needs the oracle's screenshot under target/"]
fn the_pause_panel_matches_the_oracle_screenshot() -> Result<(), String> {
    let (app, original) = stage_and_screenshot("floor", "screens-input/pause", Frames::Recorded)?;
    let (largest, mean, above) = difference_outside(&app, &original, &CHAT_LINE_AREA);
    eprintln!("pause: largest difference {largest}, mean {mean:.3}, above 0, 2, 4, 8: {above:?}");
    let (chat_largest, _, _) = difference_inside(&app, &original, &CHAT_LINE_AREA);
    eprintln!("pause chat: largest difference {chat_largest}");
    assert!(
        largest <= WORLD_CLIPS_TOLERANCE,
        "largest difference {largest}"
    );
    assert!(
        chat_largest <= CHAT_LINE_TOLERANCE,
        "chat largest difference {chat_largest}"
    );
    Ok(())
}

/// The screen damage edges (`pb0`..`pb3`, triggered by acid water on
/// `damage_edges`) match the oracle's screenshot
/// (`target/screens/damage_edges`). Ignored: it needs the local
/// screenshot.
#[test]
#[ignore = "needs the oracle's screenshot under target/"]
fn the_screen_damage_edges_match_the_oracle_screenshot() -> Result<(), String> {
    let (app, original) =
        stage_and_screenshot("damage_edges", "screens/damage_edges", Frames::Recorded)?;
    let (largest, mean, above) = difference_outside(&app, &original, &CHAT_LINE_AREA);
    eprintln!(
        "damage_edges: largest difference {largest}, mean {mean:.3}, above 0, 2, 4, 8: {above:?}"
    );
    assert!(largest <= LIGHTS_TOLERANCE, "largest difference {largest}");
    Ok(())
}

/// Custom-image decorations (PNG and case-232 tinted rotated JPEG)
/// fetched through a local loopback HTTP route match the oracle's
/// screenshot (`target/screens/custom_decor`). Ignored: it needs the
/// local screenshot.
#[test]
#[ignore = "needs the oracle's screenshot under target/"]
fn the_custom_decor_from_local_route_matches_the_oracle_screenshot() -> Result<(), String> {
    let (app, original) = stage_and_screenshot_with_custom_images(
        "test/custom_decor.xml",
        "screens/custom_decor",
        Frames::Recorded,
        SaveData::new(),
        &[
            (90001, "images/logo.png"),
            (90002, "images/panel3_tile.jpg"),
        ],
    )?;
    let (largest, mean, above) = difference_outside(&app, &original, &CHAT_LINE_AREA);
    eprintln!(
        "custom_decor: largest difference {largest}, mean {mean:.3}, above 0, 2, 4, 8: {above:?}"
    );
    assert!(
        largest <= WORLD_CLIPS_TOLERANCE,
        "largest difference {largest}"
    );
    Ok(())
}

/// Window rectangle covering the 6.25x-upscaled far custom background on
/// `custom_bg` (`128x128` JPEG upscaled to cover 800x400, where tiny-skia
/// bilinear differs from Skia's bicubic filter by up to 13 on sharp edges).
const FAR_CUSTOM_BG_EXCLUDED: [(u32, u32, u32, u32); 2] = [CHAT_LINE_AREA[0], (600, 100, 740, 215)];

/// Bilinear vs Skia bicubic tolerance on the 6.25x-upscaled far JPEG tile.
const FAR_UPSCALE_TOLERANCE: u8 = 14;

/// Custom-image backgrounds (shared untinted PNG, shared `#ff8040`
/// tinted JPEG, foreground PNG, and far `#80c0ff` tinted JPEG) fetched
/// through a local loopback HTTP route match the oracle's screenshot
/// (`target/screens/custom_bg`). Ignored: it needs the local screenshot.
#[test]
#[ignore = "needs the oracle's screenshot under target/"]
fn the_custom_backgrounds_from_local_route_match_the_oracle_screenshot() -> Result<(), String> {
    let (app, original) = stage_and_screenshot_with_custom_images(
        "test/custom_bg.xml",
        "screens/custom_bg",
        Frames::Recorded,
        SaveData::new(),
        &[
            (90001, "images/logo.png"),
            (90002, "images/panel3_tile.jpg"),
        ],
    )?;
    let (largest, mean, above) = difference_outside(&app, &original, &FAR_CUSTOM_BG_EXCLUDED);
    let (far_largest, far_mean, far_above) =
        difference_inside(&app, &original, &[(600, 100, 740, 215)]);
    eprintln!(
        "custom_bg: largest difference {largest}, mean {mean:.3}, above 0, 2, 4, 8: {above:?}"
    );
    eprintln!(
        "custom_bg far: largest difference {far_largest}, mean {far_mean:.3}, above 0, 2, 4, 8: {far_above:?}"
    );
    assert!(
        largest <= WORLD_CLIPS_TOLERANCE,
        "largest difference {largest}"
    );
    assert!(
        far_largest <= FAR_UPSCALE_TOLERANCE,
        "far largest difference {far_largest}"
    );
    Ok(())
}

/// The sticker picker overlay (`Alt` held on `floor`) matches the
/// oracle's screenshot (`target/screens-input/sticker_picker`). Ignored:
/// it needs the local screenshot.
#[test]
#[ignore = "needs the oracle's screenshot under target/"]
fn the_sticker_picker_matches_the_oracle_screenshot() -> Result<(), String> {
    let (app, original) =
        stage_and_screenshot("floor", "screens-input/sticker_picker", Frames::Recorded)?;
    let (largest, mean, above) = difference_outside(&app, &original, &CHAT_LINE_AREA);
    eprintln!(
        "sticker_picker: largest difference {largest}, mean {mean:.3}, above 0, 2, 4, 8: {above:?}"
    );
    assert!(
        largest <= WORLD_CLIPS_TOLERANCE,
        "largest difference {largest}"
    );
    Ok(())
}

/// Draw a multiplayer overlay state on `floor` and load the oracle's
/// screenshot (`target/screens-mp/<name>.png`) and JSON dump
/// (`target/screens-mp/<name>.json`).
fn draw_mp_panel_against_oracle(
    name: &str,
    configure: impl FnOnce(
        &mut Page,
        &mut crate::desktop::game::display::hud::HudLook,
        &serde_json::Value,
    ),
) -> Result<(tiny_skia::Pixmap, tiny_skia::Pixmap), String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/screens-mp");
    let original = tiny_skia::Pixmap::load_png(root.join(format!("{name}.png")))
        .map_err(|error| error.to_string())?;
    let dump_text = std::fs::read_to_string(root.join(format!("{name}.json")))
        .map_err(|error| error.to_string())?;
    let dump: serde_json::Value =
        serde_json::from_str(&dump_text).map_err(|error| error.to_string())?;
    let now = dump
        .get("now")
        .and_then(serde_json::Value::as_f64)
        .unwrap_or(START);
    let assets_root = crate::desktop::settings::default_assets();
    let mut assets = crate::desktop::media::Assets::load(&assets_root)?;
    let time = Cell::new(now);
    let mut host = Host::new(|| time.get(), Draws::from_seed(SEED.0, SEED.1));
    let mut page = crate::desktop::game::start::load_named(
        map("test/floor.xml")?,
        (SaveData::new(), ORACLE_NICKNAME),
        (
            f64::from(SCREENSHOT_WINDOW.0),
            f64::from(SCREENSHOT_WINDOW.1),
        ),
        &mut host,
    )
    .map_err(|stop| stop.to_string())?;
    page.game.state.mp_mode = true;
    page.game.state.darkness_visible = true;
    page.game.state.darkness_alpha = 1.0;
    configure(&mut page, &mut host.hud, &dump);
    let mut frame =
        tiny_skia::Pixmap::new(SCREENSHOT_WINDOW.0, SCREENSHOT_WINDOW.1).ok_or("no frame")?;
    frame.fill(tiny_skia::Color::BLACK);
    let camera = (
        dump.pointer("/game/x")
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(0.0),
        dump.pointer("/game/y")
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(0.0),
    );
    let view = crate::desktop::game::display::stage::StageView {
        game: &page.game,
        camera,
        sky: &host.sky,
        backgrounds: &host.backgrounds,
        lights: &host.lights,
        decors: &host.decors,
        characters: &host.characters,
        hud: &host.hud,
        time: now,
        moment: now,
    };
    let _ = assets.stage.draw(
        &mut frame,
        tiny_skia::Transform::from_translate(0.0, SCREENSHOT_WINDOW.2),
        &view,
    );
    frame
        .save_png(root.join(format!("app-{name}.png")))
        .map_err(|error| error.to_string())?;
    Ok((frame, original))
}

/// The multiplayer scoreboard (`Tab` in `target/screens-mp/scoreboard.png`)
/// matches the oracle's screenshot across the entire 580x270 scoreboard
/// panel (`(110, 171)` to `(690, 441)`). Ignored: needs local MP capture.
#[test]
#[ignore = "needs the oracle's screenshot under target/"]
fn the_scoreboard_matches_the_oracle_screenshot() -> Result<(), String> {
    let (app, original) = draw_mp_panel_against_oracle("scoreboard", |page, hud, dump| {
        let state = &mut page.game.state;
        state.frame_close.panel_shown = true;
        state.main_timeline.mp_logs_shown = Some(false);
        state.lag_panel_shown = false;
        state.main_timeline.level_start.time_played_multi = dump
            .get("now")
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(START);
        state.game_mode = 1.0;
        state.mp_allow_leaderboard_details = true;
        state.mp_myid = 0.0;
        state.mp_spectator = false;
        state.slots_total = 17.0;
        let mut details = pb2_game::multiplayer::MatchDetails::default();
        details.fields.push((
            String::from("players_max"),
            pb2_game::map_load::first_pass::skin_properties::SkinValue::Number(1.0),
        ));
        details.fields.push((
            String::from("match_owner_login"),
            pb2_game::map_load::first_pass::skin_properties::SkinValue::Text(String::from(
                "Observer",
            )),
        ));
        state.multiplayer.match_details = Some(details);
        if let Some(player) = page.game.world.mens.first_mut() {
            player.io = true;
            player.isplayer = true;
            player.ping = 182.0;
        }
        if let Some(record) = page.game.level.characters.first_mut() {
            record.nickname = String::from("Observer");
            record.kills = 0.0;
            record.deaths = 0.0;
        }
        hud.mp_panels.footer_meta = [
            String::from("Game by Observer"),
            String::from("floor"),
            String::from("USA, Arizona"),
        ];
        if let Some(rows) = dump
            .pointer("/scoreboard/rows")
            .and_then(serde_json::Value::as_array)
        {
            hud.mp_panels.row_alphas = rows
                .iter()
                .map(|row| {
                    row.get("alpha")
                        .and_then(serde_json::Value::as_f64)
                        .unwrap_or(1.0)
                })
                .collect();
        }
    })?;
    let panel_area = [(110, 171, 690, 441)];
    let (largest, mean, above) = difference_inside(&app, &original, &panel_area);
    eprintln!(
        "scoreboard: largest difference {largest}, mean {mean:.3}, above 0, 2, 4, 8: {above:?}"
    );
    assert!(largest <= 10, "largest difference {largest}");
    assert!(mean <= 0.1, "mean difference {mean:.3}");
    Ok(())
}

/// The multiplayer action logs panel (`View logs` in
/// `target/screens-mp/logs.png`) matches the oracle's screenshot across
/// the panel's opaque/semi-transparent UI. Ignored: needs local MP capture.
#[test]
#[ignore = "needs the oracle's screenshot under target/"]
fn the_mp_logs_panel_matches_the_oracle_screenshot() -> Result<(), String> {
    let (app, original) = draw_mp_panel_against_oracle("logs", |page, hud, dump| {
        let state = &mut page.game.state;
        state.darkness_visible = false;
        state.darkness_alpha = 0.0;
        state.frame_close.panel_shown = false;
        state.main_timeline.mp_logs_shown = Some(true);
        state.lag_panel_shown = false;
        let title = dump
            .pointer("/logs/title")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default();
        let timestamp = title
            .strip_prefix("Multiplayer action logs ( ")
            .and_then(|rest| rest.strip_suffix(" )"))
            .unwrap_or(title);
        hud.mp_panels.logs_timestamp = String::from(timestamp);
        if let Some(lines) = dump
            .pointer("/logs/lines")
            .and_then(serde_json::Value::as_array)
        {
            let mut parsed = Vec::with_capacity(lines.len());
            for index in 0..lines.len() {
                let Some(entry) = lines.get(index) else {
                    continue;
                };
                let text = entry
                    .get("text")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or_default();
                let color_str = entry
                    .get("color")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("#ffffff");
                let color = crate::desktop::game::display::text::field::hex_color(color_str)
                    .unwrap_or([0xFF, 0xFF, 0xFF, 0xFF]);
                let current_y = entry
                    .get("y")
                    .and_then(serde_json::Value::as_f64)
                    .unwrap_or(0.0);
                let next_y = lines
                    .get(index + 1)
                    .and_then(|next| next.get("y"))
                    .and_then(serde_json::Value::as_f64);
                let advance = next_y.map_or(10.0, |next| (next - current_y).max(8.0));
                parsed.push(
                    crate::desktop::game::display::mp_panels::LogLine::with_advance(
                        String::from(text),
                        color,
                        advance,
                    ),
                );
            }
            hud.mp_panels.log_lines = parsed;
        }
    })?;
    let panel_area = [(10, 140, 790, 460)];
    let (largest, mean, above) = difference_inside(&app, &original, &panel_area);
    eprintln!("mp_logs: largest difference {largest}, mean {mean:.3}, above 0, 2, 4, 8: {above:?}");
    assert!(largest <= 32, "largest difference {largest}");
    Ok(())
}

/// The multiplayer lag panel (`Connection Problem: Your ping is 0 ms` in
/// `target/screens-mp/lag.png`) matches the oracle's screenshot across
/// `(297, 100)` to `(593, 120)`. Ignored: needs local MP capture.
#[test]
#[ignore = "needs the oracle's screenshot under target/"]
fn the_lag_panel_matches_the_oracle_screenshot() -> Result<(), String> {
    let (app, original) = draw_mp_panel_against_oracle("lag", |page, hud, dump| {
        let state = &mut page.game.state;
        state.darkness_visible = false;
        state.darkness_alpha = 0.0;
        state.frame_close.panel_shown = false;
        state.main_timeline.mp_logs_shown = Some(false);
        state.hud.energy_visible = false;
        state.track_mp_logs = 1.0;
        state.lag_panel_shown = true;
        let text = dump
            .pointer("/lag/text")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default();
        hud.set_lag_text(String::from(text));
    })?;
    let lag_area = [(297, 100, 593, 120)];
    let (largest, mean, above) = difference_inside(&app, &original, &lag_area);
    eprintln!(
        "lag_panel: largest difference {largest}, mean {mean:.3}, above 0, 2, 4, 8: {above:?}"
    );
    assert!(
        largest <= WORLD_CLIPS_TOLERANCE,
        "largest difference {largest}"
    );
    Ok(())
}

/// Interactive desktop flow: starting in menus enters `NamePrompt`, submits
/// a nickname to enter Menu, navigates Menu -> Campaign -> Difficulty ->
/// Loading -> Gaming (`c0a.map`) via real click/key handlers and timers.
#[test]
fn a_player_can_start_campaign_level_from_the_main_menu() -> Result<(), String> {
    use pb2_game::main_timeline::FrameLabel;
    let time = Cell::new(START);
    let mut host = Host::new(|| time.get(), Draws::from_seed(SEED.0, SEED.1));
    let mut page = crate::desktop::game::start::load_menus(SaveData::new(), WINDOW, &mut host)
        .map_err(|stop| stop.to_string())?;
    assert_eq!(
        FrameLabel::from_frame(page.game.state.main_timeline_frame),
        Some(FrameLabel::NamePrompt)
    );
    for ch in "Observer".chars() {
        let _ = crate::desktop::game::display::screens::handle_key(
            &mut page,
            &mut host,
            65,
            &ch.to_string(),
        );
    }
    let _ = crate::desktop::game::display::screens::handle_key(&mut page, &mut host, 13, "");
    time.set(time.get() + STEP);
    page.run_page_timeouts(time.get(), &mut host)
        .map_err(|_| String::from("name prompt timeout"))?;
    assert_eq!(
        FrameLabel::from_frame(page.game.state.main_timeline_frame),
        Some(FrameLabel::Menu)
    );
    let empty_texts = std::collections::BTreeMap::new();
    let campaign_pos =
        crate::desktop::game::display::screens::menu::project_panel_point(50.0, 10.0)
            .ok_or("project campaign button")?;
    assert!(crate::desktop::game::display::screens::handle_click(
        &mut page,
        &mut host,
        &empty_texts,
        campaign_pos,
    ));
    assert_eq!(
        FrameLabel::from_frame(page.game.state.main_timeline_frame),
        Some(FrameLabel::Campaign)
    );
    assert!(crate::desktop::game::display::screens::handle_click(
        &mut page,
        &mut host,
        &empty_texts,
        (42.0, 87.0),
    ));
    assert_eq!(
        FrameLabel::from_frame(page.game.state.main_timeline_frame),
        Some(FrameLabel::Difficulty)
    );
    assert!(crate::desktop::game::display::screens::handle_click(
        &mut page,
        &mut host,
        &empty_texts,
        (400.0, 220.0),
    ));
    assert_eq!(
        FrameLabel::from_frame(page.game.state.main_timeline_frame),
        Some(FrameLabel::Loading)
    );
    time.set(time.get() + STEP);
    page.run_page_timeouts(time.get(), &mut host)
        .map_err(|_| String::from("loading timeout"))?;
    assert_eq!(
        FrameLabel::from_frame(page.game.state.main_timeline_frame),
        Some(FrameLabel::Gaming)
    );
    assert_eq!(page.game.state.map_id, "c0a");
    Ok(())
}

/// Render a menu screen into an `800 x 600` letterboxed frame (stage at
/// `y = 100..500`, matching the oracle browser viewport) and compare with
/// `target/screens-menus/<name>/original.png`.
fn compare_menu_screen(
    assets: &mut crate::desktop::media::Assets,
    name: &str,
    label: pb2_game::main_timeline::FrameLabel,
    setup: impl FnOnce(
        &mut pb2_game::page::Page,
        &mut crate::desktop::game::display::screens::MenuScreenState,
        &serde_json::Value,
    ) -> (f64, f64),
) -> Result<(u8, f64, [u64; 4]), String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/screens-menus")
        .join(name);
    let original = crate::desktop::media::decode_image(&dir.join("original.png"))?;
    let state_json: serde_json::Value = std::fs::read_to_string(dir.join("state.json"))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or(serde_json::Value::Null);
    let time = Cell::new(START);
    let mut host = Host::new(|| time.get(), Draws::from_seed(SEED.0, SEED.1));
    let mut page =
        crate::desktop::game::start::load_menus(SaveData::new(), (800.0, 600.0), &mut host)
            .map_err(|stop| stop.to_string())?;
    page.game.state.main_timeline.load_input.nickname = String::from("Observer");
    page.game
        .change_frame(label, &mut host)
        .map_err(|_| format!("change_frame({name}) failed"))?;
    let cursor = setup(&mut page, &mut host.menu_screen, &state_json);
    let mut frame = tiny_skia::Pixmap::new(800, 600).ok_or("no frame")?;
    frame.fill(tiny_skia::Color::BLACK);
    let stage_transform = tiny_skia::Transform::from_translate(0.0, 100.0);
    assets.stage.draw_screen(
        &mut frame,
        stage_transform,
        &page.game,
        &page.settings,
        &host.menu_screen,
        cursor,
        START,
    );
    let stage_area = [(0, 100, 800, 500)];
    let mut worst = (0_u8, 0_u32, 0_u32, [0_u8; 3], [0_u8; 3]);
    let mut bbox = (800_u32, 400_u32, 0_u32, 0_u32);
    for py in 100..500_u32 {
        for px in 0..800_u32 {
            let idx = usize::try_from(py * 800 + px).unwrap_or(0);
            let left = frame
                .pixels()
                .get(idx)
                .copied()
                .unwrap_or(tiny_skia::PremultipliedColorU8::TRANSPARENT);
            let right = original
                .pixels()
                .get(idx)
                .copied()
                .unwrap_or(tiny_skia::PremultipliedColorU8::TRANSPARENT);
            let delta = left
                .red()
                .abs_diff(right.red())
                .max(left.green().abs_diff(right.green()))
                .max(left.blue().abs_diff(right.blue()));
            if delta > worst.0 {
                worst = (
                    delta,
                    px,
                    py - 100,
                    [left.red(), left.green(), left.blue()],
                    [right.red(), right.green(), right.blue()],
                );
            }
            if delta > 8 {
                bbox.0 = bbox.0.min(px);
                bbox.1 = bbox.1.min(py - 100);
                bbox.2 = bbox.2.max(px);
                bbox.3 = bbox.3.max(py - 100);
            }
        }
    }
    eprintln!(
        "  {name} worst ({}, {}): delta {} app={:?} orig={:?}, >8 bbox ({}..={}, {}..={})",
        worst.1, worst.2, worst.0, worst.3, worst.4, bbox.0, bbox.2, bbox.1, bbox.3
    );
    Ok(difference_inside(&frame, &original, &stage_area))
}

/// All ten menu screens (`menu`, `settings`, `difficulty`, `equipment`,
/// `campaign`, `achievements`, `custom_map`, `name_prompt`, `loading`,
/// `credits`) render and match their oracle screenshots under
/// `target/screens-menus/`. Ignored: needs local menu screenshots.
#[test]
#[ignore = "needs the oracle's screenshots under target/"]
fn the_ten_menu_screens_match_the_oracle_screenshots() -> Result<(), String> {
    use pb2_game::main_timeline::FrameLabel;
    let mut assets =
        crate::desktop::media::Assets::load(&crate::desktop::settings::default_assets())?;
    let screens: [(&str, FrameLabel, f64, f64); 10] = [
        ("menu", FrameLabel::Menu, 380.0, 2.5),
        ("settings", FrameLabel::Options, 380.0, 0.25),
        ("difficulty", FrameLabel::Difficulty, 380.0, 0.25),
        ("equipment", FrameLabel::Equipment, 380.0, 1.0),
        ("campaign", FrameLabel::Campaign, 380.0, 1.0),
        ("achievements", FrameLabel::Achievements, 380.0, 0.35),
        ("custom_map", FrameLabel::Custom, 380.0, 0.5),
        ("name_prompt", FrameLabel::NamePrompt, 380.0, 0.05),
        ("loading", FrameLabel::Loading, 380.0, 0.5),
        ("credits", FrameLabel::Credits, 184.0, 2.5),
    ];
    for (name, label, credits_y, max_mean) in screens {
        let (largest, mean, above) =
            compare_menu_screen(&mut assets, name, label, |page, screen, json| {
                if let Some(bg) = json.get("menuBg")
                    && let (Some(bx), Some(by)) = (
                        bg.get("x").and_then(serde_json::Value::as_f64),
                        bg.get("y").and_then(serde_json::Value::as_f64),
                    )
                {
                    screen.menu_bg_pos = (bx, by);
                }
                if label == FrameLabel::NamePrompt {
                    page.game.state.main_timeline.load_input.nickname.clear();
                    page.game.state.main_timeline.name_prompt_input = Some(String::new());
                }
                if label == FrameLabel::Credits {
                    screen.credits_scroll = credits_y;
                }
                match label {
                    FrameLabel::Loading => (400.0, 220.0),
                    _ => (1.0, 0.0),
                }
            })?;
        eprintln!(
            "menu_screen {name}: largest difference {largest}, mean {mean:.3}, above 0, 2, 4, 8: {above:?}"
        );
        assert!(
            mean <= max_mean,
            "menu_screen {name} mean difference {mean:.3} > {max_mean}"
        );
    }
    Ok(())
}
