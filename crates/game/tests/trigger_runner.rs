//! The trigger runner on hand-built triggers: the stack order of a
//! called trigger, the calls a trigger uses, the `catch` of a throwing
//! action, the trace of an unknown type and a few cases as the original
//! reads them (game/scripts/actions.js). No capture records the runner;
//! these pin the statements read from the source.
use pb2_game::atom::World;
use pb2_game::contact::{Event, Events, State};
use pb2_game::main_timeline::FrameLabel;
use pb2_game::map_load::decor::DecorRecord;
use pb2_game::map_load::level::{ActionTarget, Level, MapText, TriggerRecord};
use pb2_game::region::{Region, Timer, Trigger, UseTarget};
use pb2_game::trigger::events::TriggerEvent;
use pb2_game::trigger::{Game, exec_trigger};

/// A number target.
fn number(value: f64) -> ActionTarget {
    ActionTarget::Decoded(UseTarget::Index(value))
}

/// A text target.
fn text(value: &str) -> ActionTarget {
    ActionTarget::Decoded(UseTarget::Name(value.to_owned()))
}

/// A trigger record of `(type, A, B)` actions.
fn record(actions: &[(f64, ActionTarget, ActionTarget)]) -> TriggerRecord {
    TriggerRecord {
        actions_total: f64::from(u32::try_from(actions.len()).unwrap_or(0)),
        actions_type: actions.iter().map(|(kind, _, _)| *kind).collect(),
        actions_target_a: actions.iter().map(|(_, first, _)| first.clone()).collect(),
        actions_target_b: actions
            .iter()
            .map(|(_, _, second)| second.clone())
            .collect(),
        uid: MapText::Text("#t".to_owned()),
        ..TriggerRecord::default()
    }
}

/// A level on its `gaming` label with these triggers, all enabled with
/// unlimited calls.
fn game_with(triggers: Vec<TriggerRecord>) -> (State, World, Level) {
    let mut state = State {
        main_timeline_frame: FrameLabel::Gaming.frame(),
        ..State::default()
    };
    state.timerstotal = 1.0;
    let world = World {
        triggers: triggers
            .iter()
            .map(|_| {
                Some(Trigger {
                    enabledd: true,
                    maxcalls: -1.0,
                })
            })
            .collect(),
        timers: vec![Some(Timer::default())],
        ..World::default()
    };
    let level = Level {
        triggers,
        ..Level::default()
    };
    (state, world, level)
}

/// Run trigger `index`.
fn run(game: &mut (State, World, Level), index: f64) -> (Option<bool>, Events) {
    let (state, world, level) = game;
    let mut events = Events::default();
    let ran = exec_trigger(
        &mut Game {
            state,
            world,
            level,
            events: &mut events,
        },
        &UseTarget::Index(index),
    );
    (ran, events)
}

/// Case 99 pushes the called trigger, which runs to its end before the
/// caller's next action: trigger 1 switches timer 0 on, then trigger 0's
/// second action switches it off again.
#[test]
fn a_called_trigger_runs_before_the_next_action() {
    let mut game = game_with(vec![
        record(&[
            (99.0, number(1.0), number(-1.0)),
            (26.0, number(0.0), number(-1.0)),
        ]),
        record(&[(25.0, number(0.0), number(-1.0))]),
    ]);
    let (ran, _) = run(&mut game, 0.0);
    assert_eq!(ran, Some(true));
    assert_eq!(
        game.1
            .timers
            .first()
            .cloned()
            .flatten()
            .map(|timer| timer.enabledd),
        Some(false)
    );
    let mut game = game_with(vec![
        record(&[
            (26.0, number(0.0), number(-1.0)),
            (99.0, number(1.0), number(-1.0)),
        ]),
        record(&[(25.0, number(0.0), number(-1.0))]),
    ]);
    run(&mut game, 0.0);
    assert_eq!(
        game.1
            .timers
            .first()
            .cloned()
            .flatten()
            .map(|timer| timer.enabledd),
        Some(true)
    );
}

/// A trigger with calls left uses one at its end; with none it runs no
/// action. Off the `gaming` label the runner returns `false`.
#[test]
fn calls_are_used_at_the_end() {
    let mut game = game_with(vec![record(&[(5.0, text("0.25"), number(-1.0))])]);
    if let Some(Some(trigger)) = game.1.triggers.first_mut() {
        trigger.maxcalls = 1.0;
    }
    run(&mut game, 0.0);
    assert_eq!(game.0.gravity.to_bits(), 0.25_f64.to_bits());
    assert_eq!(
        game.1
            .triggers
            .first()
            .cloned()
            .flatten()
            .map(|trigger| trigger.maxcalls),
        Some(0.0)
    );
    game.0.gravity = 1.0;
    run(&mut game, 0.0);
    assert_eq!(game.0.gravity.to_bits(), 1.0_f64.to_bits());
    game.0.main_timeline_frame = FrameLabel::Menu.frame();
    assert_eq!(run(&mut game, 0.0).0, Some(false));
}

/// Region 3 does not exist: case 2 throws at 174, the `catch` reports
/// the trigger's `uid` and action number and drops the trigger, so its
/// second action never runs; the converted targets stay written.
#[test]
fn a_throwing_action_ends_its_trigger() {
    let mut game = game_with(vec![record(&[
        (2.0, text("0"), text("3")),
        (5.0, number(2.0), number(-1.0)),
    ])]);
    game.1.regions = vec![Region::default()];
    let (ran, events) = run(&mut game, 0.0);
    assert_eq!(ran, Some(true));
    assert!(events.0.contains(&Event::Trigger(TriggerEvent::ActionError(
        "#t".to_owned(),
        1.0,
        174
    ))));
    assert_eq!(game.0.gravity.to_bits(), 0.0_f64.to_bits());
    assert_eq!(
        game.2
            .triggers
            .first()
            .map(|trigger| trigger.actions_target_b.clone()),
        Some(vec![number(3.0), number(-1.0)])
    );
}

/// An unknown type is traced once; an untranslated case stops the runner
/// with its line.
#[test]
fn unknown_and_untranslated_types() {
    let mut game = game_with(vec![record(&[
        (900.0, number(0.0), number(0.0)),
        (900.0, number(0.0), number(0.0)),
    ])]);
    let (ran, events) = run(&mut game, 0.0);
    assert_eq!(ran, Some(true));
    let traced = events
        .0
        .iter()
        .filter(|event| matches!(event, Event::Trigger(TriggerEvent::UnknownAction(_))))
        .count();
    assert_eq!(traced, 1);
    let mut game = game_with(vec![record(&[(30.0, number(0.0), text("a"))])]);
    let (ran, events) = run(&mut game, 0.0);
    assert_eq!(ran, None);
    assert_eq!(pb2_game::trigger::stop_of(&events), Some((Some(30), 975)));
}

/// Case 34: a decoration goes to a frame label it has and hides its
/// bitmap; a model `c<id>` shows custom image `id` on the bitmap once,
/// and an id no custom image has throws into the runner's `catch`. A
/// decoration that does not exist throws too.
#[test]
fn a_decoration_changes_its_model() {
    let stone = DecorRecord {
        label: "stone".to_owned(),
        ..DecorRecord::default()
    };
    let mut game = game_with(vec![record(&[(34.0, text("0"), text("stone2"))])]);
    game.2.decors = vec![stone.clone()];
    let (ran, events) = run(&mut game, 0.0);
    assert_eq!(ran, Some(true));
    assert_eq!(
        game.2.decors.first().map(|decor| decor.label.as_str()),
        Some("stone2")
    );
    assert!(events.0.contains(&Event::Trigger(TriggerEvent::DecorFrame(
        0.0,
        "stone2".to_owned()
    ))));
    let mut game = game_with(vec![record(&[
        (34.0, number(0.0), text("c7")),
        (34.0, number(0.0), text("c7")),
    ])]);
    game.2.decors = vec![stone.clone()];
    game.2.custom_images = vec![7.0];
    let (_, events) = run(&mut game, 0.0);
    let decor = game.2.decors.first().cloned().unwrap_or_default();
    assert!(decor.bitmap_visible);
    assert_eq!(decor.bitmap_image, Some(7.0));
    assert_eq!(decor.label, "stone");
    let shown = events
        .0
        .iter()
        .filter(|event| matches!(event, Event::Trigger(TriggerEvent::DecorBitmap(..))))
        .count();
    assert_eq!(shown, 1);
    let mut game = game_with(vec![record(&[(34.0, number(0.0), text("c8"))])]);
    game.2.decors = vec![stone];
    let (ran, events) = run(&mut game, 0.0);
    assert_eq!(ran, Some(true));
    assert!(
        events
            .0
            .iter()
            .any(|event| matches!(event, Event::Trigger(TriggerEvent::ActionError(_, _, 1184))))
    );
    let mut game = game_with(vec![record(&[(34.0, number(3.0), text("stone"))])]);
    let (_, events) = run(&mut game, 0.0);
    assert!(
        events
            .0
            .iter()
            .any(|event| matches!(event, Event::Trigger(TriggerEvent::ActionError(_, _, 1145))))
    );
}

/// Case 43: the text `"0"` clears the hint; with hints on, a text with a
/// level variable shows its value.
#[test]
fn a_hint_takes_the_level_variables() {
    let mut game = game_with(vec![record(&[(43.0, text("go"), number(-1.0))])]);
    game.0.hints = true;
    run(&mut game, 0.0);
    assert_eq!(game.0.hint.current_hint, "go");
    let mut game = game_with(vec![record(&[(43.0, text("0"), number(-1.0))])]);
    game.0.hint.current_hint = "old".to_owned();
    run(&mut game, 0.0);
    assert_eq!(game.0.hint.current_hint, "");
}
