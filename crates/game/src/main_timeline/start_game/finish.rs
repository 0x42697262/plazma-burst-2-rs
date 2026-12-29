//! The part of `StartGame` from the map on: the map loads, the clock starts,
//! the panels show the level, the level's listeners are added, and a map that
//! did not load sends the player back.
use crate::contact::{Event, Events, State};
use crate::main_timeline::events::ScreenEvent;
use crate::main_timeline::start_game::StartError;
use crate::main_timeline::{PageTimeout, PageTimeoutCall};
use crate::site::Site;
use alloc::string::String;

/// Milliseconds after which the darkness shrinks without screen fade
/// effects.
const DARKNESS_DELAY: f64 = 100.0;

/// Milliseconds after which a level that did not load sends the player
/// back.
const FAILED_LEVEL_DELAY: f64 = 0.0;

/// After the map: the clock of the last server answer, the darkness's
/// timeout and the hero list's offset.
///
/// # Errors
/// [`StartError::Untranslated`] in multiplayer, where the hero list is
/// built.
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
        return Err(StartError::Untranslated(Site::AfterMap));
    }
    Ok(())
}

/// The darkness's timeout.
pub fn shrink_darkness(events: &mut Events) {
    events.push(Event::Screen(ScreenEvent::DarknessShrunk));
}

/// The camera follows the local player, who may spawn; the multiplayer
/// clock starts; the menu shows the map's name and the heal hint hides.
///
/// # Errors
/// [`StartError::Untranslated`] in multiplayer, where the hero panel's
/// texts are set.
pub(crate) fn show_level(
    state: &mut State,
    events: &mut Events,
    clock: &mut dyn FnMut() -> f64,
) -> Result<(), StartError> {
    state.death_cam = state.mp_myid;
    state.spawn = true;
    state.main_timeline.level_start.time_played_multi = clock();
    if state.mp_mode {
        return Err(StartError::Untranslated(Site::ShowLevel));
    }
    events.push(Event::Screen(ScreenEvent::MenuShowsMapName));
    events.push(Event::HideHealHint);
    Ok(())
}

/// The rating stars, the layers' mouse, the clips' interpolation and the
/// screenshot function.
pub(crate) fn add_menu_parts(state: &State, events: &mut Events) {
    let is_rated = state.force_custom_map || state.mp_mode;
    events.push(Event::Screen(ScreenEvent::RatingShown(is_rated)));
    events.push(Event::Screen(ScreenEvent::LayersIgnoreMouse));
    events.push(Event::Screen(ScreenEvent::ClearClipInterpolation));
    events.push(Event::Screen(ScreenEvent::DefineScreenshotUpload));
}

/// Experience may be earned; a forced custom map in single player is
/// rated once per page: where its name (`next_map_temp`, `"undefined"`
/// without one) is not rated yet, or is `dm0`, it is marked and the
/// experience task of a custom map runs ([`crate::limb_break::exp_task`],
/// which only traces that the tasks are disabled).
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub(crate) fn allow_experience(state: &mut State, events: &mut Events) {
    state.main_timeline.level_start.can_get_exp_for_level = true;
    if state.force_custom_map {
        if !state.mp_mode {
            let name = state
                .next_map_temp
                .clone()
                .unwrap_or_else(|| String::from(UNDEFINED_NAME));
            if !state.rated_custom_maps.contains(&name) || name == ALWAYS_RATED_MAP {
                state.rated_custom_maps.insert(name);
                crate::limb_break::exp_task(events, CUSTOM_MAP_TASK);
            }
        }
    }
}

/// The key `undefined` gives as an object's property name.
const UNDEFINED_NAME: &str = "undefined";

/// The map rated at each start, `dm0`.
const ALWAYS_RATED_MAP: &str = "dm0";

/// The experience task of playing a custom map.
const CUSTOM_MAP_TASK: f64 = 21.0;

/// The stage's six listeners of the level, the sound's volume, and the
/// pointer lock; or, where the map did not load, the game stops and the
/// player is sent back.
///
/// # Errors
/// [`StartError::Thrown`] where `StopGame` or the pointer lock reads the
/// multiplayer log panel while it does not exist.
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
            .ok_or(StartError::Thrown(Site::AddListeners1))?;
        state.main_timeline.page_timeouts.push(PageTimeout {
            call: PageTimeoutCall::LeaveFailedLevel,
            delay: FAILED_LEVEL_DELAY,
        });
        return Ok(());
    }
    crate::main_timeline::stop_game::update_pointer_lock(state, events)
        .ok_or(StartError::Thrown(Site::AddListeners2))
}
