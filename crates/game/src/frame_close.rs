//! The last statements of the frame's `try` body: the looping sounds, the
//! hit sounds, the debug screen, the multiplayer game timer, and two HUD
//! updates of the original.
use crate::atom::World;
use crate::contact::{Event, Events, State};
use crate::map_load::first_pass::skin_properties::SkinValue;
use crate::map_load::level::Level;
use crate::site::Site;
use alloc::string::String;
use alloc::vec::Vec;
use pb2_js_number::{js_ceil, js_floor};

/// A team button of a multiplayer HUD and its two text fields.
#[derive(Debug, Clone, PartialEq)]
pub struct TeamButton {
    /// The team, the map's key.
    pub team: f64,
    /// The caption field's text: the team's short name and `":"`.
    pub caption: String,
    /// The caption field's measured width: its graphics' bounds times
    /// its scale, as the page's text drawing measured it.
    pub caption_width: f64,
    /// The colour the button was given.
    pub color: String,
    /// The value given to the score field's text: the team's score, or
    /// 0 ([`crate::hud_buttons::score_text`] reads it).
    pub score: SkinValue,
    /// The button's frame: 3 for the local player's team, else 1.
    pub frame: f64,
    /// `visible`.
    pub visible: bool,
    /// `isRemoved`: the button left the display list, which also took
    /// its listeners.
    pub removed: bool,
}

/// Team buttons above which the HUD may hide them.
const FEW_TEAM_BUTTONS: f64 = 2.0;

/// The co-op timer clip of a multiplayer HUD and its text field.
#[derive(Debug, Clone, PartialEq)]
pub struct CoopTimer {
    /// The clip has a parent.
    pub has_parent: bool,
    /// `visible`.
    pub visible: bool,
    /// Its text field's `text`.
    pub text: String,
    /// Its text field's `textColor`.
    pub color: String,
}

/// The key of the match details' co-op state.
const COOP_STATE: &str = "coop_state";

/// The key of the match details' time of the next co-op decision.
const COOP_STATE_RETHINK_AFTER: &str = "coop_state_rethink_after";

/// The co-op state once the round ended, `match_state_one`.
const MATCH_STATE_ONE: f64 = 1.0;

/// The co-op state before a new round, `match_state_two`.
const MATCH_STATE_TWO: f64 = 2.0;

/// Milliseconds in a second.
const SECOND: f64 = 1000.0;

/// The sound of a new second while the round waits, `"warmup_ping"`.
const WARMUP_PING: &str = "warmup_ping";

/// The sound of the round's last seconds, `"coop_time_warning"`.
const TIME_WARNING: &str = "coop_time_warning";

/// The timer's colours: while the round waits, in its last 10 seconds,
/// its last 15, and otherwise.
const TIMER_COLORS: (&str, &str, &str, &str) = ("#ffffff66", "#ff0000", "#ffff00", "#ffffff");

/// The seconds within which the timer turns red, yellow, and warns.
const TIMER_LIMITS: (f64, f64, f64) = (10.0, 15.0, 5.0);

/// The seconds past which the timer shows no time.
const ENDLESS: f64 = 216_000.0;

/// What the timer shows past [`ENDLESS`].
const ENDLESS_TEXT: &str = "\u{221e}";

/// Seconds in a minute, minutes in an hour.
const SIXTY: f64 = 60.0;

/// The separator of the timer's parts, and the digit that pads them.
const TIMER_TEXT: (&str, char) = (":", '0');

/// The frame's tail globals and the HUD state it reads.
#[derive(Debug, Clone, PartialEq)]
pub struct FrameClose {
    /// `gtlt`: when `manage_game_timer` last ran.
    pub gtlt: f64,
    /// `globalThis.coop_timer`, the co-op timer of a multiplayer HUD:
    /// `null` (`None`) until `HUD.make_coop_timer` makes it in
    /// multiplayer.
    pub coop_timer: Option<CoopTimer>,
    /// The local of `HUD.update_coop_timer` holding the seconds it last
    /// showed: -1 where it is declared and where the multiplayer
    /// interface is remade.
    pub coop_timer_seconds: f64,
    /// The local of `HUD.update_coop_timer` holding the co-op state it
    /// last saw: -1 where it is declared.
    pub coop_timer_state: SkinValue,
    /// `team_buttons`, the team buttons of a multiplayer HUD in the order
    /// the map keeps them: an empty map where it is declared.
    pub team_buttons: Vec<TeamButton>,
    /// The local `widest_team_caption` of the HUD's block: the widest
    /// caption the last team buttons measured, 0 where it is declared.
    pub widest_team_caption: f64,
    /// `globalThis.blue_team_button` and `globalThis.red_team_button`,
    /// the buttons of teams 13 and 12 in the second reduced mode: their
    /// places in [`FrameClose::team_buttons`], `None` for `null` (and
    /// `undefined` before the first are made).
    pub team_button_refs: (Option<usize>, Option<usize>),
    /// `team_buttons_shown`, whether the team buttons were last shown:
    /// `undefined` (`None`) where it is declared.
    pub team_buttons_shown: Option<bool>,
    /// `key_ctrl`: `false` where it is declared.
    pub key_ctrl: bool,
    /// `globalThis.menu_panel.visible`, the menu panel is shown.
    pub menu_shown: bool,
    /// `second_panel.visible`, the second panel is shown.
    pub panel_shown: bool,
}

/// Where the update of the co-op timer starts: no seconds and no state
/// seen yet.
const NOTHING_SEEN: f64 = -1.0;

impl Default for FrameClose {
    fn default() -> Self {
        Self {
            gtlt: 0.0,
            coop_timer: None,
            coop_timer_seconds: NOTHING_SEEN,
            coop_timer_state: SkinValue::Number(NOTHING_SEEN),
            team_buttons: Vec::new(),
            widest_team_caption: 0.0,
            team_button_refs: (None, None),
            team_buttons_shown: None,
            key_ctrl: false,
            menu_shown: false,
            panel_shown: false,
        }
    }
}

/// Run the frame's last statements inside its `try`. `clock` is
/// `getTimer()`, which `Date.now()` reads too while a task runs.
pub fn close_frame(
    state: &mut State,
    world: &World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    crate::gravitator_sound::update_gravitator_vol(state, world, level, events, clock)?;
    let gspeed = state.gspeed;
    crate::hit_sound::damage_sound_logic(state, events, gspeed)?;
    if state.debug_mode {
        events.push(Event::PlaceDebugScreen(
            state.game_horizontal,
            state.game_vertical,
        ));
    }
    if state.mp_mode {
        manage_game_timer(state, clock);
    }
    update_coop_timer(state, events, clock)?;
    update_team_buttons(state, events);
    Some(())
}

/// `manage_game_timer`: the time of this frame.
pub fn manage_game_timer(state: &mut State, clock: &mut impl FnMut() -> f64) {
    state.frame_close.gtlt = clock();
}

/// `HUD.update_coop_timer`: the co-op timer of a multiplayer HUD, where
/// it exists and has a parent, counts the seconds to the server's next
/// co-op decision. A new second pings while the round waits (or when the
/// wait starts or ends); the timer shows while that time is finite, its
/// colour by the state and the seconds left, with a warning sound in the
/// last five seconds of a round, and its text the seconds as `h:mm:ss`.
/// Its place on the HUD is display ([`Event::PlaceCoopTimer`]). `None`
/// where the original throws: no match details.
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "The original compares strictly, in nested tests"
)]
pub(crate) fn update_coop_timer(
    state: &mut State,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    let Some(timer) = &state.frame_close.coop_timer else {
        return Some(());
    };
    if !timer.has_parent {
        return Some(());
    }
    let Some(details) = &state.multiplayer.match_details else {
        return crate::thrown::throw(state, Site::UpdateCoopTimer);
    };
    let rethink_after = details.get(COOP_STATE_RETHINK_AFTER).to_number();
    let time = js_ceil(crate::contact::js_max(0.0, rethink_after - clock()) / SECOND);
    let coop_state = details.get(COOP_STATE).clone();
    let is_state = |value: &SkinValue, wanted: f64| matches!(value, SkinValue::Number(found) if *found == wanted);
    let last = state.frame_close.coop_timer_seconds;
    if last != time {
        if timer.visible {
            let was_waiting = is_state(&state.frame_close.coop_timer_state, MATCH_STATE_TWO);
            let is_waiting = is_state(&coop_state, MATCH_STATE_TWO);
            if is_waiting || (last != 0.0 && was_waiting != is_waiting) {
                crate::positioned_sound::play_sound_source_full(
                    state,
                    events,
                    Some(String::from(WARMUP_PING)),
                    1.0,
                )?;
            }
        }
    }
    let is_visible = rethink_after.is_finite();
    state.frame_close.coop_timer.as_mut()?.visible = is_visible;
    if is_visible {
        events.push(Event::PlaceCoopTimer);
        if state.frame_close.coop_timer_seconds != time {
            let (waiting, red, yellow, white) = TIMER_COLORS;
            let (red_limit, yellow_limit, warning_limit) = TIMER_LIMITS;
            let is_stopped =
                is_state(&coop_state, MATCH_STATE_TWO) || is_state(&coop_state, MATCH_STATE_ONE);
            let color = if is_stopped {
                waiting
            } else {
                timer_color(time, (red_limit, yellow_limit), (red, yellow, white))
            };
            state.frame_close.coop_timer.as_mut()?.color = String::from(color);
            if !is_stopped && time <= warning_limit {
                crate::positioned_sound::play_sound_source_full(
                    state,
                    events,
                    Some(String::from(TIME_WARNING)),
                    1.0,
                )?;
            }
            state.frame_close.coop_timer_seconds = time;
            let text = timer_text(time);
            state.frame_close.coop_timer.as_mut()?.text = text;
        }
    } else {
        state.frame_close.coop_timer_seconds = time;
    }
    state.frame_close.coop_timer_state = coop_state;
    Some(())
}

/// The colour of `time` seconds left in a round: red, yellow, else white.
fn timer_color<'text>(
    time: f64,
    (red_limit, yellow_limit): (f64, f64),
    (red, yellow, white): (&'text str, &'text str, &'text str),
) -> &'text str {
    if time <= red_limit {
        return red;
    }
    if time <= yellow_limit {
        return yellow;
    }
    white
}

/// The timer's text of `time` seconds: endless past [`ENDLESS`], else
/// its parts in base 60 from the largest, each part after the first
/// padded to two digits, joined by colons (none for no time).
fn timer_text(time: f64) -> String {
    if time > ENDLESS {
        return String::from(ENDLESS_TEXT);
    }
    let mut parts: alloc::vec::Vec<String> = alloc::vec::Vec::new();
    let mut left = time;
    while left > 0.0 {
        parts.insert(0, crate::number_text::number_to_string(left % SIXTY));
        left = js_floor(left / SIXTY);
    }
    let (separator, pad) = TIMER_TEXT;
    for part in parts.iter_mut().skip(1) {
        while part.encode_utf16().count() < 2 {
            part.insert(0, pad);
        }
    }
    parts.join(separator)
}

/// The team buttons hide while the local player plays, not in a menu,
/// with more than two of them; they change only when that changes. A
/// button in the display list whose visibility changes holds a mouse
/// over listener, so the page runs the mouse's listeners again at the
/// next tick (`schedule_mouse_move_event`).
#[expect(clippy::float_cmp, reason = "The original compares with `===`")]
pub(crate) fn update_team_buttons(state: &mut State, events: &mut Events) {
    let close = &state.frame_close;
    let is_playing = !close.key_ctrl
        && state.system_non_stop
        && !state.mp_spectator
        && state.mp_myid == state.death_cam
        && !close.menu_shown
        && !close.panel_shown;
    let count = crate::atom::index_value(close.team_buttons.len()).unwrap_or(f64::INFINITY);
    let shown = !(count > FEW_TEAM_BUTTONS && is_playing);
    if close.team_buttons_shown == Some(shown) {
        return;
    }
    state.frame_close.team_buttons_shown = Some(shown);
    events.push(Event::ShowTeamButtons(shown));
    for index in 0..state.frame_close.team_buttons.len() {
        let Some(button) = state.frame_close.team_buttons.get_mut(index) else {
            continue;
        };
        if button.visible != shown {
            let is_listening = !button.removed;
            button.visible = shown;
            if is_listening {
                state.schedule_mouse_move_event = true;
            }
        }
    }
}
