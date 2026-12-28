//! The custom map screen: its backdrop, instructions, web link, map-id
//! field and three buttons. The field and buttons are display events; the
//! forced-custom-map mode, death screen and play time are translated.
use crate::atom::World;
use crate::contact::{Event, Events, State};
use crate::main_timeline::events::ScreenEvent;
use crate::map_load::level::Level;

/// `HUD.CreateCustomMapScreen()`: the screen is built, then its map id,
/// button listeners and input focus show. `None` where
/// [`show_custom_map`] returns `None`.
pub fn create_custom_map_screen(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    events.push(Event::Screen(ScreenEvent::CreateCustomMapScreen));
    show_custom_map(state, world, level, events, clock)
}

/// `HUD.DisposeCustomMapScreen()`: the clip leaves the stage, the alert
/// screen closes and the map-id field's global becomes `null`.
pub fn dispose_custom_map_screen(events: &mut Events) {
    events.push(Event::Screen(ScreenEvent::DisposeCustomMapScreen));
}

/// The custom map screen's start: the death screen hides, the volumes
/// reset, the stage takes high quality, the play time starts over, custom
/// maps are forced, the map-id field takes the page's parameter or the
/// empty string, the buttons take their listeners and the field takes
/// focus. `None` where the original throws.
fn show_custom_map(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    crate::main_timeline::screens::stop_timeline();
    state.darkness_visible = false;
    state.darkness_alpha = 0.0;
    crate::main_timeline::screens::reset_vol(state);
    crate::gravitator_sound::update_gravitator_vol(state, world, level, events, clock)?;
    events.push(Event::Screen(ScreenEvent::StageQualityHigh));
    state.fun_time_spend = 0.0;
    state.force_custom_map = true;
    let map_id = state
        .main_timeline
        .custom_map_parameter
        .clone()
        .unwrap_or_default();
    events.push(Event::Screen(ScreenEvent::CustomMapInput(map_id)));
    events.push(Event::Screen(ScreenEvent::CustomMapButtons));
    events.push(Event::Screen(ScreenEvent::CustomMapInputFocus));
    Some(())
}
