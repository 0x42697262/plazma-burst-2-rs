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

/// The library's sound of the LMG (`custom_volume` 3).
const LMG_SOUND: &str = "wea_lmg";

/// A finite single-precision master volume whose product with a
/// `custom_volume` of 2 or more overflows IEEE 754 single precision.
const HALF_FLOAT32_MAX: f64 = 2.0e38;

/// A source a trigger defined for a name the library does not list
/// throws in its play, after the ear volumes.
#[test]
fn a_defined_source_of_an_unlisted_name_throws() {
    let mut state = state();
    let mut world = world(FiringSound::defined("no_such_sound".into()));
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
    let mut world = world(FiringSound::defined(PISTOL_SOUND.into()));
    let (ran, events) = fire(&mut state, &mut world);
    assert_eq!(ran, None);
    assert_eq!(sound_throw(&events), Some(SoundThrow::Volumes));
    assert_eq!(
        pb2_game::thrown::catch(&mut state).map(|thrown| thrown.site),
        Some(Site::Gain)
    );
    assert!(state.sound_mix.stranded_callback);
}

/// A firing sound with `custom_volume` above 1 clones the channel's
/// `SoundTransform` before multiplying its volume: a finite master
/// volume whose product overflows single-precision float throws at the
/// gain setter, and the callback stays on the clone rather than
/// stranding `vol3d[last_channel]`.
#[test]
fn a_gun_sound_with_custom_volume_above_one_overflows_without_stranding() {
    let mut state = state();
    state.sound_mix.master_volume = HALF_FLOAT32_MAX;
    let mut world = world(FiringSound::Library(LMG_SOUND));
    let (ran, events) = fire(&mut state, &mut world);
    assert_eq!(ran, None);
    assert_eq!(sound_throw(&events), Some(SoundThrow::Volumes));
    assert_eq!(
        pb2_game::thrown::catch(&mut state).map(|thrown| thrown.site),
        Some(Site::Gain)
    );
    assert!(!state.sound_mix.stranded_callback);
}

/// The same finite master volume with `custom_volume` 1 does not
/// overflow single-precision float and plays without throwing.
#[test]
fn a_gun_sound_with_unit_custom_volume_does_not_overflow_at_half_float32_max() {
    let mut state = state();
    state.sound_mix.master_volume = HALF_FLOAT32_MAX;
    let mut world = world(FiringSound::Library(PISTOL_SOUND));
    let (ran, events) = fire(&mut state, &mut world);
    assert_eq!(ran, Some(()));
    assert_eq!(sound_throw(&events), None);
    assert!(plays_gun_sound(&events));
    assert!(!state.sound_mix.stranded_callback);
}

/// `play_sound_source_full` with `custom_volume` 2 (as the server's
/// `RELIABLE_PLAY_SOUND` uses) multiplies the volume on a cloned
/// transform, throwing at the gain setter on overflow without stranding
/// the channel slot, and throws on an unlisted sound name.
#[test]
fn play_sound_source_full_with_custom_volume_above_one() {
    let mut loud_state = state();
    loud_state.sound_mix.master_volume = HALF_FLOAT32_MAX;
    let mut events = Events::default();
    let ran = pb2_game::positioned_sound::play_sound_source_full(
        &mut loud_state,
        &mut events,
        Some(String::from(PISTOL_SOUND)),
        2.0,
    );
    assert_eq!(ran, None);
    assert_eq!(
        pb2_game::thrown::catch(&mut loud_state).map(|thrown| thrown.site),
        Some(Site::Gain)
    );
    assert!(!loud_state.sound_mix.stranded_callback);
    assert!(
        events
            .0
            .contains(&Event::FullSoundThrew(SoundThrow::Volumes))
    );

    let mut unlisted_state = state();
    let mut events = Events::default();
    let ran = pb2_game::positioned_sound::play_sound_source_full(
        &mut unlisted_state,
        &mut events,
        Some(String::from("no_such_sound")),
        2.0,
    );
    assert_eq!(ran, None);
    assert_eq!(
        pb2_game::thrown::catch(&mut unlisted_state).map(|thrown| thrown.site),
        Some(Site::Unlisted)
    );
    assert!(
        events
            .0
            .contains(&Event::FullSoundThrew(SoundThrow::Unlisted))
    );
}

/// `play_sound_full` of a sound with `custom_volume` above 1 (`HitDamage`,
/// volume 3) throws without stranding; one with `custom_volume` 1
/// (`Chat`) strands the channel slot when the gain is not finite.
#[test]
fn play_sound_full_strands_only_when_custom_volume_is_one() {
    let mut hit_state = state();
    hit_state.sound_mix.master_volume = HALF_FLOAT32_MAX;
    let mut events = Events::default();
    let ran = pb2_game::positioned_sound::play_sound_full(
        &mut hit_state,
        &mut events,
        pb2_game::contact::Sound::HitDamage,
    );
    assert_eq!(ran, None);
    assert_eq!(
        pb2_game::thrown::catch(&mut hit_state).map(|thrown| thrown.site),
        Some(Site::Gain)
    );
    assert!(!hit_state.sound_mix.stranded_callback);

    let mut chat_state = state();
    chat_state.sound_mix.master_volume = f64::NAN;
    let mut events = Events::default();
    let ran = pb2_game::positioned_sound::play_sound_full(
        &mut chat_state,
        &mut events,
        pb2_game::contact::Sound::Chat,
    );
    assert_eq!(ran, None);
    assert_eq!(
        pb2_game::thrown::catch(&mut chat_state).map(|thrown| thrown.site),
        Some(Site::Gain)
    );
    assert!(chat_state.sound_mix.stranded_callback);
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
