//! The local player's grenade throw of the game loop (frame2.js:
//! 41362–41519). A key press starts it (`mini_scenario_cur` 0, frame2.js:
//! 26081–26092 and 27226–27285); in phase 0 it takes a grenade of the
//! chosen kind from the player's guns, or in multiplayer from the counts,
//! or ends; in phase 1 the grenade is put in the hand
//! ([`spawn_held_grenade`]); phases 1 to 7 swing the arms back and forth
//! and phase 7 lets go; after phase 15 the throw ends.
use crate::atom::{World, element, slot};
use crate::atom_life::{SleepTimer, wake_up_atom};
use crate::bone::turn_bone;
use crate::contact::{Event, Events, State};
use crate::integration::Gun;
use crate::level_variables::VariableValue;
use crate::map_load::level::ClipRef;
use crate::projectile::spawn_held_grenade;
use crate::script_value::ScriptValue;
use crate::trace::{ThinRectangles, trace_line_f_nopushers};
use crate::weapon_bar::update_weps;
use core::f64::consts::PI;
use pb2_js_number::{js_cos, js_sin};

/// `mini_scenario_cur` with no throw running, and the throw.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:41362–41366
const SCENARIO: (f64, f64) = (-1.0, 0.0);

/// The frag, portal and shield grenade kinds.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:41370, 41427, 41437
const GRENADE_KINDS: (f64, f64, f64) = (1.0, 2.0, 3.0);

/// The `netcode` from which a thrown grenade's kind is the pressed key's.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:41373–41373
const KEYED_NETCODE: f64 = 3.0;

/// The `wep` of a grenade.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:41389–41389
const GRENADE_WEAPON: f64 = -2.0;

/// Where a taken grenade's clip is put before it is removed.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:41394–41395
const AWAY: f64 = -10000.0;

/// The phases: the grenade goes in the hand, the arm swings up until,
/// swings back until, lets go at, and the throw ends after.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:41454–41510
const PHASES: (f64, f64, f64, f64, f64) = (1.0, 5.0, 7.0, 7.0, 15.0);

/// Reach of the swung arm from the head, from the body, the second arm's
/// lift and the grenade's speed share while swung and when let go.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:41463–41503
const SWING: (f64, f64, f64, f64, f64, f64) = (10.0, 30.0, 25.0, 40.0, 10.0, 15.0);

/// The `power` of the arm pulls.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:41463–41463
const ARM_PULL: f64 = 1.0;

/// The thrown grenade's state, globals of the original.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeldGrenade {
    /// The scenario running, `mini_scenario_cur` (`$HcT1р`): -1 where it
    /// is declared (frame2.js:4149) and at a level start (frame18.js:289).
    pub mini_scenario_cur: f64,
    /// Its phase, `mini_scenario_phase` (`$AcTес`): 0 where it is
    /// declared (frame2.js:4150).
    pub mini_scenario_phase: f64,
    /// Kind of the grenade whose key was pressed, `pressed_grenade_kind`
    /// (`$lIOo0о`): -1 where it is declared (frame2.js:26077), set by the
    /// keys at 27226, 27258 and 27282.
    pub pressed_grenade_kind: f64,
}

impl Default for HeldGrenade {
    fn default() -> Self {
        Self {
            mini_scenario_cur: SCENARIO.0,
            mini_scenario_phase: 0.0,
            pressed_grenade_kind: SCENARIO.0,
        }
    }
}

/// Run one tick of the local player's throw. `None` where the original
/// reads a missing character, gun, special or atom and throws.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:41362–41519
/// Flash: `onEnterFrame`, `flash/pb2_re34_fla/MainTimeline.as:36907`
///
/// # Incomplete
/// Where the player's `arm_nade` is not a number (a spectator's throw, as
/// `spawn_held_grenade` sets it only for the local player who plays), the
/// original writes the arrays' property `undefined`, which a `Vec` cannot
/// hold: this returns `None` there.
#[expect(clippy::float_cmp, reason = "Keep the original exact comparisons")]
pub fn update_held_grenade(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
) -> Option<()> {
    let (idle, throwing) = SCENARIO;
    if state.held_grenade.mini_scenario_cur != idle {
        if state.held_grenade.mini_scenario_cur == throwing {
            state.mc = slot(state.mp_myid).map_or(ClipRef::Undefined, ClipRef::Character);
            state.i3 = GRENADE_KINDS.0;
            if state.mp_mode {
                if state.netcode < KEYED_NETCODE {
                    let special = world
                        .mp_myspecials
                        .get(slot(state.mp_assigning_special)?)?
                        .as_ref()?;
                    state.i3 = special.nadekind;
                } else {
                    state.i3 = state.held_grenade.pressed_grenade_kind;
                }
            }
            if state.held_grenade.mini_scenario_phase == 0.0 {
                take_grenade(state, world, events)?;
            }
            swing(state, world, events)?;
            if state.held_grenade.mini_scenario_phase > PHASES.4 {
                state.held_grenade.mini_scenario_cur = idle;
            }
        }
        state.held_grenade.mini_scenario_phase += 1.0;
    }
    Some(())
}

/// Phase 0: take a grenade of kind `i3` from the player's guns, or in
/// multiplayer from the counts; with none the throw ends.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:41383–41451
#[expect(
    clippy::collapsible_if,
    clippy::float_cmp,
    clippy::unnecessary_semicolon,
    reason = "Keep the original nested tests and exact comparisons; the \
              semicolon keeps the `if` chain a statement"
)]
fn take_grenade(state: &mut State, world: &mut World, events: &mut Events) -> Option<()> {
    state.ok = true;
    state.i2 = 0.0;
    while state.i2 < state.gunstotal {
        let index = state.i2;
        let gun = world.guns.get(slot(index)?)?;
        if gun.io {
            if !gun.forcars {
                if gun.picken_by == state.mp_myid {
                    if gun.wep == GRENADE_WEAPON {
                        if gun.clip.nadekind == state.i3 {
                            remove_taken(state, world, events, index)?;
                            state.i2 = state.gunstotal;
                            state.ok = false;
                            update_weps(state, world, events)?;
                        }
                    }
                }
            }
        }
        state.i2 += 1.0;
    }
    if state.mp_mode {
        let (frag, portal, shield) = GRENADE_KINDS;
        if state.i3 == frag {
            if state.grenades_total > 0.0 {
                state.grenades_total -= 1.0;
                state.ok = false;
                update_weps(state, world, events)?;
            }
        } else if state.i3 == portal {
            if state.grenades_port_total > 0.0 {
                state.grenades_port_total -= 1.0;
                state.ok = false;
                update_weps(state, world, events)?;
            }
        } else if state.i3 == shield {
            if state.grenades_sh_total > 0.0 {
                state.grenades_sh_total -= 1.0;
                state.ok = false;
                update_weps(state, world, events)?;
            }
        };
    }
    if state.ok {
        state.held_grenade.mini_scenario_cur = SCENARIO.0;
        state.held_grenade.mini_scenario_phase = 0.0;
    }
    Some(())
}

/// The taken grenade's gun: in single player its clip goes away and the
/// slot becomes `new Object()` with only `io` false; in multiplayer it
/// fades and its slot is freed.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:41392–41407
///
/// # Quirk
/// The removed clip's `scaleX` (41396) is a display property of a clip no
/// longer shown; this crate keeps no `scaleX` of a gun.
#[expect(clippy::if_not_else, reason = "Keep the original branch order")]
fn remove_taken(state: &State, world: &mut World, events: &mut Events, index: f64) -> Option<()> {
    let gun = world.guns.get_mut(slot(index)?)?;
    if !state.mp_mode {
        gun.position_horizontal = AWAY;
        gun.position_vertical = AWAY;
        gun.clip.scale_y = VariableValue::Number(0.0);
        events.push(Event::RemoveGunClip(index));
        *gun = Gun {
            plain_object: Some(crate::integration::PlainObject::default()),
            ..Gun::default()
        };
        gun.io = false;
    } else {
        gun.clip.alpha = 0.0;
        gun.io = false;
    }
    Some(())
}

/// Phases 1 and on: the grenade goes in the hand, then the arms swing
/// while the player lives, and phase 7 lets go of the grenade.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:41454–41509
#[expect(clippy::float_cmp, reason = "Keep the original exact comparisons")]
fn swing(state: &mut State, world: &mut World, events: &mut Events) -> Option<()> {
    let (spawn_at, raise_until, swing_until, release_at, _) = PHASES;
    let (head_reach, head_lift, body_reach, arm_lift, swung_speed, released_speed) = SWING;
    let phase = state.held_grenade.mini_scenario_phase;
    if phase == spawn_at {
        spawn_held_grenade(state, world, events, state.i3, state.mp_myid)?;
    }
    let phase = state.held_grenade.mini_scenario_phase;
    if phase >= spawn_at {
        let me = slot(state.mp_myid)?;
        if !world.mens.get(me)?.dead {
            if phase < raise_until {
                let player = world.mens.get(me)?;
                let target = (
                    element(&world.atoms.ax, player.b_head_end)? + player.side * head_reach,
                    element(&world.atoms.ay, player.b_head_end)? + head_lift,
                );
                let arm = player.b_arm2;
                turn_bone(state, world, arm, target, me, ARM_PULL)?;
            } else if phase < swing_until {
                state.xx = world.mens.get(me)?.ang + PI;
                state.yy = js_cos(state.xx);
                state.xx = js_sin(state.xx);
                let player = world.mens.get(me)?;
                let target = (
                    element(&world.atoms.ax, player.b_body)? - state.xx * body_reach,
                    element(&world.atoms.ay, player.b_body)? - state.yy * body_reach,
                );
                let arm = player.b_arm2;
                turn_bone(state, world, arm, target, me, ARM_PULL)?;
            }
            state.xx = world.mens.get(me)?.ang + PI;
            state.yy = js_cos(state.xx);
            state.xx = js_sin(state.xx);
            if phase < swing_until {
                let player = world.mens.get(me)?;
                let target = (
                    element(&world.atoms.ax, player.b_head_end)? + player.side * head_reach,
                    element(&world.atoms.ay, player.b_body)? + arm_lift,
                );
                let arm = player.b_arm1;
                turn_bone(state, world, arm, target, me, ARM_PULL)?;
                let player = world.mens.get(me)?;
                let grenade = held_atom(player.arm_nade)?;
                let (toe, second_arm, body) = (player.b_toe, player.b_arm2, player.b_body);
                let from = (
                    element(&world.atoms.ax, toe)?,
                    element(&world.atoms.ay, toe)?,
                );
                let to = (
                    element(&world.atoms.ax, second_arm)?,
                    element(&world.atoms.ay, second_arm)?,
                );
                let is_clear = trace_line_f_nopushers(
                    state,
                    from.0,
                    from.1,
                    to.0,
                    to.1,
                    ThinRectangles::Test,
                )?;
                let source = if is_clear {
                    second_arm
                } else {
                    toe
                };
                let horizontal = element(&world.atoms.ax, source)?;
                *world.atoms.ax.get_mut(slot(grenade)?)? = horizontal;
                let vertical = element(&world.atoms.ay, source)?;
                *world.atoms.ay.get_mut(slot(grenade)?)? = vertical;
                let share = phase / release_at;
                let speed = -state.xx * swung_speed * share + element(&world.atoms.atox, body)?;
                *world.atoms.atox.get_mut(slot(grenade)?)? = speed;
                let speed = -state.yy * swung_speed * share + element(&world.atoms.atoy, body)?;
                *world.atoms.atoy.get_mut(slot(grenade)?)? = speed;
            }
            if phase == release_at {
                let player = world.mens.get(me)?;
                let grenade = held_atom(player.arm_nade)?;
                let body = player.b_body;
                let speed = -state.xx * released_speed + element(&world.atoms.atox, body)?;
                *world.atoms.atox.get_mut(slot(grenade)?)? = speed;
                let speed = -state.yy * released_speed + element(&world.atoms.atoy, body)?;
                *world.atoms.atoy.get_mut(slot(grenade)?)? = speed;
                wake_up_atom(world, grenade, SleepTimer::Reset)?;
            }
        }
    }
    Some(())
}

/// The atom of the grenade in the hand; `None` where `arm_nade` is not a
/// number (see the `# Incomplete` of [`update_held_grenade`]).
fn held_atom(arm_nade: ScriptValue) -> Option<f64> {
    match arm_nade {
        ScriptValue::Number(atom) => Some(atom),
        ScriptValue::Undefined | ScriptValue::Null | ScriptValue::Boolean(_) => None,
    }
}

/// `$HpООАA(n)`: with no throw running, a local player who lives, has
/// arms and is not a multiplayer spectator starts throw `n` at phase 0;
/// returns whether it started. A missing local player is the original's
/// `TypeError`: `None`.
///
/// Original: `$HpООАA`, game/scripts/frame2.js:26079–26101
#[expect(clippy::float_cmp, reason = "The original compares with `===`")]
pub fn start_mini_scenario(state: &mut State, world: &World, scenario: f64) -> Option<bool> {
    let (none, _) = SCENARIO;
    if state.held_grenade.mini_scenario_cur == none {
        let player = world.mens.get(slot(state.mp_myid)?)?;
        if player.dead || player.brk_arms || (state.mp_mode && state.mp_spectator) {
            return Some(false);
        }
        state.held_grenade.mini_scenario_cur = scenario;
        state.held_grenade.mini_scenario_phase = 0.0;
        return Some(true);
    }
    Some(false)
}
