//! Boundary checks for branches not separated by the sampled input schedules.
use crate::{
    Equipment, Horizontal, Milliseconds, Rectangle, Vertical, WallGrid, World, character::movement,
};

const FLOOR: Rectangle = Rectangle {
    left: -800.,
    top: 0.,
    width: 1600.,
    height: 160.,
};
const AIRBORNE: (f64, f64) = (0., -240.);

fn airborne() -> Result<World, &'static str> {
    let grid = WallGrid::new(FLOOR, 1).ok_or("floor")?;
    World::new(grid, FLOOR, AIRBORNE, Equipment::Armed).ok_or("airborne")
}

#[test]
fn running_jump_requires_aligned_velocity_strictly_beyond_threshold() -> Result<(), &'static str> {
    for direction in [-1., 1.] {
        for (velocity, boost) in [
            (-1., false),
            (0., false),
            (movement::RUNNING_THRESHOLD, false),
            (movement::RUNNING_THRESHOLD.next_up(), true),
        ] {
            let mut world = airborne()?;
            world.player.moving_speed = direction;
            world.player.across = direction * velocity;
            let mut expected = world.player.across;
            if boost {
                expected += direction;
            }
            world.jump();
            assert_eq!(world.velocity().0.to_bits(), expected.to_bits());
        }
    }
    Ok(())
}

#[test]
fn air_steering_stops_at_the_limit() -> Result<(), &'static str> {
    let mut world = airborne()?;
    world.player.across = movement::STEERING_LIMIT;
    world.advance(Milliseconds(17), Horizontal::Right, Vertical::Neutral);
    assert_eq!(
        world.velocity().0.to_bits(),
        movement::STEERING_LIMIT.to_bits()
    );
    Ok(())
}

#[test]
fn step_draw_requires_crossing_the_phase_boundary() -> Result<(), &'static str> {
    let mut world = airborne()?;
    world.player.moving_speed = 1.;
    world.player.phase = -core::f64::consts::PI;
    assert!(!world.walk(0.));
    assert!(world.walk(1.));
    Ok(())
}

#[test]
fn invalid_pointer_does_not_replace_previous_target() -> Result<(), &'static str> {
    let mut world = airborne()?;
    let valid = crate::Offset {
        horizontal: AIRBORNE.0,
        vertical: AIRBORNE.1,
    };
    world.aim_at(valid);
    for invalid in [
        crate::Offset {
            horizontal: f64::NAN,
            ..valid
        },
        crate::Offset {
            vertical: f64::INFINITY,
            ..valid
        },
    ] {
        world.aim_at(invalid);
        let target = world.player.target.ok_or("target lost")?;
        assert_eq!(target.horizontal.to_bits(), valid.horizontal.to_bits());
        assert_eq!(target.vertical.to_bits(), valid.vertical.to_bits());
    }
    Ok(())
}

const SIDE: Rectangle = Rectangle {
    left: 80.,
    top: -250.,
    width: 40.,
    height: 250.,
};
const LEFT_FACE: f64 = 75.;
const RIGHT_FACE: f64 = 125.;
const MID_HEIGHT: f64 = -140.;
const RUN: f64 = 9.;
const PUSH: f64 = 7.;
const SPEED: f64 = 0.5;

fn beside_wall(horizontal: f64, vertical: f64) -> Result<World, &'static str> {
    let grid = WallGrid::new(
        Rectangle {
            top: SIDE.top,
            height: FLOOR.height - SIDE.top,
            ..FLOOR
        },
        2,
    )
    .ok_or("grid")?;
    World::new(grid, FLOOR, (horizontal, vertical), Equipment::EmptyHands)
        .and_then(|world| world.with_wall(grid, SIDE))
        .ok_or("side")
}

/// Exact strict intervals at game/scripts/frame2.js:23868–23876 and
/// `flash/pb2_re34_fla/MainTimeline.as:22086–22105`.
#[test]
fn rebound_requires_both_open_speed_intervals_and_a_free_direction() -> Result<(), &'static str> {
    const MIN: f64 = 6.;
    const MAX: f64 = 16.;
    const UP: f64 = -8.;
    const DOWN: f64 = 4.;
    for (face, direction, into, away) in [
        (LEFT_FACE, 1., Horizontal::Right, Horizontal::Left),
        (RIGHT_FACE, -1., Horizontal::Left, Horizontal::Right),
    ] {
        let origin = beside_wall(face, MID_HEIGHT)?;
        for (across, down, command, vertical, allowed) in [
            (MIN, 0., away, Vertical::Jump, false),
            (MIN.next_up(), 0., away, Vertical::Jump, true),
            (MAX.next_down(), 0., away, Vertical::Jump, true),
            (MAX, 0., away, Vertical::Jump, false),
            (RUN, UP, away, Vertical::Jump, false),
            (RUN, UP.next_up(), away, Vertical::Jump, true),
            (RUN, DOWN.next_down(), away, Vertical::Jump, true),
            (RUN, DOWN, away, Vertical::Jump, false),
            (RUN, 0., into, Vertical::Jump, false),
            (RUN, 0., Horizontal::Neutral, Vertical::Jump, true),
            (RUN, 0., away, Vertical::Neutral, false),
        ] {
            let mut world = origin.clone();
            world.player.across = direction * across;
            world.player.down = down;
            world.contacts(command, vertical, SPEED);
            let expected = if allowed {
                -direction * PUSH
            } else {
                0.
            };
            assert_eq!(
                world.velocity().0.to_bits(),
                expected.to_bits(),
                "{face} {across} {down} {command:?}"
            );
            if allowed {
                assert_eq!(world.velocity().1.to_bits(), down.min(-PUSH).to_bits());
            }
        }
    }
    Ok(())
}

#[test]
fn wall_responses_separate_outgoing_speed_and_normal_drag() -> Result<(), &'static str> {
    const SLOW: f64 = 4.;
    const DROP: f64 = 2.;
    const RETAIN: f64 = 0.9;
    const AMPLIFY: f64 = 1.25;
    for (face, direction) in [(LEFT_FACE, -1.), (RIGHT_FACE, 1.)] {
        for (across, expected, down) in [
            (SLOW.next_down(), 0., DROP),
            (SLOW, direction * SLOW * AMPLIFY, DROP * RETAIN),
        ] {
            let mut world = beside_wall(face, MID_HEIGHT)?;
            world.player.across = direction * across;
            world.player.down = DROP;
            world.contacts(Horizontal::Neutral, Vertical::Neutral, SPEED);
            assert_eq!(world.velocity().0.to_bits(), expected.to_bits());
            assert_eq!(world.velocity().1.to_bits(), down.to_bits());
        }
    }
    Ok(())
}

#[cfg(feature = "authored-world")]
#[test]
fn contact_history_delays_another_impact_draw() {
    let mut impacts = crate::character::motion::draws::Impacts::default();
    impacts.contact(1, 7.);
    impacts.contact(5, 8.);
    impacts.begin(1);
    impacts.contact(1, 8.);
    assert_eq!(impacts.requests, 0);
    impacts.begin(1);
    impacts.contact(1, 7_f64.next_up());
    assert_eq!(impacts.requests, 1);
}

#[cfg(feature = "authored-world")]
#[test]
fn spawn_records_and_damping_depend_on_support() -> Result<(), &'static str> {
    use crate::{PhysicsQuality, Spawn, skeleton::Point};
    let spawn = Spawn {
        horizontal: 0.,
        vertical: -240.,
        speed_horizontal: 2.,
        speed_vertical: 4.,
    };
    let mut full = airborne()?.at_spawn(spawn);
    let mut lite = full.clone().with_physics(PhysicsQuality::Lite);
    assert!(lite.records_atoms());
    let before = full.atoms.get(Point::Toe);
    full.spawn_physics(0.5);
    lite.spawn_physics(0.5);
    assert!(full.records_atoms());
    assert!(!lite.records_atoms());
    let toe = lite.atoms.get(Point::Toe);
    assert_eq!(
        toe.previous.vertical.to_bits(),
        (before.previous.vertical + 2.).to_bits()
    );
    assert_eq!(
        full.atoms.get(Point::Toe).velocity.vertical.to_bits(),
        3.92_f64.to_bits()
    );
    for depth in [0., 100., 101.] {
        let mut supported = airborne()?.at_spawn(spawn);
        let floor = Rectangle {
            top: before.position.vertical + supported.atoms.radius[0] + 3. - depth,
            height: 100.,
            ..FLOOR
        };
        supported.level = alloc::sync::Arc::new(
            crate::Level::from_geometry(spawn, alloc::vec![floor]).ok_or("floor")?,
        );
        supported.spawn_physics(0.5);
        assert_eq!(
            supported.atoms.get(Point::Toe).velocity.vertical.to_bits() == 4_f64.to_bits(),
            depth <= 100.
        );
    }
    Ok(())
}

#[test]
fn stride_at_pi_does_not_request_a_sound() -> Result<(), &'static str> {
    let mut world = airborne()?;
    world.player.phase = core::f64::consts::PI;
    world.player.moving_speed = 0.;
    assert!(!world.walk(1.));
    Ok(())
}

#[test]
fn surface_bounds_include_exact_tangency_and_exclude_separated_sweeps() {
    use crate::{Atom, Offset, character::motion::surface::collide};
    const BLOCK: Rectangle = Rectangle {
        left: 0.,
        top: 0.,
        width: 20.,
        height: 20.,
    };
    for (horizontal, vertical, dx, dy) in [
        (-2., 10., -1., 0.),
        (22., 10., 1., 0.),
        (10., -3., 0., -1.),
        (10., 22., 0., 1.),
    ] {
        for (gap, expected) in [(0., true), (1., false), (2., false)] {
            let position = Offset {
                horizontal: horizontal + gap * dx,
                vertical: vertical + gap * dy,
            };
            let mut atom = Atom {
                position,
                previous: position,
                velocity: Offset {
                    horizontal: 0.,
                    vertical: 0.,
                },
            };
            assert_eq!(
                collide(&mut atom, BLOCK, 2., 1., position, position, |_, _| false).is_some(),
                expected
            );
            if !expected {
                atom.position = Offset {
                    horizontal: 10.,
                    vertical: 10.,
                };
                assert!(
                    collide(&mut atom, BLOCK, 2., 1., position, position, |_, _| false).is_none()
                );
            }
        }
    }
}

#[test]
fn embedded_tie_retains_horizontal_impact_and_queries_rewound_center() {
    use crate::{Atom, Offset, character::motion::surface::collide};
    let position = Offset {
        horizontal: 0.,
        vertical: 80.,
    };
    let mut atom = Atom {
        position,
        previous: position,
        velocity: Offset {
            horizontal: 2.,
            vertical: 4.,
        },
    };
    let impact = collide(
        &mut atom,
        FLOOR,
        2.,
        0.5,
        position,
        position,
        |across, down| {
            assert_eq!(across.to_bits(), (-1_f64).to_bits());
            assert_eq!(down.to_bits(), 78_f64.to_bits());
            true
        },
    );
    assert_eq!(
        impact.map(|(value, _)| value.to_bits()),
        Some(2_f64.to_bits())
    );
}

#[test]
fn interpolation_needs_two_distinct_samples() {
    let mut samples = crate::ViewSamples::default();
    assert!(!samples.ready());
    for time in [20, 20, 19] {
        samples.record(Milliseconds(time));
        assert!(!samples.ready());
    }
    samples.record(Milliseconds(21));
    assert!(samples.ready());
}

#[test]
fn zero_velocity_uses_far_face_for_a_displaced_atom() {
    use crate::{Atom, Offset, character::motion::surface::collide};
    for (horizontal, vertical, prior_horizontal, prior_vertical) in
        [(790., 80., 810., 80.), (0., 150., 0., 170.)]
    {
        let position = Offset {
            horizontal,
            vertical,
        };
        let prior = Offset {
            horizontal: prior_horizontal,
            vertical: prior_vertical,
        };
        let mut atom = Atom {
            position,
            previous: prior,
            velocity: Offset {
                horizontal: 0.,
                vertical: 0.,
            },
        };
        let probed = core::cell::Cell::new(false);
        let occupied = |_: f64, _: f64| {
            probed.set(true);
            false
        };
        let result = collide(&mut atom, FLOOR, 2., 1., position, prior, occupied);
        assert!(!probed.get());
        assert!(result.is_some());
        assert!(
            atom.position.horizontal.to_bits() == 802_f64.to_bits()
                || atom.position.vertical.to_bits() == 162_f64.to_bits()
        );
    }
}

#[test]
fn rejected_sweep_cannot_cross_from_outside_the_expanded_bounds() {
    use crate::{Atom, Offset, character::motion::surface::collide};
    const BLOCK: Rectangle = Rectangle {
        left: 0.,
        top: 0.,
        width: 20.,
        height: 20.,
    };
    for (horizontal, vertical, across, down) in [
        (-3., 10., 13., 0.),
        (23., 10., -13., 0.),
        (10., -4., 0., 14.),
        (10., 23., 0., -13.),
    ] {
        let original = Offset {
            horizontal,
            vertical,
        };
        let mut atom = Atom {
            position: Offset {
                horizontal: 10.,
                vertical: 10.,
            },
            previous: original,
            velocity: Offset {
                horizontal: across,
                vertical: down,
            },
        };
        assert!(collide(&mut atom, BLOCK, 2., 1., original, original, |_, _| false).is_none());
    }
}

#[test]
fn ledge_activation_excludes_exact_view_limits() -> Result<(), &'static str> {
    let mut world = airborne()?;
    world.camera = crate::Offset {
        horizontal: 50.,
        vertical: 50.,
    };
    for (horizontal, vertical, active) in [
        (-750., 0., false),
        (-749., 0., true),
        (1450., 0., false),
        (1449., 0., true),
        (0., -650., false),
        (0., -649., true),
        (0., 950., false),
        (0., 949., true),
    ] {
        let ledge = crate::Ledge {
            horizontal,
            vertical,
            side: 1,
        };
        world.activate_ledges();
        assert_eq!(world.ledge_active(ledge), active);
    }
    Ok(())
}

#[test]
fn elapsed_status_limits_are_strict() -> Result<(), &'static str> {
    let mut world = airborne()?;
    world.player.status.regeneration = 90.;
    world.player.status.regenerate(2.);
    assert_eq!(world.player.status.regeneration.to_bits(), 90_f64.to_bits());
    world.player.status.pause = 0.;
    world.player.status.idle(1.);
    assert_eq!(world.player.status.pause.to_bits(), 0_f64.to_bits());
    Ok(())
}

#[test]
fn enabling_slow_motion_requires_spare_energy_and_an_inactive_clock() -> Result<(), &'static str> {
    const COST: f64 = 10.;
    let mut enable = crate::MovementInput::default();
    enable.set(crate::MovementKey::Enable, true);
    let mut world = airborne()?;
    world.energy = COST;
    world.controls(enable);
    assert_eq!(world.shift_state(), (false, true, COST));
    world.controls(crate::MovementInput::default());
    world.energy = World::CAPACITY;
    world.controls(enable);
    world.controls(crate::MovementInput::default());
    world.controls(enable);
    assert_eq!(world.shift_state(), (true, true, World::CAPACITY - COST));
    Ok(())
}

#[test]
fn local_airborne_step_rejects_an_unused_draw() -> Result<(), &'static str> {
    let mut world = airborne()?;
    let pointer = crate::Offset {
        horizontal: AIRBORNE.0,
        vertical: AIRBORNE.1,
    };
    assert_eq!(
        world.local_step(
            Milliseconds(17),
            Horizontal::Right,
            Vertical::Neutral,
            pointer,
            Some(0.)
        ),
        Err(crate::DrawError::Unused)
    );
    Ok(())
}

#[test]
fn impact_thresholds_and_loss_follow_contact_direction() -> Result<(), &'static str> {
    for (speed, loss) in [(14., 0.), (-15., 3.), (20., 4.)] {
        let mut world = airborne()?;
        let initial = world.stability();
        world.player.across = speed;
        world.horizontal_impact();
        assert_eq!(world.stability().to_bits(), (initial - loss).to_bits());
    }
    for (normal, speed, loss) in [
        (-1., -12., 0.),
        (-1., -15., 3.),
        (0., 15., 0.),
        (1., 17., 0.),
        (1., 20., 1.),
    ] {
        let mut world = airborne()?;
        let initial = world.stability();
        world.player.down = speed;
        world.vertical_impact(normal);
        assert_eq!(world.stability().to_bits(), (initial - loss).to_bits());
    }
    Ok(())
}

#[test]
fn upright_recovery_starts_at_zero_balance() -> Result<(), &'static str> {
    let mut world = airborne()?;
    world.player.stability = 0.;
    world.recover_stability(1., Horizontal::Neutral);
    assert_eq!(world.stability().to_bits(), (0.1_f64 * 0.1).to_bits());
    Ok(())
}

#[test]
fn resting_speed_uses_mean_leg_height_and_strict_threshold() -> Result<(), &'static str> {
    use crate::skeleton::Point;
    const TORSO: f64 = -200.;
    const BALANCE: f64 = -0.4;
    const CHANGE: f64 = 0.02;
    for (second, expected) in [(-260., BALANCE), (-258., BALANCE + CHANGE)] {
        let mut world = airborne()?;
        world.player.stability = BALANCE;
        for (point, height) in [
            (Point::Toe, TORSO),
            (Point::Torso, TORSO),
            (Point::First, -280.),
            (Point::Second, second),
        ] {
            let mut atom = world.atoms.get(point);
            atom.position.vertical = height;
            atom.velocity.horizontal = 5.;
            atom.velocity.vertical = 0.;
            world.atoms.set(point, atom);
        }
        world.recover_stability(1., Horizontal::Neutral);
        assert_eq!(world.stability().to_bits(), expected.to_bits());
    }
    Ok(())
}

#[test]
fn recovery_begins_after_the_delay_and_stops_at_the_counter_limit() -> Result<(), &'static str> {
    for (health, counter, after, recovered) in [
        (0., 31., 31., 0.),
        (50., 29., 30., 50.),
        (50., 30., 31., 51.),
        (50., 59., 60., 52.),
        (50., 89., 90., 54.),
        (50., 180., 180., 54.),
    ] {
        let mut status = airborne()?.player.status;
        status.health = health;
        status.regeneration = counter;
        status.regenerate(1.);
        assert_eq!(status.regeneration.to_bits(), f64::to_bits(after));
        assert_eq!(status.health.to_bits(), f64::to_bits(recovered));
        assert_eq!(status.previous_health.to_bits(), f64::to_bits(recovered));
    }
    Ok(())
}

#[test]
fn half_stability_preserves_direction_and_scales_jump() -> Result<(), &'static str> {
    let mut world = airborne()?;
    world.player.stability = 0.5;
    assert_eq!(
        world.direction(Horizontal::Right).to_bits(),
        1_f64.to_bits()
    );
    world.jump();
    assert_eq!(
        world.player.down.to_bits(),
        (movement::JUMP * 0.5).to_bits()
    );
    Ok(())
}

#[test]
fn pointer_updates_with_only_one_nonzero_coordinate() -> Result<(), &'static str> {
    let mut world = airborne()?;
    for (horizontal, vertical) in [(0., 120.), (80., 0.)] {
        world.advance_pointer(
            Milliseconds(17),
            Horizontal::Neutral,
            Vertical::Neutral,
            crate::Offset {
                horizontal,
                vertical,
            },
        );
        assert_eq!(world.pointer.horizontal.to_bits(), horizontal.to_bits());
        assert_eq!(world.pointer.vertical.to_bits(), vertical.to_bits());
    }
    Ok(())
}

#[test]
fn local_swing_reserves_the_first_draw_only_when_ready() -> Result<(), &'static str> {
    let mut world = airborne()?;
    world.player.equipment = Equipment::EmptyHands;
    world.attack(false);
    assert_eq!(world.swing_sound(Some(0.)), Err(crate::DrawError::Unused));
    assert_eq!(world.swing_sound(None), Ok(None));
    world.attack(true);
    assert_eq!(world.swing_sound(None), Ok(None));
    world.player.status.pause = 0.;
    assert_eq!(world.swing_sound(None), Err(crate::DrawError::Missing));
    let [first, _, _] = crate::SWINGS;
    assert_eq!(world.swing_sound(Some(0.)), Ok(Some(first)));
    assert_eq!(world.swing_sound(None), Ok(None));
    Ok(())
}

#[test]
fn idle_and_swing_wrap_only_beyond_a_full_turn() -> Result<(), &'static str> {
    use core::f64::consts::TAU;
    let mut world = airborne()?;
    world.player.equipment = Equipment::EmptyHands;
    world.player.status.pause = 0.;
    world.attack(true);
    world.player.waiting = TAU;
    world.player.swing = TAU;
    world.update_body(0.);
    world.blade_motion(0.);
    assert_eq!(world.player.waiting.to_bits(), TAU.to_bits());
    assert_eq!(world.player.swing.to_bits(), TAU.to_bits());
    Ok(())
}

#[test]
fn stationary_torso_does_not_spend_blade_charge() -> Result<(), &'static str> {
    use crate::skeleton::Point;
    let mut world = airborne()?;
    world.player.equipment = Equipment::EmptyHands;
    world.player.status.pause = 0.;
    world.attack(true);
    world.player.charge = 1.;
    let mut torso = world.atoms.get(Point::Torso);
    torso.velocity.vertical = 0.;
    world.atoms.set(Point::Torso, torso);
    world.blade_motion(1.);
    assert_eq!(world.player.charge.to_bits(), 1_f64.to_bits());
    Ok(())
}

#[test]
fn left_limp_roll_pushes_the_torso_left() -> Result<(), &'static str> {
    let mut world = airborne()?;
    world.controls.limp = true;
    let [_, before, _, _] = world.body();
    world.recover_stability(1., Horizontal::Left);
    let [_, after, _, _] = world.body();
    assert!(after.velocity.horizontal < before.velocity.horizontal);
    Ok(())
}

#[test]
fn positive_stability_boundary_keeps_the_airborne_position() -> Result<(), &'static str> {
    let mut world = airborne()?;
    world.player.stability = 0.2;
    world.advance(Milliseconds(17), Horizontal::Neutral, Vertical::Neutral);
    assert_eq!(world.player.vertical.to_bits(), AIRBORNE.1.to_bits());
    Ok(())
}

/// Face flags at game/scripts/frame2.js:24835–24854,24893–24924.
/// Each endpoint includes the radius and a further thirty units.
#[test]
fn pressure_faces_include_only_the_interior_of_each_edge() -> Result<(), &'static str> {
    use crate::{
        Atom, Offset,
        character::motion::surface::{Face, collide},
    };
    const BLOCK: Rectangle = Rectangle {
        left: 10.,
        top: 20.,
        width: 200.,
        height: 200.,
    };
    const RADIUS: f64 = 2.;
    const NEAR: f64 = RADIUS + 30.;
    const FAR: f64 = BLOCK.width - NEAR;
    const MID: f64 = BLOCK.width / 2.;
    let probe = |horizontal, vertical| {
        let position = Offset {
            horizontal,
            vertical,
        };
        let mut atom = Atom {
            position,
            previous: position,
            velocity: Offset {
                horizontal: 0.,
                vertical: 0.,
            },
        };
        let (_, face) = collide(&mut atom, BLOCK, RADIUS, 1., position, position, |_, _| {
            false
        })
        .ok_or("no impact")?;
        Ok::<_, &'static str>(face)
    };
    for distance in [NEAR, MID, FAR] {
        let across = BLOCK.left + distance;
        let down = BLOCK.top + distance;
        assert!(matches!(probe(BLOCK.left, down)?, Some(Face::Left)));
        assert!(matches!(
            probe(BLOCK.left + BLOCK.width, down)?,
            Some(Face::Right)
        ));
        assert!(matches!(probe(across, BLOCK.top)?, Some(Face::Top)));
        assert!(matches!(
            probe(across, BLOCK.top + BLOCK.height)?,
            Some(Face::Bottom)
        ));
    }
    for distance in [NEAR - 1., FAR + 1.] {
        assert!(probe(BLOCK.left, BLOCK.top + distance)?.is_none());
        assert!(probe(BLOCK.left + distance, BLOCK.top)?.is_none());
    }
    assert!(matches!(
        probe(BLOCK.left + MID, BLOCK.top + MID)?,
        Some(Face::Top)
    ));
    Ok(())
}

#[test]
fn zero_balance_follows_the_toe_and_minus_one_disables_pose_targets() -> Result<(), &'static str> {
    use crate::skeleton::Point;
    let mut world = airborne()?;
    world.player.stability = 0.;
    world.player.horizontal = 20.;
    let toe = world.atoms.get(Point::Toe);
    world.advance(Milliseconds(17), Horizontal::Neutral, Vertical::Neutral);
    assert_eq!(
        world.player.horizontal.to_bits(),
        toe.position.horizontal.to_bits()
    );

    let mut world = airborne()?;
    world.player.equipment = Equipment::EmptyHands;
    world.player.stability = -1.;
    let hand = world.atoms.get(Point::Front);
    let head = world.atoms.get(Point::Head);
    world.advance(Milliseconds(17), Horizontal::Neutral, Vertical::Neutral);
    assert_eq!(
        world.atoms.get(Point::Front).position.horizontal.to_bits(),
        hand.position.horizontal.to_bits()
    );
    assert_eq!(
        world.atoms.get(Point::Head).velocity.horizontal.to_bits(),
        head.velocity.horizontal.to_bits()
    );
    Ok(())
}

#[test]
fn exhausted_blades_preserve_negative_zero_during_ascent() -> Result<(), &'static str> {
    use crate::skeleton::Point;
    let mut world = airborne()?;
    world.player.equipment = Equipment::EmptyHands;
    world.player.status.pause = 0.;
    world.attack(true);
    world.player.charge = 0.;
    world.player.aim = core::f64::consts::FRAC_PI_2;
    world.player.across = -0.;
    let mut torso = world.atoms.get(Point::Torso);
    torso.velocity.vertical = -1.;
    world.atoms.set(Point::Torso, torso);
    world.blade_motion(1.);
    assert_eq!(world.player.across.to_bits(), (-0_f64).to_bits());
    Ok(())
}
