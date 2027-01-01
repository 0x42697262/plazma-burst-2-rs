//! Case 383 and the sprite cases on a hand-built trigger where case 383
//! made a sprite the prototype of `trigger_sprites` (`__proto__`): the
//! accessors of the display class run with the object as `this`, the
//! frame label getter builds its labels from an own `label_to_frame`, the
//! prototype's `parent` is its layer. The `sprite_prototype` and
//! `sprite_accessors` maps (target/custom-trigger103 and 105) replay them
//! against the oracle.

use pb2_game::atom::World;
use pb2_game::contact::{Event, Events, State};
use pb2_game::main_timeline::FrameLabel;
use pb2_game::map_load::level::{ActionTarget, Level, MapText, TriggerRecord};
use pb2_game::region::{Trigger, UseTarget};
use pb2_game::site::Site;
use pb2_game::trigger::events::{LayerProperty, SpriteLayer, TriggerEvent};
use pb2_game::trigger::{Clock, Game, exec_trigger};

/// `performance.now()` reads given to one run.
const STANDING_READS: usize = 64;

/// What one run of a trigger left.
struct Run {
    /// What the runner returned.
    ran: Option<bool>,
    /// The globals.
    state: State,
    /// The level's objects.
    level: Level,
    /// The events.
    events: Events,
}

/// Run one trigger of the actions `(type, A, B)` after case 100 gives the
/// variable `v_x` the text `12.5`.
fn run_actions(given: &[(f64, &str, &str)]) -> Run {
    let mut actions = vec![(100.0, "v_x", "12.5")];
    actions.extend_from_slice(given);
    let text = |value: &str| ActionTarget::Text(MapText::Text(value.to_owned()));
    let mut state = State {
        main_timeline_frame: FrameLabel::Gaming.frame(),
        performance_reads: std::iter::repeat_n(0.0, STANDING_READS).collect(),
        ..State::default()
    };
    let mut world = World {
        triggers: vec![Some(Trigger {
            enabledd: true,
            maxcalls: -1.0,
            region_call_flag: None,
        })],
        ..World::default()
    };
    let total = f64::from(u32::try_from(actions.len()).unwrap_or(0));
    let mut level = Level {
        triggers: vec![TriggerRecord {
            actions_total: total,
            actions_type: actions.iter().map(|action| action.0).collect(),
            actions_target_a: actions.iter().map(|action| text(action.1)).collect(),
            actions_target_b: actions.iter().map(|action| text(action.2)).collect(),
            uid: MapText::Text("#t".to_owned()),
            ..TriggerRecord::default()
        }],
        ..Level::default()
    };
    let mut events = Events::default();
    let ran = exec_trigger(
        &mut Game {
            state: &mut state,
            world: &mut world,
            level: &mut level,
            events: &mut events,
            clock: Clock(&|| 0.0, None),
        },
        &UseTarget::Index(0.0),
    );
    Run {
        ran,
        state,
        level,
        events,
    }
}

/// The trigger events of a run.
fn trigger_events(run: &Run) -> Vec<&TriggerEvent> {
    run.events
        .0
        .iter()
        .filter_map(|event| match event {
            Event::Trigger(found) => Some(found),
            _ => None,
        })
        .collect()
}

/// The sites the runner's `catch` took, in order.
fn errors(run: &Run) -> Vec<Site> {
    trigger_events(run)
        .into_iter()
        .filter_map(|event| match event {
            TriggerEvent::ActionError(_, _, site) => Some(*site),
            _ => None,
        })
        .collect()
}

/// The sprite `trigger_sprites` owns under `key`.
fn own(run: &Run, key: &str) -> Option<usize> {
    run.level
        .trigger_sprites
        .iter()
        .find(|(name, _)| name == key)
        .map(|(_, sprite)| *sprite)
}

/// Through the prototype sprite, `visible` keeps the new sprite in
/// `_visible`, whose getter reads it back to add it to its layer, and
/// case 384 picks it by `visible`.
#[test]
fn visible_keeps_the_sprite_in_its_field() {
    let run = run_actions(&[
        (383.0, "__proto__", "2"),
        (383.0, "visible", "3"),
        (384.0, "visible", "0"),
    ]);
    assert_eq!(run.ran, Some(true));
    let kept = own(&run, "_visible");
    assert!(kept.is_some());
    assert_eq!(own(&run, "visible"), None);
    assert_eq!(run.level.overlay_sprite_made, kept);
    assert!(trigger_events(&run).contains(&&TriggerEvent::SpriteAdded(
        kept.unwrap_or(usize::MAX),
        SpriteLayer::Front
    )));
    assert_eq!(
        kept.and_then(|at| run.level.sprites.get(at))
            .and_then(|sprite| sprite.parent),
        Some(SpriteLayer::Front)
    );
}

/// `onFrameChanged` keeps the sprite in `_onFrameChanged` and calls it,
/// which throws in the setter; `onEndReached` keeps it in `_onEndReached`
/// and reads `undefined`, which is added to no layer.
#[test]
fn setters_keep_the_sprite_and_add_nothing() {
    let run = run_actions(&[
        (383.0, "__proto__", "2"),
        (383.0, "onEndReached", "2"),
        (383.0, "onFrameChanged", "2"),
    ]);
    assert_eq!(errors(&run), vec![Site::FrameChangedCall]);
    let added = trigger_events(&run)
        .into_iter()
        .filter(|event| matches!(event, TriggerEvent::SpriteAdded(..)))
        .count();
    assert_eq!(added, 1);
    assert!(own(&run, "_onEndReached").is_some());
    assert!(own(&run, "_onFrameChanged").is_some());
}

/// The frame label getter with no `label_to_frame` reads a property of
/// `null`; with an own sprite there it builds `frame_to_label`, whose key
/// `"1"` names `alpha`, the last property of value 1, and `currentLabel`
/// gives that text, which case 383 cannot add to a layer.
#[test]
fn the_frame_label_getter_builds_labels() {
    let run = run_actions(&[
        (383.0, "__proto__", "2"),
        (384.0, "currentLabel", "0"),
        (383.0, "label_to_frame", "2"),
        (383.0, "currentLabel", "2"),
    ]);
    assert_eq!(errors(&run), vec![Site::FrameLabelRead]);
    let built = run_actions(&[
        (383.0, "__proto__", "2"),
        (383.0, "label_to_frame", "2"),
        (383.0, "currentLabel", "2"),
    ]);
    assert_eq!(errors(&built), vec![Site::AddChildType]);
    let labels = built.level.trigger_sprites_labels.unwrap_or_default();
    let named = |key: &str| {
        labels
            .iter()
            .find(|(text, _)| text == key)
            .map(|(_, name)| name.clone())
    };
    assert_eq!(named("1"), Some("alpha".to_owned()));
    assert_eq!(named("[object Object]"), Some("listeners".to_owned()));
    assert_eq!(named("30"), Some("totalFrames".to_owned()));
}

/// Case 413 through the prototype sprite's `parent` moves the `game`
/// clip, and case 419 scales it, `scaleY` first.
#[test]
fn the_parent_layer_takes_the_property() {
    let run = run_actions(&[
        (383.0, "__proto__", "2"),
        (413.0, "parent", "v_x"),
        (419.0, "parent", "v_x"),
    ]);
    assert_eq!(run.ran, Some(true));
    assert_eq!(run.state.game_horizontal.to_bits(), 12.5_f64.to_bits());
    assert_eq!(
        (
            run.state.game_clip_scale.0.to_bits(),
            run.state.game_clip_scale.1.to_bits()
        ),
        (12.5_f64.to_bits(), 12.5_f64.to_bits())
    );
    let changes: Vec<&TriggerEvent> = trigger_events(&run)
        .into_iter()
        .filter(|event| matches!(event, TriggerEvent::LayerChanged(..)))
        .collect();
    assert_eq!(
        changes,
        vec![
            &TriggerEvent::LayerChanged(SpriteLayer::Game, LayerProperty::Horizontal, 12.5),
            &TriggerEvent::LayerChanged(SpriteLayer::Game, LayerProperty::ScaleVertical, 12.5),
            &TriggerEvent::LayerChanged(SpriteLayer::Game, LayerProperty::ScaleHorizontal, 12.5),
        ]
    );
}

/// Before any prototype sprite, `__proto__` reads `Object.prototype`,
/// which takes the property: every variable of that name the map has not
/// set reads it, and `for in` lists it after the own names, so that a key
/// holding `x` has the number written in.
#[test]
fn object_prototype_takes_the_property() {
    let run = run_actions(&[
        (413.0, "__proto__", "v_x"),
        (125.0, "v_c", "x"),
        (383.0, "s_x", "2"),
    ]);
    assert_eq!(run.ran, Some(true));
    assert_eq!(
        pb2_game::level_variables::object_prototype_number(&run.state.level_variables, "x")
            .map(f64::to_bits),
        Some(12.5_f64.to_bits())
    );
    let copied = pb2_game::level_variables::read_variable(&run.state.level_variables, "v_c");
    assert_eq!(
        copied,
        Some(pb2_game::level_variables::VariableValue::Number(12.5))
    );
    assert!(own(&run, "s_12.5").is_some());
}

/// A sprite the object owns under `hasOwnProperty` is no function: the
/// next case 383 throws at its test.
#[test]
fn an_own_has_own_property_throws() {
    let run = run_actions(&[(383.0, "hasOwnProperty", "2"), (383.0, "other", "2")]);
    assert_eq!(errors(&run), vec![Site::MakeSprite]);
    assert_eq!(own(&run, "other"), None);
}

/// The ownership check reads the unexpanded text. Two creations with
/// the same variable therefore leave the first sprite on its old layer
/// while the expanded key refers to the second. The literal key is owned.
#[test]
fn case_383_checks_the_raw_key_before_replacing_variables() {
    let run = run_actions(&[
        (383.0, "sprite_v_x", "1"),
        (383.0, "sprite_v_x", "2"),
        (383.0, "sprite_12.5", "3"),
    ]);
    assert_eq!(run.ran, Some(true));
    assert!(errors(&run).is_empty());
    assert_eq!(own(&run, "sprite_v_x"), None);
    assert_eq!(own(&run, "sprite_12.5"), Some(1));
    assert_eq!(run.level.sprites.len(), 2);
    assert_eq!(
        run.level.sprites.get(1).and_then(|sprite| sprite.parent),
        Some(SpriteLayer::Game)
    );
}
