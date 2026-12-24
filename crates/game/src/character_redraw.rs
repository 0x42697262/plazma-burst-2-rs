//! The character's redraw `$OМoMА` (frame2.js:7891–8119), an HTML5-only
//! method that places the health bar, leg, arm, body and head clips of a
//! character at the interpolated positions of its atoms; Flash draws them
//! inline in `PlayerLogic` (MainTimeline.as:33514). The leg and arm bones
//! it calls write the globals `trans` and `minus_trans`
//! ([`crate::limb_bone`]). Two of its other writes are read outside the
//! display: each interpolated position stamps the newest
//! sample of its atom with the draw time (frame2.js:25033), which the next
//! sample copies, and the angle of the spine goes to the global `xx`
//! (8000–8003). Those run here; the clips are placed by the display on
//! [`Event::RedrawCharacter`].
use crate::atom::{ElementKey, World, index_value};
use crate::contact::{Event, Events, Player, State, js_max, js_min};
use crate::interpolation::{Point, interpolated_atom_position};
use crate::limb_bone::{LimbBones, arm_bone, leg_bone};
use crate::script_value::read;
use pb2_js_number::js_atan2;

/// Interpolated position of one atom of the character at `time`.
fn position(state: &State, world: &mut World, atom: impl ElementKey, time: f64) -> Option<Point> {
    let mut point = Point::default();
    interpolated_atom_position(state, world, atom, time, &mut point)?;
    Some(point)
}

/// A leg's bend at its full length.
///
/// Original: literals in `$OМoMА`, game/scripts/frame2.js:7934–7945
const LEG_FULL_PHASE: f64 = 120.0;

/// The distance of a leg's atoms at its full bend.
///
/// Original: literal in `$OМoMА`, game/scripts/frame2.js:7944–7946
const LEG_LENGTH: f64 = 31.0;

/// An arm's bend at its full length.
///
/// Original: literals in `$OМoMА`, game/scripts/frame2.js:7951–7958
const ARM_FULL_PHASE: f64 = 60.0;

/// The distance of an arm's atoms at its full bend.
///
/// Original: literal in `$OМoMА`, game/scripts/frame2.js:7957–7959
const ARM_LENGTH: f64 = 30.0;

/// The smallest bend of a limb.
///
/// Original: literal in `$OМoMА`, game/scripts/frame2.js:7943–7958
const LEAST_PHASE: f64 = 1.0;

/// The model of `mdl_leg1_upper` whose legs bend the other way.
///
/// Original: literal in `$OМoMА`, game/scripts/frame2.js:7940
const BENT_LEG_MODEL: f64 = 34.0;

/// `Math.max(1,Math.min(full,Dist2D(from,to)/length*full/mc.scale))`.
fn phase(from: Point, to: Point, (length, full): (f64, f64), scale: f64) -> f64 {
    let distance = crate::physics::dist2_d(
        from.position_horizontal,
        from.position_vertical,
        to.position_horizontal,
        to.position_vertical,
    );
    js_max(LEAST_PHASE, js_min(full, distance / length * full / scale))
}

/// Bend the legs and arms of `mover` from the interpolated positions of
/// its toe, legs, body and arms: broken legs or arms are bent fully.
///
/// Original: block in `$OМoMА`, game/scripts/frame2.js:7932–7960
fn bend_limbs(state: &mut State, mover: &Player, points: [Point; 6]) -> LimbBones {
    let [toe, leg1, leg2, body, arm1, arm2] = points;
    let mut bones = LimbBones::default();
    if mover.brk_legs {
        bones.legs[0] = leg_bone(state, LEG_FULL_PHASE, false);
        bones.legs[1] = leg_bone(state, LEG_FULL_PHASE, false);
    } else {
        let is_bent = mover.models.leg1_upper.strict_number() == Some(BENT_LEG_MODEL);
        let leg = (LEG_LENGTH, LEG_FULL_PHASE);
        bones.legs[0] = leg_bone(state, phase(toe, leg1, leg, mover.scale), is_bent);
        bones.legs[1] = leg_bone(state, phase(toe, leg2, leg, mover.scale), is_bent);
    }
    if mover.brk_arms {
        bones.arms[0] = arm_bone(state, ARM_FULL_PHASE);
        bones.arms[1] = arm_bone(state, ARM_FULL_PHASE);
    } else {
        let arm = (ARM_LENGTH, ARM_FULL_PHASE);
        bones.arms[0] = arm_bone(state, phase(body, arm1, arm, mover.scale));
        bones.arms[1] = arm_bone(state, phase(body, arm2, arm, mover.scale));
    }
    bones
}

/// Redraw character `index` at `time`, the method's parameter `t`
/// (`Date.now()` where the caller passes none). The head's position is
/// taken first; while the toe or the body is awake, the positions of the
/// toe, legs, body, arms, split atoms and head end are taken in the
/// original order and `xx` becomes the angle from the body to the toe, or
/// to the upper split atom of a split body while blood is shown or in
/// multiplayer. `None` where the original throws.
///
/// The leg and arm bones it calls ([`leg_bone`] and [`arm_bone`]) write
/// the globals `trans` and `minus_trans`; the clips they place go to the
/// display in [`Event::LimbBones`].
///
/// Original: `$OМoMА`, game/scripts/frame2.js:7891–8119
pub(crate) fn redraw_character(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: usize,
    time: f64,
) -> Option<()> {
    let mover: Player = world.mens.get(index)?.clone();
    position(state, world, mover.b_head_start, time)?;
    let is_awake = read(&world.atoms.aio, mover.b_toe).is_truthy()
        || read(&world.atoms.aio, mover.b_body).is_truthy();
    if is_awake {
        let toe = position(state, world, mover.b_toe, time)?;
        let leg1 = position(state, world, mover.b_leg1, time)?;
        let leg2 = position(state, world, mover.b_leg2, time)?;
        let body = position(state, world, mover.b_body, time)?;
        let arm1 = position(state, world, mover.b_arm1, time)?;
        let arm2 = position(state, world, mover.b_arm2, time)?;
        let upper_split = position(state, world, mover.b_brk1, time)?;
        position(state, world, mover.b_brk2, time)?;
        position(state, world, mover.b_head_end, time)?;
        let bones = bend_limbs(state, &mover, [toe, leg1, leg2, body, arm1, arm2]);
        events.push(Event::LimbBones(index_value(index)?, bones));
        let is_split_shown = mover.brk_body && (state.violence || state.mp_mode);
        if is_split_shown {
            state.xx = js_atan2(
                upper_split.position_horizontal - body.position_horizontal,
                upper_split.position_vertical - body.position_vertical,
            );
        } else {
            state.xx = js_atan2(
                toe.position_horizontal - body.position_horizontal,
                toe.position_vertical - body.position_vertical,
            );
        }
    }
    events.push(Event::RedrawCharacter(index_value(index)?, time));
    Some(())
}
