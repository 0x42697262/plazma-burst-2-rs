//! Hand-built checks of `door_logic`: a door stepping toward its target
//! and waking atoms, a door stopping with its sound, and the
//! untranslated trigger and attachment calls. Each expected value is the
//! original's arithmetic written out.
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
use pb2_game::main_timeline::FrameLabel;
use pb2_game::map_load::level::{
    ActionTarget, Attachment, AttachmentChild, AttachmentResolved, ClipRef, DoorClip, Level,
    MapText, TriggerRecord,
};
use pb2_game::region::{Region, Trigger, UseTarget};
use pb2_game::script_value::ScriptValue;
use pb2_game::spatial::Door;
use pb2_game::trigger::events::TriggerEvent;
use pb2_js_number::js_sqrt;

/// The frame's time stamp.
const TIME: f64 = 1234.0;

/// `performance.now()` reads given to a test, a clock that stands still:
/// the trigger runner's profile adds nothing.
const STANDING_READS: usize = 64;

/// One moving 20 by 40 door at (0, 0) bound for (30, 40) at speed 5,
/// with sound, and `GSPEED` 1.
fn moving_door() -> (State, World, Level) {
    let mut state = State {
        performance_reads: std::iter::repeat_n(0.0, STANDING_READS).collect(),
        ..State::default()
    };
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
        door_logic(
            &mut state,
            &mut world,
            &mut level,
            &mut events,
            &|| 0.0,
            TIME
        ),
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
    let sound = pb2_game::positioned_sound::positioned_transform(&state, 37.0, 56.0);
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
        door_logic(
            &mut state,
            &mut world,
            &mut level,
            &mut events,
            &|| 0.0,
            TIME
        ),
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
        vec![Event::DoorStopSound(0.0, 27.0 + 10.0, 36.0 + 20.0, sound)]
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
        door_logic(
            &mut state,
            &mut world,
            &mut level,
            &mut events,
            &|| 0.0,
            TIME
        ),
        Some(())
    );
    assert!(events.0.is_empty());
    assert!(!state.doors[0].moving);
}

/// A region of use rule 5 under the stopped door runs its trigger: here
/// action 1 sets the door's speed from the text "7.5", converted and
/// written back, and the trigger's one call is used.
#[test]
fn a_trigger_under_a_stopped_door_runs() {
    let (mut state, mut world, mut level) = moving_door();
    state.main_timeline_frame = FrameLabel::Gaming.frame();
    state.doors[0].position_horizontal = 30.0;
    state.doors[0].position_vertical = 40.0;
    state.regionstotal = 1.0;
    world.regions = vec![Region {
        position_horizontal: 30.0,
        position_vertical: 40.0,
        width: 20.0,
        height: 40.0,
        use_on: 5.0,
        use_target: UseTarget::Index(0.0),
        ..Region::default()
    }];
    world.triggers = vec![Some(Trigger {
        enabledd: true,
        maxcalls: 1.0,
        region_call_flag: None,
    })];
    level.triggers = vec![TriggerRecord {
        actions_total: 1.0,
        actions_target_a: vec![ActionTarget::Decoded(UseTarget::Index(0.0))],
        actions_target_b: vec![ActionTarget::Decoded(UseTarget::Name("7.5".to_owned()))],
        actions_type: vec![1.0],
        ..TriggerRecord::default()
    }];
    let mut events = Events::default();
    assert_eq!(
        door_logic(
            &mut state,
            &mut world,
            &mut level,
            &mut events,
            &|| 0.0,
            TIME
        ),
        Some(())
    );
    assert_eq!(level.doors[0].maxspeed, 7.5);
    assert_eq!(
        level.triggers[0].actions_target_b,
        vec![ActionTarget::Decoded(UseTarget::Index(7.5))]
    );
    assert_eq!(
        world.triggers[0].as_ref().map(|found| found.maxcalls),
        Some(0.0)
    );
}

/// A trigger that does not exist is reported and skipped.
#[test]
fn a_missing_trigger_is_reported() {
    let (mut state, mut world, mut level) = moving_door();
    state.main_timeline_frame = FrameLabel::Gaming.frame();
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
        door_logic(
            &mut state,
            &mut world,
            &mut level,
            &mut events,
            &|| 0.0,
            TIME
        ),
        Some(())
    );
    assert!(
        events
            .0
            .contains(&Event::Trigger(TriggerEvent::TriggerNotFound))
    );
}

#[test]
fn an_unresolved_attachment_of_a_moving_door_stops() {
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
        door_logic(
            &mut state,
            &mut world,
            &mut level,
            &mut events,
            &|| 0.0,
            TIME
        ),
        None
    );
    state.doors[0].moving = false;
    assert_eq!(
        door_logic(
            &mut state,
            &mut world,
            &mut level,
            &mut events,
            &|| 0.0,
            TIME
        ),
        Some(())
    );
}

#[test]
fn an_attached_door_and_decoration_follow_the_moving_door() {
    let (mut state, mut world, mut level) = moving_door();
    state.doorstotal = 2.0;
    state.doors.push(Door {
        position_horizontal: 100.0,
        position_vertical: 7.0,
        moving: true,
        ..Door::default()
    });
    level.doors.push(DoorClip {
        position_horizontal: 100.0,
        position_vertical: 7.0,
        moving: true,
        ..DoorClip::default()
    });
    level.decors = vec![pb2_game::map_load::decor::DecorRecord {
        label: "hakase".into(),
        on_move: true,
        ..Default::default()
    }];
    let resolved = |horizontal: f64, vertical: f64| AttachmentResolved {
        parent: Some(ClipRef::Door(0)),
        dx: Some(horizontal),
        dy: Some(vertical),
        width_offset: None,
        height_offset: None,
    };
    level.attachments = vec![
        Attachment {
            parent: MapText::Text("#door*1".into()),
            child: AttachmentChild::Clip(ClipRef::Door(1)),
            kind: 0.0,
            id: None,
            foreground: None,
            resolved: resolved(100.0, 7.0),
        },
        Attachment {
            parent: MapText::Text("#door*1".into()),
            child: AttachmentChild::Clip(ClipRef::Decor(0)),
            kind: 2.0,
            id: None,
            foreground: None,
            resolved: resolved(-10.0, -20.0),
        },
    ];
    let mut events = Events::default();
    assert_eq!(
        door_logic(
            &mut state,
            &mut world,
            &mut level,
            &mut events,
            &|| 0.0,
            TIME
        ),
        Some(())
    );
    let parent = state.doors[0].clone();
    let attached = &state.doors[1];
    assert!(!attached.moving && !level.doors[1].moving);
    assert_eq!(
        attached.position_horizontal,
        parent.position_horizontal + 100.0
    );
    assert_eq!(attached.position_vertical, parent.position_vertical + 7.0);
    assert_eq!(attached.tox, parent.tox);
    assert_eq!(
        level.doors[1].position_horizontal,
        attached.position_horizontal
    );
    let decor = &level.decors[0];
    assert_eq!(decor.position_horizontal, parent.position_horizontal - 10.0);
    assert_eq!(decor.position_vertical, parent.position_vertical - 20.0);
    assert_eq!(
        decor.moved_position,
        Some((decor.position_horizontal, decor.position_vertical))
    );
}
