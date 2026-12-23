//! The screens a level end reaches: the loading screen of a restart
//! (game/scripts/frame17.js), the mission failed screen
//! (game/scripts/screens/MissionFailed.js) and the credits
//! (game/scripts/screens/Credits.js). What they build is a screen event;
//! what they change in the game (the death screen, the sound volumes, the
//! cursor, the global `i`, the start of the next level) is translated.
use crate::atom::World;
use crate::contact::{Event, Events, State};
use crate::main_timeline::events::ScreenEvent;
use crate::main_timeline::{FrameLabel, PageTimeout, PageTimeoutCall};
use crate::map_load::level::Level;
use pb2_js_number::js_floor;

/// Milliseconds before the loading screen starts the level.
///
/// Original: literal in `StartLoadingScreen`, game/scripts/frame17.js:39–39
const LOADING_DELAY: f64 = 40.0;

/// Tips of the mission failed screen, the factor of `Math.random()`.
///
/// Original: literal in `$HI1еoI`, game/scripts/screens/MissionFailed.js:160–160
const TIPS: f64 = 20.0;

/// The cursor's frames for the labels `loading` and `gaming`, and the
/// first frame that shows its text and keeps its opacity.
///
/// Original: literals in `myCursor.gotoAndStop`, game/scripts/ui.js:506–526
const CURSOR_FRAMES: (f64, f64, f64) = (6.0, 7.0, 7.0);

/// The cursor's opacity and size after `gotoAndStop`.
///
/// Original: literals in `myCursor.gotoAndStop`, game/scripts/ui.js:522–527
const CURSOR_RESET: f64 = 1.0;

/// What `myCursor.gotoAndStop` is given: a frame number, or one of the two
/// labels it knows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CursorFrame {
    /// A number.
    Number(f64),
    /// `"loading"` (`$cНOНM`).
    Loading,
    /// `"gaming"` (`$0рHpT`).
    Gaming,
}

/// The loading screen of a restart: the death screen hides, the volumes
/// reset, the cursor shows its loading frame, and the level starts 40
/// milliseconds later. `clock` is `getTimer()`. `None` where
/// `update_gravitator_vol` returns `None`.
///
/// Original: `StartLoadingScreen`, game/scripts/frame17.js:2–46
pub fn start_loading_screen(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    events.push(Event::Screen(ScreenEvent::StageScaleShowAll));
    events.push(Event::Screen(ScreenEvent::StageAlignDefault));
    state.darkness_visible = false;
    state.darkness_alpha = 0.0;
    events.push(Event::Screen(ScreenEvent::HideLevelTitle));
    events.push(Event::Screen(ScreenEvent::RewindLevelTitle));
    reset_vol(state);
    crate::gravitator_sound::update_gravitator_vol(state, world, level, events, clock)?;
    events.push(Event::Screen(ScreenEvent::StageQualityHigh));
    events.push(Event::LastError(""));
    cursor_go_to_and_stop(state, events, CursorFrame::Loading);
    state.main_timeline.page_timeouts.push(PageTimeout {
        call: PageTimeoutCall::StartLevelAfterLoading,
        delay: LOADING_DELAY,
    });
    Some(())
}

/// The loading screen's timeout: the protected values are checked, the
/// stage goes to `gaming`, and they are stored again.
///
/// Original: anonymous function in `StartLoadingScreen`, game/scripts/frame17.js:31–39
///
/// `None` where the frame change to `gaming` does: where the level start
/// reaches code not translated yet (see
/// [`crate::main_timeline::start_game::start_game`]).
pub fn start_level_after_loading(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    crate::frame::var_change_prevent_start(state, world)?;
    crate::main_timeline::go_to_and_stop(state, world, level, events, FrameLabel::Gaming, clock)?;
    crate::frame::var_change_prevent_end(state, world, level, events)
}

/// `HUD.CreateMissionFailedScreen()`: the screen is built, then shown.
/// `None` where [`show_mission_failed`] returns `None`.
///
/// Original: `HUD.CreateMissionFailedScreen`, game/scripts/screens/MissionFailed.js:7–51
pub fn create_mission_failed_screen(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    events.push(Event::Screen(ScreenEvent::CreateMissionFailedScreen));
    show_mission_failed(state, world, level, events, clock)
}

/// The mission failed screen's start, the block's `$HI1еoI`: the death
/// screen hides, the volumes reset, the caption tells why, `LAST_ERROR`
/// clears and a random tip shows. `None` where `update_gravitator_vol`
/// returns `None` or no draw is left for `Math.random()`.
///
/// Original: `$HI1еoI`, game/scripts/screens/MissionFailed.js:59–332
pub fn show_mission_failed(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    state.darkness_visible = false;
    state.darkness_alpha = 0.0;
    events.push(Event::Screen(ScreenEvent::HideLevelTitle));
    events.push(Event::Screen(ScreenEvent::RewindLevelTitle));
    events.push(Event::Screen(ScreenEvent::StageScaleShowAll));
    events.push(Event::Screen(ScreenEvent::StageAlignDefault));
    reset_vol(state);
    crate::gravitator_sound::update_gravitator_vol(state, world, level, events, clock)?;
    events.push(Event::Screen(ScreenEvent::StageQualityHigh));
    events.push(Event::Screen(ScreenEvent::StageFocus));
    events.push(Event::Screen(ScreenEvent::MissionFailedCaption(
        state.force_custom_map,
    )));
    events.push(Event::LastError(""));
    events.push(Event::Screen(ScreenEvent::MissionFailedRetryButtons));
    state.loop_index = js_floor(state.random()? * TIPS);
    events.push(Event::Screen(ScreenEvent::MissionFailedTip(
        state.loop_index,
    )));
    events.push(Event::Screen(ScreenEvent::MissionFailedOtherButtons));
    Some(())
}

/// A click on the mission failed screen's retry button: the click sound,
/// the cursor plays its loading frame (`myCursor.gotoAndPlay`,
/// ui.js:530–534) and the stage goes to `loading`, whose frame change
/// starts the level again. `None` where the frame change does.
///
/// Original: anonymous function in `$HI1еoI`, game/scripts/screens/MissionFailed.js:89–96
pub fn retry_mission(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    events.push(Event::Screen(ScreenEvent::InfoActSound));
    cursor_go_to_and_stop(state, events, CursorFrame::Loading);
    state.crosshair.is_playing = true;
    crate::main_timeline::go_to_and_stop(state, world, level, events, FrameLabel::Loading, clock)
}

/// `HUD.CreateCreditsScreen()`: the credits are built, then the volumes
/// reset and the looping sounds are mixed. `None` where
/// `update_gravitator_vol` returns `None`.
///
/// Original: `HUD.CreateCreditsScreen`, game/scripts/screens/Credits.js:181–503
pub fn create_credits_screen(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    events.push(Event::Screen(ScreenEvent::CreateCreditsScreen));
    reset_vol(state);
    crate::gravitator_sound::update_gravitator_vol(state, world, level, events, clock)
}

/// The sound transforms take the volume settings, while sound is on.
///
/// Original: `$eНеlе`, game/scripts/frame2.js:43769–43777
/// Flash: `ResetVol`
pub fn reset_vol(state: &mut State) {
    if state.sound_mix.nonmute {
        state.sound_mix.master_volume = state.sound_mix.fx_volume;
        state.sound_mix.vol2_volume = state.sound_mix.music_volume;
        state.sound_mix.vol2_custom_volume = state.sound_mix.custom_music_volume;
    }
}

/// `myCursor.gotoAndStop(frame)`: the cursor and its clip take the frame
/// and stop, at full size, the text showing from the aiming frame on and
/// the clip opaque below it.
///
/// Original: `gotoAndStop`, game/scripts/ui.js:501–528
///
/// # Quirk
/// A label other than `loading` and `gaming` leaves `f` a string
/// (`else 8;`, ui.js:511); no caller passes one, so [`CursorFrame`] has no
/// such variant (a `dead_candidate`).
pub fn cursor_go_to_and_stop(state: &mut State, events: &mut Events, frame: CursorFrame) {
    let (loading_frame, gaming_frame, text_frame) = CURSOR_FRAMES;
    let number = match frame {
        CursorFrame::Number(value) => value,
        CursorFrame::Loading => loading_frame,
        CursorFrame::Gaming => gaming_frame,
    };
    state.crosshair.current_frame = number;
    state.crosshair.sprite.go_to_and_stop(number);
    state.crosshair.is_playing = false;
    state.crosshair.sprite.scale_x = CURSOR_RESET;
    state.crosshair.sprite.scale_y = CURSOR_RESET;
    events.push(Event::Screen(ScreenEvent::CursorTextVisible(
        number >= text_frame,
    )));
    if number < text_frame {
        state.crosshair.sprite.alpha = CURSOR_RESET;
    }
}
