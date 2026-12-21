//! Bone history threshold behavior.
#![no_std]
#![forbid(unsafe_code)]
use pb2_sim::{Atom, Offset, PhysicsQuality};
const INITIAL: Atom = Atom {
    position: Offset {
        horizontal: 3.,
        vertical: -17.,
    },
    previous: Offset {
        horizontal: 2.,
        vertical: -15.,
    },
    velocity: Offset {
        horizontal: 1.,
        vertical: -1.,
    },
};
const TARGET: Offset = Offset {
    horizontal: 21.,
    vertical: -42.,
};
const OWNER: Offset = Offset {
    horizontal: 3.25,
    vertical: -2.75,
};
/// The lite history update uses a strict weight threshold at game/scripts/frame2.js:17811.
#[test]
fn lite_history_boundary() {
    const FULL_GAIN: f64 = 1.;
    const THRESHOLD_SPEED: f64 = 0.4;
    let mut atom = INITIAL;
    atom.turn_bone(
        TARGET,
        OWNER,
        FULL_GAIN,
        THRESHOLD_SPEED,
        PhysicsQuality::Lite,
    );
    assert_eq!(
        atom.previous.horizontal.to_bits(),
        INITIAL.previous.horizontal.to_bits()
    );
    assert_eq!(
        atom.previous.vertical.to_bits(),
        INITIAL.previous.vertical.to_bits()
    );
    atom.turn_bone(
        TARGET,
        OWNER,
        FULL_GAIN,
        THRESHOLD_SPEED.next_up(),
        PhysicsQuality::Lite,
    );
    assert_ne!(
        atom.previous.horizontal.to_bits(),
        INITIAL.previous.horizontal.to_bits()
    );
}
