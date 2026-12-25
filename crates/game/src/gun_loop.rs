//! The gun loop of the game loop (frame2.js:40525–41071): each gun in use
//! thinks, reloads, and near the view or held follows its holder's hand
//! or hangs on its body, may be dropped, fades out on the ground, is
//! picked up, and aims its laser ray.
use crate::atom::{ElementKey, World, element, slot};
use crate::atom_life::{SleepTimer, wake_up_atom};
use crate::bone::snap_bone;
use crate::contact::{Event, Events, Player, State, Subject};
use crate::frame::FrameLocals;
use crate::gun_frame::{READY_FRAME, goto_and_stop, next_frame, set_mc_frame};
use crate::gun_pickup::{
    GRENADE_KINDS, GRENADE_WEAPON, NOBODY, destroy_gun, finish_reload, is_reduced_mode,
    pick_up_gun, place_from_atoms, set_picken_by,
};
use crate::gun_script::think_now;
use crate::integration::Gun;
use crate::level_variables::VariableValue;
use crate::line_trace::trace_line;
use crate::map_load::level::{ClipRef, Level};
use crate::physics::dist2_d;
use crate::script_value::{ScriptValue, read, write};
use crate::trace::check_cross_simple_opti;
use crate::weapon::changed_gun;
use core::f64::consts::PI;
use pb2_js_number::{js_atan2, js_cos, js_floor, js_sin};

/// Distance within which a player keeps an unheld gun of a multiplayer
/// match from being made anew.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:40543–40544
const RELOAD_GUARD: f64 = 800.0;

/// Distance along the back of a gun hung there, per unit of scale.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:40701–40702
const BACK_OFFSET: f64 = 15.0;

/// The `attachment` values: toe and leg, back, head, head start, body.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:40693–40713
const ATTACHMENTS: [f64; 5] = [0.0, 1.0, 2.0, 3.0, 4.0];

/// Stability below which an unstable bot may drop its gun.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:40746–40746
const DROP_STABILITY: f64 = -0.2;

/// Chance per tick of `gspeed` that a dying or unstable bot drops its gun.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:40746–40746
const DROP_CHANCE: f64 = 0.01;

/// Push of a dead holder's gun, per atom.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:40759–40763
const DROP_PUSH: (f64, f64) = (1.0, 2.0);

/// `amat` of a held gun's atoms, and of an unheld one's.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:40793, 40878
const GUN_MATERIALS: (f64, f64) = (-1.0, 2.0);

/// Ticks after which an unheld gun fades, under stress and otherwise,
/// and its fade per tick.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:40816–40822
const FADE: [(f64, f64); 2] = [(200.0, 0.4), (400.0, 0.1)];

/// Opacity of a gun lying where it is kept.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:40833–40834
const OPAQUE: f64 = 1.0;

/// Least stability of a character that picks a gun up.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:40865–40865
const PICK_STABILITY: f64 = -0.5;

/// Reach of a pickup: to the sides, above and below the character.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:40869–40872
const PICK_REACH: (f64, f64, f64) = (40.0, 90.0, 30.0);

/// Length of the laser ray, and the height of a character it hits.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:40908–40923
const RAY: (f64, f64) = (3000.0, 81.0);

/// Blink period of the status lamp in `fps_now` units, its half, and the
/// lamp frames: off, on and blinking.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:40994, 41052
const LAMP: (f64, f64, [f64; 3]) = (64.0, 32.0, [1.0, 2.0, 3.0]);

fn gun(world: &World, index: f64) -> Option<&Gun> {
    world.guns.get(slot(index)?)
}

fn gun_mut(world: &mut World, index: f64) -> Option<&mut Gun> {
    world.guns.get_mut(slot(index)?)
}

fn character(world: &World, index: f64) -> Option<&Player> {
    world.mens.get(slot(index)?)
}

fn atom(list: &[f64], index: impl ElementKey) -> Option<f64> {
    element(list, index)
}

fn atom_mut(list: &mut [f64], index: impl ElementKey) -> Option<&mut f64> {
    list.get_mut(slot(index)?)
}

/// The tick speed of a gun: the local player's own for its gun.
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
fn gun_speed(state: &State, holder: f64) -> f64 {
    if holder == state.mp_myid {
        state.gspeed2
    } else {
        state.gspeed
    }
}

/// Run each gun in use; the loop variable is the frame's local `i`.
/// `frame_time` is the frame's time stamp; `clock` is `getTimer()`.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:40525–41071
///
/// # Incomplete
/// - Where a multiplayer app would make an unheld gun anew
///   (frame2.js:40549–40550), `$еАеО1` (8574–9134) is not translated: this
///   returns `None`.
/// - Where the trigger runner [`crate::trigger::exec_trigger`] stops in a
///   gun's `onreload` (40570): this returns `None`.
/// - A gun hung on the body (`attachment` 4, 40715) passes the character
///   object as the atom whose speed it takes, so `atox` and `atoy` of its
///   atom become `undefined`, which the number arrays of this crate cannot
///   hold: this returns `None` there.
/// - The frame scripts of [`crate::gun_frame`] that are not translated.
pub fn update_guns(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    locals: &mut FrameLocals,
    frame_time: f64,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    let mut index = 0.0;
    locals.loop_index = Some(index);
    while index < state.gunstotal {
        if gun(world, index)?.io {
            update_gun(
                state, world, level, events, locals, index, frame_time, clock,
            )?;
        }
        index += 1.0;
        locals.loop_index = Some(index);
    }
    Some(())
}

/// The loop body for a gun in use.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:40527–41071
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original loose comparisons and nested tests"
)]
fn update_gun(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    locals: &mut FrameLocals,
    index: f64,
    frame_time: f64,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    let gun_slot = slot(index)?;
    let current = gun(world, index)?;
    if let Some(script) = current.clip.think_now {
        let speed = gun_speed(state, current.picken_by) * current.speed_multiplier;
        think_now(script, state, gun_mut(world, index)?, events, speed)?;
    }
    if !gun(world, index)?.ready {
        crate::trigger::shared_clock(clock, |now| {
            reload(state, world, level, events, now, locals, index)
        })?;
    }
    let current = gun(world, index)?;
    if current.ready {
        if current.current_frame != READY_FRAME {
            goto_and_stop(state, world, events, gun_slot, READY_FRAME)?;
            gun_mut(world, index)?.floatframe = READY_FRAME;
        }
    }
    let current = gun(world, index)?;
    let front = current.b_p1;
    let is_on_screen = atom(&world.atoms.ax, front)? > state.render_min_x
        && atom(&world.atoms.ax, front)? < state.render_max_x
        && atom(&world.atoms.ay, front)? > state.render_min_y
        && atom(&world.atoms.ay, front)? < state.render_max_y;
    let is_held_active =
        current.picken_by != -1.0 && read(&world.atoms.aactive, current.picken_by).is_truthy();
    if is_on_screen || state.firstframe || is_held_active {
        update_shown_gun(state, world, events, locals, index, frame_time, clock)?;
    } else {
        write(
            &mut world.atoms.aactive,
            index + state.owner_base_guns,
            ScriptValue::Boolean(false),
        )?;
        let hidden = gun_mut(world, index)?;
        if hidden.clip.visible {
            hidden.clip.visible = false;
        }
    }
    if gun(world, index)?.clip.has_ray {
        aim_ray(state, world, events, locals, index)?;
    }
    Some(())
}

/// A gun that is not ready: in a multiplayer app an unheld gun far from
/// every player is made anew, then its clip advances by the tick speed
/// until it has reloaded.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:40532–40602
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original comparisons and nested tests"
)]
fn reload(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
    locals: &mut FrameLocals,
    index: f64,
) -> Option<()> {
    let gun_slot = slot(index)?;
    if state.mp_mode {
        if state.mp_app {
            let current = gun(world, index)?;
            if current.picken_by == -1.0 {
                if !current.ready {
                    if is_reduced_mode(state.game_mode) {
                        guard_reload(state, world, locals, index)?;
                        if locals.allow_reload == Some(true) {
                            return None;
                        }
                    }
                }
            }
        }
    }
    let current = gun_mut(world, index)?;
    if current.picken_by == state.mp_myid {
        current.floatframe += state.gspeed2 * current.speed_multiplier;
    } else {
        current.floatframe += state.gspeed * current.speed_multiplier;
    }
    let current = gun(world, index)?;
    if current.floatframe >= current.total_frames {
        if !current.ready {
            if current.picken_by != -1.0 {
                if current.clip.onreload.is_not_strictly_minus_one() {
                    let holder = current.picken_by;
                    state.trigger_player_initiator = holder;
                    if holder == state.mp_myid || !character(world, holder)?.isplayer {
                        let onreload = current.clip.onreload.clone();
                        let ran = crate::trigger::exec_trigger(
                            &mut crate::trigger::Game {
                                state,
                                world,
                                level,
                                events,
                                clock: crate::trigger::Clock(clock),
                            },
                            &onreload,
                        )?;
                        if ran {
                            if holder == state.mp_myid && state.mp_mode {
                                events.push(Event::Trigger(
                                    crate::trigger::events::TriggerEvent::SendGunTrigger(onreload),
                                ));
                            }
                        }
                    }
                }
            }
        }
        finish_reload(state, world, events, index)?;
    } else if current.current_frame < js_floor(current.floatframe) {
        let mut skips = 0.0;
        loop {
            let current = gun(world, index)?;
            let goes_on = skips < js_floor(current.floatframe) - current.current_frame;
            if !goes_on {
                break;
            }
            next_frame(state, world, events, gun_slot)?;
            skips += 1.0;
        }
    } else {
        let frame = js_floor(current.floatframe);
        set_mc_frame(state, world, events, gun_slot, frame)?;
    }
    Some(())
}

/// `allow_reload` holds unless a player in use is within 800 units; the
/// loop variable is the frame's local `i2`.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:40539–40548
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
fn guard_reload(state: &State, world: &World, locals: &mut FrameLocals, index: f64) -> Option<()> {
    locals.allow_reload = Some(true);
    let current = gun(world, index)?;
    let mut other = 0.0;
    locals.second_loop_index = Some(other);
    while other < state.playerstotal {
        let player = character(world, other)?;
        if player.io {
            if (player.position_horizontal - current.position_horizontal).abs() < RELOAD_GUARD {
                if (player.position_vertical - current.position_vertical).abs() < RELOAD_GUARD {
                    locals.allow_reload = Some(false);
                    break;
                }
            }
        }
        other += 1.0;
        locals.second_loop_index = Some(other);
    }
    Some(())
}

/// A gun near the view or held by an active character: the global `mc`
/// names it, its spread settles, it follows its holder or lies on the
/// ground, its clip is placed from its atoms and an unheld gun may be
/// picked up.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:40621–40884
#[expect(
    clippy::float_cmp,
    reason = "The original compares the holder strictly and loosely, both numbers"
)]
fn update_shown_gun(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    locals: &mut FrameLocals,
    index: f64,
    frame_time: f64,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    let gun_slot = slot(index)?;
    state.mc = ClipRef::Gun(gun_slot);
    let mc = gun_mut(world, index)?;
    if mc.av > mc.clip.stat_averange_max {
        mc.av = mc.clip.stat_averange_max - mc.clip.stat_averange_substract;
    } else if mc.picken_by == state.mp_myid {
        mc.av -= mc.clip.stat_averange_substract * state.gspeed2;
    } else {
        mc.av -= mc.clip.stat_averange_substract * state.gspeed;
    }
    if mc.av < mc.clip.stat_averange_min {
        mc.av = mc.clip.stat_averange_min;
    }
    write(
        &mut world.atoms.aactive,
        index + state.owner_base_guns,
        ScriptValue::Boolean(true),
    )?;
    if gun(world, index)?.forcars {
        let mc = gun(world, index)?;
        if mc.picken_by != -1.0 {
            state.mc2 = Some(Subject::Vehicle(slot(mc.picken_by)?));
            let (held, _) = GUN_MATERIALS;
            let (front, rear) = (mc.b_p1, mc.b_p2);
            *atom_mut(&mut world.atoms.amat, front)? = held;
            *atom_mut(&mut world.atoms.amat, rear)? = held;
        }
    } else {
        update_character_gun(state, world, events, locals, index)?;
    }
    if gun(world, index)?.io {
        place_from_atoms(state, world, index, frame_time)?;
        if gun(world, index)?.picken_by == -1.0 {
            if !gun(world, index)?.forcars {
                offer_gun(state, world, events, locals, index, clock)?;
            }
            let (_, lying) = GUN_MATERIALS;
            let mc = gun(world, index)?;
            let (front, rear) = (mc.b_p1, mc.b_p2);
            *atom_mut(&mut world.atoms.amat, front)? = lying;
            *atom_mut(&mut world.atoms.amat, rear)? = lying;
        }
        let shown = gun_mut(world, index)?;
        if !shown.clip.visible {
            shown.clip.visible = true;
        }
    }
    Some(())
}

/// A gun that is not a vehicle's: a gun whose holder is gone is let go; a
/// held gun follows its holder and may be dropped; an unheld one fades
/// out unless kept.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:40645–40837
#[expect(
    clippy::float_cmp,
    reason = "The original compares loosely, both numbers"
)]
fn update_character_gun(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    locals: &mut FrameLocals,
    index: f64,
) -> Option<()> {
    let holder = gun(world, index)?.picken_by;
    if holder != -1.0 && !character(world, holder)?.io {
        set_picken_by(state, world, events, slot(index)?, NOBODY)?;
    }
    let holder = gun(world, index)?.picken_by;
    if holder == -1.0 {
        fade_unheld(state, world, events, locals, index)?;
    } else {
        follow_holder(state, world, events, index, holder)?;
    }
    Some(())
}

/// A held gun takes its holder's side and opacity, sits in its hand or
/// hangs on its body, may be dropped, and its atoms wake up as held
/// material.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:40654–40795
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original comparisons and nested tests"
)]
fn follow_holder(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    holder: f64,
) -> Option<()> {
    let holder_slot = slot(holder)?;
    state.mc2 = Some(Subject::Character(holder_slot));
    let mc2 = world.mens.get(holder_slot)?.clone();
    let mc = gun_mut(world, index)?;
    mc.clip.scale_y = VariableValue::Number(mc2.side);
    if mc.clip.alpha != mc2.alpha {
        mc.clip.alpha = mc2.alpha;
    }
    if mc2.curwea == index {
        if !mc2.brk_arms {
            hold_in_hand(state, world, index, &mc2)?;
        }
    } else {
        hang_on_body(state, world, index, &mc2)?;
    }
    if mc2.can_drop_guns {
        if may_drop(state, world, &mc2)? {
            let is_released = !state.casual_mode
                || !state.strict_mode
                || mc2.team != character(world, state.mp_myid)?.team
                || mc2.brk_arms
                || mc2.brk_head
                || mc2.brk_legs
                || mc2.brk_body;
            if is_released {
                let may_let_go = !mc2.isplayer
                    || (gun(world, index)?.picken_by == state.mp_myid && !state.mp_spectator)
                    || !state.mp_mode;
                if may_let_go {
                    drop_gun(state, world, events, index, holder_slot)?;
                }
            }
        }
    }
    let mc = gun(world, index)?;
    let (front, rear) = (mc.b_p1, mc.b_p2);
    wake_up_atom(world, front, SleepTimer::Reset)?;
    wake_up_atom(world, rear, SleepTimer::Reset)?;
    let (held, _) = GUN_MATERIALS;
    *atom_mut(&mut world.atoms.amat, front)? = held;
    *atom_mut(&mut world.atoms.amat, rear)? = held;
    Some(())
}

/// Whether the holder lets the gun go: it is dead, or a dying or unstable
/// bot of another team than the local player's on a draw under one
/// percent of `gspeed`, which is drawn only for such a bot.
///
/// Original: condition in `$cHIIH`, game/scripts/frame2.js:40745–40747
#[expect(
    clippy::float_cmp,
    reason = "The original compares teams loosely, both numbers"
)]
fn may_drop(state: &mut State, world: &World, mc2: &Player) -> Option<bool> {
    if mc2.dead {
        return Some(true);
    }
    if mc2.isplayer {
        return Some(false);
    }
    let is_failing = (mc2.dying && state.dying_weapon_drop)
        || (mc2.stability < DROP_STABILITY && state.unstable_weapon_drop);
    if !is_failing {
        return Some(false);
    }
    let is_drawn = state.random()? < DROP_CHANCE * state.gspeed;
    if !is_drawn {
        return Some(false);
    }
    Some(mc2.team != character(world, state.mp_myid)?.team)
}

/// The gun in hand: along the arm from the body, its front at the arm
/// and its rear one constraint length further, unless its holder is a
/// dying bot in easy mode.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:40676–40689
fn hold_in_hand(state: &mut State, world: &mut World, index: f64, mc2: &Player) -> Option<()> {
    let mc = gun(world, index)?.clone();
    let atoms = &world.atoms;
    state.xx = js_atan2(
        atom(&atoms.ax, mc2.b_body)? - atom(&atoms.ax, mc2.b_arm1)?,
        atom(&atoms.ay, mc2.b_body)? - atom(&atoms.ay, mc2.b_arm1)?,
    );
    state.yy = element(&world.chains.chdef, mc.clip.ch_ch1)?;
    let arm_horizontal = atom(&world.atoms.ax, mc2.b_arm1)?;
    let arm_vertical = atom(&world.atoms.ay, mc2.b_arm1)?;
    let target = (
        arm_horizontal + js_sin(state.xx - PI / 2.0) * mc.clip.zpos * mc2.side,
        arm_vertical + js_cos(state.xx - PI / 2.0) * mc.clip.zpos * mc2.side,
    );
    snap_bone(world, mc.b_p1, target, mc2.b_arm1)?;
    if !mc2.dying || mc2.isplayer || !state.easy_mode {
        let arm_horizontal = atom(&world.atoms.ax, mc2.b_arm1)?;
        let arm_vertical = atom(&world.atoms.ay, mc2.b_arm1)?;
        let target = (
            arm_horizontal - js_sin(state.xx) * state.yy
                + js_sin(state.xx - PI / 2.0) * mc.clip.zpos * mc2.side,
            arm_vertical - js_cos(state.xx) * state.yy
                + js_cos(state.xx - PI / 2.0) * mc.clip.zpos * mc2.side,
        );
        snap_bone(world, mc.b_p2, target, mc2.b_arm1)?;
    }
    Some(())
}

/// A held gun not in hand hangs on its holder by its `attachment`.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:40692–40742
#[expect(
    clippy::float_cmp,
    reason = "The original compares loosely, both numbers"
)]
fn hang_on_body(state: &mut State, world: &mut World, index: f64, mc2: &Player) -> Option<()> {
    let [toe_and_leg, back, head, head_start, body] = ATTACHMENTS;
    let mc = gun(world, index)?.clone();
    if mc.clip.attachment == toe_and_leg {
        snap_to_atom(world, mc.b_p1, mc2.b_toe)?;
        snap_to_atom(world, mc.b_p2, mc2.b_leg1)?;
    }
    if mc.clip.attachment == back {
        let atoms = &world.atoms;
        state.xx = js_atan2(
            atom(&atoms.ax, mc2.b_body)? - atom(&atoms.ax, mc2.b_toe)?,
            atom(&atoms.ay, mc2.b_body)? - atom(&atoms.ay, mc2.b_toe)?,
        ) - PI / 2.0;
        let target = (
            atom(&world.atoms.ax, mc2.b_toe)?
                - js_sin(state.xx) * BACK_OFFSET * mc2.side * mc2.scale,
            atom(&world.atoms.ay, mc2.b_toe)?
                - js_cos(state.xx) * BACK_OFFSET * mc2.side * mc2.scale,
        );
        snap_bone(world, mc.b_p2, target, mc2.b_toe)?;
        let target = (
            atom(&world.atoms.ax, mc2.b_body)?
                - js_sin(state.xx) * BACK_OFFSET * mc2.side * mc2.scale,
            atom(&world.atoms.ay, mc2.b_body)?
                - js_cos(state.xx) * BACK_OFFSET * mc2.side * mc2.scale,
        );
        snap_bone(world, mc.b_p1, target, mc2.b_body)?;
    }
    if mc.clip.attachment == head {
        snap_to_atom(world, mc.b_p1, mc2.b_head_start)?;
        snap_to_atom(world, mc.b_p2, mc2.b_head_end)?;
    }
    if mc.clip.attachment == head_start {
        snap_to_atom(world, mc.b_p1, mc2.b_head_start)?;
    }
    if mc.clip.attachment == body {
        return None;
    }
    Some(())
}

/// `snap_bone(atom, ax[anchor], ay[anchor], anchor)`.
fn snap_to_atom(world: &mut World, moved: impl ElementKey, anchor: impl ElementKey) -> Option<()> {
    let target = (
        atom(&world.atoms.ax, anchor)?,
        atom(&world.atoms.ay, anchor)?,
    );
    snap_bone(world, moved, target, anchor)
}

/// The holder lets the gun go: it no longer holds it in hand, a dead
/// holder's gun is pushed in a random direction, and the local player
/// loses the grenade.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:40751–40785
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original comparisons and nested tests"
)]
fn drop_gun(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    holder_slot: usize,
) -> Option<()> {
    let mc2 = world.mens.get_mut(holder_slot)?;
    if mc2.curwea == index {
        mc2.curwea = -1.0;
    }
    let holder = gun(world, index)?.picken_by;
    changed_gun(state, world, events, holder)?;
    if world.mens.get(holder_slot)?.dead {
        let (turn, push) = DROP_PUSH;
        state.xx = turn + state.random()? * PI * 2.0;
        let mc = gun(world, index)?;
        let (front, rear) = (mc.b_p1, mc.b_p2);
        *atom_mut(&mut world.atoms.atox, front)? += js_sin(state.xx) * push;
        *atom_mut(&mut world.atoms.atoy, front)? += js_cos(state.xx) * push;
        *atom_mut(&mut world.atoms.atox, rear)? -= js_sin(state.xx) * push;
        *atom_mut(&mut world.atoms.atoy, rear)? -= js_cos(state.xx) * push;
    }
    let mc = gun(world, index)?;
    let (frag, portal, shield) = GRENADE_KINDS;
    if mc.picken_by == state.mp_myid {
        if mc.wep == GRENADE_WEAPON {
            if mc.clip.nadekind == frag {
                if state.grenades_total > 0.0 {
                    state.grenades_total -= 1.0;
                }
            }
            if mc.clip.nadekind == portal {
                if state.grenades_port_total > 0.0 {
                    state.grenades_port_total -= 1.0;
                }
            }
            if mc.clip.nadekind == shield {
                if state.grenades_sh_total > 0.0 {
                    state.grenades_sh_total -= 1.0;
                }
            }
        }
    }
    set_picken_by(state, world, events, slot(index)?, NOBODY)?;
    Some(())
}

/// An unheld gun: unless the local player holds a gun of the same model
/// and at least its upgrade, a gun of another team than the local
/// player's fades out in single player and is removed; otherwise it is
/// opaque. The loop variable is the frame's local `i2`.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:40797–40836
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original comparisons and nested tests"
)]
fn fade_unheld(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    locals: &mut FrameLocals,
    index: f64,
) -> Option<()> {
    state.ok = true;
    let mc = gun(world, index)?.clone();
    let mut other = 0.0;
    locals.second_loop_index = Some(other);
    while other < state.gunstotal && state.ok {
        let candidate = gun(world, other)?;
        if candidate.io {
            if !candidate.forcars {
                if candidate.wep > 0.0 {
                    if candidate.picken_by == state.mp_myid {
                        if candidate.model == mc.model {
                            if candidate.clip.upg >= mc.clip.upg {
                                state.ok = false;
                            }
                        }
                    }
                }
            }
        }
        other += 1.0;
        locals.second_loop_index = Some(other);
    }
    let local_team = character(world, state.mp_myid)?.team;
    let is_fading = (mc.command != -1.0 || !state.ok) && mc.command != local_team && !state.mp_mode;
    if is_fading {
        let [(stress_after, stress_fade), (fade_after, fade)] = FADE;
        let faded = gun_mut(world, index)?;
        if (!state.super_computer && (!state.hq || state.c_sim_stress)) || state.meat_mode {
            faded.clip.deadtim += 1.0;
        }
        if state.c_sim_stress {
            if faded.clip.deadtim > stress_after {
                faded.clip.alpha -= stress_fade;
            }
        } else if faded.clip.deadtim > fade_after {
            faded.clip.alpha -= fade;
        }
        if faded.clip.alpha < 0.0 {
            destroy_gun(state, world, events, index)?;
        }
    } else {
        let kept = gun_mut(world, index)?;
        if kept.clip.alpha != OPAQUE {
            kept.clip.alpha = OPAQUE;
        }
    }
    Some(())
}

/// An unheld gun is picked up by the first character in reach that may
/// take it: alive, a bot or the local player who is not a spectator, of
/// its team where it has one, steady and with whole arms. The loop
/// variable is the frame's local `i2`.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:40859–40877
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original comparisons and nested tests"
)]
fn offer_gun(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    locals: &mut FrameLocals,
    index: f64,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    let (side_reach, reach_above, reach_below) = PICK_REACH;
    let mut other = 0.0;
    locals.second_loop_index = Some(other);
    while other < state.playerstotal && gun(world, index)?.picken_by == -1.0 {
        let candidate = character(world, other)?;
        if !candidate.dead {
            if !candidate.isplayer || (state.mp_myid == other && !state.mp_spectator) {
                let mc = gun(world, index)?;
                let local_team = character(world, state.mp_myid)?.team;
                let may_take = mc.command == -1.0
                    || (state.mp_mode && state.game_mode == crate::contact::FIRST_REDUCED_MODE)
                    || (mc.command != -1.0
                        && mc.command == candidate.team
                        && (candidate.isplayer || local_team != candidate.team));
                if may_take {
                    if candidate.stability >= PICK_STABILITY {
                        state.mc2 = Some(Subject::Character(slot(other)?));
                        if !candidate.brk_arms {
                            if mc.position_horizontal > candidate.position_horizontal - side_reach {
                                if mc.position_horizontal
                                    < candidate.position_horizontal + side_reach
                                {
                                    if mc.position_vertical
                                        > candidate.position_vertical - reach_above
                                    {
                                        if mc.position_vertical
                                            < candidate.position_vertical + reach_below
                                        {
                                            pick_up_gun(
                                                state,
                                                world,
                                                events,
                                                (index, other),
                                                (false, true),
                                                clock,
                                            )?;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        other += 1.0;
        locals.second_loop_index = Some(other);
    }
    Some(())
}

/// A gun with a laser ray: held in hand by a living character, it traces
/// 3000 units along its holder's aim to the nearest enemy or wall; its
/// status lamp blinks on a hit, and the ray is shown while it is ready.
/// The loop variable is the frame's local `i2`.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:40895–41070
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original comparisons and nested tests"
)]
fn aim_ray(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    locals: &mut FrameLocals,
    index: f64,
) -> Option<()> {
    state.ok = false;
    state.ok2 = false;
    let mut target = -1.0;
    let holder = gun(world, index)?.picken_by;
    if holder != -1.0 {
        if !character(world, holder)?.dead {
            if character(world, holder)?.curwea == index {
                state.ok2 = true;
                trace_ray(state, world, locals, index, holder, &mut target)?;
            }
        }
    }
    let (period, half, [off, on, blinking]) = LAMP;
    let mc = gun(world, index)?;
    if mc.ready {
        if mc.clip.has_rifle_status {
            if state.ok {
                let frame = lamp_frame(state.fps_now, period, half, (on, blinking));
                events.push(Event::RifleStatusFrame(index, frame));
                report_april_damage(state, events, mc, (index, target));
            } else {
                events.push(Event::RifleStatusFrame(index, off));
            }
        }
    }
    if state.ok2 && mc.ready {
        let angle = character(world, mc.picken_by)?.ang;
        events.push(Event::ShowGunRay(index, state.horizontal_contact, angle));
    } else {
        events.push(Event::HideGunRay(index));
    }
    Some(())
}

/// In April 2025 the ray's target counts four damage per tick in the
/// network damage report.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:40997–41049
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original strict comparison and nested tests"
)]
fn report_april_damage(state: &State, events: &mut Events, mc: &Gun, (index, target): (f64, f64)) {
    if state.april_2025 {
        if target != -1.0 {
            let speed = gun_speed(state, mc.picken_by);
            events.push(Event::AprilRayDamage(target, speed, index));
        }
    }
}

/// The lamp frame of a hit: on for the first half of each blink period
/// of `fps_now`, blinking for the second.
fn lamp_frame(fps_now: f64, period: f64, half: f64, (on, blinking): (f64, f64)) -> f64 {
    if fps_now % period < half {
        on
    } else {
        blinking
    }
}

/// The trace of the ray: `xx`, `yy` its start, `xx2`, `yy2` its end and
/// `u` its length, shortened to each enemy it reaches in sight and each
/// box edge it crosses.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:40905–40986
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original comparisons and nested tests"
)]
fn trace_ray(
    state: &mut State,
    world: &World,
    locals: &mut FrameLocals,
    index: f64,
    holder: f64,
    target: &mut f64,
) -> Option<()> {
    let (length, height) = RAY;
    let mc = gun(world, index)?;
    let aim = character(world, holder)?;
    state.xx = mc.position_horizontal;
    state.yy = mc.position_vertical;
    state.xx2 = state.xx + js_sin(aim.ang) * length;
    state.yy2 = state.yy + js_cos(aim.ang) * length;
    state.horizontal_contact = length;
    let mut other = 0.0;
    locals.second_loop_index = Some(other);
    while other < state.playerstotal {
        let enemy = character(world, other)?;
        if !enemy.dying || state.april_2025 {
            if !enemy.dead {
                if character(world, holder)?.team != enemy.team {
                    let ray = [state.xx, state.yy, state.xx2, state.yy2];
                    let width = state.player_width;
                    let is_crossed = check_cross_simple_opti(
                        state,
                        ray,
                        [
                            enemy.position_horizontal - width,
                            enemy.position_vertical - height,
                            enemy.position_horizontal + width,
                            enemy.position_vertical,
                        ],
                    ) || check_cross_simple_opti(
                        state,
                        ray,
                        [
                            enemy.position_horizontal + width,
                            enemy.position_vertical - height,
                            enemy.position_horizontal - width,
                            enemy.position_vertical,
                        ],
                    );
                    if is_crossed {
                        let (hit_horizontal, hit_vertical) = (state.retux, state.retuy);
                        let (start_horizontal, start_vertical) = (state.xx, state.yy);
                        if trace_line(
                            state,
                            world,
                            hit_horizontal,
                            hit_vertical,
                            start_horizontal,
                            start_vertical,
                        )? {
                            state.ok = true;
                            shorten_ray(state);
                            if state.vertical_contact < state.horizontal_contact {
                                *target = other;
                            }
                            take_shorter(state);
                        }
                    }
                }
            }
        }
        other += 1.0;
        locals.second_loop_index = Some(other);
    }
    let mut other = 0.0;
    locals.second_loop_index = Some(other);
    while other < state.boxestotal {
        let box_slot = slot(other)?;
        let spatial = &state.spatial;
        let left = *spatial.boxx.get(box_slot)?;
        let top = *spatial.boxy.get(box_slot)?;
        let right = left + *spatial.boxw.get(box_slot)?;
        let bottom = top + *spatial.boxh.get(box_slot)?;
        for edge in [
            [left, top, right, top],
            [left, bottom, right, bottom],
            [left, top, left, bottom],
            [right, top, right, bottom],
        ] {
            let ray = [state.xx, state.yy, state.xx2, state.yy2];
            if check_cross_simple_opti(state, ray, edge) {
                shorten_ray(state);
                take_shorter(state);
            }
        }
        other += 1.0;
        locals.second_loop_index = Some(other);
    }
    Some(())
}

/// `v=dist2_d(xx,yy,retux,retuy)`.
fn shorten_ray(state: &mut State) {
    state.vertical_contact = dist2_d(state.xx, state.yy, state.retux, state.retuy);
}

/// `if(v<u){xx2=retux;yy2=retuy;u=v;}`.
fn take_shorter(state: &mut State) {
    if state.vertical_contact < state.horizontal_contact {
        state.xx2 = state.retux;
        state.yy2 = state.retuy;
        state.horizontal_contact = state.vertical_contact;
    }
}
