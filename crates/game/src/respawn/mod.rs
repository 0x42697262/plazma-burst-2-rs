//! `handle_respawn_and_level_end`: the death screen `darkness`. While the
//! local player is dead or the level ends it darkens; once dark, a
//! multiplayer player respawns ([`crate::respawn::search`],
//! [`crate::respawn::respawn_at`]) and a level that ends leaves to its next
//! screen ([`crate::respawn::level_end`]). Otherwise it lightens and hides.
//! The globals it writes that [`State`] and [`Level`] did not hold are in
//! [`Respawn`].
use crate::atom::{World, slot};
use crate::contact::{Events, FIRST_REDUCED_MODE, LevelEnd, SECOND_REDUCED_MODE, State, js_min};
use crate::map_load::level::Level;
use alloc::vec::Vec;

pub mod level_end;
pub mod queue;
pub mod respawn_at;
pub mod search;
pub mod spawn_guns;
pub mod text;

/// Game mode `multiplayer.team_mode`.
const TEAM_MODE: f64 = crate::swim::TEAM_MODE;

/// `mp_fps` above which a dead player's frame rate is capped, and the
/// cap.
const DEAD_MP_FPS: f64 = 5.0;

/// The credits fade's step per tick of `wspeed`, the fade above which
/// the death screen darkens too, and the death screen's step then.
const CREDITS_FADE: (f64, f64, f64) = (0.02, 1.5, 0.01);

/// Milliseconds after the last badge, and the death screen's opacity
/// below which, a completed level darkens; its step per tick of `wspeed`.
const COMPLETE_FADE: (f64, f64, f64) = (8000.0, 0.5, 0.1);

/// Other players in the room at or below which the death screen of any
/// game mode darkens at the fast step.
const FEW_ROOM_PLAYERS: f64 = 4.0;

/// The multiplayer death screen's step per tick of `gspeed` and of the
/// respawn timer's speed, and the slow step of the second reduced mode.
const MP_FADE: (f64, f64) = (0.01, 0.005);

/// The single-player death screen's step per tick of `wspeed`.
const SP_FADE: f64 = 0.01;

/// Darkness a team match's spectator of a dead or missing player keeps.
const WATCHING_DEAD: f64 = 0.5;

/// `death_cam` of no player.
const NO_PLAYER: f64 = -1.0;

/// The death screen's step per tick of `wspeed` as it lightens.
const LIGHTEN: f64 = 0.1;

/// A pending call of `set_timeout` that
/// [`crate::respawn::respawn_at`] schedules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeoutCall {
    /// The anonymous function of `spawn_guns_later`, translated as
    /// [`crate::respawn::respawn_at::spawn_guns_later`].
    SpawnGunsLater,
    /// The loop of the menu's variables panel, of the menu panel with
    /// this count ([`crate::esc_menu::variables_loop`]).
    MenuVariables(u32),
    /// A run of the search of a respawn point with this handle
    /// ([`crate::respawn::queue::run_search`]).
    RespawnSearch(u32),
    /// The anonymous function of `frag_report`, translated as
    /// [`crate::frag_report::refill_grenade`].
    GrenadeRefill,
    /// Check the local slot again after the ranked chat command delay.
    RankedKill,
}

/// The answer of the server's respawn queue that lets the player respawn.
pub const RESPAWN_QUEUE_ACCEPTED: &str = "k";

/// One entry `{f,t,cancel}` of the timer list `timeouts`.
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
    /// `respawn_logic_last_addr`: the step reached, which the frame's
    /// error report names; 0 where it is declared.
    pub respawn_logic_last_addr: f64,
    /// `HUD.settings_open`, the settings screen is open: `false`
    /// where it is declared, `true` while the original shows it (70,
    /// 784).
    pub settings_shown: bool,
    /// `globalThis.fade_clip.visible`, the stage's fade clip above
    /// the screens: hidden at a level start.
    pub fade_visible: bool,
    /// `globalThis.fade_clip.alpha`: 0 at a level start.
    pub fade_alpha: f64,
    /// `LAST_BADGE`: `getTimer()` of the last badge; 0 where it is
    /// declared.
    pub last_badge: f64,
    /// `room_players`: other players listed in the room; 0 where it
    /// is declared.
    pub room_players: f64,
    /// `grenade_refill_calls`: timer calls since the last grenade
    /// refill, an implicit global first written at 14320.
    pub grenade_refill_calls: f64,
    /// `mp_start_grenades_count`: 0 where it is declared and at a level
    /// start, set by the map.
    pub mp_start_grenades_count: f64,
    /// `mp_start_grenades_port_count`: 0 where it is declared and at a
    /// level start, set by the map.
    pub mp_start_grenades_port_count: f64,
    /// `mp_start_grenades_sh_count`: 0 where it is declared and at a level
    /// start, set by the map.
    pub mp_start_grenades_sh_count: f64,
    /// `stage.pb0` exists.
    pub has_blood_overlays: bool,
    /// `talkerch` is not `null` or `undefined`: `undefined` where it
    /// is declared, a sound channel from 43617.
    pub has_talkerch: bool,
    /// The timer list `timeouts`: an empty array where it is
    /// declared and at a level start; the stage's frame listener
    /// runs and removes the due entries
    /// ([`crate::timeouts::run_timeouts`]).
    pub timeouts: Vec<Timeout>,
    /// The timer list `pause_timeouts`: an empty array where it is
    /// declared; only `pause_timeout`
    /// ([`crate::esc_menu::pause_timeout`]) adds to it, and the same
    /// listener runs it after `timeouts`.
    pub menu_timeouts: Vec<Timeout>,
    /// The closures of the answers of the respawn queue whose search
    /// has a run pending.
    pub searches: Vec<crate::respawn::queue::RespawnSearch>,
    /// The handle of the next search.
    pub next_search: u32,
}

/// The death screen and what follows it, run every tick by the frame
/// inside its own `try`. `clock` is `getTimer()`, `date_now` is
/// `Date.now()`.
///
/// # Incomplete
/// Not translated, so this returns `None` where the original reaches
/// it: in the frame change of the main timeline that each level end calls
/// (`stage._onFrameChanged`), the screens of the campaign and the
/// multiplayer lobby, in [`crate::respawn::level_end::goto_and_stop`].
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
