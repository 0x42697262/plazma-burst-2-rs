//! `handle_respawn_and_level_end` (frame2.js:42163–43096): the death
//! screen `darkness`. While the local player is dead or the level ends it
//! darkens; once dark, a multiplayer player respawns
//! ([`crate::respawn::search`], [`crate::respawn::respawn_at`]) and a
//! level that ends leaves to its next screen ([`crate::respawn::level_end`]).
//! Otherwise it lightens and hides. The globals it writes that
//! [`State`] and [`Level`] did not hold are in [`Respawn`].
use crate::atom::{World, slot};
use crate::contact::{Events, FIRST_REDUCED_MODE, LevelEnd, SECOND_REDUCED_MODE, State, js_min};
use crate::map_load::level::Level;
use alloc::string::String;
use alloc::vec::Vec;

pub mod level_end;
pub mod respawn_at;
pub mod search;
pub mod spawn_guns;
pub mod text;

/// Game mode `$ММ.$рocoТ`.
///
/// Original: `$ММ.$рocoТ`, game/scripts/libs/flash.js:38–38
const TEAM_MODE: f64 = crate::swim::TEAM_MODE;

/// `mp_fps` above which a dead player's frame rate is capped, and the
/// cap.
///
/// Original: literals in `$АрH0рс`, game/scripts/frame2.js:42179–42180
const DEAD_MP_FPS: f64 = 5.0;

/// The credits fade's step per tick of `wspeed`, the fade above which
/// the death screen darkens too, and the death screen's step then.
///
/// Original: literals in `$АрH0рс`, game/scripts/frame2.js:42191–42194
const CREDITS_FADE: (f64, f64, f64) = (0.02, 1.5, 0.01);

/// Milliseconds after the last badge, and the death screen's opacity
/// below which, a completed level darkens; its step per tick of `wspeed`.
///
/// Original: literals in `$АрH0рс`, game/scripts/frame2.js:42199–42201
const COMPLETE_FADE: (f64, f64, f64) = (8000.0, 0.5, 0.1);

/// Other players in the room at or below which the death screen of any
/// game mode darkens at the fast step.
///
/// Original: literal in `$АрH0рс`, game/scripts/frame2.js:42210–42210
const FEW_ROOM_PLAYERS: f64 = 4.0;

/// The multiplayer death screen's step per tick of `gspeed` and of the
/// respawn timer's speed, and the slow step of the second reduced mode.
///
/// Original: literals in `$АрH0рс`, game/scripts/frame2.js:42211–42214
const MP_FADE: (f64, f64) = (0.01, 0.005);

/// The single-player death screen's step per tick of `wspeed`.
///
/// Original: literal in `$АрH0рс`, game/scripts/frame2.js:42219–42219
const SP_FADE: f64 = 0.01;

/// Darkness a team match's spectator of a dead or missing player keeps.
///
/// Original: literals in `$АрH0рс`, game/scripts/frame2.js:42237–42238
const WATCHING_DEAD: f64 = 0.5;

/// `death_cam` of no player.
///
/// Original: literal in `$АрH0рс`, game/scripts/frame2.js:42235–42235
const NO_PLAYER: f64 = -1.0;

/// The death screen's step per tick of `wspeed` as it lightens.
///
/// Original: literal in `$АрH0рс`, game/scripts/frame2.js:43087–43087
const LIGHTEN: f64 = 0.1;

/// The value `$ММ.match_details.respawn_model` takes for the respawn
/// model with a server queue.
///
/// Original: `$НОНАМ`, game/scripts/frame2.js:42272–42272
pub const RESPAWN_MODEL_V2: &str = "v2";

/// A pending call of `$ТMО1e` (frame2.js:42152–42161) that
/// [`crate::respawn::respawn_at`] schedules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeoutCall {
    /// The anonymous function of frame2.js:42930–42960, translated as
    /// [`crate::respawn::respawn_at::spawn_guns_later`].
    SpawnGunsLater,
}

/// One entry `{f,t,cancel}` of the timer list `$I1МTl`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Timeout {
    /// The function `f`.
    pub call: TimeoutCall,
    /// `t`: the `getTimer()` at which it runs, -1 once cancelled.
    pub time: f64,
}

/// The globals of `handle_respawn_and_level_end` and its callees that
/// [`State`] and [`Level`] do not hold.
#[derive(Debug, Clone, Default, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Each flag is a global of the original"
)]
pub struct Respawn {
    /// `respawn_logic_last_addr` (`$HHсeAH`): the step reached, which the
    /// frame's error report names (frame2.js:42088); 0 where it is
    /// declared (frame2.js:42162).
    pub respawn_logic_last_addr: f64,
    /// `HUD.$pоIНp`, the settings screen is open: `false` where it is
    /// declared (game/scripts/screens/HUD.js:61), `true` while
    /// `Settings.js` shows it (70, 784).
    pub settings_shown: bool,
    /// `globalThis.$A1Hpe.visible`, the stage's fade clip above the
    /// screens: hidden at a level start (frame18.js:1075).
    pub fade_visible: bool,
    /// `globalThis.$A1Hpe.alpha`: 0 at a level start (frame18.js:1076).
    pub fade_alpha: f64,
    /// `LAST_BADGE` (`$HTMМо`): `getTimer()` of the last badge
    /// (frame2.js:1279); 0 where it is declared (1287).
    pub last_badge: f64,
    /// `$HHcМlH`: other players listed in the room (frame2.js:20909–
    /// 20932); 0 where it is declared (20587).
    pub room_players: f64,
    /// `$ММ.match_details.respawn_model`, sent by the server; empty for
    /// `undefined`.
    pub respawn_model: String,
    /// `$AHеAМ`: timer calls since the last grenade refill
    /// (frame2.js:4409–4413), an implicit global first written at 14320.
    pub grenade_refill_calls: f64,
    /// `mp_start_grenades_count` (`$cоcAM`): 0 where it is declared
    /// (frame2.js:1121) and at a level start (frame18.js:1082), set by the
    /// map (frame2.js:12036).
    pub mp_start_grenades_count: f64,
    /// `mp_start_grenades_port_count` (`$11сoH`): 0 where it is declared
    /// (frame2.js:1122) and at a level start (frame18.js:1083), set by the
    /// map (frame2.js:12041).
    pub mp_start_grenades_port_count: f64,
    /// `mp_start_grenades_sh_count` (`$coТcТ`): 0 where it is declared
    /// (frame2.js:1123) and at a level start (frame18.js:1084), set by the
    /// map (frame2.js:12047).
    pub mp_start_grenades_sh_count: f64,
    /// `stage.pb0` exists (frame2.js:20535).
    pub has_blood_overlays: bool,
    /// `talkerch` (`$0lH1p`) is not `null` or `undefined`: `undefined`
    /// where it is declared (frame2.js:43524), a sound channel from
    /// 43617.
    pub has_talkerch: bool,
    /// The timer list `$I1МTl`: an empty array where it is declared
    /// (frame2.js:42142) and at a level start (frame18.js:93); the
    /// stage's frame listener runs and removes the due entries
    /// (frame2.js:42112–42132, [`crate::timeouts::run_timeouts`]).
    pub timeouts: Vec<Timeout>,
    /// The timer list `$TIcOрТ`: an empty array where it is declared
    /// (frame2.js:42143); only the pause menu's `$рOcT0o`
    /// (frame2.js:42144–42151, called at
    /// game/scripts/screens/EscMenu.js:361–364), which is not translated,
    /// adds to it, and the same listener runs it after `$I1МTl`.
    pub menu_timeouts: Vec<Timeout>,
}

/// The death screen and what follows it, run every tick by the frame
/// (frame2.js:42083) inside its own `try`. `clock` is `getTimer()`,
/// `date_now` is `Date.now()`.
///
/// Original: `$АрH0рс`, game/scripts/frame2.js:42163–43096
///
/// # Incomplete
/// Not translated, so this returns `None` where the original reaches
/// them:
/// - the respawn model `"v2"` of a multiplayer match, its server queue
///   request and the search for a respawn point in its answer
///   (frame2.js:42274–42724), in [`crate::respawn::search::respawn`];
/// - in the frame change of the main timeline that each level end calls
///   (`stage._onFrameChanged`, game/scripts/flash.js:3423–3559), the
///   screens of the campaign and the multiplayer lobby, in
///   [`crate::respawn::level_end::goto_and_stop`];
/// - a remembered respawn point of the model `"v2"` (frame2.js:42832),
///   in [`crate::respawn::respawn_at::respawn_at`].
pub fn handle_respawn_and_level_end(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
    date_now: &mut impl FnMut() -> f64,
) -> Option<()> {
    mark(state, 0);
    if !state.frame_close.menu_shown && !state.respawn.settings_shown && state.darkness_visible {
        mark(state, 1);
        let is_dead = world.mens.get(slot(state.mp_myid)?)?.dead;
        if (is_dead && !state.mp_spectator) || state.level_end_force != LevelEnd::Continue {
            darken(state, world, level, events, clock, date_now)?;
        } else {
            lighten(state);
        }
    }
    Some(())
}

/// `respawn_logic_last_addr=address`: the step the function reached.
fn mark(state: &mut State, address: u8) {
    state.respawn.respawn_logic_last_addr = f64::from(address);
}

/// The death screen darkens; once dark, the player respawns or the level
/// ends.
///
/// Original: block in `$АрH0рс`, game/scripts/frame2.js:42174–43082
#[expect(
    clippy::collapsible_if,
    clippy::unnecessary_semicolon,
    reason = "Keep the original nested tests"
)]
fn darken(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
    date_now: &mut impl FnMut() -> f64,
) -> Option<()> {
    mark(state, 2);
    if !state.mp_mode {
        if world.mens.get(slot(state.mp_myid)?)?.dead {
            if state.frame_rate.mp_fps > DEAD_MP_FPS {
                state.frame_rate.mp_fps = DEAD_MP_FPS;
            }
        }
    }
    mark(state, 3);
    if state.darkness_alpha < 1.0 {
        mark(state, 4);
        if state.level_end_force == LevelEnd::Credits {
            fade_credits(state);
        } else {
            fade_to_end(state, level, clock);
        }
        state.whitness_alpha = js_min(1.0 - state.darkness_alpha, state.whitness_alpha);
        if state.darkness_alpha > 1.0 {
            state.darkness_alpha = 1.0;
        }
    } else {
        state.system_non_stop = false;
    }
    mark(state, 5);
    if !state.spawn {
        if state.mp_mode && state.game_mode == TEAM_MODE {
            if state.death_cam != NO_PLAYER && is_missing_or_dead(world, state.death_cam) {
                if state.darkness_alpha > WATCHING_DEAD {
                    state.darkness_alpha = WATCHING_DEAD;
                }
            } else {
                state.darkness_alpha = 0.0;
            };
        }
    }
    mark(state, 6);
    if !state.system_non_stop {
        if state.darkness_alpha >= 1.0 {
            mark(state, 7);
            if state.mp_mode && state.level_end_force != LevelEnd::Exit {
                if !state.mp_spectator {
                    mark(state, 8);
                    crate::respawn::search::respawn(state, world, level, events, clock, date_now)?;
                    state.system_non_stop = true;
                }
            } else {
                mark(state, 9);
                crate::respawn::level_end::end_level(state, world, level, events, clock)?;
            };
        }
    }
    Some(())
}

/// `!mens[index]||mens[index].dead`.
fn is_missing_or_dead(world: &World, index: f64) -> bool {
    match slot(index).and_then(|found| world.mens.get(found)) {
        None => true,
        Some(player) => player.dead,
    }
}

/// The credits fade shows and grows; past its limit the death screen
/// darkens.
///
/// Original: block in `$АрH0рс`, game/scripts/frame2.js:42189–42196
fn fade_credits(state: &mut State) {
    let (step, limit, darkness_step) = CREDITS_FADE;
    state.respawn.fade_visible = true;
    state.respawn.fade_alpha += step * state.wspeed;
    if state.respawn.fade_alpha > limit {
        state.darkness_alpha += darkness_step * state.wspeed;
    }
}

/// A completed level darkens fast once its last badge has shown; a
/// multiplayer death screen darkens at the respawn timer's speed while
/// the player waits for no first spawn, a single-player one steadily.
///
/// Original: block in `$АрH0рс`, game/scripts/frame2.js:42198–42221
fn fade_to_end(state: &mut State, level: &Level, clock: &mut impl FnMut() -> f64) {
    let (badge_wait, half, complete_step) = COMPLETE_FADE;
    if state.level_end_force == LevelEnd::Complete
        && (clock() - state.respawn.last_badge > badge_wait || state.darkness_alpha < half)
    {
        state.darkness_alpha += complete_step * state.wspeed;
    }
    if state.mp_mode {
        if !state.spawn {
            let timer_speed = level.multiplayer_repsawn_timer_speed;
            if timer_speed != 0.0 {
                let (fast, slow) = MP_FADE;
                if state.game_mode == FIRST_REDUCED_MODE
                    || state.game_mode == TEAM_MODE
                    || state.respawn.room_players <= FEW_ROOM_PLAYERS
                {
                    state.darkness_alpha += fast * state.gspeed * timer_speed;
                } else if state.game_mode == SECOND_REDUCED_MODE {
                    state.darkness_alpha += slow * state.gspeed * timer_speed;
                }
            }
        }
    } else {
        state.darkness_alpha += SP_FADE * state.wspeed;
    }
}

/// The death screen lightens, then hides.
///
/// Original: block in `$АрH0рс`, game/scripts/frame2.js:43084–43094
fn lighten(state: &mut State) {
    if state.darkness_alpha > 0.0 {
        state.darkness_alpha -= LIGHTEN * state.wspeed;
        if state.darkness_alpha < 0.0 {
            state.darkness_alpha = 0.0;
        }
    } else {
        state.darkness_visible = false;
    }
}
