//! The character's redraw `redraw_character`, an HTML5-only method that
//! places the health bar, leg, arm, body and head clips of a character at
//! the interpolated positions of its atoms; Flash draws them inline in
//! `PlayerLogic`. The leg and arm bones it calls write the globals `trans`
//! and `minus_trans` ([`crate::limb_bone`]). Two of its other writes are
//! read outside the display: each interpolated position stamps the newest
//! sample of its atom with the draw time, which the next sample copies,
//! and the angle of the spine goes to the global `xx`. Those run here; the
//! places it gives the clips go to the display in
//! [`Event::RedrawCharacter`] ([`RedrawnParts`]).
use crate::atom::{ElementKey, World, index_value};
use crate::contact::{Event, Events, Player, State, js_max, js_min};
use crate::interpolation::{Point, interpolated_atom_position};
use crate::limb_bone::{LimbBones, arm_bone, leg_bone};
use crate::script_value::read;
use core::f64::consts::PI;
use pb2_js_number::{js_atan2, js_cos, js_sin};

/// The `x`, `y`, `rotation` (in degrees) and `scaleX` the redraw gives
/// one clip of the character, in the character clip's space.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PartPlace {
    /// `x`.
    pub horizontal: f64,
    /// `y`.
    pub vertical: f64,
    /// `rotation`.
    pub rotation: f64,
    /// `scaleX`.
    pub scale_x: f64,
}

/// The places the redraw gives the leg, toe, body, arm and head clips,
/// in the order it writes them.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BodyParts {
    /// `leg1`.
    pub leg1: PartPlace,
    /// `leg2`.
    pub leg2: PartPlace,
    /// `toe`.
    pub toe: PartPlace,
    /// `body`.
    pub body: PartPlace,
    /// `arm1`.
    pub arm1: PartPlace,
    /// `arm2`.
    pub arm2: PartPlace,
    /// `head`.
    pub head: PartPlace,
}

/// What one redraw places: the health bar clip `gui` (`x` and `y`), and,
/// while the toe or the body is awake, the other clips; `None` leaves
/// them where they were.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RedrawnParts {
    /// `gui.x` and `gui.y`.
    pub gui: (f64, f64),
    /// The leg, toe, body, arm and head clips.
    pub body_parts: Option<BodyParts>,
}

/// How far above the head's start the health bar is placed.
const GUI_RISE: f64 = 50.0;

/// Degrees in half a turn.
const HALF_TURN: f64 = 180.0;

/// How far right of the first the second leg and arm clips are placed.
const SECOND_LIMB_SHIFT: f64 = 2.0;

/// How far along the spine the body clip is placed from the body atom of
/// a split body, and from the toe of a whole one, at scale 1.
const BODY_REACH: (f64, f64) = (24.0, 1.5);

/// How far up the spine from the body clip the arm clips are placed, at
/// scale 1.
const SHOULDER_REACH: f64 = 23.5;

/// How far up the spine from the body clip the head clip is placed, at
/// scale 1.
const NECK_REACH: f64 = 29.0;

/// Interpolated position of one atom of the character at `time`.
fn position(state: &State, world: &mut World, atom: impl ElementKey, time: f64) -> Option<Point> {
    let mut point = Point::default();
    interpolated_atom_position(state, world, atom, time, &mut point)?;
    Some(point)
}

/// A leg's bend at its full length.
const LEG_FULL_PHASE: f64 = 120.0;

/// The distance of a leg's atoms at its full bend.
const LEG_LENGTH: f64 = 31.0;

/// An arm's bend at its full length.
const ARM_FULL_PHASE: f64 = 60.0;

/// The distance of an arm's atoms at its full bend.
const ARM_LENGTH: f64 = 30.0;

/// The smallest bend of a limb.
const LEAST_PHASE: f64 = 1.0;

/// The model of `mdl_leg1_upper` whose legs bend the other way.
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
fn bend_limbs(state: &mut State, mover: &Player, points: [Point; 6]) -> LimbBones {
    let [toe, leg1, leg2, body, arm1, arm2] = points;
    let mut bones = LimbBones::default();
    if mover.brk_legs {
        bones.legs[0] = leg_bone(state, LEG_FULL_PHASE, false);
        bones.legs[1] = leg_bone(state, LEG_FULL_PHASE, false);
    } else {
        let is_bent = mover.models.leg1_upper.strict_number() == Some(BENT_LEG_MODEL);
        let leg = (LEG_LENGTH, LEG_FULL_PHASE);
        bones.legs[0] = leg_bone(
            state,
            phase(
                toe,
                leg1,
                leg,
                mover.scale_number(&state.level_variables.arrays),
            ),
            is_bent,
        );
        bones.legs[1] = leg_bone(
            state,
            phase(
                toe,
                leg2,
                leg,
                mover.scale_number(&state.level_variables.arrays),
            ),
            is_bent,
        );
    }
    if mover.brk_arms {
        bones.arms[0] = arm_bone(state, ARM_FULL_PHASE);
        bones.arms[1] = arm_bone(state, ARM_FULL_PHASE);
    } else {
        let arm = (ARM_LENGTH, ARM_FULL_PHASE);
        bones.arms[0] = arm_bone(
            state,
            phase(
                body,
                arm1,
                arm,
                mover.scale_number(&state.level_variables.arrays),
            ),
        );
        bones.arms[1] = arm_bone(
            state,
            phase(
                body,
                arm2,
                arm,
                mover.scale_number(&state.level_variables.arrays),
            ),
        );
    }
    bones
}

/// Redraw character `index` at `time`, the method's parameter `t`
/// (`Date.now()` where the caller passes none). The head's position is
/// taken first and places the health bar; while the toe or the body is
/// awake, the positions of the toe, legs, body, arms, split atoms and
/// head end are taken in the original order and place the legs, then the
/// bones bend them, then the toe, the body, the arms and the head are
/// placed, and `xx` becomes the angle from the body to the toe, or to the
/// upper split atom of a split body while blood is shown or in
/// multiplayer. `None` where the original throws.
///
/// The leg and arm bones it calls ([`leg_bone`] and [`arm_bone`]) write
/// the globals `trans` and `minus_trans`; the clips they place go to the
/// display in [`Event::LimbBones`], the other clips' places in
/// [`Event::RedrawCharacter`].
pub(crate) fn redraw_character(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: usize,
    time: f64,
) -> Option<()> {
    let mover: Player = world.mens.get(index)?.clone();
    let origin = (mover.position_horizontal, mover.position_vertical);
    let head_start = position(state, world, mover.b_head_start, time)?;
    let mut parts = RedrawnParts {
        gui: (
            head_start.position_horizontal - origin.0,
            head_start.position_vertical - origin.1 - GUI_RISE,
        ),
        body_parts: None,
    };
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
        let lower_split = position(state, world, mover.b_brk2, time)?;
        let head_end = position(state, world, mover.b_head_end, time)?;
        let side_scale = mover.side * mover.scale_number(&state.level_variables.arrays);
        let leg_places = place_legs(toe, (leg1, leg2), origin, side_scale);
        let bones = bend_limbs(state, &mover, [toe, leg1, leg2, body, arm1, arm2]);
        events.push(Event::LimbBones(index_value(index)?, bones));
        let is_split_shown = mover.brk_body && (state.violence || state.mp_mode);
        let toe_target = if is_split_shown {
            lower_split
        } else {
            body
        };
        let toe_place = PartPlace {
            scale_x: side_scale,
            horizontal: toe.position_horizontal - origin.0,
            vertical: toe.position_vertical - origin.1,
            rotation: -js_atan2(
                toe.position_horizontal - toe_target.position_horizontal,
                toe.position_vertical - toe_target.position_vertical,
            ) / PI
                * HALF_TURN,
        };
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
        let scale = mover.scale_number(&state.level_variables.arrays);
        let spine = state.xx;
        let (split_reach, whole_reach) = BODY_REACH;
        let body_place = if mover.brk_body {
            PartPlace {
                scale_x: side_scale,
                horizontal: body.position_horizontal - origin.0
                    + js_sin(spine) * split_reach * scale,
                vertical: body.position_vertical - origin.1 + js_cos(spine) * split_reach * scale,
                rotation: -spine / PI * HALF_TURN,
            }
        } else {
            PartPlace {
                scale_x: side_scale,
                horizontal: toe.position_horizontal - origin.0
                    + js_sin(spine) * whole_reach * scale,
                vertical: toe.position_vertical - origin.1 + js_cos(spine) * whole_reach * scale,
                rotation: -spine / PI * HALF_TURN,
            }
        };
        let arm_places = place_arms((&body_place, body), (arm1, arm2), origin, (spine, scale));
        let head_horizontal = body_place.horizontal - js_sin(spine) * NECK_REACH * scale;
        let head_vertical = body_place.vertical - js_cos(spine) * NECK_REACH * scale;
        let head_place = PartPlace {
            scale_x: side_scale,
            horizontal: head_horizontal,
            vertical: head_vertical,
            rotation: -js_atan2(
                head_horizontal + origin.0 - head_end.position_horizontal,
                head_vertical + origin.1 - head_end.position_vertical,
            ) / PI
                * HALF_TURN,
        };
        parts.body_parts = Some(BodyParts {
            leg1: leg_places.0,
            leg2: leg_places.1,
            toe: toe_place,
            body: body_place,
            arm1: arm_places.0,
            arm2: arm_places.1,
            head: head_place,
        });
    }
    events.push(Event::RedrawCharacter(index_value(index)?, time, parts));
    Some(())
}

/// The places of `leg1` and `leg2`: at the toe (the second 2 to the
/// right), turned from the toe toward each leg atom, scaled by the side
/// times the scale, `side_scale`; `origin` is the character clip's place.
fn place_legs(
    toe: Point,
    (leg1, leg2): (Point, Point),
    origin: (f64, f64),
    side_scale: f64,
) -> (PartPlace, PartPlace) {
    let turn = |toward: Point| {
        HALF_TURN
            - js_atan2(
                toe.position_horizontal - toward.position_horizontal,
                toe.position_vertical - toward.position_vertical,
            ) / PI
                * HALF_TURN
    };
    let first = PartPlace {
        scale_x: side_scale,
        horizontal: toe.position_horizontal - origin.0,
        vertical: toe.position_vertical - origin.1,
        rotation: turn(leg1),
    };
    let second = PartPlace {
        scale_x: side_scale,
        horizontal: toe.position_horizontal - origin.0 + SECOND_LIMB_SHIFT,
        vertical: toe.position_vertical - origin.1,
        rotation: turn(leg2),
    };
    (first, second)
}

/// The places of `arm1` and `arm2`: up the spine from the body clip
/// `body` (the second 2 to the right), turned from there toward each arm
/// atom, scaled as the body; `origin` is the character clip's place,
/// `spine` the angle `xx` and `scale` the character's scale. The
/// original's other branch, at the body atom `body_atom`, is guarded by
/// `if(0)` and never runs.
fn place_arms(
    (body, body_atom): (&PartPlace, Point),
    (arm1, arm2): (Point, Point),
    origin: (f64, f64),
    (spine, scale): (f64, f64),
) -> (PartPlace, PartPlace) {
    let is_at_body_atom = false;
    let turn = |horizontal: f64, vertical: f64, toward: Point| {
        HALF_TURN
            - js_atan2(
                horizontal + origin.0 - toward.position_horizontal,
                vertical + origin.1 - toward.position_vertical,
            ) / PI
                * HALF_TURN
    };
    let (first_horizontal, first_vertical) = if is_at_body_atom {
        (
            body_atom.position_horizontal - origin.0,
            body_atom.position_vertical - origin.1,
        )
    } else {
        (
            body.horizontal - js_sin(spine) * SHOULDER_REACH * scale,
            body.vertical - js_cos(spine) * SHOULDER_REACH * scale,
        )
    };
    let first = PartPlace {
        scale_x: body.scale_x,
        horizontal: first_horizontal,
        vertical: first_vertical,
        rotation: turn(first_horizontal, first_vertical, arm1),
    };
    let (second_horizontal, second_vertical) = if is_at_body_atom {
        (
            body_atom.position_horizontal - origin.0 + SECOND_LIMB_SHIFT,
            body_atom.position_vertical - origin.1,
        )
    } else {
        (
            body.horizontal - js_sin(spine) * SHOULDER_REACH * scale + SECOND_LIMB_SHIFT,
            body.vertical - js_cos(spine) * SHOULDER_REACH * scale,
        )
    };
    let second = PartPlace {
        scale_x: body.scale_x,
        horizontal: second_horizontal,
        vertical: second_vertical,
        rotation: turn(second_horizontal, second_vertical, arm2),
    };
    (first, second)
}
