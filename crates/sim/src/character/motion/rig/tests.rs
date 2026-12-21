//! Exact boundaries for intact links.
use crate::{
    Atom, Offset, Rectangle,
    skeleton::{Limit, Link, Point},
};

fn at(horizontal: f64) -> Atom {
    let position = Offset {
        horizontal,
        vertical: 0.,
    };
    Atom {
        position,
        previous: position,
        velocity: Offset {
            horizontal: 0.,
            vertical: 0.,
        },
    }
}

#[test]
fn strict_limits_and_emergency_displacement() {
    const SOLID: Rectangle = Rectangle {
        left: -50.,
        top: -50.,
        width: 100.,
        height: 100.,
    };
    for limit in [Limit::Min, Limit::Max] {
        assert!(!Link(Point::Toe, Point::First, limit, 10., 1.).active(10.));
    }
    for (rest, length) in [(20., 30.), (4., 11.), (20., 10.)] {
        let mut first = at(0.);
        let mut second = at(length);
        Link(Point::Toe, Point::First, Limit::Fixed, rest, 0.5).apply(
            &mut first,
            &mut second,
            1.,
            &[SOLID],
        );
        assert_eq!(first.position.horizontal.to_bits(), 0_f64.to_bits());
    }
    let mut first = at(0.);
    let mut second = at(4.);
    Link(Point::Toe, Point::First, Limit::Fixed, 2., 0.6).apply(
        &mut first,
        &mut second,
        1.,
        &[SOLID],
    );
    assert_eq!(first.velocity.horizontal.to_bits(), 0.6_f64.to_bits());
}

#[test]
fn retry_requires_both_strict_residual_thresholds() {
    for (rest, length) in [(23., 38.), (31., 46.5)] {
        let link = Link(Point::Toe, Point::First, Limit::Fixed, rest, 1.);
        assert!(!link.requires_retry(length));
        assert!(link.requires_retry(length.next_up()));
    }
}

#[test]
fn pressure_needs_opposite_interior_faces_on_the_same_atom() -> Result<(), &'static str> {
    use crate::{
        Equipment, WallGrid, World,
        character::motion::{rig::pressure::Faces, surface::Face},
    };
    const FLOOR: crate::Rectangle = crate::Rectangle {
        left: -800.,
        top: 0.,
        width: 1600.,
        height: 160.,
    };
    let grid = WallGrid::new(FLOOR, 1).ok_or("grid")?;
    let mut world = World::new(grid, FLOOR, (0., -140.), Equipment::EmptyHands).ok_or("world")?;
    let mut faces = Faces::default();
    faces.add(Some(Face::Left));
    faces.add(Some(Face::Top));
    world.player.stability = 0.;
    world.pressure(&faces);
    assert_eq!(world.player.status.pressure.to_bits(), 0_f64.to_bits());
    faces.add(Some(Face::Right));
    world.player.stability = 1.;
    world.pressure(&faces);
    assert_eq!(world.player.status.pressure.to_bits(), 0_f64.to_bits());
    world.player.stability = 0.;
    world.pressure(&faces);
    assert_eq!(world.stability().to_bits(), (-0.1_f64).to_bits());
    assert_eq!(world.impacts.pain_after, Some(0));
    let previous = world.player.status.pressure;
    assert!(previous > 0.);
    world.impacts.pain_after = None;
    world.pressure(&Faces::default());
    assert_eq!(world.player.status.pressure.to_bits(), previous.to_bits());
    let mut released = Faces::default();
    released.add(Some(Face::Bottom));
    world.pressure(&released);
    assert_eq!(previous.to_bits(), 2_f64.to_bits());
    assert_eq!(world.player.status.pressure.to_bits(), 1_f64.to_bits());
    assert_eq!(world.impacts.pain_after, None);
    Ok(())
}

#[test]
fn exact_rest_length_preserves_negative_zero() {
    const LENGTH: f64 = 10.;
    let mut first = at(0.);
    first.velocity.horizontal = -0.;
    let mut second = at(LENGTH);
    Link(Point::Toe, Point::First, Limit::Fixed, LENGTH, 1.).apply(
        &mut first,
        &mut second,
        1.,
        &[],
    );
    assert_eq!(first.velocity.horizontal.to_bits(), (-0_f64).to_bits());
}

#[test]
fn bone_weight_saturates_above_double_speed() {
    let mut atom = at(0.);
    let target = at(1.).position;
    atom.turn_bone(
        target,
        atom.velocity,
        1.,
        2_f64.next_up(),
        crate::PhysicsQuality::Full,
    );
    assert_eq!(
        atom.position.horizontal.to_bits(),
        target.horizontal.to_bits()
    );
}
