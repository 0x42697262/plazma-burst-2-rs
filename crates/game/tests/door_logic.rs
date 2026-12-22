//! Hand-built checks of `door_logic` (frame2.js:28196–28272): a door
//! stepping toward its target and waking atoms, a door stopping with its
//! sound, and the untranslated trigger and attachment calls. Each
//! expected value is the original's arithmetic written out.
#![cfg(feature = "physics")]
#![expect(
    clippy::float_cmp,
    clippy::indexing_slicing,
    clippy::field_reassign_with_default,
    reason = "Hand-built states set field by field and compared exactly as the original computes"
)]

use pb2_game::atom::World;
use pb2_game::contact::{Event, Events, State};
use pb2_game::door_logic::door_logic;
use pb2_game::map_load::level::{
    Attachment, AttachmentChild, AttachmentResolved, ClipRef, DoorClip, Level, MapText,
};
use pb2_game::region::{Region, UseTarget};
use pb2_game::script_value::ScriptValue;
use pb2_game::spatial::Door;
use pb2_js_number::js_sqrt;

/// The frame's time stamp.
const TIME: f64 = 1234.0;

/// One moving 20 by 40 door at (0, 0) bound for (30, 40) at speed 5,
/// with sound, and `GSPEED` 1.
fn moving_door() -> (State, World, Level) {
    let mut state = State::default();
    state.gspeed = 1.0;
    state.doorstotal = 1.0;
    state.doors = vec![Door {
        width: 20.0,
        height: 40.0,
        moving: true,
        ..Door::default()
    }];
    let mut level = Level::default();
    level.doors = vec![DoorClip {
        vis: true,
        width: 20.0,
        height: 40.0,
        moving: true,
        tarx: 30.0,
        tary: 40.0,
        maxspeed: 5.0,
        playsounds: true,
        ..DoorClip::default()
    }];
    (state, World::default(), level)
}

#[test]
fn a_far_door_steps_toward_its_target_and_wakes_near_atoms() {
    let (mut state, mut world, mut level) = moving_door();
    state.atotal = 2.0;
    world.atoms.ax = vec![30.0, 500.0];
    world.atoms.ay = vec![10.0, 10.0];
    world.atoms.arad = vec![5.0, 5.0];
    world.atoms.aio = vec![ScriptValue::Boolean(false), ScriptValue::Boolean(false)];
    world.atoms.atim = vec![ScriptValue::Number(7.0), ScriptValue::Number(7.0)];
    let mut events = Events::default();
    assert_eq!(
        door_logic(&mut state, &mut world, &mut level, &mut events, TIME),
        Some(())
    );
    assert_eq!(state.xx2, js_sqrt(30.0 * 30.0 + 40.0 * 40.0));
    assert_eq!(state.yy2, 5.0);
    let door = &state.doors[0];
    assert_eq!(door.position_horizontal, 30.0 / 50.0 * 5.0);
    assert_eq!(door.position_vertical, 40.0 / 50.0 * 5.0);
    assert_eq!(door.tox, 30.0 / 50.0 * 5.0);
    assert_eq!(door.toy, 40.0 / 50.0 * 5.0);
    assert!(door.moving);
    let clip = &level.doors[0];
    assert_eq!(
        (
            clip.position_horizontal,
            clip.position_vertical,
            clip.tox,
            clip.toy
        ),
        (
            door.position_horizontal,
            door.position_vertical,
            door.tox,
            door.toy
        )
    );
    assert_eq!(
        world.atoms.aio,
        vec![ScriptValue::Boolean(true), ScriptValue::Boolean(false)]
    );
    assert_eq!(
        world.atoms.atim,
        vec![ScriptValue::Number(0.0), ScriptValue::Number(7.0)]
    );
    assert_eq!(state.i2, 2.0);
    assert!(events.0.is_empty());
}

#[test]
fn a_near_door_stops_on_its_target_with_its_sound() {
    let (mut state, mut world, mut level) = moving_door();
    state.doors[0].position_horizontal = 27.0;
    state.doors[0].position_vertical = 36.0;
    state.regionstotal = 1.0;
    world.regions = vec![Region {
        position_horizontal: 30.0,
        position_vertical: 40.0,
        width: 20.0,
        height: 40.0,
        use_on: 5.0,
        use_target: UseTarget::Index(-1.0),
        ..Region::default()
    }];
    let mut events = Events::default();
    assert_eq!(
        door_logic(&mut state, &mut world, &mut level, &mut events, TIME),
        Some(())
    );
    let door = &state.doors[0];
    assert!(!door.moving);
    assert!(!level.doors[0].moving);
    assert_eq!(
        (door.position_horizontal, door.position_vertical),
        (30.0, 40.0)
    );
    assert_eq!((door.tox, door.toy), (0.0, 0.0));
    assert_eq!(
        events.0,
        vec![Event::DoorStopSound(0.0, 27.0 + 10.0, 36.0 + 20.0)]
    );
    assert_eq!(state.i2, 1.0);
}

#[test]
fn a_muted_or_hidden_door_stops_silently() {
    let (mut state, mut world, mut level) = moving_door();
    state.doors[0].position_horizontal = 30.0;
    state.doors[0].position_vertical = 40.0;
    level.doors[0].vis = false;
    let mut events = Events::default();
    assert_eq!(
        door_logic(&mut state, &mut world, &mut level, &mut events, TIME),
        Some(())
    );
    assert!(events.0.is_empty());
    assert!(!state.doors[0].moving);
}

#[test]
fn a_trigger_under_a_stopped_door_is_not_translated() {
    let (mut state, mut world, mut level) = moving_door();
    state.doors[0].position_horizontal = 30.0;
    state.doors[0].position_vertical = 40.0;
    state.regionstotal = 1.0;
    world.regions = vec![Region {
        position_horizontal: 30.0,
        position_vertical: 40.0,
        width: 20.0,
        height: 40.0,
        use_on: 5.0,
        use_target: UseTarget::Index(2.0),
        ..Region::default()
    }];
    let mut events = Events::default();
    assert_eq!(
        door_logic(&mut state, &mut world, &mut level, &mut events, TIME),
        None
    );
}

#[test]
fn attachments_of_a_moving_door_are_not_translated() {
    let (mut state, mut world, mut level) = moving_door();
    level.attachments = vec![Attachment {
        parent: MapText::Text("door".into()),
        child: AttachmentChild::Clip(ClipRef::Door(0)),
        kind: 0.0,
        id: None,
        foreground: None,
        resolved: AttachmentResolved::default(),
    }];
    let mut events = Events::default();
    assert_eq!(
        door_logic(&mut state, &mut world, &mut level, &mut events, TIME),
        None
    );
    state.doors[0].moving = false;
    assert_eq!(
        door_logic(&mut state, &mut world, &mut level, &mut events, TIME),
        Some(())
    );
}
