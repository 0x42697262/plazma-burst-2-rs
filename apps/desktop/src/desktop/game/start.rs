//! Start a level as the page does ([`pb2_game::page::Page::start`]): the
//! page's declarations, the settings of the save, then the stage goes to
//! `gaming`, whose frame change runs the level start `StartGame` with its
//! call of `LoadMap`. Where the page stops, [`stop_of`] says where.
use crate::desktop::game::host::Host;
use crate::desktop::game::stop::Stop;
use pb2_game::contact::Events;
use pb2_game::frame::FrameInput;
use pb2_game::main_timeline::{FrameLabel, PageTimeoutCall};
use pb2_game::page::settings::SaveData;
use pb2_game::page::{Game, LevelStart, Page, PageHost, PageStop};

/// The name the player types in the name prompt (`nickname`, declared
/// `""`); the window has no name prompt.
const NICKNAME: &str = "Player";

/// Start the page on `map_text` with the save `save` in a window of
/// `window` (its inner width and height in page pixels), as a map the
/// player typed into the custom map screen: the window opens map files,
/// and the oracle plays its test maps and campaign levels that way too.
///
/// # Errors
/// [`Stop`] where the page's declarations run out of draws, or the level
/// start reaches code not translated yet, writes a value this crate
/// cannot hold, or throws.
pub(crate) fn load<Clock: FnMut() -> f64>(
    map_text: String,
    save: SaveData,
    window: (f64, f64),
    host: &mut Host<Clock>,
) -> Result<Page, Stop> {
    load_named(map_text, (save, NICKNAME), window, host)
}

/// Start the page in the menu flow (Name Prompt -> Main Menu -> Campaign ->
/// Difficulty -> Loading -> Gaming), with all local campaign maps preloaded.
///
/// # Errors
/// As [`load`].
pub(crate) fn load_menus<Clock: FnMut() -> f64>(
    save: SaveData,
    window: (f64, f64),
    host: &mut Host<Clock>,
) -> Result<Page, Stop> {
    Page::start_menus(save, window, campaign_maps(), host)
        .map_err(|stop| stop_of(stop, host, FrameInput::default()))
}

/// [`load`] with the name `nickname` typed in the name prompt.
///
/// # Errors
/// As [`load`].
pub(crate) fn load_named<Clock: FnMut() -> f64>(
    map_text: String,
    (save, nickname): (SaveData, &str),
    window: (f64, f64),
    host: &mut Host<Clock>,
) -> Result<Page, Stop> {
    let start = LevelStart {
        map_text,
        nickname: nickname.into(),
        save,
        window,
        cached_maps: campaign_maps(),
    };
    Page::start_custom_map(start, host).map_err(|stop| stop_of(stop, host, FrameInput::default()))
}

/// The campaign's levels in `maps/campaign`, which the page's script
/// holds by name (`c0a` to `c41a`, the texts `tools/fetch_campaign`
/// checks against the pinned build); a level whose file is missing is
/// left out.
fn campaign_maps() -> Vec<(String, String)> {
    let cwd_folder = std::path::Path::new(CAMPAIGN_FOLDER);
    let fallback = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../maps/campaign");
    let folder = if cwd_folder.is_dir() {
        cwd_folder
    } else {
        fallback.as_path()
    };
    (0..CAMPAIGN_LEVELS)
        .filter_map(|level| {
            let name = format!("c{level}a");
            let path = folder.join(format!("{name}.map"));
            std::fs::read_to_string(path).ok().map(|text| (name, text))
        })
        .collect()
}

/// The campaign's levels.
const CAMPAIGN_LEVELS: u32 = 42;

/// The folder of the campaign's levels, from the working directory.
const CAMPAIGN_FOLDER: &str = "maps/campaign";

/// Where the page stopped. `input` is the frame input of the tick, for a
/// stop in the frame handler.
pub(crate) fn stop_of<Clock: FnMut() -> f64>(
    stop: PageStop,
    host: &mut Host<Clock>,
    input: FrameInput,
) -> Stop {
    match stop {
        PageStop::Draws => Stop::Draws,
        PageStop::FrameChange(label, before) => locate(*before, label, &mut || host.date_now()),
        PageStop::Timeout(PageTimeoutCall::StartLevelAfterLoading, before) => {
            locate(*before, FrameLabel::Gaming, &mut || host.date_now())
        }
        PageStop::Timeout(
            PageTimeoutCall::ShrinkDarkness
            | PageTimeoutCall::LeaveFailedLevel
            | PageTimeoutCall::AwardLevelBadge
            | PageTimeoutCall::QuickSave
            | PageTimeoutCall::QuickLoad
            | PageTimeoutCall::SongFade(_)
            | PageTimeoutCall::ScreenshotReady
            | PageTimeoutCall::ForgetPlayerInfo(_)
            | PageTimeoutCall::NamePromptContinue,
            _,
        ) => Stop::Timeout,
        PageStop::TimerLists => Stop::TimerLists,
        PageStop::KeyHandler(code, events) => key_stop(&events, code),
        PageStop::MouseHandler => Stop::MouseHandler,
        PageStop::Frame(events) => {
            if let Some((case, line)) = pb2_game::trigger::stop_of(&events) {
                return Stop::Trigger(case, line);
            }
            match host.frame.take() {
                Some((before, reads)) => {
                    let (callee, site) = crate::desktop::game::tick::locate(*before, input, &reads);
                    Stop::Frame { callee, site }
                }
                None => Stop::FrameChange,
            }
        }
        PageStop::PageTask(site) => Stop::Frame {
            callee: "page callback",
            site,
        },
        PageStop::Render => Stop::Render,
    }
}

/// Where a key handler stopped: in a trigger it ran, or in the handler.
fn key_stop(events: &Events, code: u32) -> Stop {
    match pb2_game::trigger::stop_of(events) {
        Some((case, line)) => Stop::Trigger(case, line),
        None => Stop::KeyHandler(code),
    }
}

/// Where a frame change to `label` stopped: for `gaming`, the level
/// start's own error on a copy of the state from before.
fn locate(mut before: Game, label: FrameLabel, clock: &mut impl FnMut() -> f64) -> Stop {
    if label != FrameLabel::Gaming {
        return Stop::FrameChange;
    }
    before.state.main_timeline_frame = label.frame();
    let mut events = Events::default();
    match pb2_game::main_timeline::start_game::start_game(
        &mut before.state,
        &mut before.world,
        &mut before.level,
        &mut events,
        clock,
    ) {
        Ok(()) => Stop::FrameChange,
        Err(error) => Stop::Start(error),
    }
}

/// Click the mission failed screen's retry button, which the window does
/// not draw: a click anywhere on that screen.
///
/// # Errors
/// [`Stop::FrameChange`] where the retry returns `None`.
pub(crate) fn retry<Clock: FnMut() -> f64>(
    page: &mut Page,
    host: &mut Host<Clock>,
) -> Result<(), Stop> {
    let mut events = Events::default();
    host.supply(&mut page.game.state);
    let game = &mut page.game;
    pb2_game::main_timeline::screens::retry_mission(
        &mut game.state,
        &mut game.world,
        &mut game.level,
        &mut events,
        &mut || host.date_now(),
    )
    .ok_or(Stop::FrameChange)?;
    page.game.take_timeouts(host);
    Ok(())
}

/// Whether the stage shows the mission failed screen.
pub(crate) fn is_failed(page: &Page) -> bool {
    FrameLabel::from_frame(page.game.state.main_timeline_frame) == Some(FrameLabel::Main)
}
