//! Arms of a character (frame2.js:37239–37289), part of the limb poses of
//! `PlayerLogic` ([`crate::limb_pose`]): a gun is held along the aim by
//! both hands, or by the front hand while the local player pulls with
//! the kinetic key; without a gun, firing swings the psi blade and idle
//! arms hang swaying with the speed.
use crate::atom::{World, element, slot};
use crate::contact::{Player, State};
use crate::standing::turn;
use pb2_js_number::{js_cos, js_sin};

/// `curwea` of a character holding no gun.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:37239–37239
const NO_GUN: f64 = -1.0;

/// Share of the arms' turn kept while firing a gun.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:37242–37242
const FIRING_SHARE: f64 = 0.7;

/// Factor of the arms' turn holding a gun.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:37246–37253
const GUN_TURN: f64 = 1.5;

/// Reach of a hand along the aim, times the gun's `xpos1` or `xpos2`, in
/// units of the scale.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:37246–37248
const GUN_REACH: f64 = 30.0;

/// Reach of the front hand along the aim, and its drop, while the other
/// hand pulls, in units of the scale.
///
/// Original: literals in `$0Мpеol`, game/scripts/frame2.js:37253–37253
const PULLING_REACH: (f64, f64) = (15.0, 15.0);

/// Strength of the arms' turn swinging the psi blade.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:37261–37261
const SWING_TURN: f64 = 0.6;

/// Share of the swing's turn kept without the psi blade.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:37265–37265
const BARE_SWING_SHARE: f64 = 0.9;

/// Middle reach of the arms and its swing with `melee_ani` without the psi
/// blade (the globals `u` and `v`).
///
/// Original: literals in `$0Мpеol`, game/scripts/frame2.js:37266–37267
const BARE_SWING_REACH: (f64, f64) = (30.0, 15.0);

/// Middle reach of the arms and its swing with `melee_ani` with the psi
/// blade.
///
/// Original: literals in `$0Мpеol`, game/scripts/frame2.js:37271–37272
const BLADE_SWING_REACH: (f64, f64) = (25.0, 20.0);

/// Longest reach of an arm in a swing.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:37275–37278
const SWING_REACH_MAX: f64 = 30.0;

/// Angle of each arm from the aim in a swing, and the share of the swing
/// phase added to it.
///
/// Original: literals in `$0Мpеol`, game/scripts/frame2.js:37279–37280
const SWING_ANGLE: (f64, f64) = (0.1, 0.3);

/// Horizontal offset of each idle hand from the body, its swing per unit
/// of horizontal speed, and the rate of the idle phase.
///
/// Original: literals in `$0Мpеol`, game/scripts/frame2.js:37284 and 37287
const IDLE_HAND: (f64, f64, f64) = (5.0, 2.0, 0.5);

/// Drop of each idle hand below the body, and its share of the vertical
/// speed, in units of the scale.
///
/// Original: literals in `$0Мpеol`, game/scripts/frame2.js:37284 and 37287
const IDLE_DROP: (f64, f64) = (25.0, 1.0);

/// Share of the arms' turn of idle arms.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:37284 and 37287
const IDLE_TURN: f64 = 0.3;

fn character<'world>(state: &State, world: &'world World) -> Option<&'world Player> {
    world.mens.get(state.mc.character()?)
}

/// Pose the arms of `mc`, player `player_index`, with the strength `xx`.
/// `None` where the original throws.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:37239–37289
#[expect(
    clippy::float_cmp,
    clippy::if_not_else,
    reason = "Keep the original exact comparisons and branch order"
)]
pub(crate) fn pose_arms(state: &mut State, world: &mut World, player_index: f64) -> Option<()> {
    let mover = character(state, world)?;
    if mover.curwea != NO_GUN {
        if mover.act_fire {
            state.xx *= FIRING_SHARE;
        }
        hold_gun(state, world, player_index)?;
    } else {
        let mover = character(state, world)?;
        if mover.act_fire && (player_index != state.mp_myid || !state.key_kinetic) {
            swing_blade(state, world)?;
        } else {
            hang_arms(state, world, player_index)?;
        }
    }
    Some(())
}

/// Both hands along the aim at the gun's reaches; while the local player
/// pulls with the kinetic key and does not fire, the front hand only,
/// nearer and lower.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:37244–37254
#[expect(
    clippy::float_cmp,
    reason = "The original compares the player index exactly"
)]
fn hold_gun(state: &State, world: &mut World, player_index: f64) -> Option<()> {
    let is_other = player_index != state.mp_myid;
    let act_fire = character(state, world)?.act_fire;
    if is_other || act_fire || !state.key_kinetic {
        let (arm, target) = hand_on_gun(state, world, Hand::Front)?;
        turn(state, world, arm, target, state.xx * GUN_TURN)?;
        if is_other || !state.key_kinetic {
            let (arm, target) = hand_on_gun(state, world, Hand::Back)?;
            turn(state, world, arm, target, state.xx * GUN_TURN)?;
        }
    } else if state.key_kinetic {
        let (reach, drop) = PULLING_REACH;
        let mover = character(state, world)?;
        let gun = world.guns.get(slot(mover.curwea)?)?;
        let body_horizontal = element(&world.atoms.ax, mover.b_body)?;
        let body_vertical = element(&world.atoms.ay, mover.b_body)?;
        let target = (
            body_horizontal + js_sin(mover.ang) * reach * gun.xpos1 * mover.scale,
            body_vertical + (js_cos(mover.ang) * reach * gun.xpos1 + drop) * mover.scale,
        );
        let arm = mover.b_arm1;
        turn(state, world, arm, target, state.xx * GUN_TURN)?;
    }
    Some(())
}

/// A hand of a character holding a gun.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hand {
    /// `b_arm1` at the gun's `xpos1`.
    Front,
    /// `b_arm2` at the gun's `xpos2`.
    Back,
}

/// The arm atom of `hand` and its point along the aim at the gun's reach.
fn hand_on_gun(state: &State, world: &World, hand: Hand) -> Option<(Option<f64>, (f64, f64))> {
    let mover = character(state, world)?;
    let gun = world.guns.get(slot(mover.curwea)?)?;
    let (arm, reach) = match hand {
        Hand::Front => (mover.b_arm1, gun.xpos1),
        Hand::Back => (mover.b_arm2, gun.xpos2),
    };
    let body_horizontal = element(&world.atoms.ax, mover.b_body)?;
    let body_vertical = element(&world.atoms.ay, mover.b_body)?;
    let target = (
        body_horizontal + js_sin(mover.ang) * GUN_REACH * reach * mover.scale,
        body_vertical + js_cos(mover.ang) * GUN_REACH * reach * mover.scale,
    );
    Some((arm, target))
}

/// Swing both arms with the melee phase `melee_ani`, wider with the psi
/// blade; the reaches are the globals `u` and `v`.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:37261–37280
fn swing_blade(state: &mut State, world: &mut World) -> Option<()> {
    state.xx = SWING_TURN;
    let mover = character(state, world)?;
    let phase = mover.melee_ani;
    if state.no_psi || mover.no_psi {
        state.xx *= BARE_SWING_SHARE;
        let (middle, swing) = BARE_SWING_REACH;
        state.horizontal_contact = middle + js_sin(phase) * swing;
        state.vertical_contact = middle - js_sin(phase) * swing;
    } else {
        let (middle, swing) = BLADE_SWING_REACH;
        state.horizontal_contact = middle + js_sin(phase) * swing;
        state.vertical_contact = middle - js_sin(phase) * swing;
    }
    if state.horizontal_contact > SWING_REACH_MAX {
        state.horizontal_contact = SWING_REACH_MAX;
    }
    if state.vertical_contact > SWING_REACH_MAX {
        state.vertical_contact = SWING_REACH_MAX;
    }
    let (spread, phase_share) = SWING_ANGLE;
    let mover = character(state, world)?;
    let (angle, scale, first_arm) = (mover.ang, mover.scale, mover.b_arm1);
    let body_horizontal = element(&world.atoms.ax, mover.b_body)?;
    let body_vertical = element(&world.atoms.ay, mover.b_body)?;
    let reach = state.horizontal_contact;
    let target = (
        body_horizontal + js_sin(angle - spread + js_sin(phase) * phase_share) * reach * scale,
        body_vertical + js_cos(angle - spread + js_sin(phase) * phase_share) * reach * scale,
    );
    turn(state, world, first_arm, target, state.xx)?;
    let mover = character(state, world)?;
    let (angle, scale, phase, second_arm) = (mover.ang, mover.scale, mover.melee_ani, mover.b_arm2);
    let body_horizontal = element(&world.atoms.ax, mover.b_body)?;
    let body_vertical = element(&world.atoms.ay, mover.b_body)?;
    let reach = state.vertical_contact;
    let target = (
        body_horizontal + js_sin(angle + spread + js_cos(phase) * phase_share) * reach * scale,
        body_vertical + js_cos(angle + spread + js_sin(phase) * phase_share) * reach * scale,
    );
    turn(state, world, second_arm, target, state.xx)
}

/// Idle arms hang below the body, swaying with the speed and the idle
/// phase; the back arm only when the local player does not pull with the
/// kinetic key.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:37284–37287
#[expect(
    clippy::float_cmp,
    reason = "The original compares the player index exactly"
)]
fn hang_arms(state: &State, world: &mut World, player_index: f64) -> Option<()> {
    let (arm, target) = idle_hand(state, world, Hand::Front)?;
    turn(state, world, arm, target, state.xx * IDLE_TURN)?;
    if player_index != state.mp_myid || !state.key_kinetic {
        let (arm, target) = idle_hand(state, world, Hand::Back)?;
        turn(state, world, arm, target, state.xx * IDLE_TURN)?;
    }
    Some(())
}

/// The arm atom of `hand` and the point it hangs toward: the front hand
/// ahead of the body and dropping with the vertical speed, the back hand
/// behind it and rising with it.
fn idle_hand(state: &State, world: &World, hand: Hand) -> Option<(Option<f64>, (f64, f64))> {
    let (offset, swing, rate) = IDLE_HAND;
    let (drop, speed_share) = IDLE_DROP;
    let mover = character(state, world)?;
    let body_horizontal = element(&world.atoms.ax, mover.b_body)?;
    let body_vertical = element(&world.atoms.ay, mover.b_body)?;
    let sway = js_sin(mover.idle_phase * rate);
    let point = match hand {
        Hand::Front => (
            mover.b_arm1,
            (
                body_horizontal + (offset + mover.tox * swing * sway) * mover.scale,
                body_vertical + (drop + mover.toy * speed_share) * mover.scale,
            ),
        ),
        Hand::Back => (
            mover.b_arm2,
            (
                body_horizontal + (-offset - mover.tox * swing * sway) * mover.scale,
                body_vertical + (drop - mover.toy * speed_share) * mover.scale,
            ),
        ),
    };
    Some(point)
}
