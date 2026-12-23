//! The leg and arm bones `$с0сеО` and `$МOocM` (frame2.js:20415–20530),
//! which the character's redraw calls for each leg and arm: from a phase,
//! the distance of the limb's atoms scaled to 1 to 120 (legs) or 1 to 60
//! (arms), they bend the limb's clips. They write the globals `trans`
//! (`$еlIpcO`) and `minus_trans` (`$el0eOc`), which only they read; the
//! clips they place go to the display in [`LimbBones`].
use crate::contact::State;

/// The `x`, `y` and `rotation` a bone gives one clip of a limb.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Placement {
    /// `x`.
    pub horizontal: f64,
    /// `y`.
    pub vertical: f64,
    /// `rotation`, in degrees.
    pub rotation: f64,
}

/// What an arm bone places: `lower` and `upper.rotation`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ArmBone {
    /// The clip `lower`.
    pub lower: Placement,
    /// `upper.rotation`, in degrees.
    pub upper_rotation: f64,
}

/// What a leg bone places: `lower`, `middle` and `upper.rotation`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LegBone {
    /// The clip `lower`.
    pub lower: Placement,
    /// The clip `middle`.
    pub middle: Placement,
    /// `upper.rotation`, in degrees.
    pub upper_rotation: f64,
}

/// The bones of one redraw: `leg1`, `leg2`, `arm1` and `arm2`, in the
/// order the redraw bends them (frame2.js:7932–7960).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LimbBones {
    /// `leg1` and `leg2`.
    pub legs: [LegBone; 2],
    /// `arm1` and `arm2`.
    pub arms: [ArmBone; 2],
}

/// An arm's phase per half of its bend.
///
/// Original: literals in `$МOocM`, game/scripts/frame2.js:20421–20434
const ARM_HALF: f64 = 30.0;

/// The first half of an arm's bend: `lower.x`, `lower.y`,
/// `lower.rotation` and `upper.rotation`, each `(a, b)` of
/// `a*minus_trans ∓ b*trans`.
///
/// Original: literals in `$МOocM`, game/scripts/frame2.js:20426–20430
const ARM_FIRST_HALF: [(f64, f64); 4] = [(-14.6, 13.1), (3.5, 7.5), (-63.3, 54.3), (61.3, 42.3)];

/// The second half of an arm's bend: `lower.x` and `lower.y` as above,
/// then the factors of `minus_trans` of `lower.rotation` and
/// `upper.rotation`.
///
/// Original: literals in `$МOocM`, game/scripts/frame2.js:20437–20441
const ARM_SECOND_HALF: ([(f64, f64); 2], f64, f64) = ([(-13.1, 3.05), (7.5, 13.7)], -54.3, 42.3);

/// A leg's phase per third of its bend after the first two.
///
/// Original: literals in `$с0сеО`, game/scripts/frame2.js:20479–20512
const LEG_THIRD: f64 = 30.0;

/// A leg's phase at the end of its first part, which is two thirds.
///
/// Original: literal in `$с0сеО`, game/scripts/frame2.js:20479–20481
const LEG_FIRST_PART: f64 = 60.0;

/// A leg's phase at the end of its second part.
///
/// Original: literal in `$с0сеО`, game/scripts/frame2.js:20495
const LEG_SECOND_PART: f64 = 90.0;

/// The thirds subtracted from the phase in the second and third part.
///
/// Original: literals in `$с0сеО`, game/scripts/frame2.js:20497 and 20512
const LEG_PART_OFFSETS: (f64, f64) = (2.0, 3.0);

/// The locals of the middle clip of a straight leg: `x`, `y` and
/// `rotation` at the phases 90, 60 and 0, and the side factor.
///
/// Original: literals in `$с0сеО`, game/scripts/frame2.js:20446–20457
const STRAIGHT_LEG: LegLocals = LegLocals {
    at_ninety: (5.35, 8.95, 40.4),
    at_sixty: (8.7, 6.75, 65.0),
    at_zero: (9.1, 7.85, 85.3),
    side: 1.0,
};

/// The same locals of a bent leg.
///
/// Original: literals in `$с0сеО`, game/scripts/frame2.js:20459–20473
const BENT_LEG: LegLocals = LegLocals {
    at_ninety: (-4.4, 6.25, -4.6),
    at_sixty: (-5.0, 0.35, -3.2),
    at_zero: (-6.1, 2.4, -10.7),
    side: -1.0,
};

/// The first part of a leg's bend: `lower.x`, `lower.y` and
/// `lower.rotation`, each `(a, b)` of `a*minus_trans ∓ b*trans`, and the
/// factor of `upper.rotation`.
///
/// Original: literals in `$с0сеО`, game/scripts/frame2.js:20484–20492
const LEG_FIRST: ([(f64, f64); 3], f64) = ([(-8.35, 7.9), (9.75, 13.25), (3.4, 14.0)], 55.4);

/// The second part, as [`LEG_FIRST`], and the two factors of
/// `upper.rotation`.
///
/// Original: literals in `$с0сеО`, game/scripts/frame2.js:20500–20508
const LEG_SECOND: ([(f64, f64); 3], (f64, f64)) =
    ([(-7.9, 6.9), (13.25, 20.75), (14.0, 6.8)], (-55.4, 39.4));

/// The third part: `lower.x` and `lower.y` as above, the factor of
/// `lower.rotation`, the `middle` ends at phase 120 and the factors of
/// `upper.rotation`.
///
/// Original: literals in `$с0сеО`, game/scripts/frame2.js:20515–20523
const LEG_THIRD_PART: LegEnd = LegEnd {
    lower: [(-6.9, 4.35), (20.75, 29.95)],
    lower_rotation: 6.8,
    middle_end: (0.3, 14.1, 6.3),
    upper: (8.5, 39.4),
};

/// The `var` locals of the leg bone that a bent leg changes
/// (frame2.js:20446–20473).
#[derive(Debug, Clone, Copy)]
struct LegLocals {
    /// `$pTТо0е`, `$M1оlIр`, `$lAо1TT`.
    at_ninety: (f64, f64, f64),
    /// `$pHoеАс`, `$0АIHpA`, `$M1Н1lM`.
    at_sixty: (f64, f64, f64),
    /// `$срlOHр`, `$сAAсAe`, `$cМIHМТ`.
    at_zero: (f64, f64, f64),
    /// `$oI1орe`.
    side: f64,
}

/// The literals of the last part of a leg's bend.
#[derive(Debug, Clone, Copy)]
struct LegEnd {
    /// `lower.x` and `lower.y`.
    lower: [(f64, f64); 2],
    /// `lower.rotation`.
    lower_rotation: f64,
    /// The `trans` factors of `middle.x` (subtracted), `middle.y` and
    /// `middle.rotation`.
    middle_end: (f64, f64, f64),
    /// `upper.rotation`: the factor of `trans` and of `minus_trans`.
    upper: (f64, f64),
}

/// Set `trans` and `minus_trans` (`$еlIpcO=…; $el0eOc=1-$еlIpcO;`) and
/// return both.
fn set_trans(state: &mut State, trans: f64) -> (f64, f64) {
    state.trans = Some(trans);
    let minus_trans = 1.0 - trans;
    state.minus_trans = Some(minus_trans);
    (trans, minus_trans)
}

/// Bend an arm to `phase` (1 to 60): the first half lowers the forearm,
/// the second straightens it.
///
/// Original: `$МOocM`, game/scripts/frame2.js:20418–20443
/// Flash: `ArmBone`
pub(crate) fn arm_bone(state: &mut State, phase: f64) -> ArmBone {
    let mut bone = ArmBone::default();
    if phase < ARM_HALF {
        let (trans, minus_trans) = set_trans(state, phase / ARM_HALF);
        let [horizontal, vertical, rotation, upper] = ARM_FIRST_HALF;
        bone.lower.horizontal = horizontal.0 * minus_trans - horizontal.1 * trans;
        bone.lower.vertical = vertical.0 * minus_trans + vertical.1 * trans;
        bone.lower.rotation = rotation.0 * minus_trans - rotation.1 * trans;
        bone.upper_rotation = upper.0 * minus_trans + upper.1 * trans;
    } else {
        let (trans, minus_trans) = set_trans(state, phase / ARM_HALF - 1.0);
        let ([horizontal, vertical], rotation, upper) = ARM_SECOND_HALF;
        bone.lower.horizontal = horizontal.0 * minus_trans - horizontal.1 * trans;
        bone.lower.vertical = vertical.0 * minus_trans + vertical.1 * trans;
        bone.lower.rotation = rotation * minus_trans;
        bone.upper_rotation = upper * minus_trans;
    }
    bone
}

/// Bend a leg to `phase` (1 to 120) in three parts; a bent leg
/// (`is_bent`, the model 34 of `mdl_leg1_upper`) turns its middle and
/// upper clips the other way. The fourth parameter, the character's
/// `stand`, is not read.
///
/// Original: `$с0сеО`, game/scripts/frame2.js:20444–20530
/// Flash: `LegBone`
pub(crate) fn leg_bone(state: &mut State, phase: f64, is_bent: bool) -> LegBone {
    let mut locals = STRAIGHT_LEG;
    if is_bent {
        locals = BENT_LEG;
    }
    let side = locals.side;
    let mut bone = LegBone::default();
    if phase < LEG_FIRST_PART {
        let (trans, minus_trans) = set_trans(state, phase / LEG_FIRST_PART);
        let ([horizontal, vertical, rotation], upper) = LEG_FIRST;
        bone.lower.horizontal = horizontal.0 * minus_trans - horizontal.1 * trans;
        bone.lower.vertical = vertical.0 * minus_trans + vertical.1 * trans;
        bone.lower.rotation = rotation.0 * minus_trans + rotation.1 * trans;
        bone.middle.horizontal = locals.at_zero.0 * minus_trans + locals.at_sixty.0 * trans;
        bone.middle.vertical = locals.at_zero.1 * minus_trans + locals.at_sixty.1 * trans;
        bone.middle.rotation = locals.at_zero.2 * minus_trans + locals.at_sixty.2 * trans;
        bone.upper_rotation = -upper * minus_trans * side - upper * trans * side;
    } else if phase < LEG_SECOND_PART {
        let (trans, minus_trans) = set_trans(state, phase / LEG_THIRD - LEG_PART_OFFSETS.0);
        let ([horizontal, vertical, rotation], upper) = LEG_SECOND;
        bone.lower.horizontal = horizontal.0 * minus_trans - horizontal.1 * trans;
        bone.lower.vertical = vertical.0 * minus_trans + vertical.1 * trans;
        bone.lower.rotation = rotation.0 * minus_trans + rotation.1 * trans;
        bone.middle.horizontal = locals.at_sixty.0 * minus_trans + locals.at_ninety.0 * trans;
        bone.middle.vertical = locals.at_sixty.1 * minus_trans + locals.at_ninety.1 * trans;
        bone.middle.rotation = locals.at_sixty.2 * minus_trans + locals.at_ninety.2 * trans;
        bone.upper_rotation = upper.0 * minus_trans * side - upper.1 * trans * side;
    } else {
        let (trans, minus_trans) = set_trans(state, phase / LEG_THIRD - LEG_PART_OFFSETS.1);
        let end = LEG_THIRD_PART;
        let [horizontal, vertical] = end.lower;
        bone.lower.horizontal = horizontal.0 * minus_trans - horizontal.1 * trans;
        bone.lower.vertical = vertical.0 * minus_trans + vertical.1 * trans;
        bone.lower.rotation = end.lower_rotation * minus_trans;
        bone.middle.horizontal = locals.at_ninety.0 * minus_trans - end.middle_end.0 * trans;
        bone.middle.vertical = locals.at_ninety.1 * minus_trans + end.middle_end.1 * trans;
        bone.middle.rotation = locals.at_ninety.2 * minus_trans + end.middle_end.2 * trans;
        bone.upper_rotation = end.upper.0 * trans - end.upper.1 * minus_trans * side;
    }
    bone
}
