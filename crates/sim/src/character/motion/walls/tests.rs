//! Probe and response boundaries between sampled dispatches.
use crate::{Equipment, Horizontal, Rectangle, Vertical, WallGrid, World};

const FLOOR: Rectangle = Rectangle {
    left: -500.,
    top: 0.,
    width: 1000.,
    height: 100.,
};
const WALL: Rectangle = Rectangle {
    left: 100.,
    top: -400.,
    width: 60.,
    height: 400.,
};

fn scene() -> Result<World, &'static str> {
    World::new(
        WallGrid::new(FLOOR, 1).ok_or("grid")?,
        FLOOR,
        (0., -150.),
        Equipment::EmptyHands,
    )
    .ok_or("spawn")
}

#[test]
fn corridor_clearance_and_height() -> Result<(), &'static str> {
    let grid = WallGrid::new(FLOOR, 1).ok_or("grid")?;
    let left = Rectangle {
        left: -100.,
        width: 20.,
        top: -82.,
        height: 82.,
    };
    let right = Rectangle { left: 100., ..left };
    let world = scene()?;
    assert!(world.clone().with_corridor(grid, left, right).is_some());
    for invalid in [
        Rectangle { width: 65., ..left },
        Rectangle { top: -81., ..left },
        Rectangle { top: -83., ..left },
        Rectangle { left: -29., ..left },
    ] {
        assert!(world.clone().with_corridor(grid, invalid, right).is_none());
    }
    assert!(
        world
            .with_corridor(grid, left, Rectangle { left: 9., ..right })
            .is_none()
    );
    Ok(())
}

#[test]
fn lip_probes_and_bottom_endpoints() -> Result<(), &'static str> {
    let mut world = scene()?;
    world.player.vertical = -380.;
    for (position, probe, direction) in [
        (95., 110., 1.),
        (165., 150., -1.),
        (100., 115., 0.),
        (160., 145., 0.),
    ] {
        world.player.horizontal = position;
        for height in [-475., -435.] {
            world = world
                .with_wall(
                    WallGrid::new(FLOOR, 1).ok_or("grid")?,
                    Rectangle {
                        left: probe - 1.,
                        width: 2.,
                        top: height - 1.,
                        height: 2.,
                    },
                )
                .ok_or("wall")?;
            assert_eq!(
                world.normal(WALL, -400., 82., 1.).0.to_bits(),
                f64::to_bits(direction)
            );
        }
    }
    world = scene()?;
    world.player.vertical = -17.;
    for (position, direction) in [(109., 1.), (110., 0.), (150., 0.), (151., -1.)] {
        world.player.horizontal = position;
        assert_eq!(
            world.normal(WALL, -400., 82., 1.).0.to_bits(),
            f64::to_bits(direction)
        );
    }
    world.player.horizontal = 95.;
    for height in [-358., -18.] {
        world.player.vertical = height;
        assert_eq!(
            world.normal(WALL, -400., 82., 1.).0.to_bits(),
            35_f64.to_bits()
        );
    }
    Ok(())
}

#[test]
fn wide_and_tall_normals_use_previous_center() -> Result<(), &'static str> {
    let mut world = scene()?;
    world.player.across = 8.;
    world.player.down = 6.;
    world.player.vertical = 60.;
    for (position, expected) in [(-500., 85.), (0., 0.), (500., -77.)] {
        world.player.horizontal = position;
        let (across, down) = world.normal(FLOOR, 0., 182., 0.5);
        assert_eq!(across.to_bits(), f64::to_bits(expected));
        assert_eq!(down.to_bits(), 75_f64.to_bits());
    }
    world.player.horizontal = 120.;
    world.player.vertical = -347.;
    let (across, down) = world.normal(WALL, -400., 82., 0.5);
    assert_eq!(across.to_bits(), 14_f64.to_bits());
    assert_eq!(down.to_bits(), 31_f64.to_bits());
    Ok(())
}

#[test]
fn outward_velocity_rebounds_and_ceiling_preserves_downward_speed() -> Result<(), &'static str> {
    let mut world = scene()?;
    world = world
        .with_wall(WallGrid::new(FLOOR, 1).ok_or("grid")?, WALL)
        .ok_or("wall")?;
    for (position, velocity, expected) in [(94., -4., -5.), (166., 4., 5.)] {
        world.player.horizontal = position;
        world.player.across = velocity;
        world.contacts(Horizontal::Neutral, Vertical::Neutral, 0.5);
        assert_eq!(world.player.across.to_bits(), f64::to_bits(expected));
    }
    world = scene()?;
    world.player.horizontal = 0.;
    world.player.vertical = 182.;
    world.player.down = 4.;
    world.contacts(Horizontal::Neutral, Vertical::Neutral, 1.);
    assert_eq!(world.player.down.to_bits(), 5_f64.to_bits());
    assert_eq!(world.player.vertical.to_bits(), 184_f64.to_bits());
    Ok(())
}

#[test]
fn overhead_probe_insets_each_end_and_tracks_crouch() -> Result<(), &'static str> {
    for (horizontal, vertical, expected) in [
        (-510., 185., false),
        (-509., 185., true),
        (509., 189., true),
        (510., 185., false),
        (0., 190., false),
    ] {
        let mut world = scene()?;
        world.player.horizontal = horizontal;
        world.player.vertical = vertical;
        world.player.sit = 0.5;
        assert_eq!(
            world.contacts(Horizontal::Neutral, Vertical::Neutral, 1.),
            expected
        );
    }
    Ok(())
}

#[test]
fn landing_drag_excludes_both_endpoints() -> Result<(), &'static str> {
    for (height, expected) in [(15., 10.), (16., 8.), (42., 10.)] {
        let mut world = scene()?;
        world.player.vertical = height;
        world.player.across = 10.;
        world.player.stand = true;
        world.contacts(Horizontal::Neutral, Vertical::Neutral, 1.);
        assert_eq!(world.player.across.to_bits(), f64::to_bits(expected));
    }
    Ok(())
}

#[test]
fn rebound_uses_both_previous_normal_and_current_half() -> Result<(), &'static str> {
    for (position, velocity, expected) in [
        (130., -9., -7.),
        (131., -9., 7.),
        (129., -9., -7.),
        (131., 9., -7.),
    ] {
        let mut world = scene()?;
        world = world
            .with_wall(WallGrid::new(FLOOR, 1).ok_or("grid")?, WALL)
            .ok_or("wall")?;
        world.player.horizontal = position;
        world.player.across = velocity;
        world.contacts(Horizontal::Neutral, Vertical::Jump, 1.);
        assert_eq!(world.player.across.to_bits(), f64::to_bits(expected));
    }
    Ok(())
}

#[test]
fn ceiling_only_forces_tuck_below_threshold() -> Result<(), &'static str> {
    for (sit, expected) in [(0.8, 0.8), (0.79, 1.)] {
        let mut world = scene()?;
        world.player.vertical = 182.;
        world.player.stand = true;
        world.player.sit = sit;
        world.contacts(Horizontal::Neutral, Vertical::Neutral, 1.);
        assert_eq!(world.player.sit.to_bits(), f64::to_bits(expected));
    }
    Ok(())
}

#[test]
fn probes_end_at_right_edge() -> Result<(), &'static str> {
    let mut world = scene()?;
    world = world
        .with_wall(WallGrid::new(FLOOR, 1).ok_or("grid")?, WALL)
        .ok_or("wall")?;
    assert!(world.obstructed(160., -100.));
    assert!(!world.obstructed(161., -100.));
    Ok(())
}

#[test]
fn translated_and_lower_end_normals() -> Result<(), &'static str> {
    let mut world = scene()?;
    world.player.vertical = -160.;
    world.player.horizontal = 0.;
    let wide = Rectangle {
        top: -220.,
        ..FLOOR
    };
    assert_eq!(
        world.normal(wide, -220., -38., 1.).1.to_bits(),
        72_f64.to_bits()
    );
    world.player.vertical = -30.;
    world.player.down = -110.;
    assert_eq!(
        world.normal(WALL, -400., 82., 1.).1.to_bits(),
        0_f64.to_bits()
    );
    world.player.down = -130.;
    assert_eq!(
        world.normal(WALL, -400., 82., 1.).1.to_bits(),
        (-17_f64).to_bits()
    );
    Ok(())
}

#[test]
fn translated_grid_keeps_floor_candidates() -> Result<(), &'static str> {
    let floor = Rectangle {
        top: 2000.,
        ..FLOOR
    };
    let mut world = World::new(
        WallGrid::new(floor, 1).ok_or("grid")?,
        floor,
        (0., 1850.),
        Equipment::EmptyHands,
    )
    .ok_or("world")?;
    world.player.vertical = 2001.;
    world.contacts(Horizontal::Neutral, Vertical::Neutral, 1.);
    assert!(world.player.stand);
    Ok(())
}

#[test]
fn no_jump_with_only_thirty_units_of_wall_remaining() -> Result<(), &'static str> {
    let mut world = scene()?;
    world = world
        .with_wall(
            WallGrid::new(FLOOR, 1).ok_or("grid")?,
            Rectangle {
                height: 200.,
                ..WALL
            },
        )
        .ok_or("wall")?;
    world.player.vertical = -148.;
    world.player.horizontal = 95.;
    world.player.across = 9.;
    world.contacts(Horizontal::Neutral, Vertical::Jump, 1.);
    assert_eq!(world.player.across.to_bits(), 0_f64.to_bits());
    Ok(())
}

#[test]
fn square_uses_the_horizontal_midpoint_even_when_rounding_separates_centers()
-> Result<(), &'static str> {
    const SQUARE: Rectangle = Rectangle {
        left: -127.8,
        top: 0.,
        width: 180.,
        height: 118.,
    };
    let mut world = scene()?;
    world.player.horizontal = -30.;
    world.player.vertical = 60.;
    let center = SQUARE.left - 10. + 100.;
    let (across, _) = world.normal(SQUARE, 0., 200., 1.);
    assert_eq!(
        across.to_bits(),
        (center - world.player.horizontal).to_bits()
    );
    Ok(())
}

/// The cell at frame2.js:36060–36072 stays fixed while successive floor
/// responses move the feet across cell boundaries.
#[test]
fn overlapping_floors_keep_the_initial_candidate_cell() -> Result<(), &'static str> {
    use crate::{Level, Spawn};
    const FEET: f64 = 180.;
    const LAST_TOP: f64 = -100.;
    let spawn = Spawn {
        horizontal: 0.,
        vertical: FEET,
        speed_horizontal: 0.,
        speed_vertical: 0.,
    };
    let walls = [140., 100., 60., 20., -20., -60., LAST_TOP]
        .into_iter()
        .map(|top| Rectangle {
            left: -50.,
            top,
            width: 100.,
            height: 100.,
        })
        .collect();
    let mut world = scene()?;
    world.level = alloc::sync::Arc::new(Level::from_geometry(spawn, walls).ok_or("floors")?);
    world.player.vertical = FEET;
    world.contacts(Horizontal::Neutral, Vertical::Neutral, 1.);
    assert_eq!(world.player.vertical.to_bits(), (LAST_TOP + 1.).to_bits());
    Ok(())
}
