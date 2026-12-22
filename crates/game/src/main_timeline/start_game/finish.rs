//! The part of `StartGame` from the map on (game/scripts/frame18.js:1109–1773):
//! the map loads, the clock starts, the panels show the level, the
//! level's listeners are added, and a map that did not load sends the
//! player back.
use crate::contact::{Event, Events, State};
use crate::main_timeline::events::ScreenEvent;
use crate::main_timeline::start_game::StartError;
use crate::main_timeline::{PageTimeout, PageTimeoutCall};

/// Milliseconds after which the darkness shrinks without screen fade
/// effects.
///
/// Original: literal in `StartGame`, game/scripts/frame18.js:1117–1117
const DARKNESS_DELAY: f64 = 100.0;

/// Milliseconds after which a level that did not load sends the player
/// back.
///
/// Original: literal in `StartGame`, game/scripts/frame18.js:1767–1767
const FAILED_LEVEL_DELAY: f64 = 0.0;

/// After the map: the clock of the last server answer, the darkness's
/// timeout and the hero list's offset.
///
/// # Errors
/// [`StartError::Untranslated`] in multiplayer, where the hero list is
/// built (frame18.js:1122–1237).
///
/// Original: block in `StartGame`, game/scripts/frame18.js:1110–1124
pub(crate) fn after_map(
    state: &mut State,
    clock: &mut dyn FnMut() -> f64,
) -> Result<(), StartError> {
    state.mp_ping1 = clock();
    if !state.hud.screen_fade_effects {
        state.main_timeline.page_timeouts.push(PageTimeout {
            call: PageTimeoutCall::ShrinkDarkness,
            delay: DARKNESS_DELAY,
        });
    }
    state.main_timeline.level_start.hero_list_frame_offset = 0.0;
    if state.mp_mode {
        return Err(StartError::Untranslated("frame18.js", 1124));
    }
    Ok(())
}

/// The darkness's timeout.
///
/// Original: anonymous function in `StartGame`, game/scripts/frame18.js:1113–1117
pub fn shrink_darkness(events: &mut Events) {
    events.push(Event::Screen(ScreenEvent::DarknessShrunk));
}

/// The camera follows the local player, who may spawn; the multiplayer
/// clock starts; the menu shows the map's name and the heal hint hides.
///
/// # Errors
/// [`StartError::Untranslated`] in multiplayer, where the hero panel's
/// texts are set (frame18.js:1247–1252).
///
/// Original: block in `StartGame`, game/scripts/frame18.js:1240–1260
pub(crate) fn show_level(
    state: &mut State,
    events: &mut Events,
    clock: &mut dyn FnMut() -> f64,
) -> Result<(), StartError> {
    state.death_cam = state.mp_myid;
    state.spawn = true;
    state.main_timeline.level_start.time_played_multi = clock();
    if state.mp_mode {
        return Err(StartError::Untranslated("frame18.js", 1247));
    }
    events.push(Event::Screen(ScreenEvent::MenuShowsMapName));
    events.push(Event::HideHealHint);
    Ok(())
}

/// The rating stars, the layers' mouse, the clips' interpolation and the
/// screenshot function.
///
/// Original: block in `StartGame`, game/scripts/frame18.js:1269–1270
/// Original: block in `StartGame`, game/scripts/frame18.js:1337–1346
/// Original: block in `StartGame`, game/scripts/frame18.js:1354, 1362, 1367, 1375, 1383, 1389, 1397, 1405, 1411, 1419, 1427, 1433, 1441, 1449, 1473–1494 and 1724
pub(crate) fn add_menu_parts(state: &State, events: &mut Events) {
    let is_rated = state.force_custom_map || state.mp_mode;
    events.push(Event::Screen(ScreenEvent::RatingShown(is_rated)));
    events.push(Event::Screen(ScreenEvent::LayersIgnoreMouse));
    events.push(Event::Screen(ScreenEvent::ClearClipInterpolation));
    events.push(Event::Screen(ScreenEvent::DefineScreenshotUpload));
}

/// Experience may be earned; a forced custom map in single player is
/// rated once.
///
/// # Errors
/// [`StartError::Untranslated`] where a forced custom map in single
/// player is played, which reads the map's id `$рTТА` and calls the
/// experience task `exp_task` (frame2.js), not translated.
///
/// Original: block in `StartGame`, game/scripts/frame18.js:1726–1737
pub(crate) fn allow_experience(state: &mut State) -> Result<(), StartError> {
    state.main_timeline.level_start.can_get_exp_for_level = true;
    if state.force_custom_map && !state.mp_mode {
        return Err(StartError::Untranslated("frame18.js", 1732));
    }
    Ok(())
}

/// The stage's six listeners of the level, the sound's volume, and the
/// pointer lock; or, where the map did not load, the game stops and the
/// player is sent back.
///
/// # Errors
/// [`StartError::Thrown`] where `StopGame` or the pointer lock reads the
/// multiplayer log panel while it does not exist.
///
/// Original: block in `StartGame`, game/scripts/frame18.js:1740–1772
pub(crate) fn add_listeners(
    state: &mut State,
    level: &mut crate::map_load::level::Level,
    events: &mut Events,
    loaded: bool,
) -> Result<(), StartError> {
    let listeners = &mut state.main_timeline.listeners;
    listeners.mouse_down = true;
    listeners.mouse_up = true;
    listeners.mouse_wheel = true;
    listeners.mouse_over = true;
    listeners.activate = true;
    listeners.deactivate = true;
    events.push(Event::Screen(ScreenEvent::UpdateGlobalVolume));
    if !loaded {
        crate::main_timeline::stop_game::stop_game(state, level, events)
            .ok_or(StartError::Thrown("frame18.js", 1755))?;
        state.main_timeline.page_timeouts.push(PageTimeout {
            call: PageTimeoutCall::LeaveFailedLevel,
            delay: FAILED_LEVEL_DELAY,
        });
        return Ok(());
    }
    crate::main_timeline::stop_game::update_pointer_lock(state, events)
        .ok_or(StartError::Thrown("frame18.js", 1771))
}
