//! The last statements of the frame's `try` body: the looping sounds, the
//! hit sounds, the debug screen, the multiplayer game timer, and two HUD
//! updates of the original.
use crate::atom::World;
use crate::contact::{Event, Events, State};
use crate::map_load::level::Level;

/// Team buttons above which the HUD may hide them.
const FEW_TEAM_BUTTONS: f64 = 2.0;

/// The frame's tail globals and the HUD state it reads.
#[derive(Debug, Clone, Default, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Each flag is a global of the original"
)]
pub struct FrameClose {
    /// `gtlt`: when `manage_game_timer` last ran.
    pub gtlt: f64,
    /// `globalThis.coop_timer`, the co-op timer of a multiplayer HUD,
    /// exists and has a parent: `null` until `HUD.make_coop_timer` makes
    /// it in multiplayer.
    pub has_coop_timer: bool,
    /// `team_buttons.size`, the team buttons of a multiplayer HUD: an
    /// empty map where it is declared.
    pub team_buttons: f64,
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

/// Run the frame's last statements inside its `try`. `clock` is
/// `getTimer()`.
///
/// # Incomplete
/// The co-op timer of a multiplayer HUD, `HUD.update_coop_timer` past
/// its first test, is not translated: where the timer exists this
/// returns `None`.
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
    update_coop_timer(state)?;
    update_team_buttons(state, events);
    Some(())
}

/// `manage_game_timer`: the time of this frame.
pub fn manage_game_timer(state: &mut State, clock: &mut impl FnMut() -> f64) {
    state.frame_close.gtlt = clock();
}

/// The co-op timer of a multiplayer HUD; nothing without one.
///
/// # Incomplete
/// The body past the tests, is not translated: where the timer exists
/// this returns `None`.
fn update_coop_timer(state: &State) -> Option<()> {
    if !state.frame_close.has_coop_timer {
        return Some(());
    }
    None
}

/// The team buttons hide while the local player plays, not in a menu,
/// with more than two of them; they change only when that changes.
#[expect(clippy::float_cmp, reason = "The original compares with `===`")]
fn update_team_buttons(state: &mut State, events: &mut Events) {
    let close = &state.frame_close;
    let is_playing = !close.key_ctrl
        && state.system_non_stop
        && !state.mp_spectator
        && state.mp_myid == state.death_cam
        && !close.menu_shown
        && !close.panel_shown;
    let shown = !(close.team_buttons > FEW_TEAM_BUTTONS && is_playing);
    if close.team_buttons_shown == Some(shown) {
        return;
    }
    state.frame_close.team_buttons_shown = Some(shown);
    events.push(Event::ShowTeamButtons(shown));
}
