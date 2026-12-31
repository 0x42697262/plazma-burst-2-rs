//! A gun's firing sound on hand-built worlds: the shot plays the source
//! its `sou` holds, by its name. A source a trigger defined for a name
//! the library does not list throws in the play; with a master volume
//! that is not finite, the audio player's update callback throws only
//! where the sound's data is decoded.
#![cfg(feature = "physics")]

use pb2_game::atom::{Atoms, World};
use pb2_game::contact::{Event, Events, Player, State};
use pb2_game::firing_sound::FiringSound;
use pb2_game::integration::Gun;
use pb2_game::map_load::level::{ClipRef, Level};
use pb2_game::positioned_sound::SoundThrow;
use pb2_game::region::UseTarget;
use pb2_game::script_value::ScriptValue;
use pb2_game::site::Site;

/// Atoms 0 to 7 of the shooter, 8 and 9 of the gun.
const ATOMS: usize = 10;

/// The library's sound of the pistol's class.
const PISTOL_SOUND: &str = "wea_pistol";

fn shooter() -> Player {
    Player {
        io: true,
        isplayer: true,
        hea: 100.0,
        hmax: 100.0,
        real_hea: 100.0,
        incar: -1.0,
        hunt: 3.0,
        stability: 1.0,
        b_body: Some(0.0),
        b_toe: Some(1.0),
        b_leg1: Some(2.0),
        b_leg2: Some(3.0),
        b_arm1: Some(4.0),
        b_arm2: Some(5.0),
        b_head_start: Some(6.0),
        b_head_end: Some(7.0),
        curwea: 0.0,
        act_fire: true,
        b_brk1: Some(0.0),
        b_brk2: Some(0.0),
        ..Player::default()
    }
}

fn world(sound: FiringSound) -> World {
    let numbers: Vec<f64> = (0..ATOMS)
        .map(|index| f64::from(u32::try_from(index).unwrap_or_default()))
        .collect();
    World {
        atoms: Atoms {
            ax: numbers.clone(),
            ay: numbers.clone(),
            atox: numbers.clone(),
            atoy: numbers,
            aio: vec![ScriptValue::Boolean(false); ATOMS],
            atim: vec![ScriptValue::Number(9.0); ATOMS],
            ..Atoms::default()
        },
        mens: vec![shooter()],
        guns: vec![Gun {
            ready: true,
            stat_count: 0.0,
            picken_by: 0.0,
            b_p1: Some(8.0),
            b_p2: Some(9.0),
            total_frames: 2.0,
            onshot: UseTarget::Index(-1.0),
            model: "gun_pistol".into(),
            sou: sound,
            ..Gun::default()
        }],
        ..World::default()
    }
}

fn state() -> State {
    let mut state = State {
        playerstotal: 1.0,
        mc: ClipRef::Character(0),
        dist_to_face: 1000.0,
        draws: [0.5, 0.5].into(),
        ..State::default()
    };
    state.sound_mix.nonmute = true;
    state.main_timeline.game_visible = true;
    state
}

/// The shot of the gun of `world` in `state`: whether it ran to its end,
/// and its events.
fn fire(state: &mut State, world: &mut World) -> (Option<()>, Events) {
    let mut events = Events::default();
    let ran = pb2_game::fire::update_fire(
        state,
        world,
        &mut Level::default(),
        &mut events,
        &|| 0.0,
        0.0,
    );
    (ran, events)
}

fn sound_throw(events: &Events) -> Option<SoundThrow> {
    events.0.iter().find_map(|event| match event {
        Event::SoundThrew(_, _, how) => Some(*how),
        _ => None,
    })
}

fn plays_gun_sound(events: &Events) -> bool {
    events
        .0
        .iter()
        .any(|event| matches!(event, Event::PlayGunSound(..)))
}

/// The class's source of a listed sound plays.
#[test]
fn a_library_source_plays() {
    let mut state = state();
    let mut world = world(FiringSound::Library(PISTOL_SOUND));
    let (ran, events) = fire(&mut state, &mut world);
    assert_eq!(ran, Some(()));
    assert!(plays_gun_sound(&events));
    assert_eq!(sound_throw(&events), None);
}

/// A source a trigger defined for a name the library does not list
/// throws in its play, after the ear volumes.
#[test]
fn a_defined_source_of_an_unlisted_name_throws() {
    let mut state = state();
    let mut world = world(FiringSound::Defined("no_such_sound".into()));
    let (ran, events) = fire(&mut state, &mut world);
    assert_eq!(ran, None);
    assert_eq!(sound_throw(&events), Some(SoundThrow::Unlisted));
    assert_eq!(
        pb2_game::thrown::catch(&mut state).map(|thrown| thrown.site),
        Some(Site::Unlisted)
    );
    assert!(!plays_gun_sound(&events));
}

/// With a master volume that is not finite, the update callback of the
/// decoded sound throws where it writes the gain.
#[test]
fn a_decoded_sound_throws_on_a_volume_that_is_not_finite() {
    let mut state = state();
    state.sound_mix.master_volume = f64::NAN;
    let mut world = world(FiringSound::Defined(PISTOL_SOUND.into()));
    let (ran, events) = fire(&mut state, &mut world);
    assert_eq!(ran, None);
    assert_eq!(sound_throw(&events), Some(SoundThrow::Volumes));
    assert_eq!(
        pb2_game::thrown::catch(&mut state).map(|thrown| thrown.site),
        Some(Site::Gain)
    );
    assert!(state.sound_mix.stranded_callback);
}

/// The same sound with its data still pending gives no channel, so no
/// callback: the shot plays it and runs on.
#[test]
fn a_pending_sound_does_not_throw() {
    let mut state = state();
    state.sound_mix.master_volume = f64::NAN;
    state
        .sound_library
        .pending
        .insert(String::from(PISTOL_SOUND));
    let mut world = world(FiringSound::Library(PISTOL_SOUND));
    let (ran, events) = fire(&mut state, &mut world);
    assert_eq!(ran, Some(()));
    assert_eq!(sound_throw(&events), None);
    assert!(plays_gun_sound(&events));
    assert!(!state.sound_mix.stranded_callback);
}
