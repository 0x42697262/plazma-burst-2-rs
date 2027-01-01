//! The quick load's timer, which reaches the page around the game: its
//! save, its settings, the pointer and the window's resize handler.
use crate::contact::{Event, Events, Sound};
use crate::main_timeline::events::ScreenEvent;
use crate::main_timeline::{FrameLabel, PageTimeoutCall};
use crate::map_load::level::Level;
use crate::page::{Page, PageHost, PageStop};
use crate::quick_save::text;
use crate::site::Site;

/// The quick load's timer as its own task: the load runs
/// ([`load_body`]); where it throws, the page reports the error and goes
/// on.
///
/// # Errors
/// [`PageStop::Timeout`] where the load stops without an exception, a
/// frame change's stop where the level's restart stops.
pub fn load_now(page: &mut Page, host: &mut impl PageHost) -> Result<(), PageStop> {
    let before = page.game.clone();
    let mut events = Events::default();
    host.supply(&mut page.game.state);
    let ran = load_body(page, host, &mut events)?;
    let is_page_error = ran.is_none() && crate::thrown::catch(&mut page.game.state).is_some();
    if ran.is_none() && !is_page_error {
        return Err(PageStop::Timeout(
            PageTimeoutCall::QuickLoad,
            alloc::boxed::Box::new(before),
        ));
    }
    page.game.take_timeouts(host);
    Ok(())
}

/// The anonymous function of `QuickSave.load`: the timer is forgotten;
/// inside the anti-tamper check, in single player with a save, the stage
/// goes back to a level if it is not in one, the settings screen and the
/// confirm dialog close, the settings are saved, the save `load_index`
/// saves back from the last is written back
/// ([`crate::quick_save::restore`]) with `QuickSave.loading` set, the keys
/// and the fire button are let go, the page's save takes back what it
/// held, the settings are loaded from it, the pointer counts as moved and
/// `mouseX` and `mouseY` keep their values, the frame clock restarts, the
/// window's resize handler runs, a chat line says the game loaded, and
/// the page guard restarts ([`restart_page_guard`]); then the chat sound
/// plays.
///
/// # Errors
/// The stop of a frame change, where the stage goes back to a level.
///
/// `Ok(None)` where the original throws or a callee stops.
fn load_body(
    page: &mut Page,
    host: &mut impl PageHost,
    events: &mut Events,
) -> Result<Option<()>, PageStop> {
    page.game.state.quick_save.is_load_pending = false;
    if crate::frame::var_change_prevent_start(
        &mut page.game.state,
        &page.game.world,
        &page.game.level,
    )
    .is_none()
    {
        return Ok(None);
    }
    if page.game.state.mp_mode {
        let said = crate::chat_message::chat_new_message(
            &mut page.game.state,
            events,
            text::LOAD_IN_MATCH,
        );
        if said.is_none() {
            return Ok(None);
        }
    } else if page.game.state.quick_save.saves.is_empty() {
        let said =
            crate::chat_message::chat_new_message(&mut page.game.state, events, text::NO_SAVES);
        if said.is_none() {
            return Ok(None);
        }
    } else {
        let label = FrameLabel::from_frame(page.game.state.main_timeline_frame);
        if label != Some(FrameLabel::Gaming) {
            page.game.change_frame(FrameLabel::Loading, host)?;
            page.game.change_frame(FrameLabel::Gaming, host)?;
        }
        if load_save(page, host, events).is_none() {
            return Ok(None);
        }
    }
    let game = &mut page.game;
    let ended = crate::positioned_sound::play_sound_full(&mut game.state, events, Sound::Chat)
        .and_then(|()| {
            crate::frame::var_change_prevent_end(&mut game.state, &game.world, &game.level, events)
        });
    Ok(ended)
}

/// The load of the chosen save, from the closing of the dialogs to the
/// page guard's restart.
fn load_save(page: &mut Page, host: &mut impl PageHost, events: &mut Events) -> Option<()> {
    let game = &mut page.game;
    crate::quick_save::close_dialogs(&mut game.state, events, &mut || host.date_now())?;
    let (mouse_horizontal, mouse_vertical) = (game.state.mouse_x, game.state.mouse_y);
    crate::page::settings::store_settings(&mut page.save, &game.state, &page.settings);
    events.push(Event::SaveGame);
    let data = page.save.clone();
    let saves = &game.state.quick_save.saves;
    let newest = crate::atom::index_value(saves.len())? - 1.0;
    let chosen = saves
        .get(crate::atom::slot(
            newest - game.state.quick_save.load_index,
        )?)?
        .clone();
    game.state.quicksave_loading = true;
    crate::quick_save::restore(
        &mut game.state,
        &mut game.world,
        &mut game.level,
        events,
        &chosen,
    )?;
    events.push(Event::Screen(ScreenEvent::RedrawTextFields));
    game.state.quicksave_loading = false;
    let state = &mut game.state;
    state.key_left = false;
    state.key_right = false;
    state.key_up = false;
    state.key_grab = false;
    state.key_down = false;
    state.key_grenade = false;
    state.key_pick = false;
    state.key_fall = false;
    state.key_alt = false;
    state.key_kinetic = false;
    state.frame_close.key_ctrl = false;
    state.is_fire_held = false;
    page.save = data;
    crate::page::settings::load_settings(&mut page.save, &mut game.state, &mut page.settings);
    crate::map_load::prologue::open_protected_arrays(&mut game.level);
    page.pointer.has_moved = true;
    game.state.mouse_x = mouse_horizontal;
    game.state.mouse_y = mouse_vertical;
    crate::map_load::finish::start_frame_clock(&mut game.state, &mut || host.date_now());
    let (inner_width, inner_height) = page.layout.inner_size;
    page.layout
        .resize(game.state.render_resolution, inner_width, inner_height);
    crate::chat_message::chat_new_message(&mut game.state, events, text::LOADED)?;
    restart_page_guard(
        &mut game.state,
        &mut game.level,
        &mut page.guard,
        page.window.as_ref(),
        events,
        &mut || host.date_now(),
    )
}

/// `restart_page_guard()` of the page: in single player the page's
/// integrity guard is set up again (`Restart`, which reads `Date.now()`
/// once and leaves a new `restart_page_guard` whose own `Restart` is
/// `null`), then the protected arrays close. `None` where `Restart` is
/// `null`: a save made after an earlier load holds that function, and
/// calling it throws.
fn restart_page_guard(
    state: &mut crate::contact::State,
    level: &mut Level,
    guard: &mut crate::page::integrity::PageGuard,
    window: Option<&crate::page::Window>,
    events: &mut Events,
    date_now: &mut impl FnMut() -> f64,
) -> Option<()> {
    if state.mp_mode {
        return Some(());
    }
    if state.main_timeline.page_guard_restarted {
        return crate::thrown::throw(state, Site::QuickLoadRestart);
    }
    let started_at = date_now();
    state.main_timeline.page_guard_started_at = started_at;
    state.main_timeline.page_guard_restarted = true;
    if let Some(window) = window {
        guard.setup(guard.is_compiled, window.view.as_ref(), started_at);
    } else {
        guard.can_setup = false;
        guard.scan_index = 0;
        guard.last_scan = started_at;
        guard.is_live_site = None;
    }
    close_protected_arrays(level, guard, events);
    Some(())
}

/// `close_protected_arrays()`: where they are open, the protected arrays
/// close and the integrity check copies them ([`Event::TamperSnapshot`]).
fn close_protected_arrays(
    level: &mut Level,
    guard: &mut crate::page::integrity::PageGuard,
    events: &mut Events,
) {
    guard.close_protected_arrays(level, events);
}
