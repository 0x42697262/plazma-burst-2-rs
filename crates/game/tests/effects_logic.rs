//! Hand-built checks of `effects_logic` (frame2.js:33002–33267): the
//! frame step and release, the fire spark, the bubble and the following
//! text. Each expected value is the original's arithmetic written out.
#![cfg(feature = "physics")]
#![expect(
    clippy::float_cmp,
    clippy::indexing_slicing,
    clippy::field_reassign_with_default,
    reason = "Hand-built states set field by field and compared exactly as the original computes"
)]

use pb2_game::atom::World;
use pb2_game::contact::{Event, Events, Player, State};
use pb2_game::effect::{EffectClass, EffectClip};
use pb2_game::effects_logic::effects_logic;
use pb2_game::integration::Water;
use pb2_game::script_value::ScriptValue;

/// The frame's time stamp.
const TIME: f64 = 1234.0;

/// A shown clip of `typ` with `total_frames` frames at (100, 50), as
/// `effect` leaves it.
fn clip(typ: f64, total_frames: f64) -> EffectClip {
    EffectClip {
        class: EffectClass::FireSpark,
        typ,
        float_frame: None,
        rotation: 0.0,
        scale_x: 1.0,
        scale_y: 1.0,
        alpha: 1.0,
        blending: 1.0,
        tint: None,
        start: None,
        framespeed: None,
        life: Some(0.0),
        position_horizontal: 100.0,
        position_vertical: 50.0,
        kind: Some(7.0),
        frame_rate: Some(2.0),
        tox: Some(3.0),
        toy: Some(-1.0),
        toang: Some(0.0),
        total_frames,
        attached: None,
        text: None,
        text_alpha: 1.0,
        visible: true,
        current_frame: 1.0,
        has_expl: false,
    }
}

/// Four effect slots with `slot` in slot 1, `GSPEED` 1, gravity 0.5.
fn slots(slot: EffectClip) -> State {
    let mut state = State::default();
    state.maxef = 4.0;
    state.gspeed = 1.0;
    state.gravity = 0.5;
    state.ef = vec![None, Some(slot), None];
    state
}

/// The clip in slot 1, or a removed clip where the slot is empty.
fn shown(state: &State) -> EffectClip {
    state.ef[1].clone().unwrap_or_else(|| EffectClip {
        visible: false,
        ..clip(0.0, 30.0)
    })
}

#[test]
fn a_fire_spark_flies_steps_a_frame_and_samples() {
    let mut state = slots(EffectClip {
        life: Some(0.5),
        ..clip(3.0, 30.0)
    });
    let mut events = Events::default();
    assert_eq!(
        effects_logic(&mut state, &World::default(), &mut events, TIME),
        Some(())
    );
    let spark = shown(&state);
    assert_eq!(spark.life, Some(1.5));
    assert_eq!(spark.current_frame, 2.0);
    assert_eq!(spark.position_horizontal, 103.0);
    assert_eq!(spark.position_vertical, 49.0);
    assert_eq!(spark.toy, Some(-1.0 + 0.5));
    assert_eq!(
        events.0,
        vec![
            Event::EffectFrame(1.0, 2.0),
            Event::InterpolateEffect(1.0, TIME)
        ]
    );
    assert_eq!(state.loop_index, 4.0);
    assert_eq!(state.i2, 0.0);
}

#[test]
fn a_clip_past_its_last_frame_ends_and_is_released() {
    let mut state = slots(EffectClip {
        life: Some(15.0),
        ..clip(3.0, 30.0)
    });
    let mut events = Events::default();
    assert_eq!(
        effects_logic(&mut state, &World::default(), &mut events, TIME),
        Some(())
    );
    assert_eq!(state.ef[1], None);
    assert_eq!(
        events.0,
        vec![Event::EffectEndReached(1.0), Event::RemoveEffect(1.0)]
    );
}

/// Each class's frame count is its sprite sheet part's
/// (`game/flash_export/effects.js`, read by
/// `tools/oracle/sprite-frames.ts`): blood 90, a spark 24 and a blood
/// sprite 36, as the whole-frame captures record them; the bloodless
/// blood sets 10 and the plasma explosion shows the fire explosion's 28.
#[test]
fn a_clip_has_its_parts_frame_count() {
    let frames = pb2_game::effect::assembled_total_frames;
    assert_eq!(frames(EffectClass::Blood), Some(90.0));
    assert_eq!(frames(EffectClass::Spark), Some(24.0));
    assert_eq!(frames(EffectClass::BloodSprite), Some(36.0));
    assert_eq!(frames(EffectClass::AltBlood), Some(10.0));
    assert_eq!(frames(EffectClass::PlasmaExplosion), Some(28.0));
    assert_eq!(frames(EffectClass::UnderwaterExplosion), Some(16.0));
    assert_eq!(frames(EffectClass::SpawnText), Some(30.0));
}

#[test]
fn a_fire_spark_in_water_is_released_and_one_on_a_box_stops() {
    let mut state = slots(clip(3.0, 30.0));
    state.watertotal = 1.0;
    let mut world = World::default();
    world.water = Water {
        wax: vec![0.0],
        way: vec![0.0],
        waw: vec![200.0],
        wah: vec![200.0],
        wa_friction: vec![ScriptValue::Boolean(true)],
        wadamage: vec![0.0],
    };
    let mut events = Events::default();
    assert_eq!(
        effects_logic(&mut state, &world, &mut events, TIME),
        Some(())
    );
    assert_eq!(state.ef[1], None);
    assert_eq!(events.0, vec![Event::RemoveEffect(1.0)]);

    let mut state = slots(clip(3.0, 30.0));
    state.spatial.boxx = vec![0.0];
    state.spatial.boxy = vec![0.0];
    state.spatial.boxw = vec![200.0];
    state.spatial.boxh = vec![200.0];
    state.spatial.near_box_bsp_stepsize = 1000.0;
    state.spatial.near_box_bsp_width = 1.0;
    state.spatial.near_box_bsp_height = 1.0;
    state.spatial.near_box_bsp = vec![vec![vec![0]]];
    let mut events = Events::default();
    assert_eq!(
        effects_logic(&mut state, &World::default(), &mut events, TIME),
        Some(())
    );
    let spark = shown(&state);
    assert_eq!((spark.tox, spark.toy), (Some(0.0), Some(0.0)));
    assert!(!state.ok);
    assert_eq!(state.i2, 0.0);
}

#[test]
fn a_bubble_out_of_water_is_released_after_its_draw() {
    let mut state = slots(clip(2.0, 30.0));
    state.draws.push_back(0.75);
    let mut events = Events::default();
    assert_eq!(
        effects_logic(&mut state, &World::default(), &mut events, TIME),
        Some(())
    );
    assert_eq!(state.ef[1], None);
    assert!(state.draws.is_empty());
    assert_eq!(events.0, vec![Event::RemoveEffect(1.0)]);
}

#[test]
fn a_text_eases_toward_its_characters_head() {
    let mut text = clip(6.0, 90.0);
    text.attached = Some(0.0);
    text.text = Some("hello".into());
    let mut state = slots(text);
    let mut world = World::default();
    world.atoms.ax = vec![160.0];
    world.atoms.ay = vec![90.0];
    world.mens = vec![Player {
        b_head_start: Some(0.0),
        b_toe: Some(0.0),
        b_body: Some(0.0),
        b_arm1: Some(0.0),
        b_arm2: Some(0.0),
        b_leg1: Some(0.0),
        b_leg2: Some(0.0),
        b_head_end: Some(0.0),
        b_brk1: Some(0.0),
        b_brk2: Some(0.0),
        ..Player::default()
    }];
    let mut events = Events::default();
    assert_eq!(
        effects_logic(&mut state, &world, &mut events, TIME),
        Some(())
    );
    let text = shown(&state);
    assert_eq!(text.position_horizontal, (160.0 + 100.0 * 5.0) / 6.0);
    assert_eq!(text.position_vertical, (60.0 + 50.0 * 5.0) / 6.0);
    assert_eq!(text.alpha, 1.0);
    assert_eq!(events.0, vec![Event::InterpolateEffect(1.0, TIME)]);
}

#[test]
fn a_text_for_a_missing_character_throws() {
    let mut text = clip(6.0, 90.0);
    text.attached = Some(3.0);
    let mut state = slots(text);
    let mut events = Events::default();
    assert_eq!(
        effects_logic(&mut state, &World::default(), &mut events, TIME),
        None
    );
}

/// A clip whose `effect` threw before its setup (frame2.js:6600–6608) has
/// `undefined` life and rate: its frame is `1+~~(undefined*undefined)`,
/// 1, its life `undefined+GSPEED`, the quieted NaN of
/// `Number(undefined)`, and it stays.
#[test]
fn a_half_made_clip_stays_on_its_first_frame() {
    let mut state = slots(EffectClip {
        life: None,
        kind: None,
        frame_rate: None,
        position_horizontal: 0.0,
        position_vertical: 0.0,
        ..clip(0.0, 21.0)
    });
    let mut events = Events::default();
    assert_eq!(
        effects_logic(&mut state, &World::default(), &mut events, TIME),
        Some(())
    );
    let half_made = shown(&state);
    assert_eq!(
        half_made.life.map(f64::to_bits),
        Some((pb2_game::script_value::UNDEFINED_NUMBER + 1.0).to_bits())
    );
    assert_eq!(half_made.current_frame, 1.0);
    assert_eq!(half_made.kind, None);
    assert!(
        !events
            .0
            .iter()
            .any(|event| matches!(event, Event::EffectFrame(..))),
        "{:?}",
        events.0
    );
}

/// A teleport effect on screen whose sound throws on a stranded channel
/// (frame2.js:6403–6410, 3667) leaves its clip added but half made: no
/// place, kind, life or rate, `nextef` not moved on, and the exception
/// recorded for the caller's `catch`. The next `effect` does not keep it
/// (`$peM1Т["undefined"]`) and releases it.
#[test]
fn a_teleport_whose_sound_throws_stays_half_made() {
    let mut state = State::default();
    state.maxef = 4.0;
    state.game_scale = 1.0;
    state.screen_x = 800.0;
    state.screen_y = 600.0;
    state.ef = vec![None, None];
    state.nextef = 1.0;
    state.sound_mix.nonmute = true;
    state.sound_mix.stranded_callback = true;
    state.main_timeline.game_visible = true;
    let mut world = World::default();
    let mut events = Events::default();
    let result = pb2_game::effect::effect(
        &mut state,
        &mut world,
        &mut events,
        100.0,
        50.0,
        14.0,
        0.0,
        0.0,
    );
    assert_eq!(result, None);
    assert!(state.exception.is_some());
    assert_eq!(state.nextef, 1.0);
    assert!(state.ef[1].is_some(), "the clip stays");
    let half_made = shown(&state);
    assert_eq!(half_made.class, EffectClass::Teleport);
    assert_eq!(half_made.typ, 0.0);
    assert_eq!(
        (half_made.kind, half_made.life, half_made.frame_rate),
        (None, None, None)
    );
    assert_eq!(
        (half_made.position_horizontal, half_made.position_vertical),
        (0.0, 0.0)
    );
    assert_eq!(
        events.0.first(),
        Some(&Event::EffectPlaced(1.0, EffectClass::Teleport))
    );
    assert!(
        !events
            .0
            .iter()
            .any(|event| matches!(event, Event::Effect(..))),
        "{:?}",
        events.0
    );
    state.exception = None;
    state.sound_mix.stranded_callback = false;
    state.sound_mix.nonmute = false;
    let mut events = Events::default();
    let result = pb2_game::effect::effect(
        &mut state,
        &mut world,
        &mut events,
        100.0,
        50.0,
        14.0,
        0.0,
        0.0,
    );
    assert_eq!(result, Some(()));
    assert_eq!(events.0.first(), Some(&Event::RemoveEffect(1.0)));
    assert_eq!(state.ef[1].as_ref().and_then(|clip| clip.kind), Some(14.0));
    assert_eq!(state.nextef, 2.0);
}

/// A grid of 10 by 10 empty cells of 100 units from (0, 0).
fn grid(state: &mut State) {
    state.spatial.near_box_bsp_stepsize = 100.0;
    state.spatial.near_box_bsp_width = 10.0;
    state.spatial.near_box_bsp_height = 10.0;
    state.spatial.near_box_bsp = vec![vec![Vec::new(); 10]; 10];
}

/// A blood drop at a NaN place throws in the box lookup before it moves
/// (frame2.js:33054): in `get_near_box_bsp_at` (10407) for a NaN `x`,
/// whose column `near_box_bsp[NaN]` is `undefined`; at the `for…of` of
/// the `undefined` cell for a NaN `y` only.
#[test]
fn a_drop_at_a_nan_place_throws_in_the_box_lookup() {
    for (horizontal, vertical, line) in [(f64::NAN, 50.0, 10407), (100.0, f64::NAN, 33054)] {
        let mut state = slots(EffectClip {
            position_horizontal: horizontal,
            position_vertical: vertical,
            ..clip(1.0, 30.0)
        });
        grid(&mut state);
        let mut events = Events::default();
        assert_eq!(
            effects_logic(&mut state, &World::default(), &mut events, TIME),
            None
        );
        assert_eq!(state.exception.map(|thrown| thrown.line), Some(line));
        assert_eq!(
            shown(&state).position_horizontal.to_bits(),
            horizontal.to_bits()
        );
    }
}
