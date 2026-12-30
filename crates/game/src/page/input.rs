//! The page's key and mouse handlers. Each runs the stage's listeners of
//! its event at once, as the browser dispatches it: between two ticks,
//! never inside one.
use crate::contact::Events;
use crate::page::{Page, PageHost, PageStop};

/// `keydown` of the window: the stage's key down listeners (the game's
/// key handler) get the key's `keyCode` alone ([`key_press`]).
///
/// # Errors
/// As [`key_press`].
pub fn key_down(page: &mut Page, host: &mut impl PageHost, key_code: u32) -> Result<(), PageStop> {
    key_press(page, host, &crate::chat_input::KeyPress::code(key_code))
}

/// `keydown` of the window: the stage's key down listeners (the game's
/// key handler) get the key's `keyCode`, its text `key` and `ctrlKey`.
/// The browser repeats it while the key is held. Where the handler
/// throws, the page reports the error and goes on.
///
/// # Errors
/// [`PageStop::KeyHandler`] where the game's handler returns `None`
/// without an exception.
///
/// # Incomplete
/// The keys that click the buttons of the menu screens (Escape, Space,
/// Enter and R outside a level) and the volume key are not translated:
/// this crate draws no menu screen. The keys of the intro and login
/// screens stop the handler ([`crate::key_start::key_down_start`]).
pub fn key_press(
    page: &mut Page,
    host: &mut impl PageHost,
    press: &crate::chat_input::KeyPress,
) -> Result<(), PageStop> {
    let mut events = Events::default();
    host.supply(&mut page.game.state);
    let game = &mut page.game;
    let handled = crate::key_handlers::key_down(
        &mut game.state,
        &mut game.world,
        &mut game.level,
        &mut events,
        press,
        &mut || host.date_now(),
    );
    let is_page_error = handled.is_none() && crate::thrown::catch(&mut page.game.state).is_some();
    if handled.is_none() && !is_page_error {
        return Err(PageStop::KeyHandler(press.code, events));
    }
    page.game.take_timeouts(host);
    Ok(())
}

/// `keyup` of the window: the stage's key up listeners.
///
/// # Errors
/// [`PageStop::KeyHandler`] where the game's handler returns `None`.
pub fn key_up(page: &mut Page, host: &mut impl PageHost, key_code: u32) -> Result<(), PageStop> {
    let mut events = Events::default();
    host.supply(&mut page.game.state);
    let game = &mut page.game;
    let handled = crate::key_handlers::key_up(
        &mut game.state,
        &mut game.world,
        &mut game.level,
        &mut events,
        key_code,
        &mut || host.date_now(),
    );
    if handled.is_none() {
        return Err(PageStop::KeyHandler(key_code, events));
    }
    page.game.take_timeouts(host);
    Ok(())
}

/// `mousedown` of the window, for any button: the stage's mouse down
/// listeners (the game's fire button handler, while a level registers
/// it).
///
/// # Errors
/// [`PageStop::MouseHandler`] where the game's handler returns `None`.
///
/// # Incomplete
/// The audio context's resume, the full screen request of `FULLSCREEN`,
/// the pointer lock of `LOCK_CURSOR` and the debug drag of the right
/// button (debug mode only) are not translated.
pub fn mouse_down(page: &mut Page) -> Result<(), PageStop> {
    if page.game.state.main_timeline.listeners.mouse_down {
        let mut events = Events::default();
        let game = &mut page.game;
        let handled =
            crate::key_handlers::mouse_down(&mut game.state, &game.world, &game.level, &mut events);
        if handled.is_none() {
            return Err(PageStop::MouseHandler);
        }
    }
    Ok(())
}

/// `mouseup` of the window, for any button: the stage's mouse up
/// listeners (while a level registers them), then its click listeners
/// (buttons of the screens).
///
/// # Incomplete
/// The click listeners of the screens' buttons are not translated.
pub fn mouse_up(page: &mut Page) {
    if page.game.state.main_timeline.listeners.mouse_up {
        crate::key_handlers::mouse_up(&mut page.game.state);
    }
}

/// `pointermove` of the page's body: the position is kept for the next
/// tick or drawing ([`crate::page::pointer::Pointer::move_to`]).
pub fn pointer_move(page: &mut Page, page_horizontal: f64, page_vertical: f64) {
    page.pointer.move_to(page_horizontal, page_vertical);
}

/// `resize` of the window ([`crate::page::pointer::Layout::resize`]).
pub fn resize(page: &mut Page, inner_width: f64, inner_height: f64) {
    page.layout
        .resize(page.game.state.render_resolution, inner_width, inner_height);
}
