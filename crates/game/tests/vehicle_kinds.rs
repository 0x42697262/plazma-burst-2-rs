//! Hand-built checks of the vehicle kinds' logic in the vehicle loop: the
//! car, the walker, the capsule, the gun box, the drone and the rope. Each
//! expected value is the original's arithmetic written out.
#![cfg(feature = "physics")]
#![expect(
    clippy::float_cmp,
    clippy::indexing_slicing,
    clippy::field_reassign_with_default,
    reason = "Hand-built states set field by field and compared exactly as the original computes"
)]

use pb2_game::atom::{Atoms, BarrelClip, Vehicle, World};
use pb2_game::contact::{Event, Events, Player, State, Subject};
use pb2_game::frame::FrameLocals;
use pb2_game::integration::Gun;
use pb2_game::script_value::ScriptValue;
use pb2_game::vehicle_kinds::{VehicleSound, capsule, car, drone, gun_box, rope, walker};
use pb2_js_number::{js_atan2, js_cos, js_pow, js_sin};

/// A state at full tick speed with the local player 0.
fn state() -> State {
    let mut state = State::default();
    state.gspeed = 1.0;
    state.gspeed2 = 1.0;
    state.mp_myid = 0.0;
    state
}

/// `count` atoms at (10·n, 5·n), each with speed (1, 2), awake.
fn atoms(count: usize) -> Atoms {
    let numbers = (0..count).map(|atom| f64::from(u32::try_from(atom).unwrap_or(0)));
    let ax: Vec<f64> = numbers.clone().map(|atom| atom * 10.0).collect();
    let ay: Vec<f64> = numbers.map(|atom| atom * 5.0).collect();
    Atoms {
        lax: ax.clone(),
        lay: ay.clone(),
        ax,
        ay,
        atox: vec![1.0; count],
        atoy: vec![2.0; count],
        arad: vec![5.0; count],
        amat: vec![0.0; count],
        around: vec![true; count],
        aof: vec![0.0; count],
        atim: vec![ScriptValue::Number(3.0); count],
        aio: vec![ScriptValue::Boolean(true); count],
        ainwater: vec![false; count],
        ainwater_shape: vec![-1.0; count],
        ablood: vec![0.0; count],
        ..Atoms::default()
    }
}

/// The clock the explosions read: these vehicles run no explosion.
fn no_clock() -> f64 {
    0.0
}

/// A driver at player 0 with its leg, body and toe atoms.
fn driver(legs: (f64, f64), body: f64, toe: f64) -> Player {
    Player {
        io: true,
        hea: 100.0,
        incar: -1.0,
        holding_vehicle: -1.0,
        b_leg1: Some(legs.0),
        b_leg2: Some(legs.1),
        b_body: Some(body),
        b_toe: Some(toe),
        isplayer: true,
        b_arm1: Some(0.0),
        b_arm2: Some(0.0),
        b_head_start: Some(0.0),
        b_head_end: Some(0.0),
        b_brk1: Some(0.0),
        b_brk2: Some(0.0),
        ..Player::default()
    }
}

/// A car without a gun takes the gun for vehicles within 100 units, then
/// takes its body's position; its wheel clips and body follow the heading
/// `atan2(40, 0)`.
#[test]
fn a_driverless_car_takes_a_gun_in_reach_and_places_its_clips() {
    let mut state = state();
    state.gunstotal = 1.0;
    let mut atoms = atoms(5);
    atoms.ax = vec![10.0, 20.0, 30.0, 40.0, 0.0];
    atoms.ay = vec![5.0, 6.0, 7.0, 8.0, 8.0];
    let mut world = World {
        atoms,
        vehicles: vec![Vehicle {
            io: true,
            typ: 0.0,
            hea: 100.0,
            master: -1.0,
            side: 1.0,
            wep0: -1.0,
            b_c: Some(0.0),
            b_c2: Some(1.0),
            b_c3: Some(2.0),
            b_w1: Some(3.0),
            b_w2: Some(4.0),
            ..Vehicle::default()
        }],
        guns: vec![Gun {
            io: true,
            forcars: true,
            picken_by: -1.0,
            position_horizontal: 50.0,
            position_vertical: 50.0,
            ..Gun::default()
        }],
        ..World::default()
    };
    let mut events = Events::default();
    let mut locals = FrameLocals::default();
    assert_eq!(
        car::update_car(
            &mut state,
            &mut world,
            &mut events,
            &mut locals,
            0.0,
            &no_clock,
        ),
        Some(())
    );
    assert_eq!(world.guns[0].picken_by, 0.0);
    assert_eq!(world.vehicles[0].wep0, 0.0);
    assert_eq!(locals.second_loop_index, Some(1.0));
    assert_eq!(state.xx, js_atan2(40.0, 0.0));
    assert_eq!(world.vehicles[0].position_horizontal, 10.0);
    assert_eq!(world.vehicles[0].position_vertical, 5.0);
    assert_eq!(
        events.0,
        [
            Event::PlaceCarWheels(0.0, [30.0, 3.0, 40.0, -10.0, 3.0, 0.0]),
            Event::VehicleBodyTurn(
                0.0,
                270.0 - js_atan2(40.0, 0.0) / std::f64::consts::PI * 180.0
            ),
        ]
    );
    assert_eq!(
        world.vehicles[0].carbody_rotation,
        270.0 - js_atan2(40.0, 0.0) / std::f64::consts::PI * 180.0
    );
}

/// A driver sits on the seat atom and its walk key pushes the wheel on
/// the ground along the heading, waking it; the wheel in the air is
/// left.
#[test]
fn a_driven_car_pushes_its_wheel_on_the_ground() {
    let mut state = state();
    let mut atoms = atoms(8);
    atoms.ax[3] = 40.0;
    atoms.ax[4] = 0.0;
    atoms.ay[3] = 8.0;
    atoms.ay[4] = 8.0;
    atoms.acollided = vec![None, None, None, Some(1.0), None];
    atoms.atim[3] = ScriptValue::Number(7.0);
    let mut world = World {
        atoms,
        mens: vec![Player {
            act_movex: 1.0,
            ch_body: 0.0,
            ..driver((5.0, 6.0), 7.0, 7.0)
        }],
        vehicles: vec![Vehicle {
            io: true,
            hea: 100.0,
            master: 0.0,
            side: 1.0,
            wep0: -1.0,
            b_c: Some(0.0),
            b_c2: Some(1.0),
            b_c3: Some(2.0),
            b_w1: Some(3.0),
            b_w2: Some(4.0),
            ..Vehicle::default()
        }],
        ..World::default()
    };
    world.chains.chdef = vec![12.0];
    let mut events = Events::default();
    let mut locals = FrameLocals::default();
    assert_eq!(
        car::update_car(
            &mut state,
            &mut world,
            &mut events,
            &mut locals,
            0.0,
            &no_clock,
        ),
        Some(())
    );
    let heading = js_atan2(40.0, 0.0);
    assert_eq!(world.mens[0].stability, -0.1);
    assert_eq!(state.mc2, Some(Subject::Character(0)));
    assert_eq!((world.atoms.ax[5], world.atoms.ay[5]), (20.0, 10.0));
    assert_eq!((world.atoms.ax[7], world.atoms.ay[7]), (0.0, 0.0 - 12.0));
    assert_eq!(world.atoms.atox[3], 1.0 - js_sin(heading) * 3.0);
    assert_eq!(world.atoms.atoy[3], 2.0 - js_cos(heading) * 3.0);
    assert_eq!(world.atoms.atim[3], ScriptValue::Number(0.0));
    assert_eq!((world.atoms.atox[4], world.atoms.atoy[4]), (1.0, 2.0));
}

/// A car out of health is wrecked: its frame, its sound and an explosion
/// sound by one draw; the explosion needs the clock, which the vehicle
/// loop does not give, so it stops there.
#[test]
fn a_wrecked_car_stops_at_the_explosion_without_a_clock() {
    let mut state = state();
    state.draws.push_back(0.7);
    let mut world = World {
        atoms: atoms(5),
        vehicles: vec![Vehicle {
            io: true,
            hea: 0.0,
            master: -1.0,
            side: -1.0,
            wep0: -1.0,
            position_horizontal: 3.0,
            position_vertical: 4.0,
            b_c: Some(1.0),
            b_c2: Some(1.0),
            b_c3: Some(2.0),
            b_w1: Some(3.0),
            b_w2: Some(4.0),
            ..Vehicle::default()
        }],
        ..World::default()
    };
    let mut events = Events::default();
    let mut locals = FrameLocals::default();
    let steel = pb2_game::positioned_sound::positioned_transform(&state, 3.0, 4.0);
    let explosion = pb2_game::positioned_sound::positioned_transform(&state, 10.0, 35.0);
    let result = car::update_car(
        &mut state,
        &mut world,
        &mut events,
        &mut locals,
        0.0,
        &no_clock,
    );
    assert_eq!(result, None);
    assert!(world.vehicles[0].dead);
    assert_eq!(world.vehicles[0].current_frame, 3.0);
    assert_eq!(
        events.0,
        [
            Event::VehicleFrame(0.0, 3.0),
            Event::PlayVehicleSound(VehicleSound::SteelHard, 3.0, 4.0, steel),
            Event::VehicleBodyScale(0.0, -1.0),
            Event::PlayVehicleSound(VehicleSound::Explode1, 10.0, 35.0, explosion),
        ]
    );
}

/// A driven walker standing still settles its stride after computing it
/// (`x3`, `y3`), keeps its atoms awake, and sets each leg's constraints to
/// a third of the leg.
#[test]
fn a_driven_walker_at_rest_settles_its_stride() {
    let mut state = state();
    let mut world = World {
        atoms: atoms(9),
        mens: vec![driver((5.0, 6.0), 7.0, 8.0)],
        vehicles: vec![Vehicle {
            io: true,
            typ: 1.0,
            hea: 100.0,
            master: 0.0,
            side: 1.0,
            wep0: -1.0,
            b_p1: Some(0.0),
            b_p2: Some(1.0),
            b_p3: Some(2.0),
            b_w1: Some(3.0),
            b_w2: Some(4.0),
            move_height: 0.5,
            corpse_h: 90.0,
            ch_legs: [0.0, 1.0, 2.0, 3.0],
            ..Vehicle::default()
        }],
        ..World::default()
    };
    world.chains.chdef = vec![0.0; 4];
    let mut events = Events::default();
    let mut locals = FrameLocals::default();
    assert_eq!(
        walker::update_walker(
            &mut state,
            &mut world,
            &mut events,
            &mut locals,
            0.0,
            &no_clock,
        ),
        Some(())
    );
    assert_eq!(state.vehicle_kinds.x3, 0.0);
    assert_eq!(state.vehicle_kinds.y3, 5.0);
    assert_eq!(state.x4, 1.0);
    let walker = &world.vehicles[0];
    assert_eq!(walker.move_height, 0.45);
    assert_eq!(walker.corpse_h, 90.0);
    assert_eq!(world.mens[0].stability, -0.1);
    assert_eq!(world.atoms.atim[0], ScriptValue::Number(0.0));
    assert_eq!(world.atoms.atim[3], ScriptValue::Number(0.0));
    assert_eq!(world.atoms.atim[2], ScriptValue::Number(3.0));
    let chdef = &world.chains.chdef;
    assert_eq!(chdef[0], chdef[1]);
    assert_eq!(chdef[2], chdef[3]);
    assert_eq!(walker.position_horizontal, world.atoms.ax[0]);
    assert!(
        events
            .0
            .iter()
            .any(|event| matches!(event, Event::PlaceWalkerLegs(index, _) if *index == 0.0))
    );
}

/// A capsule out of health bursts: its constraints break, its atoms stop
/// and are kicked apart, and its lid flies off by three draws.
#[test]
fn a_capsule_bursts_by_three_draws() {
    let mut state = state();
    state.draws.extend([0.5, 0.25, 0.5]);
    let mut world = World {
        atoms: atoms(8),
        vehicles: vec![Vehicle {
            io: true,
            typ: 2.0,
            hea: 0.0,
            master: -1.0,
            corners: [Some(0.0), Some(1.0), Some(2.0), Some(3.0)],
            corners2: [Some(4.0), Some(5.0), Some(6.0), Some(7.0)],
            ch_t: [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0],
            ..Vehicle::default()
        }],
        ..World::default()
    };
    world.chains.chio = vec![ScriptValue::Boolean(true); 8];
    let mut events = Events::default();
    let mut locals = FrameLocals::default();
    assert_eq!(
        capsule::update_capsule(&mut state, &mut world, &mut events, &mut locals, 0.0),
        Some(())
    );
    let atoms = &world.atoms;
    assert_eq!(atoms.atox[6], -5.0);
    assert_eq!(atoms.atox[4], -10.0);
    assert_eq!(atoms.atox[7], 5.0);
    assert_eq!(atoms.atox[5], 10.0);
    assert_eq!((atoms.atox[1], atoms.atoy[1]), (5.0, -7.0));
    assert_eq!((atoms.atox[0], atoms.atoy[0]), (5.0, -4.5));
    assert_eq!((atoms.atox[3], atoms.atoy[3]), (0.0, 0.0));
    assert!(
        world
            .chains
            .chio
            .iter()
            .all(|state| *state == ScriptValue::Number(-1.0))
    );
    let capsule = &world.vehicles[0];
    assert!(capsule.dead);
    assert_eq!(capsule.current_frame, 3.0);
    assert_eq!(
        (capsule.position_horizontal, capsule.position_vertical),
        (15.0, 7.5)
    );
}

/// A whole box still grabbing takes a loose gun near it into its first
/// slot, hidden, and holds it between its corners; it turns with its
/// bottom edge.
#[test]
fn a_box_grabs_a_loose_gun_and_carries_it() {
    let mut state = state();
    state.gunstotal = 1.0;
    let mut world = World {
        atoms: atoms(7),
        vehicles: vec![Vehicle {
            io: true,
            typ: 3.0,
            hea: 50.0,
            grabtim: 2.0,
            wep0: -1.0,
            wep1: -1.0,
            wep2: -1.0,
            current_frame: 1.0,
            b_c: Some(4.0),
            corners: [Some(0.0), Some(1.0), Some(2.0), Some(3.0)],
            ..Vehicle::default()
        }],
        guns: vec![Gun {
            io: true,
            picken_by: -1.0,
            position_horizontal: 30.0,
            position_vertical: -40.0,
            b_p1: Some(5.0),
            b_p2: Some(6.0),
            ..Gun::default()
        }],
        ..World::default()
    };
    world.guns[0].clip.alpha = 1.0;
    let mut events = Events::default();
    let mut locals = FrameLocals::default();
    assert_eq!(
        gun_box::update_gun_box(&mut state, &mut world, &mut events, &mut locals, 0.0),
        Some(())
    );
    let found = &world.vehicles[0];
    assert_eq!(found.grabtim, 1.0);
    assert_eq!(found.wep0, 0.0);
    assert_eq!(locals.second_loop_index, Some(1.0));
    let gun = &world.guns[0];
    assert_eq!(gun.picken_by, 0.0);
    assert!(gun.forcars);
    assert_eq!(gun.clip.alpha, 0.0);
    assert_eq!(state.mc2, Some(Subject::Gun(0)));
    assert_eq!((world.atoms.ax[5], world.atoms.ay[5]), (0.0, 0.0));
    assert_eq!((world.atoms.ax[6], world.atoms.ay[6]), (30.0, 15.0));
    assert_eq!(
        (found.position_horizontal, found.position_vertical),
        (40.0, 20.0)
    );
    assert_eq!(
        events.0,
        [Event::VehicleRotation(
            0.0,
            180.0 - js_atan2(20.0 - 30.0, 10.0 - 15.0) / std::f64::consts::PI * 180.0
        )]
    );
    assert_eq!(
        world.vehicles[0].rotation,
        180.0 - js_atan2(20.0 - 30.0, 10.0 - 15.0) / std::f64::consts::PI * 180.0
    );
}

/// A box out of health breaks: a debris atom per debris clip by two
/// draws, its own atoms disposed and forgotten, and its gun let go by
/// four draws.
#[test]
fn a_box_breaks_into_debris_and_lets_its_gun_go() {
    let mut state = state();
    let box_sound = pb2_game::positioned_sound::positioned_transform(&state, 100.0, 200.0);
    state.gunstotal = 1.0;
    state.atotal = 7.0;
    state.owner_base_vehicles = 100.0;
    state
        .draws
        .extend([0.75, 0.25, 0.5, 0.5, 0.0, 0.5, 1.0, 0.25]);
    let mut world = World {
        atoms: atoms(7),
        vehicles: vec![Vehicle {
            io: true,
            typ: 3.0,
            hea: 0.0,
            wep0: 0.0,
            wep1: -1.0,
            wep2: -1.0,
            current_frame: 1.0,
            position_horizontal: 100.0,
            position_vertical: 200.0,
            b_c: Some(4.0),
            corners: [Some(0.0), Some(1.0), Some(2.0), Some(3.0)],
            debris_count: 2.0,
            debris: vec![
                BarrelClip {
                    position_horizontal: 1.0,
                    position_vertical: 2.0,
                    visible: true,
                    alpha: 1.0,
                    ..BarrelClip::default()
                },
                BarrelClip {
                    position_horizontal: -3.0,
                    position_vertical: 4.0,
                    visible: true,
                    alpha: 1.0,
                    ..BarrelClip::default()
                },
            ],
            ..Vehicle::default()
        }],
        guns: vec![Gun {
            io: true,
            forcars: true,
            picken_by: 0.0,
            b_p1: Some(5.0),
            b_p2: Some(6.0),
            ..Gun::default()
        }],
        ..World::default()
    };
    let mut events = Events::default();
    let mut locals = FrameLocals::default();
    assert_eq!(
        gun_box::update_gun_box(&mut state, &mut world, &mut events, &mut locals, 0.0),
        Some(())
    );
    let found = &world.vehicles[0];
    assert!(found.dead);
    assert_eq!(found.current_frame, 2.0);
    assert_eq!(found.debris_atoms, [Some(7.0), Some(8.0)]);
    assert_eq!(found.b_c, None);
    assert_eq!(found.corners, [None; 4]);
    let atoms = &world.atoms;
    assert_eq!((atoms.ax[7], atoms.ay[7]), (101.0, 202.0));
    assert_eq!((atoms.atox[7], atoms.atoy[7]), (5.0, -5.0));
    assert_eq!((atoms.ax[8], atoms.ay[8]), (97.0, 204.0));
    assert_eq!((atoms.atox[8], atoms.atoy[8]), (0.0, 0.0));
    assert_eq!(atoms.aof[7], 100.0);
    assert_eq!(atoms.aio[4], ScriptValue::Number(-1.0));
    let gun = &world.guns[0];
    assert_eq!(gun.picken_by, -1.0);
    assert!(!gun.forcars);
    assert_eq!(gun.clip.alpha, 1.0);
    assert_eq!((atoms.atox[5], atoms.atoy[5]), (-3.0, 0.0));
    assert_eq!((atoms.atox[6], atoms.atoy[6]), (3.0, -1.5));
    assert_eq!(locals.second_loop_index, Some(0.0));
    assert_eq!(
        events.0[..3],
        [
            Event::PlayVehicleSound(VehicleSound::BoxDie, 100.0, 200.0, box_sound),
            Event::VehicleRotation(0.0, 0.0),
            Event::VehicleFrame(0.0, 2.0),
        ]
    );
}

/// A human's drone hovers: the upper atoms lift and the lower sink, all
/// slow to 0.9 of their speed, the walk key pushes the front harder than
/// the back; its driver rides at the front atom.
#[test]
fn a_human_drone_hovers_and_carries_its_driver() {
    let mut state = state();
    let mut world = World {
        atoms: atoms(5),
        mens: vec![Player {
            act_movex: 1.0,
            tarx: 0.0,
            ..driver((4.0, 4.0), 4.0, 4.0)
        }],
        vehicles: vec![Vehicle {
            io: true,
            typ: 4.0,
            hea: 100.0,
            master: 0.0,
            side: 1.0,
            wep0: -1.0,
            b_c: Some(0.0),
            b_c1: Some(1.0),
            b_c2: Some(2.0),
            b_c3: Some(3.0),
            ..Vehicle::default()
        }],
        ..World::default()
    };
    let mut events = Events::default();
    let mut locals = FrameLocals::default();
    assert_eq!(
        drone::update_drone(
            &mut state,
            &mut world,
            &mut events,
            &mut locals,
            0.0,
            &no_clock,
        ),
        Some(())
    );
    let keep = js_pow(0.9, 1.0);
    let atoms = &world.atoms;
    assert_eq!(atoms.atoy[0], (2.0 - 0.8) * keep);
    assert_eq!(atoms.atoy[2], (2.0 + 0.8) * keep);
    assert_eq!(atoms.atox[0], keep + 1.0);
    assert_eq!(atoms.atox[3], keep + 0.5);
    assert_eq!(state.horizontal_contact, 1.0);
    let rider = &world.mens[0];
    assert_eq!(
        (rider.position_horizontal, rider.position_vertical),
        (0.0, 0.0)
    );
    assert_eq!(rider.stability, -0.1);
    assert_eq!((atoms.atox[4], atoms.atoy[4]), (0.0, 0.0));
    let flier = &world.vehicles[0];
    assert_eq!(
        (flier.position_horizontal, flier.position_vertical),
        (0.0, 100.0)
    );
    assert_eq!(
        events.0,
        [
            Event::VehicleBodyLift(0.0, -100.0),
            Event::VehicleBodyTurn(
                0.0,
                270.0 - js_atan2(-10.0, -5.0) / std::f64::consts::PI * 180.0
            ),
        ]
    );
    assert_eq!(
        world.vehicles[0].carbody_rotation,
        270.0 - js_atan2(-10.0, -5.0) / std::f64::consts::PI * 180.0
    );
}

/// A rested rope is grabbed by the local player whose back hand is within 40 units of its
/// third atom, the first in reach: the atom jumps to the hand, the holder hangs there,
/// and the atom's sleep time becomes `true`, 1.
#[test]
fn a_rope_is_grabbed_by_the_local_player() {
    let mut state = state();
    let mut atoms = atoms(11);
    for (atom, horizontal) in atoms.ax.iter_mut().enumerate() {
        *horizontal = f64::from(u32::try_from(atom).unwrap_or(0)) * 100.0;
    }
    atoms.ax[10] = 205.0;
    atoms.ay[10] = 12.0;
    atoms.aactive = vec![ScriptValue::Boolean(true)];
    let mut world = World {
        atoms,
        mens: vec![Player {
            b_arm2: Some(10.0),
            ..driver((10.0, 10.0), 10.0, 10.0)
        }],
        vehicles: vec![Vehicle {
            io: true,
            typ: 5.0,
            master: -1.0,
            resttim: 0.0,
            position_horizontal: -7.0,
            position_vertical: -9.0,
            b_c1: Some(1.0),
            b_c2: Some(2.0),
            b_c3: Some(3.0),
            rope_atoms: [
                Some(0.0),
                Some(4.0),
                Some(5.0),
                Some(6.0),
                Some(7.0),
                Some(8.0),
                Some(9.0),
            ],
            ..Vehicle::default()
        }],
        ..World::default()
    };
    let mut events = Events::default();
    let mut locals = FrameLocals::default();
    assert_eq!(
        rope::update_rope(&mut state, &mut world, &mut events, &mut locals, 0.0),
        Some(())
    );
    let found = &world.vehicles[0];
    assert_eq!(found.master, 0.0);
    assert_eq!(found.grab_position, 2.0);
    assert_eq!(world.mens[0].holding_vehicle, 0.0);
    let atoms = &world.atoms;
    assert_eq!((atoms.ax[0], atoms.ay[0]), (-7.0, -9.0));
    assert_eq!((atoms.atox[0], atoms.atoy[0]), (0.0, 0.0));
    assert_eq!((atoms.ax[2], atoms.ay[2]), (205.0, 12.0));
    assert_eq!(atoms.atim[2], ScriptValue::Boolean(true));
    assert_eq!(atoms.atim[3], ScriptValue::Number(0.0));
    assert_eq!(locals.second_loop_index, Some(9.0));
    let segments = events
        .0
        .iter()
        .filter(|event| matches!(event, Event::PlaceRopeSegment(..)))
        .count();
    assert_eq!(segments, 9);
}
