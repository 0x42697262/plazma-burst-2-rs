//! The step and contacts of `PlayerLogic` with doors, barrels and
//! vehicles, on worlds built by hand. The finished scene captures have
//! no door or barrel and only vehicles of kind 6, which no contact
//! touches, so these pin the globals each `Collision` call is given
//! (`cx`, `xx`, `cy`, `yy`, `xx2`, `yy2`, `ok3`, `x4`, `y4`, the loop
//! variables `i2`, `i3`, `i4` and `mc2`), worked out by hand from the
//! original's statements.
#![cfg(feature = "physics")]
#![expect(
    clippy::indexing_slicing,
    clippy::float_cmp,
    reason = "Hand-built worlds of fixed size, compared exactly as the original computes"
)]

use pb2_game::atom::{Atoms, Barrel, Vehicle, World};
use pb2_game::contact::{Events, Player, State, Subject};
use pb2_game::map_load::level::ClipRef;
use pb2_game::motion::update_motion;
use pb2_game::player_logic::Center;
use pb2_game::site::Site;
use pb2_game::spatial::Door;

/// A character standing at (0, 145), scale 1, no crouch, on foot.
fn character() -> Player {
    Player {
        io: true,
        isplayer: true,
        hea: 100.0,
        hmax: 100.0,
        incar: -1.0,
        stability: 1.0,
        scale: pb2_game::level_variables::VariableValue::Number(1.0),
        position_horizontal: 0.0,
        position_vertical: 145.0,
        b_toe: Some(0.0),
        b_body: Some(0.0),
        b_arm1: Some(0.0),
        b_arm2: Some(0.0),
        b_leg1: Some(0.0),
        b_leg2: Some(0.0),
        b_head_start: Some(0.0),
        b_head_end: Some(0.0),
        b_brk1: Some(0.0),
        b_brk2: Some(0.0),
        ..Player::default()
    }
}

/// Gravity 0.5, width 10, crouch height 14, unit speeds, an empty grid.
fn state() -> State {
    let mut state = State {
        mc: ClipRef::Character(0),
        gravity: 0.5,
        thispulspeed: 1.0,
        player_width: 10.0,
        sitmax: 14.0,
        gspeed: 1.0,
        gspeed2: 1.0,
        i4: 9.0,
        ..State::default()
    };
    state.spatial.near_box_bsp_stepsize = 100.0;
    state
}

fn world(atoms: Atoms) -> World {
    World {
        atoms,
        mens: vec![character()],
        ..World::default()
    }
}

/// Run the block; returns `PlayerLogic`'s `cx` and `cy` after it.
fn run(state: &mut State, world: &mut World) -> Center {
    let mut events = Events::default();
    let mut center = Center::default();
    assert_eq!(
        update_motion(state, world, &mut events, &|| 0.0, &mut center),
        Some(())
    );
    assert!(events.0.is_empty(), "{:?}", events.0);
    center
}

/// The arguments of the last `Collision` call: `cx`, `xx`, `cy`, `yy`,
/// `xx2`, `yy2`, `x4`, `y4`.
fn arguments(state: &State, center: Center) -> [f64; 8] {
    [
        center.horizontal.to_number(),
        state.xx,
        center.vertical.to_number(),
        state.yy,
        state.xx2,
        state.yy2,
        state.x4,
        state.y4,
    ]
}

#[test]
fn a_door_moves_its_box_with_its_speed() {
    let mut state = state();
    state.doorstotal = 1.0;
    state.doors = vec![Door {
        position_horizontal: 300.0,
        position_vertical: 0.0,
        width: 50.0,
        height: 20.0,
        tox: 1.0,
        toy: 2.0,
        moving: false,
    }];
    let mut world = world(Atoms::default());
    let center = run(&mut state, &mut world);
    assert_eq!(
        arguments(&state, center),
        [290.0, 360.0, 0.0, 102.0, 50.0, 20.0, 1.0, 2.0]
    );
    assert_eq!(state.i2, 0.0, "the barrel loop resets i2");
    assert!(state.ok3);
    assert!(!state.ok2);
    assert_eq!(world.mens[0].toy, 0.5);
}

#[test]
fn an_intact_barrel_is_a_box_widened_by_half_its_speed() {
    let mut state = state();
    state.barrelstotal = 1.0;
    let mut world = world(Atoms {
        atox: vec![2.0, 4.0],
        atoy: vec![-1.0, -3.0],
        ..Atoms::default()
    });
    world.barrels = pb2_game::barrel_slots::Slots::from(vec![Barrel {
        hea: 15.0,
        position_horizontal: 500.0,
        position_vertical: 0.0,
        b_left_top: 0.0,
        b_right_bottom: 1.0,
        ..Barrel::default()
    }]);
    let center = run(&mut state, &mut world);
    assert_eq!(
        arguments(&state, center),
        [481.5, 518.5, -16.0, 98.0, 20.0, 30.0, 3.0, -2.0]
    );
    assert!(state.ok3);
    assert_eq!(state.mc2, Some(Subject::Barrel(0)));
    assert_eq!(state.i2, 1.0);
}

/// A broken barrel's moving upper half: its box's bottom subtracts half
/// the vertical speed; the slow lower half leaves `x4` and `y4` at its
/// own means.
#[test]
fn a_broken_barrel_upper_half_subtracts_its_speed_from_its_bottom() {
    let mut state = state();
    state.barrelstotal = 1.0;
    let mut world = world(Atoms {
        ax: vec![10.0, 30.0, 0.0, 0.0],
        ay: vec![40.0, 60.0, 0.0, 0.0],
        atox: vec![3.0, 3.0, 0.0, 0.0],
        atoy: vec![1.0, 1.0, 0.0, 0.0],
        ..Atoms::default()
    });
    world.barrels = pb2_game::barrel_slots::Slots::from(vec![Barrel {
        hea: 0.0,
        b_left_top: 0.0,
        b_right1: 1.0,
        b_left_bottom: 2.0,
        b_right2: 3.0,
        ..Barrel::default()
    }]);
    let center = run(&mut state, &mut world);
    assert_eq!(
        arguments(&state, center),
        [8.5, 31.5, 39.5, 141.5, 20.0, 20.0, 0.0, 0.0]
    );
    assert!(!state.ok3);
}

/// The moving lower half adds half the vertical speed to its
/// bottom; the slow upper half makes no call.
#[test]
fn a_broken_barrel_lower_half_adds_its_speed_to_its_bottom() {
    let mut state = state();
    state.barrelstotal = 1.0;
    let mut world = world(Atoms {
        ax: vec![0.0, 0.0, 100.0, 200.0],
        ay: vec![0.0, 0.0, 10.0, 30.0],
        atox: vec![1.0, 1.0, 5.0, 3.0],
        atoy: vec![1.0, 1.0, -4.0, -2.0],
        ..Atoms::default()
    });
    world.barrels = pb2_game::barrel_slots::Slots::from(vec![Barrel {
        hea: 0.0,
        b_left_top: 0.0,
        b_right1: 1.0,
        b_left_bottom: 2.0,
        b_right2: 3.0,
        ..Barrel::default()
    }]);
    let center = run(&mut state, &mut world);
    assert_eq!(
        arguments(&state, center),
        [138.0, 162.0, 8.5, 113.5, 20.0, 20.0, 4.0, -3.0]
    );
    assert!(!state.ok3);
}

#[test]
fn a_two_atom_vehicle_is_touched_at_b_c_then_b_c1() {
    let mut state = state();
    state.vehiclestotal = 1.0;
    let mut world = world(Atoms {
        ax: vec![1000.0, 2000.0],
        ay: vec![0.0, 0.0],
        atox: vec![1.5, -2.0],
        atoy: vec![0.5, -1.0],
        arad: vec![10.0, 20.0],
        ..Atoms::default()
    });
    world.vehicles = vec![Vehicle {
        io: true,
        typ: 7.0,
        b_c: Some(0.0),
        b_c1: Some(1.0),
        ..Vehicle::default()
    }];
    let center = run(&mut state, &mut world);
    assert_eq!(
        arguments(&state, center),
        [1968.0, 2032.0, -21.0, 103.0, 40.0, 40.0, -2.0, -1.0]
    );
    assert_eq!((state.i2, state.i3, state.i4), (1.0, 1.0, 2.0));
    assert!(state.ok3);
}

/// Kind 1 widens each box by half its atom's speed, its last atom being
/// `b_w2b`.
#[test]
fn a_legged_vehicle_adds_half_the_speed_of_seven_atoms() {
    let mut state = state();
    state.vehiclestotal = 1.0;
    let mut world = world(Atoms {
        ax: vec![1000.0, 1100.0, 1200.0, 1300.0, 1400.0, 1500.0, 1600.0],
        ay: vec![0.0; 7],
        atox: vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0],
        atoy: vec![-1.0, -2.0, -3.0, -4.0, -5.0, -6.0, -7.0],
        arad: vec![5.0; 7],
        ..Atoms::default()
    });
    world.vehicles = vec![Vehicle {
        io: true,
        typ: 1.0,
        b_w1: Some(0.0),
        b_w2: Some(1.0),
        b_p1: Some(2.0),
        b_p2: Some(3.0),
        b_p3: Some(4.0),
        b_w1b: Some(5.0),
        b_w2b: Some(6.0),
        ..Vehicle::default()
    }];
    let center = run(&mut state, &mut world);
    assert_eq!(
        arguments(&state, center),
        [1581.5, 1618.5, -8.5, 90.5, 10.0, 10.0, 7.0, -7.0]
    );
    assert_eq!((state.i2, state.i4), (6.0, 7.0));
}

/// A wheeled vehicle adds the whole speed; its last atom is `b_w2b`.
#[test]
fn a_wheeled_vehicle_adds_the_whole_speed_of_seven_atoms() {
    let mut state = state();
    state.vehiclestotal = 1.0;
    let mut world = world(Atoms {
        ax: vec![1000.0, 1100.0, 1200.0, 1300.0, 1400.0, 1500.0, 1600.0],
        ay: vec![0.0; 7],
        atox: vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0],
        atoy: vec![-1.0, -2.0, -3.0, -4.0, -5.0, -6.0, -7.0],
        arad: vec![5.0; 7],
        ..Atoms::default()
    });
    world.vehicles = vec![Vehicle {
        io: true,
        typ: 0.0,
        b_w1: Some(0.0),
        b_w2: Some(1.0),
        b_c: Some(2.0),
        b_c2: Some(3.0),
        b_c3: Some(4.0),
        b_w1b: Some(5.0),
        b_w2b: Some(6.0),
        ..Vehicle::default()
    }];
    let center = run(&mut state, &mut world);
    assert_eq!(
        arguments(&state, center),
        [1578.0, 1622.0, -12.0, 94.0, 10.0, 10.0, 7.0, -7.0]
    );
    assert_eq!((state.i2, state.i4), (6.0, 7.0));
}

/// A rope, a dead kind 3, a vehicle out of use and kind 6 make no call;
/// `x4` keeps the 0 of `collide` and `i4` its earlier value.
#[test]
fn ropes_dead_drones_and_unused_vehicles_are_not_touched() {
    let mut state = state();
    state.vehiclestotal = 4.0;
    let mut world = world(Atoms {
        ax: vec![1000.0],
        ay: vec![0.0],
        atox: vec![1.0],
        atoy: vec![1.0],
        arad: vec![5.0],
        ..Atoms::default()
    });
    world.vehicles = vec![
        Vehicle {
            io: true,
            typ: 2.0,
            ..Vehicle::default()
        },
        Vehicle {
            io: true,
            typ: 3.0,
            dead: true,
            ..Vehicle::default()
        },
        Vehicle {
            io: false,
            typ: 4.0,
            ..Vehicle::default()
        },
        Vehicle {
            io: true,
            typ: 6.0,
            ..Vehicle::default()
        },
    ];
    run(&mut state, &mut world);
    assert_eq!((state.x4, state.i4, state.i3), (0.0, 9.0, 4.0));
    assert!(state.ok3);
}

/// A character whose feet are inside the top of a living drone's atom
/// lands on it: `Collision` sets `ok2`, stands it 1 below the box's top
/// and sets `ry`; not pinned (`retuy` is 0), it keeps its stability.
#[test]
fn a_character_lands_on_a_living_drone() {
    let mut state = state();
    state.vehiclestotal = 1.0;
    let mut world = world(Atoms {
        ax: vec![0.0],
        ay: vec![150.0],
        atox: vec![0.0],
        atoy: vec![0.0],
        arad: vec![10.0],
        ..Atoms::default()
    });
    world.vehicles = vec![Vehicle {
        io: true,
        typ: 3.0,
        b_c: Some(0.0),
        ..Vehicle::default()
    }];
    let center = run(&mut state, &mut world);
    assert_eq!(
        arguments(&state, center),
        [-20.0, 20.0, 140.0, 242.0, 20.0, 20.0, 0.0, 0.0]
    );
    let mover = &world.mens[0];
    assert_eq!(mover.position_vertical, 141.0);
    assert_eq!(mover.toy, 0.0);
    assert!(mover.stand);
    assert!(state.ok2);
    assert_eq!((state.ry, state.retuy), (1.0, 0.0));
    assert_eq!(mover.stability, 1.0);
}

/// An unstable character or one in a vehicle makes no contact.
#[test]
fn unstable_or_driving_characters_skip_the_contacts() {
    for (stability, incar) in [(-0.5, -1.0), (1.0, 0.0)] {
        let mut state = state();
        state.x4 = 7.0;
        let mut world = world(Atoms::default());
        world.mens[0].stability = stability;
        world.mens[0].incar = incar;
        run(&mut state, &mut world);
        assert_eq!(state.x4, 7.0);
        assert_eq!(world.mens[0].position_vertical, 145.0);
        assert_eq!(world.mens[0].toy, 0.5);
        assert!(!world.mens[0].stand);
    }
}

/// A character at a NaN place throws in the box lookup of its contacts,
/// before any `Collision`: in `get_near_box_bsp_at` for a NaN `x`, at
/// the `for…of` of the `undefined` cell for a NaN `y` only. No trigger
/// case reaches it: one that moves a character moves its atoms too, and
/// physics throws at a NaN atom first.
#[test]
fn a_character_at_a_nan_place_throws_in_the_box_lookup() {
    for (horizontal, vertical, line) in [
        (f64::NAN, 145.0, Site::NearBoxColumn),
        (0.0, f64::NAN, Site::CellLoop2),
    ] {
        let mut state = state();
        state.spatial.near_box_bsp_width = 10.0;
        state.spatial.near_box_bsp_height = 10.0;
        state.spatial.near_box_bsp = vec![vec![Vec::new(); 10]; 10];
        let mut world = world(Atoms::default());
        world.mens[0].position_horizontal = horizontal;
        world.mens[0].position_vertical = vertical;
        let mut events = Events::default();
        let mut center = Center::default();
        assert_eq!(
            update_motion(&mut state, &mut world, &mut events, &|| 0.0, &mut center),
            None
        );
        assert_eq!(state.exception.map(|thrown| thrown.site), Some(line));
    }
}
