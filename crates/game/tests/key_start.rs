//! The start of the key-down handler (`pb2_game::key_start`) on levels
//! built by hand: no capture presses these keys.
#![cfg(feature = "physics")]
#![expect(
    clippy::float_cmp,
    clippy::indexing_slicing,
    clippy::expect_used,
    reason = "Hand-built characters read by place; the handler's exact values compared"
)]

use pb2_game::atom::World;
use pb2_game::contact::{Event, Events, Player, State};
use pb2_game::key_handlers::key_down;
use pb2_game::key_start::key_down_start;
use pb2_game::main_timeline::{FrameLabel, PageTimeout, PageTimeoutCall};
use pb2_game::map_load::level::Level;
use pb2_game::screenshot::ScreenshotEvent;

/// `performance.now()` reads given to a test.
const STANDING_READS: usize = 64;

/// A character in play of `team` with `health`.
fn character(team: f64, health: f64, is_dying: bool) -> Player {
    Player {
        io: true,
        team,
        hea: health,
        dying: is_dying,
        curwea: -1.0,
        ..Player::default()
    }
}

/// A single-player level whose local player 0 has, after it, an enemy, a
/// dead ally, a dying ally and a living ally.
fn level() -> (State, World, Level) {
    let state = State {
        main_timeline_frame: FrameLabel::Gaming.frame(),
        system_non_stop: true,
        q_key_action: 1.0,
        weapon_slot_order: vec![0.0],
        last_gun_b4_psi: -1.0,
        last_key_code: -1.0,
        gspeed: 1.0,
        playerstotal: 5.0,
        performance_reads: std::iter::repeat_n(0.0, STANDING_READS).collect(),
        ..State::default()
    };
    let mut world = World::default();
    let mut local = character(0.0, 100.0, false);
    local.isplayer = true;
    world.mens = vec![
        local,
        character(1.0, 100.0, false),
        character(0.0, 0.0, false),
        character(0.0, 100.0, true),
        character(0.0, 100.0, false),
    ];
    (state, world, Level::default())
}

/// Press `code`; the events it made.
fn press(game: &mut (State, World, Level), code: u32) -> Option<Events> {
    let (state, world, level) = game;
    let mut events = Events::default();
    key_down(
        state,
        world,
        level,
        &mut events,
        &pb2_game::chat_input::KeyPress::code(code),
        &mut || 0.0,
    )?;
    Some(events)
}

#[test]
fn tab_with_casual_rules_hands_the_control_to_the_next_living_ally() {
    let mut game = level();
    game.0.casual_mode = true;
    let events = press(&mut game, 9).expect("tab");
    assert_eq!(game.0.mp_myid, 4.0);
    assert_eq!(game.0.gspeed, 0.01);
    assert!(!game.0.ok);
    assert_eq!(game.0.loop_index, 0.0);
    assert_eq!(game.0.i4, 5.0);
    assert!(game.1.mens[4].isplayer && !game.1.mens[0].isplayer);
    assert!(events.0.contains(&Event::ShowNewActive));
}

#[test]
fn tab_without_casual_rules_or_with_no_ally_changes_nothing() {
    let mut game = level();
    press(&mut game, 35).expect("end");
    assert_eq!(game.0.mp_myid, 0.0);
    let mut alone = level();
    alone.0.casual_mode = true;
    alone.1.mens[4].hea = 0.0;
    press(&mut alone, 9).expect("tab");
    assert_eq!(alone.0.mp_myid, 0.0);
    assert!(alone.0.ok);
    assert_eq!(alone.0.i4, 0.0);
}

#[test]
fn the_last_key_ctrl_and_alt_are_kept() {
    let mut game = level();
    game.0.main_timeline.sticker_panel = Some(false);
    press(&mut game, 17).expect("ctrl");
    assert!(game.0.frame_close.key_ctrl);
    assert_eq!(game.0.last_key_code, 17.0);
    assert!(game.0.key_pressed_anew);
    game.0.key_pressed_anew = false;
    press(&mut game, 17).expect("ctrl again");
    assert!(!game.0.key_pressed_anew);
    press(&mut game, 18).expect("alt");
    assert_eq!(game.0.main_timeline.sticker_panel, Some(true));
}

/// The screenshot `upload_screenshot` draws at the cursor, if any.
fn drawn_scale(events: &Events) -> Option<f64> {
    events.0.iter().find_map(|event| match event {
        Event::Screenshot(ScreenshotEvent::Draw {
            scale,
            corner: None,
        }) => Some(*scale),
        _ => None,
    })
}

#[test]
fn screenshot_keys_take_a_screenshot_and_f2_only_in_single_player() {
    let mut game = level();
    let events = press(&mut game, 112).expect("f1 while screenshots are not allowed");
    assert_eq!(drawn_scale(&events), None);
    game.0.main_timeline.level_start.allow_screenshoting = true;
    let events = press(&mut game, 112).expect("f1");
    assert_eq!(drawn_scale(&events), Some(0.75));
    assert_eq!(
        game.0.main_timeline.page_timeouts.last(),
        Some(&PageTimeout {
            call: PageTimeoutCall::ScreenshotReady,
            delay: 1000.0,
        })
    );
    let events = press(&mut game, 113).expect("f2 during the wait");
    assert_eq!(drawn_scale(&events), None);
    pb2_game::screenshot::screenshot_ready(&mut game.0);
    let events = press(&mut game, 113).expect("f2");
    assert_eq!(drawn_scale(&events), Some(0.5));
    pb2_game::screenshot::screenshot_ready(&mut game.0);
    game.0.mp_mode = true;
    let (state, world, level) = &mut game;
    let mut events = Events::default();
    key_down_start(state, world, level, &mut events, 113, &mut || 0.0).expect("f2 in a match");
    assert_eq!(drawn_scale(&events), None);
    assert!(game.0.screenshot.ready, "a match ignores F2");
}

#[test]
fn quick_save_keys_set_their_timers_and_a_match_tab_stops() {
    let mut game = level();
    game.0.quick_save_enabled = 2.0;
    assert!(press(&mut game, 116).is_some());
    assert!(press(&mut game, 120).is_some());
    let calls: Vec<_> = game
        .0
        .main_timeline
        .page_timeouts
        .iter()
        .map(|timeout| (timeout.call, timeout.delay))
        .collect();
    assert_eq!(
        calls,
        vec![
            (PageTimeoutCall::QuickSave, 0.0),
            (PageTimeoutCall::QuickLoad, 500.0)
        ]
    );
    game.0.quick_save_enabled = 1.0;
    game.0.main_timeline.page_timeouts.clear();
    assert!(press(&mut game, 116).is_some());
    assert!(game.0.main_timeline.page_timeouts.is_empty());
    game.0.mp_mode = true;
    assert!(press(&mut game, 9).is_none());
}
