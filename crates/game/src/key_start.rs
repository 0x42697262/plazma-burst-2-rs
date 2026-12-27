//! The start of the key-down handler, before the key binds of triggers:
//! the quick save keys, the sticker panel of the Alt key, the last key
//! pressed, the Ctrl key, the keys of the intro and login screens, and in
//! a level the screenshot keys, Escape (the menu) and Tab, which in single player
//! with casual rules hands the control to the next living ally.
//!
//! Left out, because the page does them: the `preventDefault` calls.
use crate::atom::{World, slot};
use crate::contact::{Event, Events, Sound, State};
use crate::main_timeline::FrameLabel;
use crate::map_load::level::Level;

/// `QUICK_SAVE_ENABLED` with which F5 saves and F9 loads.
const QUICK_SAVE_BY_KEYS: f64 = 2.0;

/// F5, the quick save key.
const QUICK_SAVE_KEY: u32 = 116;

/// F9, the quick load key.
const QUICK_LOAD_KEY: u32 = 120;

/// Alt, which shows the sticker panel.
const ALT_KEY: u32 = 18;

/// `Keyboard.CONTROL`.
const CONTROL_KEY: u32 = 17;

/// Escape.
const ESCAPE_KEY: u32 = 27;

/// Enter and Space, which submit the login form.
const SUBMIT_KEYS: (u32, u32) = (13, 32);

/// F1, the screenshot key of every mode.
const SCREENSHOT_KEY: u32 = 112;

/// The screenshot's scale of F1.
const SCREENSHOT_SCALE: f64 = 0.75;

/// `kind` of the screenshot the keys take, at the cursor.
const AT_CURSOR: f64 = 0.0;

/// F2, F3 and F4 with their screenshot scales, in single player only.
const SINGLE_PLAYER_SCREENSHOTS: [(u32, f64); 3] = [(113, 0.5), (114, 0.25), (115, 0.1)];

/// Tab and End, the keys of the score panel and the switch of character.
const TAB_KEYS: (u32, u32) = (9, 35);

/// `gspeed` right after the control passes to another character.
const SWITCH_SPEED: f64 = 0.01;

/// The handler's statements up to the key binds of triggers. `clock` is
/// `getTimer()`. `None` where the original reaches code not translated
/// yet: the keys of the intro and login screens, and Tab in a
/// multiplayer match, which shows the score panel; or where Escape
/// ([`crate::esc_menu::escape`]) or the quick load's chat line stops. F5
/// and F9 (with `QUICK_SAVE_ENABLED` 2, the default) set the timers of
/// the quick save and load ([`crate::quick_save`]).
///
/// # Incomplete
/// The page passes the key code only: F5 and F9 with Ctrl held, which
/// the original leaves to the browser, save and load too, and the login
/// form's Space stops whatever has the focus.
#[expect(
    clippy::float_cmp,
    reason = "Keep the original exact comparisons and nested tests"
)]
pub fn key_down_start(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    code: u32,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    if state.quick_save_enabled == QUICK_SAVE_BY_KEYS {
        if code == QUICK_SAVE_KEY {
            crate::quick_save::request_save(state);
        }
        if code == QUICK_LOAD_KEY {
            crate::quick_save::request_load(state, events)?;
        }
    }
    if code == ALT_KEY && state.main_timeline.sticker_panel.is_some() {
        state.main_timeline.sticker_panel = Some(true);
    }
    let key = f64::from(code);
    if state.last_key_code != key {
        state.last_key_code = key;
        state.key_pressed_anew = true;
    }
    if code == CONTROL_KEY {
        state.frame_close.key_ctrl = true;
    }
    let label = FrameLabel::from_frame(state.main_timeline_frame);
    if label == Some(FrameLabel::Intro) && code == ESCAPE_KEY {
        return None;
    }
    let (enter, space) = SUBMIT_KEYS;
    if label == Some(FrameLabel::LoginForm) && (code == enter || code == space) {
        return None;
    }
    let is_loading_with_chat = label == Some(FrameLabel::Loading)
        && state.keys_while_loading
        && state.main_timeline.level_start.mp_chat_input;
    if label == Some(FrameLabel::Gaming) || is_loading_with_chat {
        level_keys(state, world, level, events, code, clock)?;
    }
    Some(())
}

/// The keys of a level: a screenshot at the cursor
/// ([`crate::screenshot::upload_screenshot`], whose throw leaves the
/// handler), Escape ([`crate::esc_menu::escape`]) and Tab.
fn level_keys(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    code: u32,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    if code == SCREENSHOT_KEY {
        crate::screenshot::upload_screenshot(
            state,
            world,
            level,
            events,
            (AT_CURSOR, SCREENSHOT_SCALE, None),
        )?;
    } else if !state.mp_mode {
        for (screenshot_key, scale) in SINGLE_PLAYER_SCREENSHOTS {
            if code == screenshot_key {
                crate::screenshot::upload_screenshot(
                    state,
                    world,
                    level,
                    events,
                    (AT_CURSOR, scale, None),
                )?;
                break;
            }
        }
    }
    if code == ESCAPE_KEY {
        crate::esc_menu::escape(state, world, events, clock)?;
    }
    let (tab, end) = TAB_KEYS;
    if code == tab || code == end {
        if state.mp_mode {
            return None;
        }
        if state.casual_mode {
            switch_to_ally(state, world, events)?;
        }
    }
    Some(())
}

/// Tab with casual rules: from the character after the local player,
/// wrapping to the first, the first character in play of the player's
/// team that lives and is not dying takes the control. The loop
/// variables are the globals `i` ([`State::loop_index`]) and `i4`, and
/// `ok` the global ([`State::ok`]).
///
/// # Quirk
/// `i4` grows only where it is below `playerstotal`, and the loop ends
/// only where it comes back to the local player: a local player index at
/// or past `playerstotal` loops for ever, as the original does.
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
fn switch_to_ally(state: &mut State, world: &mut World, events: &mut Events) -> Option<()> {
    state.ok = true;
    state.loop_index = state.mp_myid;
    state.i4 = state.loop_index + 1.0;
    while state.i4 != state.loop_index && state.ok {
        if state.i4 >= state.playerstotal {
            state.i4 = 0.0;
        } else {
            let other = world.mens.get(slot(state.i4)?)?;
            let me = world.mens.get(slot(state.mp_myid)?)?;
            if other.io {
                if other.team == me.team {
                    if other.hea > 0.0 {
                        if !other.dying {
                            state.ok = false;
                            state.mp_myid = state.i4;
                            state.gspeed = SWITCH_SPEED;
                            events.push(Event::ShowNewActive);
                            crate::positioned_sound::play_sound_full(
                                state,
                                events,
                                Sound::TeamSwitch,
                            )?;
                            world.mens.get_mut(slot(state.i4)?)?.isplayer = true;
                            world.mens.get_mut(slot(state.loop_index)?)?.isplayer = false;
                            crate::weapon_bar::update_weps(state, world, events)?;
                        }
                    }
                }
            }
            state.i4 += 1.0;
        }
    }
    Some(())
}
