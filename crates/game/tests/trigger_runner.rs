//! The trigger runner on hand-built triggers: the stack order of a
//! called trigger, the calls a trigger uses, the `catch` of a throwing
//! action, the trace of an unknown type and a few cases as the original
//! reads them. No capture records the runner; these pin the statements
//! read from the source.
use pb2_game::atom::World;
use pb2_game::contact::{Event, Events, LevelEnd, Sound, State};
use pb2_game::main_timeline::FrameLabel;
use pb2_game::map_load::decor::DecorRecord;
use pb2_game::map_load::events::MapEvent;
use pb2_game::map_load::level::{ActionTarget, Level, MapText, TriggerRecord};
use pb2_game::map_load::lighting::LightEvent;
use pb2_game::region::{Region, Timer, Trigger, UseTarget};
use pb2_game::site::Site;
use pb2_game::trigger::events::TriggerEvent;
use pb2_game::trigger::{Clock, Game, exec_trigger};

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

/// `performance.now()` reads given to a test, a clock that stands still:
/// the runner's profile adds nothing.
const STANDING_READS: usize = 64;

/// A level on its `gaming` label with these triggers, all enabled with
/// unlimited calls.
fn game_with(triggers: Vec<TriggerRecord>) -> (State, World, Level) {
    let mut state = State {
        main_timeline_frame: FrameLabel::Gaming.frame(),
        performance_reads: std::iter::repeat_n(0.0, STANDING_READS).collect(),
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
                    region_call_flag: None,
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
            clock: Clock(&|| 0.0, None),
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
        Site::MoveRegion3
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

/// An unknown type is traced once. Every case label of the `switch` is
/// translated, so none stops at its line
/// (`trigger_cases::every_case_label_is_translated`).
#[test]
fn unknown_types_are_traced_once() {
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
    assert!(events.0.iter().any(|event| matches!(
        event,
        Event::Trigger(TriggerEvent::DecorFrame(index, label, placement))
            if *index == 0.0
                && label == "stone2"
                && placement.rotation == pb2_game::level_variables::VariableValue::Undefined
    )));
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
    assert!(events.0.iter().any(|event| matches!(
        event,
        Event::Trigger(TriggerEvent::ActionError(_, _, Site::SetBitmapImage3))
    )));
    let mut game = game_with(vec![record(&[(34.0, number(3.0), text("stone"))])]);
    let (_, events) = run(&mut game, 0.0);
    assert!(events.0.iter().any(|event| matches!(
        event,
        Event::Trigger(TriggerEvent::ActionError(_, _, Site::SetDecorModel2))
    )));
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

/// Run trigger `index` with the clock at `time`.
fn run_at(game: &mut (State, World, Level), index: f64, time: f64) -> (Option<bool>, Events) {
    let (state, world, level) = game;
    let mut events = Events::default();
    let ran = exec_trigger(
        &mut Game {
            state,
            world,
            level,
            events: &mut events,
            clock: Clock(&|| time, None),
        },
        &UseTarget::Index(index),
    );
    (ran, events)
}

/// A campaign level that goes on, with the statistics of a level played:
/// 10 shots, 50 damage taken, `eliminated` kills, 2 headshots and 200
/// damage made.
fn level_in_play(eliminated: f64, kind: f64) -> (State, World, Level) {
    let mut game = game_with(vec![record(&[(kind, number(1.0), text("c5a"))])]);
    let state = &mut game.0;
    state.level_end_force = LevelEnd::Continue;
    state.campaign.cmpg_this_level = 3.0;
    state.campaign.levels_passed = 3.0;
    state.campaign.award = true;
    state.fun_spent_bullets = 10.0;
    state.fun_damage_taken = 50.0;
    state.fun_eliminated = eliminated;
    state.fun_headshots_made = 2.0;
    state.fun_damage_made = 200.0;
    state.sound_mix.nonmute = true;
    state.main_timeline.level_start.badges_enabled = true;
    game
}

/// Case 7: the level is passed and gives
/// `ceil((kills*8+headshots)+(made/taken)*80)` money, 354 here; the next
/// level is chosen, the level completes and the death screen starts to
/// fade in. Without a kill the badge "Pass a mission without kills" is
/// reached at the clock's time and said in the chat, 300 more is given
/// and the money stops at 500.
#[test]
fn a_level_completes() {
    let mut game = level_in_play(4.0, 7.0);
    let (ran, events) = run_at(&mut game, 0.0, 1234.0);
    assert_eq!(ran, Some(true));
    let state = &game.0;
    assert_eq!(state.campaign.levels_passed.to_bits(), 4.0_f64.to_bits());
    assert_eq!(state.campaign.level_pointer.to_bits(), 1.0_f64.to_bits());
    assert_eq!(state.campaign.cmpg_this_level.to_bits(), 4.0_f64.to_bits());
    assert_eq!(state.campaign.cmpg_money.to_bits(), 354.0_f64.to_bits());
    assert_eq!(state.level_end_force, LevelEnd::Complete);
    assert!(state.darkness_visible);
    assert_eq!(state.darkness_alpha.to_bits(), 0.0_f64.to_bits());
    assert_eq!(state.frame_rate.mp_fps.to_bits(), 1.0_f64.to_bits());
    assert!(events.0.contains(&Event::SaveGame));
    assert!(events.0.contains(&Event::PlaySoundFull(Sound::MissionDone)));
    assert_eq!(state.respawn.last_badge.to_bits(), 0.0_f64.to_bits());

    let mut game = level_in_play(0.0, 7.0);
    let (ran, events) = run_at(&mut game, 0.0, 1234.0);
    assert_eq!(ran, Some(true));
    let state = &game.0;
    assert_eq!(state.campaign.cmpg_money.to_bits(), 500.0_f64.to_bits());
    assert_eq!(
        state.badges.badge_stat.get(10).map(|count| count.to_bits()),
        Some(1.0_f64.to_bits())
    );
    assert_eq!(state.badges.badge_reached.get(10), Some(&true));
    assert_eq!(state.respawn.last_badge.to_bits(), 1234.0_f64.to_bits());
    let said = events.0.iter().any(|event| {
        matches!(event, Event::ChatLineText(_, text)
            if text.contains("Achievement unlocked ''Pass a mission without kills''"))
    });
    assert!(said);

    let mut game = level_in_play(4.0, 7.0);
    game.0.level_end_force = LevelEnd::Failed;
    run_at(&mut game, 0.0, 1234.0);
    assert_eq!(game.0.campaign.levels_passed.to_bits(), 3.0_f64.to_bits());
}

/// Case 47: the game is beaten: the credits come, the badges of beating
/// it above Easy and of every level count, and the level is passed with
/// 10000 money.
#[test]
fn the_game_is_beaten() {
    let mut game = level_in_play(4.0, 47.0);
    let (ran, events) = run_at(&mut game, 0.0, 99.0);
    assert_eq!(ran, Some(true));
    let state = &game.0;
    assert_eq!(state.level_end_force, LevelEnd::Credits);
    assert!(state.campaign.game_beaten);
    assert_eq!(state.badges.badge_reached.get(13), Some(&true));
    assert_eq!(state.badges.badge_reached.get(11), Some(&true));
    assert_eq!(state.badges.badge_reached.get(14), Some(&false));
    assert_eq!(state.campaign.levels_passed.to_bits(), 4.0_f64.to_bits());
    assert_eq!(state.campaign.cmpg_money.to_bits(), 10000.0_f64.to_bits());
    assert_eq!(state.campaign.cmpg_this_level.to_bits(), 4.0_f64.to_bits());
    assert_eq!(state.respawn.last_badge.to_bits(), 99.0_f64.to_bits());
    assert!(events.0.contains(&Event::SaveGame));
}

/// Case 41: the voice line plays; on level 41 the line `t_switch2`
/// lights the switch region nearest the local player, and without a
/// switch region it throws into the runner's `catch`.
#[test]
fn a_voice_lights_the_nearest_switch() {
    let mut game = game_with(vec![record(&[(41.0, text("t_switch2"), number(0.0))])]);
    game.0.sound_mix.nonmute = true;
    game.0.campaign.cmpg_this_level = 40.0;
    game.0.playerstotal = 1.0;
    game.1.mens = vec![pb2_game::contact::Player::default()];
    game.1.regions = [500.0, 100.0, -50.0]
        .iter()
        .map(|horizontal| Region {
            position_horizontal: *horizontal,
            use_on: 1.0,
            ..Region::default()
        })
        .collect();
    let (ran, events) = run(&mut game, 0.0);
    assert_eq!(ran, Some(true));
    assert!(
        events
            .0
            .contains(&Event::Trigger(TriggerEvent::Voice("t_switch2".to_owned())))
    );
    assert!(
        events
            .0
            .contains(&Event::Trigger(TriggerEvent::RegionButton(2.0, 3.0)))
    );
    game.1.regions.clear();
    let (_, events) = run(&mut game, 0.0);
    assert!(
        !events
            .0
            .iter()
            .any(|event| matches!(event, Event::Trigger(TriggerEvent::RegionButton(..))))
    );
}

/// A level with region 0 at (0, 0) and region 1 at, both `size` wide and
/// high, and character 0 standing at (50, 60) with its toe atom 0 at (52,
/// 90) and a second atom 1 owned by nobody.
fn regions_with_character(kind: f64, size: (f64, f64)) -> (State, World, Level) {
    let mut game = game_with(vec![record(&[(kind, text("0"), text("1"))])]);
    let (state, world, _) = &mut game;
    state.playerstotal = 1.0;
    state.atotal = 2.0;
    state.mp_myid = 0.0;
    state.game_scale = 1.0;
    for (horizontal, vertical, width, height) in
        [(0.0, 0.0, 100.0, 100.0), (1000.0, 500.0, size.0, size.1)]
    {
        world.regions.push(Region {
            position_horizontal: horizontal,
            position_vertical: vertical,
            width,
            height,
            ..Region::default()
        });
    }
    world.mens.push(pb2_game::contact::Player {
        io: true,
        hea: 100.0,
        idd: 0.0,
        b_toe: Some(0.0),
        position_horizontal: 50.0,
        position_vertical: 60.0,
        tox: 3.0,
        side: 1.0,
        holding_vehicle: -1.0,
        incar: -1.0,
        ..pb2_game::contact::Player::default()
    });
    world.atoms.ax = vec![52.0, 7.0];
    world.atoms.ay = vec![90.0, 8.0];
    world.atoms.lax = vec![52.0, 7.0];
    world.atoms.lay = vec![90.0, 8.0];
    world.atoms.atox = vec![2.0, 1.0];
    world.atoms.aof = vec![0.0, 5.0];
    world.atom_interpolation_samples = vec![Some(Vec::new()), Some(Vec::new())];
    game
}

/// Two numbers: a position, or `tox` and `side`.
type Pair = (f64, f64);

/// Character 0's position, `tox` and `side`, and atom 0's position and
/// horizontal speed; NaN where one is missing.
fn moved_character(world: &World) -> (Pair, Pair, Pair, f64) {
    let atom = |list: &[f64]| list.first().copied().unwrap_or(f64::NAN);
    let place = (atom(&world.atoms.ax), atom(&world.atoms.ay));
    let speed = atom(&world.atoms.atox);
    match world.mens.first() {
        Some(moved) => (
            (moved.position_horizontal, moved.position_vertical),
            (moved.tox, moved.side),
            place,
            speed,
        ),
        None => ((f64::NAN, f64::NAN), (f64::NAN, f64::NAN), place, speed),
    }
}

/// Case 30: the character inside region A moves its toe to the center of
/// region B, its atom with it, the view follows the local player, and the
/// targets become numbers. With regions of the same size it keeps its
/// place in them.
#[test]
fn characters_move_to_another_region() {
    let mut game = regions_with_character(30.0, (200.0, 100.0));
    let (ran, events) = run(&mut game, 0.0);
    assert_eq!(ran, Some(true));
    let (state, world, level) = &game;
    assert_eq!(
        moved_character(world),
        ((1098.0, 520.0), (3.0, 1.0), (1100.0, 550.0), 2.0)
    );
    assert_eq!(world.atoms.ax.get(1..), Some([7.0].as_slice()));
    assert_eq!(world.atom_interpolation_samples.first(), Some(&None));
    assert_eq!(
        (state.game_horizontal, state.game_vertical),
        (-1048.0, -460.0)
    );
    assert!(events.0.contains(&Event::ClearViewInterpolation));
    assert_eq!((state.action_loop_index, state.i4), (1.0, 2.0));
    let targets = level.triggers.first().map(|record| {
        (
            record.actions_target_a.first().cloned(),
            record.actions_target_b.first().cloned(),
        )
    });
    assert_eq!(targets, Some((Some(number(0.0)), Some(number(1.0)))));

    let mut game = regions_with_character(30.0, (100.0, 100.0));
    let (ran, _) = run(&mut game, 0.0);
    assert_eq!(ran, Some(true));
    assert_eq!(moved_character(&game.1).0, (1050.0, 560.0));
}

/// Case 31: always to the center of region B, with the character's `tox`,
/// `side` and its atoms' horizontal speed mirrored. A region B that does
/// not exist throws into the runner's `catch`.
#[test]
fn characters_move_mirrored() {
    let mut game = regions_with_character(31.0, (100.0, 100.0));
    let (ran, _) = run(&mut game, 0.0);
    assert_eq!(ran, Some(true));
    assert_eq!(
        moved_character(&game.1),
        ((1048.0, 520.0), (-3.0, -1.0), (1050.0, 550.0), -2.0)
    );
    assert_eq!(game.1.atoms.atox.get(1..), Some([1.0].as_slice()));

    let mut game = regions_with_character(31.0, (100.0, 100.0));
    game.1.regions.pop();
    let (ran, events) = run(&mut game, 0.0);
    assert_eq!(ran, Some(true));
    assert!(events.0.iter().any(|event| matches!(
        event,
        Event::Trigger(TriggerEvent::ActionError(_, _, Site::MirrorCharacters5))
    )));
    assert_eq!(moved_character(&game.1).0, (50.0, 60.0));
}

/// Case 559: the character whose index variable `v` holds moves to the
/// middle of region `Math.floor(1.5)`, its own atoms with it (not atom
/// 1, another owner's), the view with it as the local player; the
/// vehicles of kinds 5 and 6 it drives lose it, one of kind 1 keeps it.
/// In a vehicle it calls `remove_vehicle`, which no script defines, and
/// throws into the runner's `catch` after the move.
#[test]
fn a_character_moves_by_variable() {
    let mut game = regions_with_character(559.0, (100.0, 100.0));
    if let Some(trigger) = game.2.triggers.first_mut() {
        trigger.actions_target_a = vec![text("v")];
        trigger.actions_target_b = vec![number(1.5)];
    }
    game.0.level_variables = pb2_game::level_variables::LevelVariables::loaded(vec![(
        "v".to_owned(),
        pb2_game::level_variables::VariableValue::Number(0.25),
    )]);
    game.0.vehiclestotal = 3.0;
    for kind in [5.0, 6.0, 1.0] {
        game.1.vehicles.push(pb2_game::atom::Vehicle {
            io: true,
            typ: kind,
            master: 0.0,
            ..pb2_game::atom::Vehicle::default()
        });
    }
    let (ran, events) = run(&mut game, 0.0);
    assert_eq!(ran, Some(true));
    assert_eq!(moved_character(&game.1).0, (1048.0, 520.0));
    assert_eq!(game.1.atoms.ax, vec![1050.0, 7.0]);
    assert_eq!(game.0.game_horizontal.to_bits(), (-998.0_f64).to_bits());
    let masters: Vec<f64> = game
        .1
        .vehicles
        .iter()
        .map(|vehicle| vehicle.master)
        .collect();
    assert_eq!(masters, vec![-1.0, -1.0, 0.0]);
    assert!(
        !events
            .0
            .iter()
            .any(|event| matches!(event, Event::Trigger(TriggerEvent::ActionError(..))))
    );

    let mut game = regions_with_character(559.0, (100.0, 100.0));
    if let Some(trigger) = game.2.triggers.first_mut() {
        trigger.actions_target_a = vec![text("v")];
        trigger.actions_target_b = vec![number(1.0)];
    }
    game.0.level_variables = pb2_game::level_variables::LevelVariables::loaded(vec![(
        "v".to_owned(),
        pb2_game::level_variables::VariableValue::Number(0.0),
    )]);
    if let Some(character) = game.1.mens.first_mut() {
        character.incar = 2.0;
    }
    let (ran, events) = run(&mut game, 0.0);
    assert_eq!(ran, Some(true));
    assert!(events.0.iter().any(|event| matches!(
        event,
        Event::Trigger(TriggerEvent::ActionError(_, _, Site::MoveAliveByVariable6))
    )));
    assert_eq!(moved_character(&game.1).0, (1048.0, 520.0));
}

/// Case 558, where no capture reaches: under light physics the atoms'
/// last places `lax` and `lay` move with them and their horizontal speed
/// changes sign; the vehicles of kinds 5 and 6 the character drives lose
/// it, one of kind 1 keeps it; in a vehicle it calls `remove_vehicle`,
/// which no script defines, and throws into the runner's `catch` after
/// the move. The test maps have no vehicles and play without light
/// physics.
#[test]
fn a_character_moves_shown_by_variable_in_light_physics() {
    let mut game = regions_with_character(558.0, (100.0, 100.0));
    if let Some(trigger) = game.2.triggers.first_mut() {
        trigger.actions_target_a = vec![text("v")];
        trigger.actions_target_b = vec![number(1.5)];
    }
    game.0.level_variables = pb2_game::level_variables::LevelVariables::loaded(vec![(
        "v".to_owned(),
        pb2_game::level_variables::VariableValue::Number(0.25),
    )]);
    game.0.lite_phys = true;
    game.0.vehiclestotal = 3.0;
    for kind in [5.0, 6.0, 1.0] {
        game.1.vehicles.push(pb2_game::atom::Vehicle {
            io: true,
            typ: kind,
            master: 0.0,
            ..pb2_game::atom::Vehicle::default()
        });
    }
    if let Some(character) = game.1.mens.first_mut() {
        character.incar = 2.0;
    }
    let (ran, events) = run(&mut game, 0.0);
    assert_eq!(ran, Some(true));
    assert_eq!(moved_character(&game.1).0, (1048.0, 520.0));
    assert_eq!(game.1.atoms.ax, vec![1050.0, 7.0]);
    assert_eq!(game.1.atoms.lax, vec![1050.0, 7.0]);
    assert_eq!(game.1.atoms.lay, vec![550.0, 8.0]);
    assert_eq!(game.1.atoms.atox, vec![-2.0, 1.0]);
    let masters: Vec<f64> = game
        .1
        .vehicles
        .iter()
        .map(|vehicle| vehicle.master)
        .collect();
    assert_eq!(masters, vec![-1.0, -1.0, 0.0]);
    assert!(events.0.iter().any(|event| matches!(
        event,
        Event::Trigger(TriggerEvent::ActionError(_, _, Site::MoveAliveShown8))
    )));
}

/// Case 316 with a killer, which no capture reaches (a trigger a death
/// starts): variable `k` becomes 1 where the killer is dying, 0 where
/// not; a killer that does not exist throws into the runner's `catch`.
#[test]
fn the_killers_dying_is_read() {
    for (dying, expected) in [(true, 1.0), (false, 0.0)] {
        let mut game = game_with(vec![record(&[(316.0, text("k"), number(0.0))])]);
        game.0.trigger_player_killer = 0.0;
        game.1.mens.push(pb2_game::contact::Player {
            dying,
            ..pb2_game::contact::Player::default()
        });
        let (ran, _) = run(&mut game, 0.0);
        assert_eq!(ran, Some(true));
        assert_eq!(
            pb2_game::level_variables::read_variable(&game.0.level_variables, "k"),
            Some(pb2_game::level_variables::VariableValue::Number(expected))
        );
    }
    let mut game = game_with(vec![record(&[(316.0, text("k"), number(0.0))])]);
    game.0.trigger_player_killer = 3.0;
    let (ran, events) = run(&mut game, 0.0);
    assert_eq!(ran, Some(true));
    assert!(events.0.iter().any(|event| matches!(
        event,
        Event::Trigger(TriggerEvent::ActionError(_, _, Site::ReadKillerDying))
    )));
}

/// Cases 309 to 311 end the level: the death screen shows at full
/// opacity, `level_end_force` becomes `"exit"` and a match is left. 309
/// does it for anyone; 310 only where the local player started the
/// trigger, 311 only where it is the trigger's killer. No capture holds
/// them: the main loop ends the level on the same tick, and the sampler
/// reads the next tick's state on the `gaming` label (the darkness map
/// replays 308 and the other branch of 310 and 311).
#[test]
fn leaving_cases_end_the_level_for_whom_they_name() {
    for (kind, initiator, killer, is_left) in [
        (309.0, -1.0, -1.0, true),
        (310.0, 0.0, -1.0, true),
        (310.0, 1.0, 0.0, false),
        (311.0, -1.0, 0.0, true),
        (311.0, 0.0, 1.0, false),
    ] {
        let mut game = game_with(vec![record(&[(kind, number(0.0), number(0.0))])]);
        game.0.level_end_force = LevelEnd::Continue;
        game.0.mp_mode = true;
        game.0.trigger_player_initiator = initiator;
        game.0.trigger_player_killer = killer;
        let (ran, events) = run(&mut game, 0.0);
        assert_eq!(ran, Some(true));
        let disconnects = events
            .0
            .iter()
            .filter(|event| matches!(event, Event::Trigger(TriggerEvent::Disconnect)))
            .count();
        if is_left {
            assert!(game.0.darkness_visible, "{kind}");
            assert_eq!(game.0.darkness_alpha.to_bits(), 1.0_f64.to_bits());
            assert_eq!(game.0.level_end_force, LevelEnd::Exit);
            assert!(!game.0.mp_mode);
            assert_eq!(disconnects, 1);
        } else {
            assert_eq!(game.0.level_end_force, LevelEnd::Continue, "{kind}");
            assert!(game.0.mp_mode);
            assert_eq!(disconnects, 0);
        }
    }
}

/// A light map with its base, bitmap, `shadowbmp` and one lamp's sprite,
/// redrawn while updates are fast.
fn lit_game(kind: f64) -> (State, World, Level) {
    let mut game = game_with(vec![record(&[(kind, number(0.0), number(0.0))])]);
    game.0.hq = true;
    game.0.optimalupd = true;
    game.0.lampstotal = 1.0;
    game.0.lamps_x = vec![0.0];
    game.0.lamps_y = vec![0.0];
    game.0.lamps_power2 = vec![1.0].into();
    game.0.light_map.light_base = true;
    game.0.light_map.light_bitmap = true;
    game.0.light_map.shadow_bitmap = Some(pb2_game::map_load::lighting::ShadowBitmap {
        smoothing: true,
        shown: true,
        visible: true,
        position_horizontal: 0.0,
        position_vertical: 0.0,
        scale_x: 1.0,
        scale_y: 1.0,
        updated: false,
    });
    game.0.light_map.lamps_sprites = vec![Some(pb2_game::map_load::lighting::LampSprite {
        center: (0.0, 0.0),
        radius: 1.0,
        ratios: Vec::new(),
        alphas: Vec::new(),
        outline: Vec::new(),
    })];
    game
}

/// Cases 54 and 55 redraw the light map with the loader's update: with
/// light physics on, a lamp switched off gives the update up, which
/// disposes of `light_base` and drops the sprites; a later redraw (with
/// updates fast again) clones the disposed base and throws into the
/// runner's `catch`. No capture reaches it: light physics is a setting
/// the sampler turns on only before the level loads, where the loader's
/// update gives up first (`target/load-map-lite`, `replay_load_map`) and
/// later redraws are off.
#[test]
fn a_lamp_switch_gives_the_light_map_up_and_then_throws() {
    let mut game = lit_game(55.0);
    game.0.lite_phys = true;
    let (ran, _) = run(&mut game, 0.0);
    assert_eq!(ran, Some(true));
    assert!(!game.0.optimalupd);
    assert!(!game.0.light_map.light_base);
    assert!(game.0.light_map.lamps_sprites.is_empty());
    assert_eq!(game.0.lamps_power2, vec![0.0].into());
    game.0.lite_phys = false;
    game.0.optimalupd = true;
    game.1.triggers = vec![Some(Trigger {
        enabledd: true,
        maxcalls: -1.0,
        region_call_flag: None,
    })];
    game.2.triggers = vec![record(&[(54.0, number(0.0), number(0.0))])];
    let (ran, events) = run(&mut game, 0.0);
    assert_eq!(ran, Some(true));
    assert!(events.0.iter().any(|event| matches!(
        event,
        Event::Trigger(TriggerEvent::ActionError(_, _, Site::SwitchLamp1))
    )));
    assert_eq!(game.0.lamps_power2, vec![1.0].into());
    assert!(game.0.exception.is_none());
}

/// A lamp of a negative power has a sprite of a negative radius:
/// `createRadialGradient` refuses it (`IndexSizeError` in the pinned
/// Chrome, and `TypeError` for a `NaN` or infinite center or radius), so
/// the redraw of case 54 throws into the runner's `catch` before the lamp
/// is drawn; a sprite whose
/// outline is a point at the origin draws nothing and does not throw.
#[test]
fn a_lamp_of_a_negative_radius_throws_when_it_is_drawn() {
    let mut game = lit_game(54.0);
    game.0.lamps_power2 = vec![0.0].into();
    if let Some(Some(sprite)) = game.0.light_map.lamps_sprites.first_mut() {
        sprite.radius = -2800.0;
        sprite.outline = vec![(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)];
    }
    let (ran, events) = run(&mut game, 0.0);
    assert_eq!(ran, Some(true));
    assert!(events.0.iter().any(|event| matches!(
        event,
        Event::Trigger(TriggerEvent::ActionError(_, _, Site::SwitchLamp1))
    )));
    assert!(!events.0.iter().any(|event| {
        match event {
            Event::LoadMap(made) => made
                .iter()
                .any(|found| matches!(found, MapEvent::Light(LightEvent::LampDrawn(..)))),
            _ => false,
        }
    }));
    let mut game = lit_game(54.0);
    game.0.lamps_power2 = vec![0.0].into();
    if let Some(Some(sprite)) = game.0.light_map.lamps_sprites.first_mut() {
        sprite.radius = f64::NAN;
    }
    let (ran, events) = run(&mut game, 0.0);
    assert_eq!(ran, Some(true));
    assert!(
        !events
            .0
            .iter()
            .any(|event| matches!(event, Event::Trigger(TriggerEvent::ActionError(..))))
    );
}

/// Case 307 ends the level with a restart: the death screen shows at
/// full opacity and `level_end_force` becomes `"restart"`. No capture
/// holds it: the main loop restarts the level on the same tick, which the
/// sampler cannot follow (the switches map replays the other flags).
#[test]
fn case_307_restarts_the_level() {
    let mut game = game_with(vec![record(&[(307.0, number(0.0), number(0.0))])]);
    game.0.level_end_force = LevelEnd::Continue;
    let (ran, _) = run(&mut game, 0.0);
    assert_eq!(ran, Some(true));
    assert!(game.0.darkness_visible);
    assert_eq!(game.0.darkness_alpha.to_bits(), 1.0_f64.to_bits());
    assert_eq!(game.0.level_end_force, LevelEnd::Restart);
}

/// Cases 275 and 276 skip the rest of the trigger while fewer custom
/// images finished loading (275) or are ready to draw (276) than were
/// requested: the next action, switching timer 0 off, does not run. No
/// capture requests custom images (the switches map runs them with none).
#[test]
fn custom_images_still_loading_skip_the_rest() {
    for (kind, finished, ready, is_skipped) in [
        (275.0, 1.0, 5.0, true),
        (275.0, 2.0, 0.0, false),
        (276.0, 5.0, 1.0, true),
        (276.0, 0.0, 2.0, false),
    ] {
        let mut game = game_with(vec![record(&[
            (kind, number(0.0), number(0.0)),
            (26.0, number(0.0), number(-1.0)),
        ])]);
        game.2.custom_images_requested = 2.0;
        game.0.main_timeline.level_start.images_finished_loading = finished;
        game.0.main_timeline.level_start.images_ready_to_render = ready;
        if let Some(Some(timer)) = game.1.timers.first_mut() {
            timer.enabledd = true;
        }
        let (ran, _) = run(&mut game, 0.0);
        assert_eq!(ran, Some(true));
        let enabled = game
            .1
            .timers
            .first()
            .cloned()
            .flatten()
            .map(|timer| timer.enabledd);
        assert_eq!(enabled, Some(is_skipped), "{kind} {finished} {ready}");
    }
}
