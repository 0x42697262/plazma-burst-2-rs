//! The loading screen's display-only lifetime. The screen owns a clip
//! nothing in the simulation reads; creating and removing that clip is
//! handed to the display in source order.
use crate::contact::{Event, Events};
use crate::main_timeline::events::ScreenEvent;

/// Build the loading screen above the fade clip: a black backdrop, the
/// tinted loading logo and the centered loading text. The clip is kept
/// only so it can be removed later.
pub fn create_loading_screen(events: &mut Events) {
    events.push(Event::Screen(ScreenEvent::CreateLoadingScreen));
}

/// Remove the loading screen's clip when it is still on the stage.
pub fn dispose_loading_screen(events: &mut Events) {
    events.push(Event::Screen(ScreenEvent::DisposeLoadingScreen));
}
