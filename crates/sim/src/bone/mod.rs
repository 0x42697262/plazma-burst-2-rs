mod tuning;

/// Pair of coordinates in original world units.
#[derive(Debug, Clone, Copy)]
pub struct Offset {
    /// Positive to the right.
    pub horizontal: f64,
    /// Positive downward.
    pub vertical: f64,
}

/// Physics setting for the previous-position correction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhysicsQuality {
    /// Update the current position only.
    Full,
    /// Apply the thresholded correction to position history too.
    Lite,
}

/// Point state touched by one `TurnBone` call.
#[derive(Debug, Clone, Copy)]
pub struct Atom {
    /// Current world position.
    pub position: Offset,
    /// Position history used by lite physics.
    pub previous: Offset,
    /// Velocity after constraints and owner blending.
    pub velocity: Offset,
}

impl Atom {
    /// Apply one target using the owner's selected GSPEED or GSPEED2.
    /// Port of game/scripts/frame2.js:17783–17849 (Flash MainTimeline.as:17003–17029).
    ///
    /// # Quirk
    /// Gains strictly above half snap to one before squaring.
    /// The previous-position adjustment uses the already updated position.
    pub fn turn_bone(
        &mut self,
        target: Offset,
        owner_velocity: Offset,
        gain: f64,
        speed: f64,
        quality: PhysicsQuality,
    ) {
        let mut weight = if gain > tuning::HALF {
            1.
        } else {
            gain
        };
        let scaled = weight * tuning::HALF;
        weight *= scaled;
        weight *= speed;
        if weight > 1. {
            weight = 1.;
        }
        self.position.horizontal -= (self.position.horizontal - target.horizontal) * weight;
        self.position.vertical -= (self.position.vertical - target.vertical) * weight;
        let across = (self.position.horizontal - target.horizontal) * weight;
        let down = (self.position.vertical - target.vertical) * weight;
        if quality == PhysicsQuality::Lite && weight > tuning::PRIOR_THRESHOLD {
            self.previous.horizontal -= across;
            self.previous.vertical -= down;
        }
        self.velocity.horizontal -= across;
        self.velocity.vertical -= down;
        self.velocity.horizontal = (self.velocity.horizontal * tuning::HISTORY
            + owner_velocity.horizontal)
            * tuning::BLEND;
        self.velocity.vertical =
            (self.velocity.vertical * tuning::HISTORY + owner_velocity.vertical) * tuning::BLEND;
    }
}

/// Sprite transform relative to its parent, before atlas registration.
#[derive(Clone, Copy, Debug)]
pub struct Transform {
    /// Local horizontal translation.
    pub horizontal: f64,
    /// Local vertical translation.
    pub vertical: f64,
    /// Clockwise rotation in degrees.
    pub rotation: f64,
}

impl Transform {
    const fn new(horizontal: f64, vertical: f64, rotation: f64) -> Self {
        Self {
            horizontal,
            vertical,
            rotation,
        }
    }

    fn between(self, other: Self, phase: f64) -> Self {
        let remaining = 1. - phase;
        Self::new(
            self.horizontal * remaining + other.horizontal * phase,
            self.vertical * remaining + other.vertical * phase,
            self.rotation * remaining + other.rotation * phase,
        )
    }
}

/// Rotations and offsets assigned to the original limb clips.
#[derive(Clone, Copy, Debug)]
pub struct LimbPose {
    /// Rotation of the upper clip in degrees.
    pub upper_rotation: f64,
    /// Additional joint used only by legs.
    pub middle: Option<Transform>,
    /// End clip.
    pub lower: Transform,
}

/// Direction of knee flexion selected by the skin.
#[derive(Clone, Copy, Debug)]
pub enum Bend {
    /// Standard leg articulation.
    Forward,
    /// Alternate joint layout for skin 34.
    Reversed,
}

/// Interpolate the arm clips given the original extension parameter.
/// Port of game/scripts/frame2.js:20418–20443 (Flash MainTimeline.as:18793).
#[must_use]
pub fn arm_pose(extension: f64) -> LimbPose {
    let scaled = extension / tuning::ARM_INTERVAL;
    let (lower, upper_rotation) = if extension < tuning::ARM_INTERVAL {
        (
            tuning::ARM_FOLDED.between(tuning::ARM_BENT, scaled),
            tuning::SHOULDER_FOLDED * (1. - scaled) + tuning::SHOULDER_BENT * scaled,
        )
    } else {
        let phase = scaled - 1.;
        let mut lower = tuning::ARM_BENT.between(tuning::ARM_EXTENDED, phase);
        lower.rotation = tuning::ARM_BENT.rotation * (1. - phase);
        (lower, tuning::SHOULDER_BENT * (1. - phase))
    };
    LimbPose {
        upper_rotation,
        middle: None,
        lower,
    }
}

/// Interpolate the leg clips without rounding the extension to a frame.
/// Port of game/scripts/frame2.js:20444–20530 (Flash MainTimeline.as:18815).
#[must_use]
pub fn leg_pose(extension: f64, direction: Bend) -> LimbPose {
    let ([folded, bent, open], sign) = match direction {
        Bend::Forward => (tuning::FORWARD, 1.),
        Bend::Reversed => (tuning::REVERSED, -1.),
    };
    if extension < tuning::FIRST {
        let phase = extension / tuning::FIRST;
        return LimbPose {
            upper_rotation: tuning::FOLDED_ANGLE * (1. - phase) * sign
                + tuning::FOLDED_ANGLE * phase * sign,
            middle: Some(folded.between(bent, phase)),
            lower: tuning::FOOT_FOLDED.between(tuning::FOOT_BENT, phase),
        };
    }
    if extension < tuning::SECOND {
        let phase = extension / tuning::INTERVAL - tuning::BENT_PHASE;
        return LimbPose {
            upper_rotation: tuning::FOLDED_ANGLE * (1. - phase) * sign
                + tuning::OPEN_ANGLE * phase * sign,
            middle: Some(bent.between(open, phase)),
            lower: tuning::FOOT_BENT.between(tuning::FOOT_OPEN, phase),
        };
    }
    let phase = extension / tuning::INTERVAL - tuning::OPEN_PHASE;
    LimbPose {
        upper_rotation: tuning::STRAIGHT_ANGLE * phase + tuning::OPEN_ANGLE * (1. - phase) * sign,
        middle: Some(open.between(tuning::STRAIGHT, phase)),
        lower: tuning::FOOT_OPEN.between(tuning::FOOT_STRAIGHT, phase),
    }
}
