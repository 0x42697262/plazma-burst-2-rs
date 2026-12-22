//! `StopGame` (game/scripts/frame18.js:1775–1794), which the frame change
//! runs on leaving `gaming`: the custom songs stop, the frame handler and
//! the level's mouse listeners are removed, the level's HUD leaves the
//! stage and the pointer lock is released.
use crate::contact::{Event, Events, State};
use crate::main_timeline::FrameLabel;
use crate::main_timeline::events::ScreenEvent;
use crate::map_load::level::Level;

/// `LOCK_CURSOR` of no pointer lock.
///
/// Original: literal in `$MМc1Т`, game/scripts/frame2.js:5501–5501
const NO_LOCK: f64 = 0.0;

/// `LOCK_CURSOR` of a lock that asks for unadjusted movement.
///
/// Original: literal in `$MМc1Т`, game/scripts/frame2.js:5503–5503
const UNADJUSTED_LOCK: f64 = 2.0;

/// Stop the level: its timer, its listeners, its HUD and the pointer lock.
/// `None` where the original throws: the multiplayer log panel is read
/// while it does not exist.
///
/// Original: `StopGame`, game/scripts/frame18.js:1775–1794
pub fn stop_game(state: &mut State, level: &mut Level, events: &mut Events) -> Option<()> {
    drop_game_timer(state, level, events);
    state.main_timeline.mp_level_started = false;
    state.main_timeline.listeners.mouse_down = false;
    state.main_timeline.listeners.mouse_up = false;
    state.main_timeline.listeners.mouse_wheel = false;
    state.main_timeline.listeners.mouse_over = false;
    state.main_timeline.listeners.activate = false;
    state.main_timeline.listeners.deactivate = false;
    dispose_game_screen(state, events);
    update_pointer_lock(state, events)
}

/// The custom songs that have a channel stop, and the list is emptied; the
/// frame handler and the right button's listener are removed. Every entry
/// of `custom_songs` is an object (`$TepоA` pushes only objects), so the
/// `if($peс1e[i])` test always holds.
///
/// Original: `$coОlp`, game/scripts/frame2.js:1007–1027
/// Flash: `DropGameTimer`
pub fn drop_game_timer(state: &mut State, level: &mut Level, events: &mut Events) {
    let mut index = 0.0;
    for song in &level.custom_songs {
        if song.has_channel {
            events.push(Event::Screen(ScreenEvent::StopCustomSong(index)));
        }
        index += 1.0;
    }
    level.custom_songs.clear();
    state.main_timeline.listeners.enter_frame = false;
    state.main_timeline.listeners.right_mouse_down = false;
}

/// The level's HUD leaves the stage; the white flash and the fade clip
/// become transparent, the heal hint and the team switch banner hide.
///
/// Original: `HUD.$сОplp`, game/scripts/screens/GameScene.js:867–921
pub fn dispose_game_screen(state: &mut State, events: &mut Events) {
    events.push(Event::Screen(ScreenEvent::RemoveStickerPanel));
    state.main_timeline.sticker_panel = None;
    events.push(Event::Screen(ScreenEvent::RemoveGameHud));
    state.whitness_alpha = 0.0;
    state.respawn.fade_alpha = 0.0;
    events.push(Event::HideHealHint);
    events.push(Event::Screen(ScreenEvent::HideNewActive));
}

/// The pointer is locked while a level plays with no menu, log panel or
/// settings screen open and `LOCK_CURSOR` set, and released otherwise.
/// `None` where the original throws: the log panel is read while it does
/// not exist.
///
/// Original: `$MМc1Т`, game/scripts/frame2.js:5497–5510
pub fn update_pointer_lock(state: &State, events: &mut Events) -> Option<()> {
    let is_gaming = FrameLabel::from_frame(state.main_timeline_frame) == Some(FrameLabel::Gaming);
    let is_playing = is_gaming
        && !state.frame_close.menu_shown
        && !state.main_timeline.mp_logs_shown?
        && !state.respawn.settings_shown;
    if is_playing {
        if state.main_timeline.lock_cursor != NO_LOCK {
            let is_unadjusted = state.main_timeline.lock_cursor == UNADJUSTED_LOCK;
            events.push(Event::Screen(ScreenEvent::RequestPointerLock(
                is_unadjusted,
            )));
        }
    } else {
        events.push(Event::Screen(ScreenEvent::ExitPointerLock));
    }
    Some(())
}
