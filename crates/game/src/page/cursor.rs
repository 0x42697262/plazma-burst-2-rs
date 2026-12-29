//! The cursor clip `myCursor`, which follows the stage's mouse position:
//! the stage's first frame listener places it after the pointer moved,
//! and every drawing places it again. The game reads its position (the
//! tooltip, the spectator's camera).
use crate::contact::{Events, State};
use crate::main_timeline::FrameLabel;
use crate::main_timeline::screens::{CursorFrame, cursor_go_to_and_stop};
use crate::page::Page;

/// The cursor's frame whose label is `loading`.
const LOADING_FRAME: f64 = 6.0;

/// The cursor's aiming frame, which it stops at while the game runs.
const AIMING_FRAME: f64 = 7.0;

/// The first frame of the main timeline from which the cursor follows
/// the mouse.
const FIRST_FOLLOWING_FRAME: f64 = 3.0;

/// The cursor's frame it plays from in the menus.
const MENU_FRAME: f64 = 1.0;

/// The frame the menu animation stops at.
const LAST_MENU_FRAME: f64 = 5.0;

/// Whether the cursor clip may move: the custom cursor is on, the clip is
/// not at its `loading` frame, and the main timeline is past its loading
/// frames.
fn may_follow(page: &Page) -> bool {
    let state = &page.game.state;
    page.settings.custom_cursor
        && state.crosshair.current_frame != LOADING_FRAME
        && state.main_timeline_frame >= FIRST_FOLLOWING_FRAME
}

/// The cursor clip moves to the stage's mouse position, unless it is at
/// the stage's corner (0, 0).
///
/// # Incomplete
/// A spectator places the cursor only while it follows no player; this
/// crate does not hold which player a spectator follows: a spectator's
/// cursor is not placed.
fn place(page: &mut Page) {
    let (horizontal, vertical) = page.pointer.stage_mouse;
    let state = &mut page.game.state;
    if state.mp_spectator {
        return;
    }
    if horizontal != 0.0 || vertical != 0.0 {
        state.cursor_position = (horizontal, vertical);
    }
}

/// The stage's first frame listener: where the pointer moved since it
/// last ran, the cursor plays its menu animation (outside a running
/// level, or over it while the menu, the log panel, the settings, the
/// second panel or the sticker panel shows) or stops at its aiming frame,
/// and moves to the mouse.
///
/// The cursor's frame changes go to `events` (its text's visibility is
/// display).
///
/// # Incomplete
/// Showing and hiding the system pointer and the clip is the host's.
pub fn follow_pointer(page: &mut Page, events: &mut Events) {
    if !page.game.state.main_timeline.momove {
        return;
    }
    page.game.state.main_timeline.momove = false;
    if !may_follow(page) {
        return;
    }
    let is_menu = {
        let state = &page.game.state;
        let is_gaming =
            FrameLabel::from_frame(state.main_timeline_frame) == Some(FrameLabel::Gaming);
        !is_gaming || is_panel_shown(state) || !state.system_non_stop || is_local_player_gone(page)
    };
    let state: &mut State = &mut page.game.state;
    if is_menu {
        cursor_go_to_and_stop(state, events, CursorFrame::Number(MENU_FRAME));
        state.crosshair.is_playing = true;
    } else if state.crosshair.current_frame != AIMING_FRAME {
        cursor_go_to_and_stop(state, events, CursorFrame::Number(AIMING_FRAME));
    }
    place(page);
}

/// A screen over the level shows the menu cursor: the menu, the log
/// panel, the settings, the second panel or the sticker panel. The log
/// panel exists in a level, whose HUD makes it.
fn is_panel_shown(state: &State) -> bool {
    state.frame_close.menu_shown
        || state.main_timeline.mp_logs_shown == Some(true)
        || state.respawn.settings_shown
        || state.frame_close.panel_shown
        || state.main_timeline.sticker_panel == Some(true)
}

/// `myCursor.cursor_tick`, the stage's frame listener the cursor adds at
/// the page's start: a playing cursor below its fifth frame goes on to
/// the next (`gotoAndPlay`).
pub fn advance_cursor(page: &mut Page, events: &mut Events) {
    let state = &mut page.game.state;
    if state.crosshair.is_playing && state.crosshair.current_frame < LAST_MENU_FRAME {
        let next = state.crosshair.current_frame + 1.0;
        cursor_go_to_and_stop(state, events, CursorFrame::Number(next));
        state.crosshair.is_playing = true;
    }
}

/// The local player's index is past the characters, or the character is
/// dead.
fn is_local_player_gone(page: &Page) -> bool {
    let index = crate::atom::slot(page.game.state.mp_myid);
    match index.and_then(|at| page.game.world.mens.get(at)) {
        Some(player) => player.dead,
        None => true,
    }
}

/// The drawing's placing of the cursor: it moves to the mouse while it
/// may follow it.
pub fn place_for_drawing(page: &mut Page) {
    if may_follow(page) {
        place(page);
    }
}
