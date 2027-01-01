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

/// Press a key with Ctrl held.
fn press_ctrl(game: &mut (State, World, Level), code: u32, key: &str) -> Option<Events> {
    let (state, world, level) = game;
    let mut events = Events::default();
    let press = KeyPress {
        code,
        key: Some(key.to_owned()),
        ctrl: true,
    };
    key_down(state, world, level, &mut events, &press, &mut || 0.0)?;
    Some(events)
}

/// Ctrl+C and Ctrl+X write the line, Ctrl+V reads; each `then` runs when
/// the page settles the call: a cut empties the line, a paste adds the
/// text, a refused call does nothing.
#[test]
fn the_clipboard_keys_settle_later() {
    use pb2_game::chat_input::{
        ClipboardCall, ClipboardResult, clipboard_settled, take_clipboard_calls,
    };
    let mut game = level();
    press(&mut game, ENTER, "Enter").expect("enter");
    press(&mut game, 65, "a").expect("a");
    press_ctrl(&mut game, 67, "c").expect("copy");
    press_ctrl(&mut game, 86, "v").expect("paste");
    let calls = take_clipboard_calls(&mut game.0);
    assert_eq!(
        calls,
        vec![ClipboardCall::Copy("a".to_owned()), ClipboardCall::Paste]
    );
    let line =
        |game: &(State, World, Level)| game.0.main_timeline.level_start.gamechat_input_text.clone();
    assert_eq!(
        line(&game),
        "a",
        "nothing changes before the promise settles"
    );
    let mut events = Events::default();
    for call in &calls {
        clipboard_settled(
            &mut game.0,
            &mut events,
            call,
            ClipboardResult::Done("a".to_owned()),
        );
    }
    assert_eq!(line(&game), "aa");
    press_ctrl(&mut game, 88, "x").expect("cut");
    let cut = take_clipboard_calls(&mut game.0);
    assert_eq!(cut, vec![ClipboardCall::Cut("aa".to_owned())]);
    let first = cut.first().expect("a cut");
    clipboard_settled(&mut game.0, &mut events, first, ClipboardResult::Refused);
    assert_eq!(line(&game), "aa");
    clipboard_settled(
        &mut game.0,
        &mut events,
        first,
        ClipboardResult::Done(String::new()),
    );
    assert_eq!(line(&game), "");
}

#[test]
fn team_label_and_empty_send_follow_the_two_key_presses() {
    use pb2_game::chat_input::T_KEY;
    let mut game = level();
    game.0.mp_mode = true;
    press(&mut game, T_KEY, "t").expect("team chat");
    assert!(game.0.main_timeline.level_start.mp_chat_input);
    assert_eq!(game.0.chat_input.label_text, "Team:");
    assert_eq!(game.0.chat_input.label_color, "#FEFE67");
    assert_eq!(
        game.0.chat_input.label_horizontal.to_bits(),
        5.0_f64.to_bits()
    );
    press(&mut game, ENTER, "Enter").expect("empty chat");
    assert!(game.0.ok);
    assert!(!game.0.main_timeline.level_start.mp_chat_input);
    assert!(!game.0.chat_input.box_shown);
    assert_eq!(game.0.chat_input.label_text, "Team:");
    assert!(game.0.multiplayer.message_log.is_empty());
    press(&mut game, ENTER, "Enter").expect("everyone");
    assert_eq!(game.0.chat_input.label_text, "Say:");
    assert_eq!(game.0.chat_input.label_color, "#ffffff");
    assert_eq!(
        game.0.chat_input.label_horizontal.to_bits(),
        7.0_f64.to_bits()
    );
}

#[test]
fn the_ranked_kill_command_waits_and_never_sends_a_chat_message() {
    use pb2_game::map_load::first_pass::skin_properties::SkinValue;
    use pb2_game::multiplayer::MatchDetails;
    use pb2_game::respawn::TimeoutCall;
    let mut game = level();
    game.0.mp_mode = true;
    let mut details = MatchDetails::default();
    details.set("approved", SkinValue::Number(1.0));
    details.set("ranked", SkinValue::Boolean(true));
    game.0.multiplayer.match_details = Some(details);
    pb2_game::chat_input::open_chat(&mut game.0, &mut Events::default(), "-kill", false);
    press(&mut game, ENTER, "Enter").expect("kill command");
    assert!(!game.0.ok);
    assert!(game.0.multiplayer.message_log.is_empty());
    let timer = game.0.respawn.timeouts.first().expect("ranked delay");
    assert_eq!(timer.call, TimeoutCall::RankedKill);
    assert_eq!(timer.time.to_bits(), 2000.0_f64.to_bits());
    assert_eq!(
        game.1.mens.first().expect("player").hea.to_bits(),
        100.0_f64.to_bits()
    );
}
