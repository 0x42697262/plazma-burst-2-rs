mod tuning;
use crate::{Bend, LimbPose, Offset, Transform, arm_pose, leg_pose};
use core::f64::consts::PI;
use pb2_js_number::{js_atan2, js_cos, js_sin, js_sqrt};

/// A root clip relative to the player's feet at unit scale.
#[derive(Debug, Clone, Copy)]
pub struct Clip {
    /// Offset and rotation before applying sprite registration.
    pub transform: Transform,
    /// Local transforms for the child clips of an arm or leg.
    pub limb: Option<LimbPose>,
}

/// Intact player clips at unit scale, facing right.
#[derive(Debug, Clone, Copy)]
pub struct SpawnPose {
    /// Original one-based head timeline.
    pub head: u16,
    /// Shared one-based frame for the remaining clips.
    pub body: u16,
    /// Back arm, back leg, toe, torso, head, front leg and front arm.
    pub clips: [Clip; 7],
}

/// Port of game/scripts/frame2.js:7920–7929,7995–8021.
fn limb(origin: Offset, angle: f64, pose: LimbPose) -> Clip {
    Clip {
        transform: Transform {
            horizontal: origin.horizontal,
            vertical: origin.vertical,
            rotation: tuning::HALF_TURN - angle / PI * tuning::HALF_TURN,
        },
        limb: Some(pose),
    }
}

/// Port of game/scripts/frame2.js:7923,7929,7977–7980,8007,8021,8033.
fn angle(origin: Offset, end: Offset) -> f64 {
    js_atan2(
        origin.horizontal - end.horizontal,
        origin.vertical - end.vertical,
    )
}

/// Port of game/scripts/frame2.js:7943–7959.
fn extension(origin: Offset, end: Offset, length: f64, frames: f64) -> f64 {
    let across = origin.horizontal - end.horizontal;
    let down = origin.vertical - end.vertical;
    (js_sqrt(across * across + down * down) / length * frames).clamp(1., frames)
}

fn plain(origin: Offset, angle: f64) -> Clip {
    Clip {
        transform: Transform {
            horizontal: origin.horizontal,
            vertical: origin.vertical,
            rotation: -angle / PI * tuning::HALF_TURN,
        },
        limb: None,
    }
}

impl SpawnPose {
    /// Select the original head before remapping body frames and assemble
    /// the initial child transforms in display order. No animations are advanced.
    /// Port of game/scripts/frame2.js:12409–12432,7785–7802,7904–8033 and
    /// game/scripts/spritesheets.js:1523–1567.
    ///
    /// # Quirk
    /// Both legs rotate about the toe. The second leg's display offset
    /// affects only translation. Pinned by `spawn_clip_transforms_match_browser`.
    #[must_use]
    pub fn new(skin: u16) -> Option<Self> {
        let point = |horizontal, vertical| Offset {
            horizontal,
            vertical,
        };
        Self::from_atoms(
            skin,
            point(0., 0.),
            point(0., tuning::TOE),
            point(0., tuning::TOE - tuning::TORSO_LENGTH),
            point(0., tuning::HEAD_END),
            [-tuning::SPREAD, tuning::SPREAD].map(|across| point(across, tuning::LEG)),
            [-tuning::SPREAD, tuning::SPREAD].map(|across| point(across, tuning::HAND)),
        )
    }

    /// Assemble intact clips from world positions without frame interpolation.
    /// Legs and hands use creation order. The head end sets the gaze direction.
    /// Port of game/scripts/frame2.js:7904–8033,12409–12432.
    #[must_use]
    pub fn from_atoms(
        skin: u16,
        feet: Offset,
        toe: Offset,
        torso: Offset,
        head_end: Offset,
        legs: [Offset; 2],
        hands: [Offset; 2],
    ) -> Option<Self> {
        if skin == 0 {
            return None;
        }
        let mut body = skin;
        if tuning::HEAD_ONLY.contains(&skin) {
            body = 1;
        }
        if skin == tuning::SPECIAL_HEAD {
            body = tuning::SPECIAL_BODY;
        }
        let bend = if body == tuning::REVERSE_KNEE {
            Bend::Reversed
        } else {
            Bend::Forward
        };
        let root = Offset {
            horizontal: toe.horizontal - feet.horizontal,
            vertical: toe.vertical - feet.vertical,
        };
        let lean = angle(toe, torso);
        let sine = js_sin(lean);
        let cosine = js_cos(lean);
        let chest = Offset {
            horizontal: root.horizontal + sine * tuning::BODY_OFFSET,
            vertical: root.vertical + cosine * tuning::BODY_OFFSET,
        };
        let anchor = |distance: f64, shift: f64| Offset {
            horizontal: chest.horizontal - sine * distance + shift,
            vertical: chest.vertical - cosine * distance,
        };
        let world = |local: Offset| Offset {
            horizontal: local.horizontal + feet.horizontal,
            vertical: local.vertical + feet.vertical,
        };
        let leg = |endpoint, shift| {
            let pose = leg_pose(
                extension(toe, endpoint, tuning::LEG_LENGTH, tuning::LEG_EXTENSION),
                bend,
            );
            limb(
                Offset {
                    horizontal: root.horizontal + shift,
                    ..root
                },
                angle(toe, endpoint),
                pose,
            )
        };
        let arm = |endpoint, shift| {
            let shoulder = anchor(tuning::SHOULDER, shift);
            let pose = arm_pose(extension(
                torso,
                endpoint,
                tuning::ARM_LENGTH,
                tuning::ARM_EXTENSION,
            ));
            limb(shoulder, angle(world(shoulder), endpoint), pose)
        };
        let head = anchor(tuning::HEAD, 0.);
        let [front_leg, back_leg] = legs;
        let [front_arm, back_arm] = hands;
        let clips = [
            arm(back_arm, tuning::BACK),
            leg(back_leg, tuning::BACK),
            plain(root, lean),
            plain(chest, lean),
            plain(head, angle(world(head), head_end)),
            leg(front_leg, 0.),
            arm(front_arm, 0.),
        ];
        Some(Self {
            head: skin,
            body,
            clips,
        })
    }
}

/// Head and gaze endpoint offsets in game/scripts/frame2.js:7801–7802.
#[test]
fn gaze_endpoint_is_nine_units_above_the_head() {
    const HEAD: f64 = -31. - 3. - 25. - 4.;
    const DISTANCE: f64 = 9.;
    assert_eq!(tuning::HEAD_END.to_bits(), (HEAD - DISTANCE).to_bits());
}
