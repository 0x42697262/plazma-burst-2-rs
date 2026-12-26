//! The chat input of a level (`pb2_game::chat_input`) on levels built by
//! hand.
#![cfg(feature = "physics")]
#![expect(clippy::expect_used, reason = "Hand-built levels")]

use pb2_game::atom::World;
use pb2_game::chat_input::KeyPress;
use pb2_game::contact::{Events, Player, State};
use pb2_game::key_handlers::key_down;
use pb2_game::main_timeline::FrameLabel;
use pb2_game::map_load::level::Level;

/// Enter's key code.
const ENTER: u32 = 13;

/// Backspace's key code.
const BACKSPACE: u32 = 8;

/// A single-player level of a forced custom map.
fn level() -> (State, World, Level) {
    let mut state = State {
        main_timeline_frame: FrameLabel::Gaming.frame(),
        system_non_stop: true,
        last_key_code: -1.0,
        force_custom_map: true,
        playerstotal: 1.0,
        ..State::default()
    };
    state.main_timeline.mp_logs_shown = Some(false);
    let world = World {
        mens: vec![Player {
            io: true,
            hea: 100.0,
            curwea: -1.0,
            ..Player::default()
        }],
        ..World::default()
    };
    let mut level = Level {
        user_says_trigger: -1.0,
        ..Level::default()
    };
    level
        .characters
        .push(pb2_game::map_load::character::CharacterRecord::default());
    (state, world, level)
}

/// Press a key with its text.
fn press(game: &mut (State, World, Level), code: u32, key: &str) -> Option<Events> {
    let (state, world, level) = game;
    let mut events = Events::default();
    let press = KeyPress {
        code,
        key: Some(key.to_owned()),
        ctrl: false,
    };
    key_down(state, world, level, &mut events, &press, &mut || 0.0)?;
    Some(events)
}

#[test]
fn enter_opens_the_chat_on_a_custom_map_and_keys_type_into_it() {
    let mut game = level();
    press(&mut game, ENTER, "Enter").expect("enter");
    assert!(game.0.main_timeline.level_start.mp_chat_input);
    assert!(game.0.chat_input.box_shown);
    press(&mut game, 72, "h").expect("h");
    press(&mut game, 73, "i").expect("i");
    press(&mut game, 16, "Shift").expect("shift");
    assert_eq!(game.0.main_timeline.level_start.gamechat_input_text, "hi");
    assert!(
        !game.0.key_left && !game.0.key_shift,
        "the keys of play wait"
    );
    press(&mut game, BACKSPACE, "Backspace").expect("backspace");
    assert_eq!(game.0.main_timeline.level_start.gamechat_input_text, "h");
}

#[test]
fn enter_without_the_campaign_passed_is_denied_and_sets_no_grenade_key() {
    let mut game = level();
    game.0.force_custom_map = false;
    press(&mut game, ENTER, "Enter").expect("enter");
    assert!(!game.0.main_timeline.level_start.mp_chat_input);
    assert!(!game.0.key_grenade);
}

#[test]
fn a_character_outside_the_list_throws() {
    let mut game = level();
    press(&mut game, ENTER, "Enter").expect("enter");
    assert!(press(&mut game, 0, "é").is_none());
    assert!(game.0.exception.is_some());
}

#[test]
fn render_0_hides_the_game() {
    let mut game = level();
    game.0.main_timeline.game_visible = true;
    press(&mut game, ENTER, "Enter").expect("enter");
    for (code, key) in [
        (82, "r"),
        (69, "e"),
        (78, "n"),
        (68, "d"),
        (69, "e"),
        (82, "r"),
        (32, " "),
        (48, "0"),
    ] {
        press(&mut game, code, key).expect("type");
    }
    press(&mut game, ENTER, "Enter").expect("send");
    assert!(!game.0.main_timeline.game_visible);
    assert!(!game.0.main_timeline.level_start.mp_chat_input);
}
