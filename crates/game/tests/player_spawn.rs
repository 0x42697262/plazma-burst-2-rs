//! `spawn_player_immediately` on worlds built by hand. The samplers
//! record no call of it (no scene spawns a character late or mends a
//! broken limb), so these pin its writes and the order of its display
//! steps, and where a part model's frame change throws
//! (`pb2_game::part_clip`).
#![cfg(feature = "physics")]
#![expect(
    clippy::indexing_slicing,
    clippy::float_cmp,
    reason = "Hand-built worlds of fixed size, compared exactly as the original computes"
)]

use pb2_game::atom::World;
use pb2_game::contact::{Event, Events, Player, SkinPartColors, SpawnStep, State};
use pb2_game::map_load::character::{CharacterValue, PartModels};
use pb2_game::part_clip::PartSlot;
use pb2_game::script_value::ScriptValue;
use pb2_game::site::Site;
use pb2_game::spawn::{NameColor, spawn_player_immediately};
use pb2_game::thrown::Exception;

/// The part clips in the order a spawn shows their models, none broken.
const PART_SLOTS: [PartSlot; 13] = [
    PartSlot::Leg1Upper,
    PartSlot::Leg1Middle,
    PartSlot::Leg1Lower,
    PartSlot::Leg2Upper,
    PartSlot::Leg2Middle,
    PartSlot::Leg2Lower,
    PartSlot::Arm1Upper,
    PartSlot::Arm1Lower,
    PartSlot::Arm2Upper,
    PartSlot::Arm2Lower,
    PartSlot::Toe,
    PartSlot::Body,
    PartSlot::Head,
];

/// The frame changes a spawn of `character` shows on its part clips, each
/// at its frame of `frames`, in [`PART_SLOTS`]' order.
fn part_frames(character: f64, frames: [f64; 13]) -> Vec<Event> {
    PART_SLOTS
        .iter()
        .zip(frames)
        .map(|(slot, frame)| Event::PartFrame(character, *slot, frame))
        .collect()
}

/// A character with every part model 1, as the loader gives every
/// character a number.
fn character(idd: f64, team: f64) -> Player {
    Player {
        io: true,
        isplayer: true,
        hea: 100.0,
        curwea: -1.0,
        idd,
        team,
        notspawned: true,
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
        models: PartModels::all(&CharacterValue::number(1.0)),
        ..Player::default()
    }
}

/// The first hero (`char` 1) on the local player's team in single
/// player: marked spawned, the first skin in `i3`, the clip frames, the
/// shown health bar, then the gun and psi redraw of `changed_gun` and
/// `redraw_psi`.
#[test]
fn a_hero_of_the_local_team_spawns_with_its_skin() {
    let mut state = State {
        plazma_game: true,
        i3: 7.0,
        ..State::default()
    };
    let mut hero = character(1.0, 0.0);
    hero.char = 1.0;
    let mut world = World {
        mens: vec![character(0.0, 0.0), hero],
        ..World::default()
    };
    let mut events = Events::default();
    assert_eq!(
        spawn_player_immediately(&mut state, &mut world, &mut events, 1.0),
        Some(())
    );
    assert!(!world.mens[1].notspawned);
    assert_eq!(state.i3, 0.0);
    assert_eq!(world.mens[1].wep_pause, 1.0);
    assert!(world.mens[1].arm1_psi_visible);
    assert_eq!(
        format!("{:?}", events.0),
        format!(
            "{:?}",
            [
                Event::SpawnDisplay(1.0, SpawnStep::Frames),
                Event::SpawnDisplay(1.0, SpawnStep::InfoText),
                Event::UpdateTeamColor(1.0, NameColor::Friendly),
                Event::SpawnDisplay(1.0, SpawnStep::Nick),
                Event::ShowGui(1.0),
                Event::SpawnDisplay(
                    1.0,
                    SpawnStep::Skin(
                        0.0,
                        SkinPartColors {
                            head: ScriptValue::Undefined,
                            body: ScriptValue::Undefined,
                            arms: ScriptValue::Undefined,
                            legs: ScriptValue::Undefined,
                        },
                    ),
                ),
                Event::SpawnDisplay(1.0, SpawnStep::Models),
            ]
            .into_iter()
            .chain(part_frames(1.0, [1.0; 13]))
            .chain([
                Event::RedrawClipScales(1.0, f64::NAN, f64::NAN),
                Event::RedrawClipScales(1.0, f64::NAN, f64::NAN)
            ])
            .collect::<Vec<_>>()
        )
    );
}

/// An enemy that is already spawned and dead in single player: no clip
/// frames, a hidden health bar, `i3` back to -1 without a skin.
#[test]
fn a_spawned_enemy_hides_its_bar_and_has_no_skin() {
    let mut state = State {
        plazma_game: true,
        ..State::default()
    };
    let mut enemy = character(1.0, 1.0);
    enemy.notspawned = false;
    enemy.hea = -5.0;
    let mut world = World {
        mens: vec![character(0.0, 0.0), enemy],
        ..World::default()
    };
    let mut events = Events::default();
    assert_eq!(
        spawn_player_immediately(&mut state, &mut world, &mut events, 1.0),
        Some(())
    );
    assert_eq!(state.i3, -1.0);
    assert!(!world.mens[1].arm1_psi_visible);
    assert_eq!(
        format!("{:?}", events.0),
        format!(
            "{:?}",
            [
                Event::SpawnDisplay(1.0, SpawnStep::InfoText),
                Event::UpdateTeamColor(1.0, NameColor::Enemy),
                Event::SpawnDisplay(1.0, SpawnStep::Nick),
                Event::GuiVisible(1.0, false),
                Event::SpawnDisplay(1.0, SpawnStep::Models),
            ]
            .into_iter()
            .chain(part_frames(1.0, [1.0; 13]))
            .chain([
                Event::RedrawClipScales(1.0, f64::NAN, f64::NAN),
                Event::RedrawClipScales(1.0, f64::NAN, f64::NAN)
            ])
            .collect::<Vec<_>>()
        )
    );
}

/// The local player in multiplayer: the disabled info check logs, the bar
/// shows, `i3` is untouched and `changed_gun` asks for the weapon bar.
#[test]
fn the_local_player_in_multiplayer_logs_the_disabled_check() {
    let mut state = State {
        mp_mode: true,
        i3: 7.0,
        ..State::default()
    };
    let mut world = World {
        mens: vec![character(0.0, 0.0)],
        ..World::default()
    };
    let mut events = Events::default();
    assert_eq!(
        spawn_player_immediately(&mut state, &mut world, &mut events, 0.0),
        Some(())
    );
    assert_eq!(state.i3, 7.0);
    assert_eq!(
        format!("{:?}", events.0),
        format!(
            "{:?}",
            [
                Event::SpawnDisplay(0.0, SpawnStep::Frames),
                Event::SpawnDisplay(0.0, SpawnStep::InfoText),
                Event::DebugTrace("CheckIfPlayerInfoUpdateNeeded has been disabled"),
                Event::UpdateTeamColor(0.0, NameColor::Player),
                Event::SpawnDisplay(0.0, SpawnStep::Nick),
                Event::ShowGui(0.0),
                Event::SpawnDisplay(0.0, SpawnStep::Models),
            ]
            .into_iter()
            .chain(part_frames(0.0, [1.0; 13]))
            .chain([
                Event::UpdateWeps,
                Event::RedrawClipScales(0.0, f64::NAN, f64::NAN),
                Event::RedrawClipScales(0.0, f64::NAN, f64::NAN),
            ])
            .collect::<Vec<_>>()
        )
    );
}

/// A bot in multiplayer hides its bar; a player list entry without a
/// character is left alone.
#[test]
fn bots_hide_their_bar_and_list_entries_stay() {
    let mut state = State {
        mp_mode: true,
        mp_myid: 0.0,
        ..State::default()
    };
    let mut bot = character(1.0, 0.0);
    bot.isplayer = false;
    let mut entry = character(2.0, 0.0);
    entry.list_only = true;
    let mut world = World {
        mens: vec![character(0.0, 0.0), bot, entry],
        ..World::default()
    };
    let mut events = Events::default();
    assert_eq!(
        spawn_player_immediately(&mut state, &mut world, &mut events, 1.0),
        Some(())
    );
    assert!(events.0.contains(&Event::GuiVisible(1.0, false)));
    let mut events = Events::default();
    assert_eq!(
        spawn_player_immediately(&mut state, &mut world, &mut events, 2.0),
        Some(())
    );
    assert!(world.mens[2].notspawned);
    assert!(events.0.is_empty());
}

/// In single player the original reads the local player's team: without
/// that character it throws.
#[test]
fn a_missing_local_player_throws_in_single_player() {
    let mut state = State {
        mp_myid: 3.0,
        ..State::default()
    };
    let mut world = World {
        mens: vec![character(0.0, 0.0)],
        ..World::default()
    };
    let mut events = Events::default();
    assert_eq!(
        spawn_player_immediately(&mut state, &mut world, &mut events, 0.0),
        None
    );
    assert!(!world.mens[0].notspawned);
    assert_eq!(world.mens[0].nick_color, None);
    assert_eq!(
        state.exception,
        Some(Exception {
            site: Site::TextColorThrow
        })
    );
}

/// `update_team_color` through the spawn: a character of the local
/// player's team takes the ally's color, of another team the
/// enemy's, the local player its own; where `mens[mp_myid]` does not
/// exist another character keeps its color.
#[test]
fn the_spawn_sets_the_name_color_by_team() {
    let mut state = State {
        plazma_game: true,
        ..State::default()
    };
    let mut world = World {
        mens: vec![
            character(0.0, 0.0),
            character(1.0, 0.0),
            character(2.0, 4.0),
        ],
        ..World::default()
    };
    for index in [0.0, 1.0, 2.0] {
        let mut events = Events::default();
        assert_eq!(
            spawn_player_immediately(&mut state, &mut world, &mut events, index),
            Some(())
        );
    }
    assert_eq!(world.mens[0].nick_color, Some(NameColor::Player));
    assert_eq!(world.mens[1].nick_color, Some(NameColor::Friendly));
    assert_eq!(world.mens[2].nick_color, Some(NameColor::Enemy));
    state.mp_mode = true;
    state.mp_myid = 7.0;
    world.mens[2].team = 0.0;
    let mut events = Events::default();
    assert_eq!(
        spawn_player_immediately(&mut state, &mut world, &mut events, 2.0),
        Some(())
    );
    assert_eq!(world.mens[2].nick_color, Some(NameColor::Enemy));
    assert!(
        events
            .0
            .contains(&Event::UpdateTeamColor(2.0, NameColor::Enemy))
    );
}

/// Spawn enemy 1 of a single-player world whose enemy has `models` and
/// whose breakable parts are broken as `broken` says (legs, arms, body,
/// head): the result, the exception and the events.
fn spawn_with(
    models: PartModels,
    broken: [bool; 4],
) -> (Option<()>, Option<Exception>, Vec<Event>) {
    let mut state = State {
        plazma_game: true,
        ..State::default()
    };
    let mut enemy = character(1.0, 1.0);
    enemy.notspawned = false;
    enemy.models = models;
    [
        enemy.brk_legs,
        enemy.brk_arms,
        enemy.brk_body,
        enemy.brk_head,
    ] = broken;
    let mut world = World {
        mens: vec![character(0.0, 0.0), enemy],
        ..World::default()
    };
    let mut events = Events::default();
    let result = spawn_player_immediately(&mut state, &mut world, &mut events, 1.0);
    (result, state.exception, events.0)
}

/// The display steps before the part models of [`spawn_with`]'s enemy.
fn steps_to_models() -> Vec<Event> {
    vec![
        Event::SpawnDisplay(1.0, SpawnStep::InfoText),
        Event::UpdateTeamColor(1.0, NameColor::Enemy),
        Event::SpawnDisplay(1.0, SpawnStep::Nick),
        Event::GuiVisible(1.0, false),
        Event::SpawnDisplay(1.0, SpawnStep::Models),
    ]
}

/// A NaN head model: the head goes to frame NaN
/// (`Math.max(1, Math.min(150, NaN))`), whose sheet entry `arr[NaN]`
/// is `undefined`, and the frame logic throws reading its size: no
/// `changed_gun`, no `redraw_psi`.
#[test]
fn a_nan_head_model_throws_in_the_frame_logic() {
    let mut models = PartModels::all(&CharacterValue::number(3.0));
    models.head = CharacterValue::number(f64::NAN);
    let (result, exception, events) = spawn_with(models, [false; 4]);
    assert_eq!(result, None);
    assert_eq!(
        exception,
        Some(Exception {
            site: Site::FrameEntry
        })
    );
    let mut frames = [3.0; 13];
    frames[12] = f64::NAN;
    let expected: Vec<Event> = steps_to_models()
        .into_iter()
        .chain(part_frames(1.0, frames))
        .collect();
    assert_eq!(format!("{events:?}"), format!("{expected:?}"));
}

/// A frame that is not a whole number has no sheet entry either
/// (`arr["1.5"]`) and throws; one beyond the frame count is held at the
/// last (150), and one below 1 at 1, and spawns.
#[test]
fn only_a_whole_frame_has_a_sheet_entry() {
    let mut models = PartModels::all(&CharacterValue::number(1.0));
    models.body = CharacterValue::number(2.5);
    let (result, exception, _) = spawn_with(models, [false; 4]);
    assert_eq!(result, None);
    assert_eq!(exception.map(|thrown| thrown.site), Some(Site::FrameEntry));
    let mut models = PartModels::all(&CharacterValue::number(f64::INFINITY));
    models.toe = CharacterValue::number(-7.5);
    models.arm1_lower = CharacterValue::number(1.0e9 + 0.5);
    let (result, exception, events) = spawn_with(models, [false; 4]);
    assert_eq!(result, Some(()));
    assert_eq!(exception, None);
    assert_eq!(events.len(), steps_to_models().len() + PART_SLOTS.len() + 2);
    let head_frames = pb2_game::sprite_sheet::part_frames("head");
    assert!(events.contains(&Event::PartFrame(1.0, PartSlot::Toe, 1.0)));
    assert!(
        head_frames.is_some_and(|last| events.contains(&Event::PartFrame(
            1.0,
            PartSlot::Head,
            last
        )))
    );
}

/// `undefined`, `null` and a boolean have no `substring` and throw in the
/// replaced `gotoAndStop`; a custom skin's text does not.
#[test]
fn a_model_that_is_no_number_nor_text_throws_at_its_skin_id() {
    for value in [
        ScriptValue::Undefined,
        ScriptValue::Null,
        ScriptValue::Boolean(true),
    ] {
        let mut models = PartModels::all(&CharacterValue::number(1.0));
        models.leg2_upper = CharacterValue::Script(value);
        let (result, exception, _) = spawn_with(models, [false; 4]);
        assert_eq!(result, None, "{value:?}");
        assert_eq!(
            exception.map(|thrown| thrown.site),
            Some(Site::SkinId),
            "{value:?}"
        );
    }
    let models = PartModels::all(&CharacterValue::Text("c12".to_owned()));
    let (result, exception, _) = spawn_with(models, [false; 4]);
    assert_eq!(result, Some(()));
    assert_eq!(exception, None);
}

/// A broken part's clip is not sent to its frame: with broken legs, arms,
/// body and head only the upper limbs take their models, and a NaN in
/// every other part throws nowhere; an upper limb's NaN still throws.
#[test]
fn a_broken_part_keeps_its_frame() {
    let mut models = PartModels::all(&CharacterValue::number(f64::NAN));
    models.leg1_upper = CharacterValue::number(1.0);
    models.leg2_upper = CharacterValue::number(1.0);
    models.arm1_upper = CharacterValue::number(1.0);
    models.arm2_upper = CharacterValue::number(1.0);
    let (result, exception, _) = spawn_with(models.clone(), [true; 4]);
    assert_eq!(result, Some(()));
    assert_eq!(exception, None);
    models.arm2_upper = CharacterValue::number(f64::NAN);
    let (result, exception, _) = spawn_with(models, [true; 4]);
    assert_eq!(result, None);
    assert_eq!(exception.map(|thrown| thrown.site), Some(Site::FrameEntry));
}
