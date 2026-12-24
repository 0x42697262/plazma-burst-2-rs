//! The last statements of the frame's `try` body (frame2.js:42028–42074):
//! the looping sounds, the hit sounds, the debug screen, the multiplayer
//! game timer, and two HUD updates of `screens/GameScene.js`.
use crate::atom::World;
use crate::contact::{Event, Events, State};
use crate::map_load::level::Level;

/// Team buttons above which the HUD may hide them.
///
/// Original: literal in `HUD.$AM0е01`, game/scripts/screens/GameScene.js:1046–1046
const FEW_TEAM_BUTTONS: f64 = 2.0;

/// The frame's tail globals and the HUD state it reads.
#[derive(Debug, Clone, Default, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Each flag is a global of the original"
)]
pub struct FrameClose {
    /// `gtlt` (`$MMТНp`): when `manage_game_timer` last ran.
    pub gtlt: f64,
    /// `globalThis.$1c0oоо`, the co-op timer of a multiplayer HUD, exists
    /// and has a parent: `null` until `HUD.$ТНООH` makes it in
    /// multiplayer (GameScene.js:1058–1067).
    pub has_coop_timer: bool,
    /// `$0р0pТо.size`, the team buttons of a multiplayer HUD: an empty
    /// map where it is declared (GameScene.js:1041).
    pub team_buttons: f64,
    /// `$оOlOlT`, whether the team buttons were last shown: `undefined`
    /// (`None`) where it is declared (GameScene.js:1042).
    pub team_buttons_shown: Option<bool>,
    /// `key_ctrl` (`$eAM0А`): `false` where it is declared (frame2.js:4746).
    pub key_ctrl: bool,
    /// `globalThis.$TeIOl.visible`, the menu panel is shown.
    pub menu_shown: bool,
    /// `$lITeI.visible`, the second panel is shown.
    pub panel_shown: bool,
}

/// Run the frame's last statements inside its `try`. `clock` is
/// `getTimer()`.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:42028–42074
///
/// # Incomplete
/// The co-op timer of a multiplayer HUD, `HUD.$plО0H1` past its first
/// test (game/scripts/screens/GameScene.js:931–1040), is not translated:
/// where the timer exists this returns `None`.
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
///
/// Original: `$Тo1MM`, game/scripts/frame2.js:1067–1070
pub fn manage_game_timer(state: &mut State, clock: &mut impl FnMut() -> f64) {
    state.frame_close.gtlt = clock();
}

/// The co-op timer of a multiplayer HUD; nothing without one.
///
/// Original: `HUD.$plО0H1`, game/scripts/screens/GameScene.js:925–930
///
/// # Incomplete
/// The body past the tests, GameScene.js:931–1040, is not translated:
/// where the timer exists this returns `None`.
fn update_coop_timer(state: &State) -> Option<()> {
    if !state.frame_close.has_coop_timer {
        return Some(());
    }
    None
}

/// The team buttons hide while the local player plays, not in a menu,
/// with more than two of them; they change only when that changes.
///
/// Original: `HUD.$AM0е01`, game/scripts/screens/GameScene.js:1044–1055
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
