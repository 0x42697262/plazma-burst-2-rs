//! The bot and half-bot control of `PlayerLogic`: the `else` of the local
//! player's controls (frame2.js:33948–34992). It revives teammates,
//! chooses guns, aims at and chases the hunted enemy, shares the hunt,
//! wanders, spots enemies, dodges projectiles and keeps its footing.
//!
//! Each private function is one contiguous block of the original, called
//! in source order. `index` is the player index, the original's `i`, and
//! `mc` is the character in that slot.
#![expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    clippy::if_not_else,
    clippy::manual_midpoint,
    clippy::similar_names,
    clippy::option_option,
    clippy::unnecessary_semicolon,
    reason = "Keep the original exact comparisons, nested tests, test order, \
              halved sums, the original's names, the null slots of puls \
              and statement ends"
)]
use crate::alert::{alerted, make_happy};
use crate::atom::{ElementKey, Projectile, World, element, slot};
use crate::bone::morph_with_time_scale;
use crate::contact::{Events, Player, State, Subject, js_max, js_min};
use crate::integration::Gun;
use crate::line_trace::{trace_ally_line, trace_line, trace_line_f};
use crate::physics::{dist2_d, math_abs, random_element};
use crate::player_logic::Center;
use crate::script_value::ScriptValue;
use crate::trace::{check_cross, trace_point, trace_point_no_ragdolls};
use crate::weapon::{calc_wep_priority, changed_gun};
use core::f64::consts::PI;
use pb2_js_number::{js_cos, js_pow, js_sin};

/// Match state in which bots stand still and the half-bot's keys are
/// ignored.
///
/// Original: `$ММ.$ОоcОMH`, game/scripts/libs/flash.js:43–43
const MATCH_STATE_TWO: f64 = 2.0;

/// Display frame of a bug swarm projectile.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:33974–33974
const BUG_FRAME: f64 = 14.0;

/// Weapon class of the defibrillator.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:33995–33995
const DEFIBRILLATOR_CLASS: f64 = 7.0;

/// The `cclass` values bots dodge by their path: the globals `$0НА0o`,
/// `$МA1ре` and `$OeесA`.
///
/// Original: game/scripts/frame2.js:4779–4781
const CROSSING_KINDS: [f64; 3] = [0.0, 1.0, 2.0];

/// The `cclass` values bots flee from within 150 units: the globals
/// `$АМeеM` and `$НТIТo`.
///
/// Original: game/scripts/frame2.js:4783 and 4785
const AREA_KINDS: [f64; 2] = [4.0, 6.0];

/// Debug texts of the bot logic, `game/_strings.js`.
const TRACE_START: &str = ":: 1 h";
/// Original: `$pOAMТ`, game/_strings.js.
const TRACE_SAME_TEAM: &str = "Attacking same team!";
/// Original: `$cНoрl`, game/_strings.js.
const TRACE_TARGET_DEAD: &str = "Cant is_firing - he is dead!";
/// Original: `$МА0HА`, game/_strings.js.
const TRACE_SELF: &str = "Cant is_firing myself!";
/// Original: `$eМpeA`, game/_strings.js.
const TRACE_END: &str = ":: 1 c";

/// The body atoms a bot looks for, the property names in the global
/// `$HeMpс` (frame2.js:7274–7281): every atom but the arms.
#[derive(Debug, Clone, Copy)]
enum BodyAtom {
    Toe,
    FirstLeg,
    SecondLeg,
    Body,
    HeadStart,
    HeadEnd,
}

impl BodyAtom {
    fn of(self, character: &Player) -> Option<f64> {
        match self {
            Self::Toe => character.b_toe,
            Self::FirstLeg => character.b_leg1,
            Self::SecondLeg => character.b_leg2,
            Self::Body => character.b_body,
            Self::HeadStart => character.b_head_start,
            Self::HeadEnd => character.b_head_end,
        }
    }
}

/// Original: `$HeMpс`, game/scripts/frame2.js:7274–7281
const SIGHT_ATOMS: [BodyAtom; 6] = [
    BodyAtom::Toe,
    BodyAtom::FirstLeg,
    BodyAtom::SecondLeg,
    BodyAtom::Body,
    BodyAtom::HeadStart,
    BodyAtom::HeadEnd,
];

fn character(world: &World, index: f64) -> Option<&Player> {
    world.mens.get(slot(index)?)
}

fn character_mut(world: &mut World, index: f64) -> Option<&mut Player> {
    world.mens.get_mut(slot(index)?)
}

fn gun(world: &World, index: f64) -> Option<&Gun> {
    world.guns.get(slot(index)?)
}

/// `puls[index]`; `Some(None)` where it is `null` or `undefined`.
fn projectile(world: &World, index: f64) -> Option<Option<&Projectile>> {
    Some(world.puls.get(slot(index)?).and_then(Option::as_ref))
}

fn atom_horizontal(world: &World, atom: impl ElementKey) -> Option<f64> {
    element(&world.atoms.ax, atom)
}

fn atom_vertical(world: &World, atom: impl ElementKey) -> Option<f64> {
    element(&world.atoms.ay, atom)
}

/// The bot and half-bot control: a character that is not a turret
/// (`botaction` 4), outside the frozen match state, that is a bot or the
/// local player driven as a half-bot. `was_firing` is the function's
/// local `$АеpOМТ`.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:33948–34992
pub fn control_bot(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    was_firing: &mut bool,
    center: &mut Center,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let mover = character(world, index)?;
    if mover.botaction == 4.0 {
        return Some(());
    }
    if state.mp_gamestate == MATCH_STATE_TWO {
        return Some(());
    }
    if mover.isplayer && !(state.mp_myid == index && state.mp_half_bot) {
        return Some(());
    }
    if state.debug_mode {
        events.debug_trace(TRACE_START);
    }
    reset_controls(state, world, index, was_firing)?;
    follow_bugs(state, world, index)?;
    revive_teammates(state, world, events, index)?;
    if state.bugs || state.injured {
        react_to_bugs(state, world, events, index)?;
    } else {
        change_weapon(state, world, events, index)?;
        state.ok = true;
        chase_hunted(state, world, events, index, center, clock)?;
    }
    if state.debug_mode {
        events.debug_trace(TRACE_END);
    }
    if state.ok {
        wander(state, world, index)?;
    }
    spot_enemies(state, world, events, index, clock)?;
    avoid_crowd(state, world, index)?;
    if character(world, index)?.incar == -1.0 {
        dodge_projectiles(state, world, events, index, clock)?;
    }
    unstick_walk(state, world, index)?;
    steer_half_bot(state, world, events, index, *was_firing)
}

/// Remember the fire button and clear the controls and the tick's flags.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:33958–33964
fn reset_controls(
    state: &mut State,
    world: &mut World,
    index: f64,
    was_firing: &mut bool,
) -> Option<()> {
    let mover = character_mut(world, index)?;
    *was_firing = mover.act_fire;
    mover.act_fire = false;
    state.bugs = false;
    state.injured = false;
    mover.act_movex = 0.0;
    mover.act_movey = 0.0;
    Some(())
}

/// Turn the aim halfway toward each enemy bug swarm within 100 units, for
/// a teammate of the local player or outside easy mode. The global `i2`
/// is the loop variable.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:33967–33981
fn follow_bugs(state: &mut State, world: &mut World, index: f64) -> Option<()> {
    let team = character(world, index)?.team;
    if team == character(world, state.mp_myid)?.team || !state.easy_mode {
        state.i2 = 0.0;
        while state.i2 <= state.pulsmax {
            if let Some(swarm) = projectile(world, state.i2)?.cloned() {
                if swarm.visible {
                    if character(world, swarm.master)?.team != team {
                        if swarm.current_frame == BUG_FRAME {
                            let mover = character(world, index)?;
                            let distance = dist2_d(
                                mover.position_horizontal,
                                mover.position_vertical,
                                swarm.position_horizontal,
                                swarm.position_vertical,
                            );
                            if distance < 100.0 {
                                state.bugs = true;
                                let mover = character_mut(world, index)?;
                                mover.tarx = (mover.tarx + swarm.position_horizontal) / 2.0;
                                mover.tary = (mover.tary + swarm.position_vertical) / 2.0;
                            }
                        }
                    }
                }
            }
            state.i2 += 1.0;
        }
    }
    Some(())
}

/// With revival on, or for an enemy of the local player: look for a
/// fallen, whole teammate within 400 units, or for itself when badly hurt,
/// and revive it with a defibrillator. The global `i2` is the loop
/// variable; a revival sets `injured`, which ends the loop.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:33983–34048
fn revive_teammates(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
) -> Option<()> {
    let team = character(world, index)?.team;
    let is_reviving = ((state.casual_mode || state.mp_mode) && state.auto_revive)
        || team != character(world, state.mp_myid)?.team;
    if is_reviving {
        let mover = character(world, index)?;
        if mover.hunt == -1.0
            || (state.mp_mode && mover.dying)
            || (state.pro_bots && mover.hunt != -1.0)
        {
            let start = if mover.dying {
                index
            } else {
                0.0
            };
            state.i2 = start;
            while state.i2 < state.playerstotal && !state.injured {
                revive_teammate(state, world, events, index)?;
                state.i2 += 1.0;
            }
        }
    }
    Some(())
}

/// One candidate `i2` of [`revive_teammates`].
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:33987–34047
fn revive_teammate(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
) -> Option<()> {
    let other = character(world, state.i2)?;
    let mover = character(world, index)?;
    if other.io {
        if other.team == mover.team {
            if other.dead || other.dying {
                let is_whole =
                    !other.brk_head && !other.brk_arms && !other.brk_legs && !other.brk_body;
                let is_self_in_need = state.i2 == index && {
                    let own = character(world, index)?;
                    own.hunt == -1.0 || own.hea <= 15.0
                };
                if is_whole || is_self_in_need {
                    let distance = dist2_d(
                        atom_horizontal(world, other.b_body)?,
                        atom_vertical(world, other.b_body)?,
                        mover.position_horizontal,
                        mover.position_vertical,
                    );
                    if distance < 400.0 {
                        state.ok = true;
                        take_defibrillator(state, world, events, index)?;
                        use_defibrillator(state, world, index)?;
                    }
                }
            }
        }
    }
    Some(())
}

/// Take a held defibrillator into the hands unless one is there already;
/// the local player in multiplayer only with a one in five draw. The
/// global `i3` is the loop variable and `ok` ends it.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:33994–34011
fn take_defibrillator(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
) -> Option<()> {
    let held = character(world, index)?.curwea;
    if held == -1.0 || gun(world, held)?.stat_class != DEFIBRILLATOR_CLASS {
        state.i3 = 0.0;
        while state.i3 < state.gunstotal && state.ok {
            let candidate = gun(world, state.i3)?;
            if candidate.io {
                if !candidate.forcars {
                    if candidate.stat_class == DEFIBRILLATOR_CLASS {
                        if candidate.picken_by == index {
                            state.ok = false;
                            let is_local = state.mp_mode && index == state.mp_myid;
                            if !is_local || state.random()? < 0.2 {
                                character_mut(world, index)?.curwea = state.i3;
                                changed_gun(state, world, events, index)?;
                            }
                        }
                    }
                }
            }
            state.i3 += 1.0;
        }
    }
    Some(())
}

/// With a defibrillator in hand, walk to the fallen teammate `i2`, aim at
/// it (at its leg for itself) and fire when within 100 units; mark it
/// revived and set `injured`.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:34013–34046
fn use_defibrillator(state: &mut State, world: &mut World, index: f64) -> Option<()> {
    let held = character(world, index)?.curwea;
    if held != -1.0 {
        if gun(world, held)?.stat_class == DEFIBRILLATOR_CLASS {
            let other = character(world, state.i2)?;
            let body_horizontal = atom_horizontal(world, other.b_body)?;
            let body_vertical = atom_vertical(world, other.b_body)?;
            let leg_horizontal = atom_horizontal(world, other.b_leg1)?;
            let leg_vertical = atom_vertical(world, other.b_leg1)?;
            let is_self = state.i2 == index;
            let mover = character_mut(world, index)?;
            if mover.position_horizontal < body_horizontal {
                mover.act_movex = 1.0;
            } else {
                mover.act_movex = -1.0;
            }
            mover.act_movey = 1.0;
            if is_self {
                mover.tarx = (mover.tarx + leg_horizontal) / 2.0;
                mover.tary = (mover.tary + leg_vertical + 20.0) / 2.0;
            } else {
                mover.tarx = (mover.tarx + body_horizontal) / 2.0;
                mover.tary = (mover.tary + body_vertical) / 2.0;
            }
            let distance = dist2_d(
                body_horizontal,
                body_vertical,
                mover.position_horizontal,
                mover.position_vertical,
            );
            if distance < 100.0 || is_self {
                mover.act_fire = true;
            }
            let other = character_mut(world, state.i2)?;
            other.deadtim = 0.0;
            other.alpha = 1.0;
            state.injured = true;
        }
    }
    Some(())
}

/// In bugs, drop the gun, or fight them with the psi blade: an enemy of
/// the local player, a one in twenty draw or `pro_bots` swings, or steps
/// back while reviving. Then clear `ok`.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:34050–34071
fn react_to_bugs(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
) -> Option<()> {
    if state.bugs {
        if character(world, index)?.curwea != -1.0 {
            character_mut(world, index)?.curwea = -1.0;
            changed_gun(state, world, events, index)?;
        } else {
            let is_enemy = character(world, index)?.team != character(world, state.mp_myid)?.team;
            if is_enemy || state.random()? > 0.95 || state.pro_bots {
                let mover = character_mut(world, index)?;
                if state.injured && mover.act_fire {
                    mover.act_movex = -mover.side;
                } else {
                    mover.act_fire = true;
                }
            }
        }
    }
    state.ok = false;
    Some(())
}

/// Now and then draw new aim offsets and reconsider the gun: drop it near
/// the aim point while hunting, or take the held gun of highest
/// [`calc_wep_priority`].
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:34075–34113
fn change_weapon(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
) -> Option<()> {
    let is_player = character(world, index)?.isplayer;
    let is_due = (is_player && state.random()? > 0.5) || (!is_player && state.random()? > 0.92);
    if is_due {
        let first = state.random()?;
        character_mut(world, index)?.rand = first;
        let second = state.random()?;
        character_mut(world, index)?.rand2 = second;
        let third = state.random()?;
        character_mut(world, index)?.rand3 = third;
        let is_local = index == state.mp_myid && state.mp_mode;
        if !is_local || state.random()? < 0.1 {
            let mover = character(world, index)?;
            if !mover.dying {
                let aim_distance = dist2_d(
                    mover.position_horizontal,
                    mover.position_vertical,
                    mover.tarx,
                    mover.tary,
                );
                if mover.curwea != -1.0 && aim_distance < 100.0 && mover.hunt != -1.0 {
                    character_mut(world, index)?.curwea = -1.0;
                    changed_gun(state, world, events, index)?;
                } else {
                    let is_unarmed_far = mover.curwea == -1.0 && aim_distance > 100.0;
                    if state.random()? > 0.8 || is_unarmed_far {
                        state.i2 = 0.0;
                        while state.i2 < state.gunstotal {
                            consider_gun(state, world, events, index)?;
                            state.i2 += 1.0;
                        }
                    }
                }
            }
        }
    }
    Some(())
}

/// Take gun `i2` when it is held by this character, not a vehicle gun,
/// not in hand, has a slot and ranks above the gun in hand; a change
/// ends the loop by setting `i2` to `gunstotal`.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:34096–34109
fn consider_gun(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
) -> Option<()> {
    let candidate = gun(world, state.i2)?;
    let held = character(world, index)?.curwea;
    if candidate.io {
        if candidate.picken_by == index {
            if !candidate.forcars {
                if state.i2 != held {
                    if candidate.wep > 0.0 {
                        let is_better = held == -1.0
                            || calc_wep_priority(state, world, held)?
                                < calc_wep_priority(state, world, state.i2)?;
                        if is_better {
                            character_mut(world, index)?.curwea = state.i2;
                            changed_gun(state, world, events, index)?;
                            state.i2 = state.gunstotal;
                        }
                    }
                }
            }
        }
    }
    Some(())
}

/// Chase the hunted enemy while it is in use.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:34120–34617
fn chase_hunted(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    center: &mut Center,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let hunt = character(world, index)?.hunt;
    if hunt != -1.0 {
        if character(world, hunt)?.io {
            aim_at_hunted(state, world, index)?;
            if may_attack(state, world, index)? {
                attack_hunted(state, world, index, center)?;
            } else {
                seek_line_or_gun(state, world, index)?;
            }
            share_hunt(state, world, events, index, clock)?;
            drop_hunt(state, world, events, index, clock)?;
        }
    }
    Some(())
}

/// Aim at the hunted enemy `mc2`: its distance from the arm in `xx`, the
/// gun class in `i3`, the aim point in `rx` and `ry` with the bot's
/// random offsets and the lead of its speed, then move the aim there.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:34123–34271
fn aim_at_hunted(state: &mut State, world: &mut World, index: f64) -> Option<()> {
    let hunt = character(world, index)?.hunt;
    state.mc2 = Some(Subject::Character(slot(hunt)?));
    let mover = character_mut(world, index)?;
    mover.act_movex = 0.0;
    mover.act_movey = 0.0;
    mover.last_contact += 1.0;
    let mover = character(world, index)?;
    let hunted = character(world, hunt)?;
    state.xx = dist2_d(
        atom_horizontal(world, mover.b_arm1)?,
        atom_vertical(world, mover.b_arm1)?,
        atom_horizontal(world, hunted.b_body)?,
        atom_vertical(world, hunted.b_body)?,
    );
    if mover.curwea != -1.0 {
        state.i3 = gun(world, mover.curwea)?.stat_class;
    } else {
        state.i3 = -1.0;
    }
    if hunted.hea > 0.0 && hunted.stability > 0.0 {
        if state.i3 != 2.0 {
            state.rx = hunted.position_horizontal - 30.0 + mover.rand * 60.0;
            state.ry = hunted.position_vertical + 10.0 - mover.rand2 * 102.0;
        } else {
            state.rx = hunted.position_horizontal - 20.0 + mover.rand * 40.0;
            state.ry = hunted.position_vertical - mover.rand2 * 82.0;
        }
        if !state.easy_mode || index == state.mp_myid {
            if state.xx < 270.0 {
                if mover.rand3 > 0.9 {
                    state.ry = hunted.position_vertical - 82.0;
                }
            }
        }
    } else {
        state.rx = atom_horizontal(world, hunted.b_body)? - 25.0 + mover.rand * 50.0;
        state.ry = atom_vertical(world, hunted.b_body)? - 25.0 + mover.rand2 * 50.0;
    }
    if hunted.incar == -1.0 {
        lead_aim(state, world, index)?;
    }
    see_hunted(state, world, index)?;
    track_hunted(state, world, index)
}

/// Lead the aim by the hunted enemy's speed over the bullet travel for
/// gun classes 0, 1, 4 and 6, and for class 0 aim past cover.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:34170–34203
fn lead_aim(state: &mut State, world: &World, index: f64) -> Option<()> {
    let mover = character(world, index)?;
    let hunted = character(world, mover.hunt)?;
    let toe_speed_horizontal = element(&world.atoms.atox, hunted.b_toe)?;
    let toe_speed_vertical = element(&world.atoms.atoy, hunted.b_toe)?;
    let arm_horizontal = atom_horizontal(world, mover.b_arm1)?;
    let arm_vertical = atom_vertical(world, mover.b_arm1)?;
    let body_horizontal = atom_horizontal(world, hunted.b_body)?;
    let body_vertical = atom_vertical(world, hunted.b_body)?;
    if state.i3 == 0.0 {
        state.rx += toe_speed_horizontal * state.xx / state.pspeed;
        state.ry += toe_speed_vertical * state.xx / state.pspeed;
        if !trace_line(
            state,
            world,
            mover.tarx,
            mover.tary,
            arm_horizontal,
            arm_vertical,
        )? {
            state.rx += (arm_horizontal - body_horizontal) / state.xx * 100.0;
            state.ry += (arm_vertical - body_vertical) / state.xx * 100.0;
        }
    }
    if state.i3 == 1.0 {
        state.rx += toe_speed_horizontal * state.xx / state.pspeed;
        state.ry += toe_speed_vertical * state.xx / state.pspeed;
    }
    if state.i3 == 4.0 || state.i3 == 6.0 {
        state.rx += toe_speed_horizontal * state.xx / state.pspeed;
        state.ry += toe_speed_vertical * state.xx / state.pspeed
            + (arm_vertical - body_vertical) * 0.5
            - math_abs(arm_horizontal - body_horizontal) * 0.5;
    }
    Some(())
}

/// `ok2`: the hunted enemy is in sight. Always with `pro_bots` unless the
/// reduced health setting in a single player campaign map; otherwise
/// when facing it, it is visible or driving, and the line is clear, or it
/// is within 100 units, or this is the local player.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:34210–34213
fn see_hunted(state: &mut State, world: &World, index: f64) -> Option<()> {
    if state.pro_bots && (!state.low_hps || state.force_custom_map || state.mp_mode) {
        state.ok2 = true;
    } else {
        let mover = character(world, index)?;
        let hunted = character(world, mover.hunt)?;
        let is_facing = (mover.side == 1.0 && mover.position_horizontal < state.rx + 100.0)
            || (mover.side == -1.0 && mover.position_horizontal > state.rx - 100.0);
        let is_seen = is_facing
            && (hunted.alpha > 0.1 || hunted.incar != -1.0)
            && trace_line(
                state,
                world,
                state.rx,
                state.ry,
                atom_horizontal(world, mover.b_arm1)?,
                atom_vertical(world, mover.b_arm1)?,
            )?;
        state.ok2 = is_seen || state.xx < 100.0 || index == state.mp_myid;
    }
    Some(())
}

/// Share of the aim kept per tick while the enemy is in sight: slow for
/// the local player in multiplayer and for bots in easy mode.
///
/// Original: arguments in `$0Мpеol`, game/scripts/frame2.js:34223–34246
fn sighted_aim_keep(state: &State, index: f64) -> f64 {
    if index == state.mp_myid && state.mp_mode {
        return 13.0 / 14.0;
    }
    if state.easy_mode && index != state.mp_myid {
        return 13.0 / 14.0;
    }
    1.0 / 2.0
}

/// In sight, or seen within `enemy_vis_tim`: count the time down, reset it
/// on sight, move the aim to `rx`, `ry` and clear `ok`. Out of sight:
/// move the aim slowly where the line is clear or the aim is far off, and
/// crouch.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:34215–34271
fn track_hunted(state: &mut State, world: &mut World, index: f64) -> Option<()> {
    let ok2 = state.ok2;
    let speed = state.thispulspeed;
    let mover = character(world, index)?;
    if mover.enemy_vis_tim > 0.0 || ok2 {
        let keep = sighted_aim_keep(state, index);
        let (rx, ry, gspeed2) = (state.rx, state.ry, state.gspeed2);
        let mover = character_mut(world, index)?;
        mover.enemy_vis_tim -= 1.0 * speed;
        if ok2 {
            mover.enemy_vis_tim = 45.0 / speed;
        }
        mover.tarx = morph_with_time_scale(mover.tarx, rx, keep, gspeed2);
        mover.tary = morph_with_time_scale(mover.tary, ry, keep, gspeed2);
        state.ok = false;
    } else {
        let arm_horizontal = atom_horizontal(world, mover.b_arm1)?;
        let arm_vertical = atom_vertical(world, mover.b_arm1)?;
        let is_clear = trace_line(
            state,
            world,
            state.rx,
            state.ry,
            arm_horizontal,
            arm_vertical,
        )?;
        let (rx, ry, gspeed2) = (state.rx, state.ry, state.gspeed2);
        let mover = character_mut(world, index)?;
        if is_clear {
            mover.tarx = morph_with_time_scale(mover.tarx, rx, 5.0 / 6.0, gspeed2);
            mover.tary = morph_with_time_scale(mover.tary, ry, 5.0 / 6.0, gspeed2);
        }
        if dist2_d(mover.tarx, mover.tary, rx, ry) > 500.0 {
            mover.tarx = morph_with_time_scale(mover.tarx, rx, 10.0 / 11.0, gspeed2);
            mover.tary = morph_with_time_scale(mover.tary, ry, 50.0 / 51.0, gspeed2);
        }
        mover.act_movey = 1.0;
    }
    Some(())
}

/// A ready gun or the psi blade in hand, not dying (outside easy mode a
/// dying bot sometimes fights) or in a vehicle, and standing or outside
/// easy mode. Short-circuits as the original does.
///
/// Original: condition in `$0Мpеol`, game/scripts/frame2.js:34276–34276
fn may_attack(state: &mut State, world: &World, index: f64) -> Option<bool> {
    let mover = character(world, index)?;
    let is_armed =
        (mover.curwea != -1.0 && gun(world, mover.curwea)?.ready) || mover.arm1_psi_visible;
    Some(
        is_armed
            && ((!mover.dying || (!state.easy_mode && state.random()? > 0.85))
                || mover.incar != -1.0)
            && (mover.stability >= -0.1 || !state.easy_mode),
    )
}

/// Attack: with the enemy in the clear line of fire and no ally in the
/// way, shoot or swing; otherwise, when healthy enough, look for a spot
/// with a clear line. `cx` holds the bot's range offset.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:34277–34418
fn attack_hunted(
    state: &mut State,
    world: &mut World,
    index: f64,
    center: &mut Center,
) -> Option<()> {
    let mover = character(world, index)?;
    center.horizontal = ScriptValue::Number(mover.rand3 * 200.0);
    let arm_horizontal = atom_horizontal(world, mover.b_arm1)?;
    let arm_vertical = atom_vertical(world, mover.b_arm1)?;
    let (tarx, tary) = (mover.tarx, mover.tary);
    let is_in_line_of_fire = !state.ok
        && ((trace_line(state, world, tarx, tary, arm_horizontal, arm_vertical)?
            || character(world, mover.hunt)?.alpha <= 0.1)
            && trace_ally_line(
                state,
                world,
                index,
                tarx,
                tary,
                arm_horizontal,
                arm_vertical,
            )?);
    if is_in_line_of_fire {
        fire_at_hunted(state, world, index, center)?;
    } else {
        let me = character(world, state.mp_myid)?;
        let mover = character(world, index)?;
        let is_healthy =
            (mover.hea > mover.hmax * 0.2 && mover.team != me.team) || mover.hea > mover.hmax * 0.5;
        if is_healthy {
            find_line_of_fire(state, world, index, center)?;
        }
    }
    Some(())
}

/// Shoot: with the psi blade, close in and swing when near; with a gun,
/// hold fire beyond its range, fire when the aim is on `rx`, `ry`, and
/// keep a distance by health.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:34284–34360
fn fire_at_hunted(
    state: &mut State,
    world: &mut World,
    index: f64,
    center: &mut Center,
) -> Option<()> {
    character_mut(world, index)?.last_contact = 0.0;
    let mover = character(world, index)?;
    let arm_horizontal = atom_horizontal(world, mover.b_arm1)?;
    let arm_vertical = atom_vertical(world, mover.b_arm1)?;
    let (rx, ry, cx) = (state.rx, state.ry, center.horizontal.to_number());
    if mover.curwea == -1.0 && mover.arm1_psi_visible {
        let mover = character_mut(world, index)?;
        if dist2_d(mover.tarx, mover.tary, arm_horizontal, arm_vertical) > 50.0 {
            if arm_horizontal > mover.tarx {
                mover.act_movex = -1.0;
            } else {
                mover.act_movex = 1.0;
            }
        }
        if dist2_d(mover.tarx, mover.tary, rx, ry) < 200.0 {
            let reach = dist2_d(
                rx,
                ry,
                mover.position_horizontal,
                mover.position_vertical - 41.0,
            );
            if reach < 70.0 {
                mover.act_fire = true;
            }
        }
    } else {
        let hunt = mover.hunt;
        shoot_gun(state, world, index, center)?;
        let hunted = character(world, hunt)?;
        let is_hunted_unarmed = hunted.curwea == -1.0 && !hunted.dying;
        let mover = character_mut(world, index)?;
        if mover.hea > mover.hmax * 0.5 {
            if dist2_d(mover.tarx, mover.tary, arm_horizontal, arm_vertical) > 250.0 + cx {
                if arm_horizontal > mover.tarx {
                    mover.act_movex = -1.0;
                } else {
                    mover.act_movex = 1.0;
                }
            }
        } else if dist2_d(mover.tarx, mover.tary, arm_horizontal, arm_vertical) < 350.0 + cx {
            if arm_horizontal < mover.tarx {
                mover.act_movex = -1.0;
            } else {
                mover.act_movex = 1.0;
            }
            if is_hunted_unarmed {
                mover.act_movex = -mover.act_movex;
            }
        }
    }
    Some(())
}

/// The gun part of [`fire_at_hunted`]: hold fire beyond range, otherwise
/// fire when the aim is close to `rx`, `ry`, the enemy is far and the
/// aim near enough, or the enemy is invisible.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:34306–34335
fn shoot_gun(state: &mut State, world: &mut World, index: f64, center: &mut Center) -> Option<()> {
    let (rx, ry, cx, xx) = (state.rx, state.ry, center.horizontal.to_number(), state.xx);
    let scale = state.game_scale;
    let mover = character(world, index)?;
    let is_beyond_range = (xx > 570.0 / scale + cx && state.easy_mode) || xx > 1400.0 / scale;
    if is_beyond_range {
        character_mut(world, index)?.act_fire = false;
        return Some(());
    }
    let aim_error = dist2_d(mover.tarx, mover.tary, rx, ry);
    let is_on_target = (state.i3 != 2.0 && aim_error < 50.0 + cx * 0.1)
        || (state.i3 == 2.0 && aim_error < 30.0)
        || (xx > 600.0 / scale && aim_error < 100.0 + cx)
        || character(world, mover.hunt)?.alpha <= 0.1;
    if !is_on_target {
        return Some(());
    }
    if index == state.mp_myid && state.mp_mode {
        if state.random()? < js_pow(0.8, state.gspeed) {
            character_mut(world, index)?.act_fire = true;
        }
    } else if state.easy_mode && index != state.mp_myid {
        if state.random()? < js_pow(0.2, state.gspeed) {
            character_mut(world, index)?.act_fire = true;
        }
    } else {
        let mover = character_mut(world, index)?;
        mover.tarx = rx;
        mover.tary = ry;
        mover.act_fire = true;
    }
    Some(())
}

/// Try spots around the arm, in the original order, for a clear line to
/// the aim point with no ally in the way, and move toward the first;
/// otherwise a random spot; otherwise toward the aim when `cx` is large.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:34365–34416
fn find_line_of_fire(
    state: &mut State,
    world: &mut World,
    index: f64,
    center: &mut Center,
) -> Option<()> {
    let (movex, movey) = choose_line_of_fire(state, world, index, center)?;
    let mover = character_mut(world, index)?;
    if let Some(value) = movex {
        mover.act_movex = value;
    }
    if let Some(value) = movey {
        mover.act_movey = value;
    }
    Some(())
}

/// The movement [`find_line_of_fire`] picks: horizontal, then vertical,
/// `None` where the original leaves the control alone.
fn choose_line_of_fire(
    state: &mut State,
    world: &World,
    index: f64,
    center: &mut Center,
) -> Option<(Option<f64>, Option<f64>)> {
    let mover = character(world, index)?;
    let arm_horizontal = atom_horizontal(world, mover.b_arm1)?;
    let arm_vertical = atom_vertical(world, mover.b_arm1)?;
    let (tarx, tary) = (mover.tarx, mover.tary);
    let cx = center.horizontal.to_number();
    let spread = 100.0 + mover.rand * 100.0;
    let raised = arm_vertical - 100.0 * mover.mobility;
    if trace_line(
        state,
        world,
        tarx,
        tary,
        arm_horizontal - spread - cx,
        arm_vertical,
    )? && trace_ally_line(
        state,
        world,
        index,
        tarx,
        tary,
        arm_horizontal,
        arm_vertical,
    )? {
        return Some((Some(-1.0), None));
    }
    if trace_line(
        state,
        world,
        tarx,
        tary,
        arm_horizontal + spread + cx,
        arm_vertical,
    )? && trace_ally_line(
        state,
        world,
        index,
        tarx,
        tary,
        arm_horizontal + 50.0 + cx,
        arm_vertical,
    )? {
        return Some((Some(1.0), None));
    }
    if trace_line(state, world, tarx, tary, arm_horizontal - spread, raised)?
        && trace_ally_line(
            state,
            world,
            index,
            tarx,
            tary,
            arm_horizontal - spread,
            raised,
        )?
    {
        return Some((Some(-1.0), Some(-1.0)));
    }
    if trace_line(state, world, tarx, tary, arm_horizontal + spread, raised)?
        && trace_ally_line(
            state,
            world,
            index,
            tarx,
            tary,
            arm_horizontal + spread,
            raised,
        )?
    {
        return Some((Some(1.0), Some(-1.0)));
    }
    if trace_line(state, world, tarx, tary, arm_horizontal, raised)?
        && trace_ally_line(state, world, index, tarx, tary, arm_horizontal, raised)?
    {
        return Some((None, Some(-1.0)));
    }
    let lowered = arm_vertical + 50.0;
    if mover.sit < 0.5
        && trace_line(state, world, tarx, tary, arm_horizontal, lowered)?
        && trace_ally_line(state, world, index, tarx, tary, arm_horizontal, lowered)?
    {
        return Some((None, Some(1.0)));
    }
    let random_horizontal = arm_horizontal + (mover.rand - 0.5) * 800.0;
    let random_vertical = arm_vertical - mover.rand2 * 200.0;
    if trace_line(
        state,
        world,
        arm_horizontal,
        arm_vertical,
        random_horizontal,
        random_vertical,
    )? && trace_line(state, world, tarx, tary, random_horizontal, random_vertical)?
        && trace_ally_line(
            state,
            world,
            index,
            tarx,
            tary,
            random_horizontal,
            random_vertical,
        )?
    {
        return Some(random_spot(mover.rand, mover.rand2));
    }
    Some(toward_aim(cx, tarx, mover.position_horizontal))
}

/// The random spot of [`find_line_of_fire`]: right or left by `rand`, up
/// when `rand2` is above one half.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:34401–34407
fn random_spot(rand: f64, rand2: f64) -> (Option<f64>, Option<f64>) {
    let movex = if rand > 0.5 {
        1.0
    } else {
        -1.0
    };
    let movey = if rand2 > 0.5 {
        Some(-1.0)
    } else {
        None
    };
    (Some(movex), movey)
}

/// The last resort of [`find_line_of_fire`]: walk toward the aim when
/// `cx` is above 80.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:34411–34415
fn toward_aim(cx: f64, tarx: f64, position_horizontal: f64) -> (Option<f64>, Option<f64>) {
    if cx > 80.0 {
        let movex = if tarx > position_horizontal {
            1.0
        } else {
            -1.0
        };
        return (Some(movex), None);
    }
    (None, None)
}

/// Not attacking: with a gun, step out of a blocked line to the enemy's
/// arm; unarmed, walk to the nearest free gun within 800 units its team
/// rule allows. The loop stores each gun in `mc2`, the nearest distance
/// in `xx` and its index in `i3`.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:34420–34484
fn seek_line_or_gun(state: &mut State, world: &mut World, index: f64) -> Option<()> {
    let mover = character(world, index)?;
    if mover.curwea != -1.0 {
        return step_out_of_cover(state, world, index);
    }
    state.i3 = -1.0;
    state.xx = 0.0;
    let hunted = character(world, mover.hunt)?;
    if hunted.incar == -1.0 {
        state.i2 = 0.0;
        while state.i2 < state.gunstotal {
            if gun(world, state.i2)?.io {
                walk_to_gun(state, world, index)?;
            }
            state.i2 += 1.0;
        }
    }
    Some(())
}

/// With the line from the body to the enemy's arm clear, try spots that
/// block it, in the original order.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:34424–34453
fn step_out_of_cover(state: &mut State, world: &mut World, index: f64) -> Option<()> {
    let mover = character(world, index)?;
    let hunted = character(world, mover.hunt)?;
    let body_horizontal = atom_horizontal(world, mover.b_body)?;
    let body_vertical = atom_vertical(world, mover.b_body)?;
    let arm_horizontal = atom_horizontal(world, hunted.b_arm1)?;
    let arm_vertical = atom_vertical(world, hunted.b_arm1)?;
    let rand3 = mover.rand3;
    if !trace_line(
        state,
        world,
        body_horizontal,
        body_vertical,
        arm_horizontal,
        arm_vertical,
    )? {
        return Some(());
    }
    let spots = [
        (
            body_horizontal + 30.0 + rand3 * 100.0,
            body_vertical,
            Some(1.0),
            None,
        ),
        (
            body_horizontal - 30.0 - rand3 * 100.0,
            body_vertical,
            Some(-1.0),
            None,
        ),
        (body_horizontal, body_vertical - 100.0, None, Some(-1.0)),
        (body_horizontal, body_vertical + 50.0, None, Some(1.0)),
        (
            body_horizontal - 200.0,
            body_vertical - 100.0,
            Some(-1.0),
            Some(-1.0),
        ),
        (
            body_horizontal + 200.0,
            body_vertical - 100.0,
            Some(1.0),
            Some(-1.0),
        ),
    ];
    for (horizontal, vertical, movex, movey) in spots {
        if !trace_line(
            state,
            world,
            horizontal,
            vertical,
            arm_horizontal,
            arm_vertical,
        )? {
            let mover = character_mut(world, index)?;
            if let Some(value) = movey {
                mover.act_movey = value;
            }
            if let Some(value) = movex {
                mover.act_movex = value;
            }
            return Some(());
        }
    }
    Some(())
}

/// Gun `i2`, stored in `mc2`: walk toward it when it is within 800 units,
/// no vehicle gun, free or held by a weak character, nearer than the best
/// so far, and its team rule allows it.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:34461–34482
fn walk_to_gun(state: &mut State, world: &mut World, index: f64) -> Option<()> {
    state.mc2 = Some(Subject::Gun(slot(state.i2)?));
    let candidate = gun(world, state.i2)?;
    let mover = character(world, index)?;
    state.yy = dist2_d(
        mover.position_horizontal,
        mover.position_vertical,
        candidate.position_horizontal,
        candidate.position_vertical,
    );
    if state.yy < 800.0 {
        if !candidate.forcars {
            let is_free =
                candidate.picken_by == -1.0 || character(world, candidate.picken_by)?.hea < 50.0;
            let is_nearest = state.i3 == -1.0 || state.yy < state.xx;
            let is_allowed = candidate.command == -1.0
                || (candidate.command != -1.0
                    && candidate.command == mover.team
                    && (mover.isplayer || character(world, state.mp_myid)?.team != mover.team));
            if is_free && is_nearest && is_allowed {
                let (gun_horizontal, gun_vertical) =
                    (candidate.position_horizontal, candidate.position_vertical);
                let mover = character_mut(world, index)?;
                if mover.position_horizontal < gun_horizontal - 20.0 {
                    mover.act_movex = 1.0;
                } else if mover.position_horizontal > gun_horizontal + 20.0 {
                    mover.act_movex = -1.0;
                } else if mover.position_vertical > gun_vertical {
                    mover.act_movey = -1.0;
                } else {
                    mover.act_movey = 1.0;
                }
                state.xx = state.yy;
                state.i3 = state.i2;
            }
        }
    }
    Some(())
}

/// With a one in two draw, tell each living teammate within 500 by 300
/// units in sight that hunts nobody about the hunt: alert it when it was
/// idle long, and when its contact is older than this bot's, give it the
/// hunt, a nearby aim and the shorter sight timer. `i2` is the loop
/// variable.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:34518–34559
fn share_hunt(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    if state.random()? > 0.5 {
        state.i2 = 0.0;
        while state.i2 < state.playerstotal {
            if state.i2 != index {
                share_hunt_with(state, world, events, index, clock)?;
            }
            state.i2 += 1.0;
        }
    }
    Some(())
}

/// One teammate `i2` of [`share_hunt`].
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:34523–34557
fn share_hunt_with(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let other = character(world, state.i2)?;
    let mover = character(world, index)?;
    let is_near = other.io
        && other.hea > 0.0
        && other.team == mover.team
        && other.hunt == -1.0
        && other.position_horizontal > mover.position_horizontal - 500.0
        && other.position_horizontal < mover.position_horizontal + 500.0
        && other.position_vertical > mover.position_vertical - 300.0
        && other.position_vertical < mover.position_vertical + 300.0;
    if !is_near {
        return Some(());
    }
    let is_seen = state.pro_bots
        || trace_line(
            state,
            world,
            other.position_horizontal,
            other.position_vertical - 50.0,
            mover.position_horizontal,
            mover.position_vertical - 50.0,
        )?;
    if is_seen {
        if other.last_contact > state.hunt_lost {
            alerted(state, world, events, slot(state.i2)?, clock)?;
        }
        let mover = Leader::of(character(world, index)?);
        let (last_contact, enemy_vis_tim) = {
            let source = character(world, index)?;
            (source.last_contact, source.enemy_vis_tim)
        };
        if character(world, state.i2)?.last_contact > last_contact + 10.0 {
            let first = state.random()?;
            let tarx = mover.tarx - 100.0 + first * 200.0;
            let other = character_mut(world, state.i2)?;
            other.last_contact = last_contact + 10.0;
            other.hunt = mover.hunt;
            other.tarx = tarx;
            let second = state.random()?;
            let other = character_mut(world, state.i2)?;
            other.tary = mover.tary - 50.0 + second * 100.0;
            if other.enemy_vis_tim > enemy_vis_tim {
                other.enemy_vis_tim = enemy_vis_tim;
            }
        }
    }
    Some(())
}

/// What `mc2` reads as at frame2.js:34579: a gun has no `dying`, `hea`,
/// `incar` or `dead`, and a barrel no `dying`, `io`, `incar` or `dead`,
/// which read `undefined` (NaN in comparisons).
#[derive(Debug, Clone, Copy)]
struct HuntedView {
    is_dying: bool,
    io: bool,
    hea: f64,
    incar: f64,
    is_dead: bool,
}

fn hunted_view(state: &State, world: &World) -> Option<HuntedView> {
    match state.mc2? {
        Subject::Character(index) => {
            let hunted = world.mens.get(index)?;
            Some(HuntedView {
                is_dying: hunted.dying,
                io: hunted.io,
                hea: hunted.hea,
                incar: hunted.incar,
                is_dead: hunted.dead,
            })
        }
        Subject::Gun(index) => Some(HuntedView {
            is_dying: false,
            io: world.guns.get(index)?.io,
            hea: f64::NAN,
            incar: f64::NAN,
            is_dead: false,
        }),
        Subject::Barrel(index) => Some(HuntedView {
            is_dying: false,
            io: false,
            hea: world.barrels.get(index)?.hea,
            incar: f64::NAN,
            is_dead: false,
        }),
        Subject::Vehicle(index) => {
            let hunted = world.vehicles.get(index)?;
            Some(HuntedView {
                is_dying: false,
                io: hunted.io,
                hea: hunted.hea,
                incar: f64::NAN,
                is_dead: hunted.dead,
            })
        }
        Subject::Decor(_) => Some(HuntedView {
            is_dying: false,
            io: false,
            hea: f64::NAN,
            incar: f64::NAN,
            is_dead: false,
        }),
    }
}

/// Drive toward the hunted enemy in a vehicle; drop a teammate; drop a
/// dead or gone `mc2` with a cheer; drop itself; drop a hunt without
/// contact for `hunt_lost` ticks.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:34561–34616
fn drop_hunt(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let mover = character(world, index)?;
    if mover.incar != -1.0 && !world.vehicles.get(slot(mover.incar)?)?.ecosystem {
        let hunted_horizontal = character(world, mover.hunt)?.position_horizontal;
        let mover = character_mut(world, index)?;
        if mover.position_horizontal < hunted_horizontal {
            mover.act_movex = 1.0;
        } else {
            mover.act_movex = -1.0;
        }
    }
    let mover = character(world, index)?;
    if character(world, mover.hunt)?.team == mover.team {
        if mover.team == 0.0 || state.pro_bots {
            character_mut(world, index)?.hunt = -1.0;
        }
        if state.debug_mode {
            events.debug_trace(TRACE_SAME_TEAM);
        }
    }
    let hunted = hunted_view(state, world)?;
    let is_enemy = character(world, index)?.team != character(world, state.mp_myid)?.team;
    let is_gone = (hunted.is_dying && (state.random()? > 0.9 && is_enemy))
        || !hunted.io
        || hunted.hea < -30.0
        || (hunted.hea <= 0.0 && hunted.incar != -1.0);
    if is_gone {
        if !state.pro_bots || hunted.is_dead {
            character_mut(world, index)?.hunt = -1.0;
        }
        if state.debug_mode {
            events.debug_trace(TRACE_TARGET_DEAD);
        }
        if character(world, index)?.botaction == 0.0 {
            let action = if state.random()? > 0.5 {
                2.0
            } else {
                3.0
            };
            character_mut(world, index)?.botaction = action;
        }
        make_happy(state, world, events, slot(index)?, clock)?;
    }
    let mover = character_mut(world, index)?;
    if mover.hunt == index {
        mover.hunt = -1.0;
        if state.debug_mode {
            events.debug_trace(TRACE_SELF);
        }
        if mover.botaction == 0.0 {
            mover.botaction = 3.0;
        }
    }
    if mover.last_contact > state.hunt_lost && !state.pro_bots {
        mover.hunt = -1.0;
        if mover.botaction == 0.0 {
            mover.botaction = 3.0;
        }
    }
    Some(())
}

/// With `ok` still set: follow the local player as its escort, or look
/// around while idle and, as a patroller, turn at ledges.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:34623–34708
fn wander(state: &mut State, world: &mut World, index: f64) -> Option<()> {
    let me = character(world, state.mp_myid)?;
    let mover = character(world, index)?;
    if mover.botaction == 1.0 && mover.team == me.team && me.hea > 0.0 {
        return follow_leader(state, world, index);
    }
    if mover.hunt == -1.0 {
        return look_around(state, world, index);
    }
    Some(())
}

/// The local player's values [`follow_leader`] reads. When the escort is
/// the local player itself (a half-bot), every read happens before the
/// function writes that property, so the copy reads as the original does.
#[derive(Debug, Clone, Copy)]
struct Leader {
    position_horizontal: f64,
    position_vertical: f64,
    side: f64,
    act_movey: f64,
    hunt: f64,
    act_fire: bool,
    tarx: f64,
    tary: f64,
}

impl Leader {
    fn of(character: &Player) -> Self {
        Self {
            position_horizontal: character.position_horizontal,
            position_vertical: character.position_vertical,
            side: character.side,
            act_movey: character.act_movey,
            hunt: character.hunt,
            act_fire: character.act_fire,
            tarx: character.tarx,
            tary: character.tary,
        }
    }
}

/// Keep beside the local player, ahead of it unless it crouches facing
/// the same way, swim to its height, crouch with it; aim with it when it
/// fights, otherwise look around.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:34627–34672
fn follow_leader(state: &mut State, world: &mut World, index: f64) -> Option<()> {
    let me = Leader::of(character(world, state.mp_myid)?);
    let side = character(world, index)?.side;
    let mut spot = me.position_horizontal + side * 100.0;
    if me.act_movey == 1.0 && me.side == side {
        spot = me.position_horizontal - side * 100.0;
    }
    let mover = character_mut(world, index)?;
    let is_away = math_abs(mover.position_horizontal - spot) * (js_sin(index) * 0.25 + 0.75)
        + math_abs(mover.position_vertical - me.position_vertical)
        > 100.0
        || math_abs(mover.position_horizontal - me.position_horizontal) < 30.0;
    if is_away {
        if mover.inwater {
            if mover.position_vertical > me.position_vertical {
                mover.act_movey = -1.0;
            } else {
                mover.act_movey = 1.0;
            }
        }
        if mover.position_horizontal > spot {
            mover.act_movex = -1.0;
        } else {
            mover.act_movex = 1.0;
        }
    } else if !mover.inwater {
        if me.side == mover.side {
            if me.act_movey != 1.0 {
                mover.act_movey = 1.0;
            }
        }
    }
    if me.hunt != -1.0 || me.act_fire {
        mover.tarx = (mover.tarx * 3.0 + me.tarx) / 4.0;
        mover.tary = (mover.tary * 3.0 + me.tary) / 4.0;
    } else {
        if mover.rand3 > 0.95 {
            mover.randtim = -mover.randtim;
            let draw = state.random()?;
            let mover = character_mut(world, index)?;
            mover.rand3 = draw * 0.95;
        }
        let mover = character_mut(world, index)?;
        if mover.randtim == 0.0 {
            mover.randtim = mover.side;
        }
        mover.tarx = (mover.tarx * 7.0
            + mover.position_horizontal
            + (mover.rand2 * 400.0 + 200.0) * mover.randtim)
            / 8.0;
        mover.tary = (mover.tary * 7.0 + mover.position_vertical - 50.0
            + (mover.rand3 * 100.0 - 50.0))
            / 8.0;
    }
    Some(())
}

/// Idle: a looking or patrolling bot sweeps its aim and a patroller walks
/// on where the floor ahead ends below a free wall; others look ahead.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:34678–34705
fn look_around(state: &mut State, world: &mut World, index: f64) -> Option<()> {
    let mover = character_mut(world, index)?;
    if mover.botaction == 2.0 || mover.botaction == 3.0 {
        if mover.rand3 > 0.95 {
            mover.randtim = -mover.randtim;
        } else {
            if mover.randtim == 0.0 {
                mover.randtim = mover.side;
            }
            mover.tarx =
                (mover.tarx * 10.0 + (mover.position_horizontal + mover.randtim * 200.0)) / 11.0;
            mover.tary = (mover.tary * 10.0
                + (mover.position_vertical - 41.0 + mover.rand2 * 100.0 - 50.0))
                / 11.0;
        }
        if mover.botaction == 3.0 {
            let side = mover.side;
            let horizontal = mover.position_horizontal;
            let vertical = mover.position_vertical;
            let is_ledge = !trace_point(state, world, horizontal + side * 50.0, vertical + 20.0)?
                || !trace_point(state, world, horizontal + side * 50.0, vertical + 150.0)?;
            if is_ledge {
                let is_walled =
                    trace_point(state, world, horizontal + side * 100.0, vertical - 40.0)?
                        || trace_point(state, world, horizontal + side * 100.0, vertical - 100.0)?;
                if is_walled {
                    character_mut(world, index)?.act_movex = side;
                }
            }
        }
    } else {
        mover.tarx = (mover.tarx * 10.0 + (mover.position_horizontal + mover.side * 200.0)) / 11.0;
        mover.tary = (mover.tary * 10.0 + (mover.position_vertical - 41.0)) / 11.0;
    }
    Some(())
}

/// Without a hunt, or standing idle, look for an enemy on screen in front
/// (anywhere with `pro_bots`) at a random body atom and hunt it when in
/// sight, alerting on a new hunt. `mc2` holds each candidate.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:34710–34754
fn spot_enemies(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let angle = state.random()? * PI;
    let offset_horizontal = js_sin(angle) * 0.5;
    let offset_vertical = js_cos(angle) * 0.5;
    let mover = character(world, index)?;
    let is_looking =
        mover.hunt == -1.0 || (mover.act_movex == 0.0 && mover.act_movey == 0.0 && !mover.act_fire);
    if is_looking {
        state.i2 = 0.0;
        while state.i2 < state.playerstotal {
            if state.i2 != index {
                if character(world, state.i2)?.io {
                    state.mc2 = Some(Subject::Character(slot(state.i2)?));
                    spot_enemy(
                        state,
                        world,
                        events,
                        index,
                        (offset_horizontal, offset_vertical),
                        clock,
                    )?;
                }
            }
            state.i2 += 1.0;
        }
    }
    Some(())
}

/// One candidate `i2` of [`spot_enemies`]; `offset` is the local
/// `xx`, `yy` pair that moves the looked-at point within the atom.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:34720–34753
fn spot_enemy(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    offset: (f64, f64),
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let other = character(world, state.i2)?;
    let mover = character(world, index)?;
    let range_horizontal = state.hscreen_x * 1.5 / state.game_scale;
    let range_vertical = state.hscreen_y * 1.5 / state.game_scale;
    let is_on_screen = other.hea > 0.0
        && !other.dying
        && other.position_horizontal > mover.position_horizontal - range_horizontal
        && other.position_horizontal < mover.position_horizontal + range_horizontal
        && other.position_vertical > mover.position_vertical - range_vertical
        && other.position_vertical < mover.position_vertical + range_vertical;
    if !is_on_screen {
        return Some(());
    }
    let is_ahead = (other.position_horizontal > mover.position_horizontal - 100.0
        && mover.side > 0.0)
        || (other.position_horizontal < mover.position_horizontal + 100.0 && mover.side < 0.0)
        || state.pro_bots;
    if is_ahead {
        if other.team != mover.team {
            let atom = random_element(state, &SIGHT_ATOMS)?.of(other);
            let radius = element(&world.atoms.arad, atom)?;
            let from_horizontal = atom_horizontal(world, atom)? + offset.0 * radius;
            let from_vertical = atom_vertical(world, atom)? + offset.1 * radius;
            let is_seen = state.pro_bots || {
                let head_horizontal = atom_horizontal(world, mover.b_head_start)?;
                let head_vertical = atom_vertical(world, mover.b_head_start)?;
                let to_horizontal = head_horizontal - 30.0 + state.random()? * 60.0;
                let to_vertical = head_vertical - 30.0 + state.random()? * 60.0;
                trace_line(
                    state,
                    world,
                    from_horizontal,
                    from_vertical,
                    to_horizontal,
                    to_vertical,
                )?
            };
            if is_seen {
                if character(world, index)?.hunt == -1.0 {
                    alerted(state, world, events, slot(index)?, clock)?;
                }
                character_mut(world, index)?.hunt = state.i2;
            }
        }
    }
    Some(())
}

/// Unless reviving, count teammates (up) and enemies in sight (down) on
/// screen in the globals `i4` and `i3`, the last enemy not hunted; when
/// outnumbered by two, back away from that enemy and stand up.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:34756–34793
fn avoid_crowd(state: &mut State, world: &mut World, index: f64) -> Option<()> {
    if state.injured {
        return Some(());
    }
    state.i4 = 0.0;
    state.i3 = 0.0;
    state.i2 = 0.0;
    while state.i2 < state.playerstotal {
        if state.i2 != index {
            if character(world, state.i2)?.io {
                state.mc2 = Some(Subject::Character(slot(state.i2)?));
                count_crowd(state, world, index)?;
            }
        }
        state.i2 += 1.0;
    }
    if state.i4 < -1.0 {
        let enemy_horizontal = character(world, state.i3)?.position_horizontal;
        let mover = character_mut(world, index)?;
        if mover.position_horizontal > enemy_horizontal {
            mover.act_movex = 1.0;
        } else {
            mover.act_movex = -1.0;
        }
        if mover.act_movey == 1.0 {
            mover.act_movey = 0.0;
        }
    }
    Some(())
}

/// One character `i2` of [`avoid_crowd`].
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:34764–34781
fn count_crowd(state: &mut State, world: &World, index: f64) -> Option<()> {
    let other = character(world, state.i2)?;
    let mover = character(world, index)?;
    let range_horizontal = state.screen_x / state.game_scale;
    let range_vertical = state.screen_y / state.game_scale;
    let is_on_screen = other.io
        && other.hea > 0.0
        && !other.dying
        && other.position_horizontal > mover.position_horizontal - range_horizontal
        && other.position_horizontal < mover.position_horizontal + range_horizontal
        && other.position_vertical > mover.position_vertical - range_vertical
        && other.position_vertical < mover.position_vertical + range_vertical;
    if is_on_screen {
        let is_counted = other.team == mover.team
            || trace_line(
                state,
                world,
                other.position_horizontal - 25.0,
                other.position_vertical - 41.0,
                atom_horizontal(world, mover.b_head_start)?,
                atom_vertical(world, mover.b_head_start)?,
            )?;
        if is_counted {
            if other.team != mover.team {
                state.i4 -= 1.0;
                if state.i2 != mover.hunt {
                    state.i3 = state.i2;
                }
            } else {
                state.i4 += 1.0;
            };
        }
    }
    Some(())
}

/// On foot: duck or jump enemy bullets crossing the body, flee grenades
/// and hunt their shooters, swing the psi blade at a near projectile,
/// then keep footing out of water. `ok` turns false and `i4` holds the
/// projectile when one is dodged.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:34796–34925
fn dodge_projectiles(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    state.ok = true;
    state.i4 = -1.0;
    state.i2 = 0.0;
    while state.i2 <= state.pulsmax {
        if let Some(shot) = projectile(world, state.i2)?.cloned() {
            if shot.visible {
                if character(world, shot.master)?.team != character(world, index)?.team {
                    if shot.master >= 0.0 {
                        react_to_projectile(state, world, events, index, &shot, clock)?;
                    }
                }
            }
        }
        state.i2 += 1.0;
    }
    if !state.ok {
        if state.i4 >= 0.0 && state.i4 <= state.pulsmax {
            let mover = character(world, index)?;
            if mover.curwea == -1.0 && mover.arm1_psi_visible {
                if state.random()? < js_pow(0.3, state.gspeed) {
                    let shot = projectile(world, state.i4)??;
                    let distance = dist2_d(
                        atom_horizontal(world, mover.b_arm1)?,
                        atom_vertical(world, mover.b_arm1)?,
                        shot.position_horizontal,
                        shot.position_vertical,
                    );
                    if distance < 150.0 {
                        character_mut(world, index)?.act_fire = true;
                    }
                }
            }
        }
    }
    if !character(world, index)?.inwater {
        keep_footing(state, world, index)?;
    }
    Some(())
}

/// Hunt the shooter `master` when it lives and the bot hunts nobody,
/// alerting first.
fn hunt_shooter(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    master: f64,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    if !character(world, master)?.dead {
        if character(world, index)?.hunt == -1.0 {
            alerted(state, world, events, slot(index)?, clock)?;
            character_mut(world, index)?.hunt = master;
        }
    }
    Some(())
}

/// One enemy projectile `i2` of [`dodge_projectiles`].
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:34804–34866
fn react_to_projectile(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    shot: &Projectile,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let (shot_horizontal, shot_vertical) = (shot.position_horizontal, shot.position_vertical);
    if CROSSING_KINDS.contains(&shot.cclass) {
        let mover = character(world, index)?;
        let is_ahead = (shot_horizontal > mover.position_horizontal && mover.side > 0.0)
            || (shot_horizontal < mover.position_horizontal && mover.side < 0.0);
        let is_seen = is_ahead && {
            let head_horizontal = atom_horizontal(world, mover.b_head_start)?;
            let head_vertical = atom_vertical(world, mover.b_head_start)?;
            trace_line(
                state,
                world,
                shot_horizontal,
                shot_vertical,
                head_horizontal,
                head_vertical,
            )?
        };
        if is_seen {
            let (horizontal, vertical) = (mover.position_horizontal, mover.position_vertical);
            let shot_index = state.i2;
            let is_low = check_cross(
                state,
                shot_horizontal,
                shot_vertical,
                shot_horizontal + shot.spx * 10.0,
                shot_vertical + shot.spy * 10.0,
                horizontal,
                vertical,
                horizontal,
                vertical - 60.0,
                shot_index,
            );
            if is_low {
                character_mut(world, index)?.act_movey = -1.0;
                hunt_shooter(state, world, events, index, shot.master, clock)?;
                state.ok = false;
                state.i4 = state.i2;
            }
            let mover = character(world, index)?;
            let (horizontal, vertical) = (mover.position_horizontal, mover.position_vertical);
            let is_high = check_cross(
                state,
                shot_horizontal - shot.spx * 5.0,
                shot_vertical - shot.spy * 5.0,
                shot_horizontal + shot.spx * 20.0,
                shot_vertical + shot.spy * 20.0,
                horizontal,
                vertical - 60.0,
                horizontal,
                vertical - 102.0,
                shot_index,
            );
            if is_high {
                character_mut(world, index)?.act_movey = 1.0;
                hunt_shooter(state, world, events, index, shot.master, clock)?;
                state.ok = false;
                state.i4 = state.i2;
            }
        }
    }
    if AREA_KINDS.contains(&shot.cclass) {
        flee_area(state, world, events, index, shot, clock)?;
    }
    let mover = character(world, index)?;
    if mover.hunt == -1.0 {
        let head_horizontal = atom_horizontal(world, mover.b_head_start)?;
        let head_vertical = atom_vertical(world, mover.b_head_start)?;
        if dist2_d(
            head_horizontal,
            head_vertical,
            shot_horizontal,
            shot_vertical,
        ) < 350.0
        {
            let is_ahead = (shot_horizontal > mover.position_horizontal && mover.side == 1.0)
                || (shot_horizontal < mover.position_horizontal && mover.side == -1.0);
            if is_ahead {
                if trace_line(
                    state,
                    world,
                    head_horizontal,
                    head_vertical,
                    shot_horizontal,
                    shot_vertical,
                )? {
                    if !character(world, shot.master)?.dead {
                        alerted(state, world, events, slot(index)?, clock)?;
                        character_mut(world, index)?.hunt = shot.master;
                    }
                }
            }
        }
    }
    Some(())
}

/// Run from a grenade or mine within 150 units in sight, jump now and
/// then, and hunt its shooter.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:34836–34857
fn flee_area(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    shot: &Projectile,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let (shot_horizontal, shot_vertical) = (shot.position_horizontal, shot.position_vertical);
    let mover = character(world, index)?;
    let is_near = mover.position_horizontal > shot_horizontal - 150.0
        && mover.position_horizontal < shot_horizontal + 150.0
        && mover.position_vertical > shot_vertical - 150.0
        && mover.position_vertical < shot_vertical + 150.0;
    if is_near {
        let head_horizontal = atom_horizontal(world, mover.b_head_start)?;
        let head_vertical = atom_vertical(world, mover.b_head_start)?;
        if trace_line(
            state,
            world,
            head_horizontal,
            head_vertical,
            shot_horizontal,
            shot_vertical,
        )? {
            let mover = character_mut(world, index)?;
            if mover.position_horizontal > shot_horizontal {
                mover.act_movex = 1.0;
            } else {
                mover.act_movex = -1.0;
            }
            if state.random()? > 0.9 {
                character_mut(world, index)?.act_movey = -1.0;
            }
            hunt_shooter(state, world, events, index, shot.master, clock)?;
        }
    }
    Some(())
}

/// Jump a gap ahead or turn back from it, step toward the side with
/// ground when falling, and jump or stop at a wall or when stuck.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:34881–34925
fn keep_footing(state: &mut State, world: &mut World, index: f64) -> Option<()> {
    let mover = character(world, index)?;
    let toe_horizontal = atom_horizontal(world, mover.b_toe)?;
    let toe_vertical = atom_vertical(world, mover.b_toe)?;
    let tox = mover.tox;
    let movex = mover.act_movex;
    let is_gap_ahead = trace_line_f(
        state,
        world,
        toe_horizontal + movex * 50.0,
        toe_vertical - 50.0,
        toe_horizontal + movex * 100.0 + tox * 10.0,
        toe_vertical + 250.0,
    )?;
    if is_gap_ahead {
        let is_clear_ahead = trace_line_f(
            state,
            world,
            toe_horizontal + movex * 50.0,
            toe_vertical + 25.0,
            toe_horizontal + movex * 150.0,
            toe_vertical + 25.0,
        )?;
        let mover = character_mut(world, index)?;
        if is_clear_ahead {
            mover.act_movey = -1.0;
        } else {
            mover.act_movex = -mover.act_movex;
            if mover.act_movey == -1.0 {
                mover.act_movey = 0.0;
            }
        }
    }
    let is_falling = trace_line_f(
        state,
        world,
        toe_horizontal,
        toe_vertical - 50.0,
        toe_horizontal + tox * 10.0,
        toe_vertical + 250.0,
    )?;
    if is_falling {
        let is_right_open = trace_line_f(
            state,
            world,
            toe_horizontal,
            toe_vertical - 50.0,
            toe_horizontal + tox * 10.0 + 100.0,
            toe_vertical + 250.0,
        )?;
        if !is_right_open {
            character_mut(world, index)?.act_movex = 1.0;
        }
        let is_left_open = trace_line_f(
            state,
            world,
            toe_horizontal,
            toe_vertical - 50.0,
            toe_horizontal + tox * 10.0 - 100.0,
            toe_vertical + 250.0,
        )?;
        if !is_left_open {
            character_mut(world, index)?.act_movex = -1.0;
        }
    }
    let movex = character(world, index)?.act_movex;
    if movex != 0.0 {
        let is_blocked =
            !trace_point_no_ragdolls(state, toe_horizontal + movex * 50.0, toe_vertical + 5.0)?
                || (math_abs(tox) < 4.0 && state.random()? > 0.9);
        if is_blocked {
            let is_low_wall =
                trace_point_no_ragdolls(state, toe_horizontal + movex * 50.0, toe_vertical - 70.0)?
                    || trace_point_no_ragdolls(
                        state,
                        toe_horizontal + movex * 50.0,
                        toe_vertical - 170.0,
                    )?;
            let mover = character_mut(world, index)?;
            if is_low_wall {
                mover.act_movey = -1.0;
            } else {
                mover.act_movex = 0.0;
            }
        }
    }
    Some(())
}

/// An escort walking on dry land that has not moved for more than 5
/// ticks of time jumps; `walk_x` and `walk_bug` remember the place.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:34927–34948
fn unstick_walk(state: &State, world: &mut World, index: f64) -> Option<()> {
    let mover = character_mut(world, index)?;
    if mover.botaction == 1.0 {
        if !mover.inwater {
            if mover.act_movex != 0.0 {
                let position = ScriptValue::Number(mover.position_horizontal);
                if position.strictly_equals(mover.walk_x) {
                    if mover.walk_bug.is_loosely_null() {
                        mover.walk_bug = ScriptValue::Number(0.0);
                    }
                    mover.walk_bug = ScriptValue::Number(mover.walk_bug.to_number() + state.gspeed);
                    if mover.walk_bug.to_number() > 5.0 {
                        mover.act_movey = -1.0;
                    }
                } else {
                    mover.walk_bug = ScriptValue::Number(0.0);
                    mover.walk_x = position;
                };
            }
        }
    }
    Some(())
}

/// The local player as a half-bot: the mouse aims while the button is
/// held, the keys override the bot's movement, the frozen state stops
/// it, and in multiplayer the aim is clamped to 800 by 400 units and a
/// new shot is announced.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:34950–34990
fn steer_half_bot(
    state: &State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    was_firing: bool,
) -> Option<()> {
    if state.mp_half_bot {
        if index == state.mp_myid {
            let mover = character_mut(world, index)?;
            if state.is_fire_held {
                mover.tarx = (state.mouse_x - state.game_horizontal) / state.game_scale;
                mover.tary = (state.mouse_y - state.game_vertical) / state.game_scale;
            }
            if state.key_up {
                mover.act_movey = -1.0;
            } else if state.key_down {
                mover.act_movey = 1.0;
            }
            if state.key_left {
                mover.act_movex = -1.0;
            } else if state.key_right {
                mover.act_movex = 1.0;
            }
            if state.mp_gamestate == MATCH_STATE_TWO {
                mover.act_movex = 0.0;
                mover.act_movey = 0.0;
            }
            if state.mp_mode {
                mover.tarx = js_max(
                    mover.position_horizontal - 800.0,
                    js_min(mover.tarx, mover.position_horizontal + 800.0),
                );
                mover.tary = js_max(
                    mover.position_vertical - 400.0,
                    js_min(mover.tary, mover.position_vertical + 400.0),
                );
                if !was_firing && mover.act_fire {
                    if !state.mp_favor_the_shooter {
                        events.announce_shot(state.mp_myid, mover.tarx, mover.tary);
                    }
                }
            }
        }
    }
    Some(())
}
