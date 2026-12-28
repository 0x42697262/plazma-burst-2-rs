//! The custom map screen: its backdrop, instructions, web link, map-id
//! field and three buttons. The field and buttons are display events; the
//! forced-custom-map mode, death screen and play time are translated.
use crate::atom::World;
use crate::contact::{Event, Events, State};
use crate::main_timeline::events::ScreenEvent;
use crate::map_load::level::Level;
use alloc::string::String;

/// The characters the recent-map list removes or replaces in a map id.
const CUSTOM_MAP_NORMALIZATION: (&str, &str, &str, &str) = ("&", ",", "=", "+");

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

/// The instructions link: ask the page to open the custom-maps website.
pub fn custom_map_link_clicked(events: &mut Events) {
    events.push(Event::Screen(ScreenEvent::CustomMapLink(
        "https://www.plazmaburst2.com/?s=1",
    )));
}

/// The Play button: refuse an empty id, else remember it, keep it as the
/// current map and open the difficulty screen.
pub fn play_custom_map(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    map_id: &str,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    if map_id.is_empty() {
        crate::chat_message::chat_new_message(
            state,
            events,
            "You can get Map ID of a custom map on official website",
        )?;
        return Some(());
    }
    events.push(Event::Screen(ScreenEvent::InfoActSound));
    let (ampersand, comma, equals, plus) = CUSTOM_MAP_NORMALIZATION;
    let normalized = map_id
        .replace(ampersand, "")
        .replace(comma, plus)
        .replace(equals, "")
        .to_lowercase();
    events.push(Event::Screen(ScreenEvent::RememberCustomMap(normalized)));
    state.map_id = String::from(map_id);
    crate::main_timeline::go_to_and_stop(
        state,
        world,
        level,
        events,
        crate::main_timeline::FrameLabel::Difficulty,
        clock,
    )
}

/// The Get Map ID button: open the custom-maps page.
pub fn custom_map_id_clicked(events: &mut Events) {
    events.push(Event::Screen(ScreenEvent::InfoActSound));
    events.push(Event::Screen(ScreenEvent::CustomMapLink(
        "https://www.plazmaburst2.com/index.php?s=1",
    )));
}

/// The Cancel button: return to the campaign screen.
pub fn cancel_custom_map(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    events.push(Event::Screen(ScreenEvent::InfoActSound));
    crate::main_timeline::go_to_and_stop(
        state,
        world,
        level,
        events,
        crate::main_timeline::FrameLabel::Campaign,
        clock,
    )
}

/// A custom-map button's mouse-over sound.
pub fn hover_custom_map_button(events: &mut Events) {
    events.push(Event::Screen(ScreenEvent::InfoOverSound));
}

/// A custom-map button's mouse-down sound.
pub fn press_custom_map_button(events: &mut Events) {
    events.push(Event::Screen(ScreenEvent::InfoDownSound));
}

/// The map-id field's mouse-down asks for the page keyboard.
pub fn custom_map_input_clicked(events: &mut Events) {
    events.push(Event::Screen(ScreenEvent::CustomMapInputClicked));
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
