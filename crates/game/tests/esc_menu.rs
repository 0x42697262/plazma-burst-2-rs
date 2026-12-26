//! Escape in a level and the in-level menu (`pb2_game::esc_menu`) on
//! levels built by hand.
#![cfg(feature = "physics")]
#![expect(
    clippy::float_cmp,
    clippy::indexing_slicing,
    clippy::expect_used,
    reason = "Hand-built characters read by place; the handler's exact values compared"
)]

use pb2_game::atom::World;
use pb2_game::contact::{Event, Events, Player, State};
use pb2_game::esc_menu::{SettingsKind, create_menu_panel, variables_loop};
use pb2_game::key_handlers::key_down;
use pb2_game::main_timeline::FrameLabel;
use pb2_game::main_timeline::events::ScreenEvent;
use pb2_game::map_load::level::Level;
use pb2_game::respawn::TimeoutCall;

/// Escape's key code.
const ESCAPE: u32 = 27;

/// The clock every test reads.
const NOW: f64 = 5000.0;

/// A single-player level with its HUD made and the menu hidden, as a
/// level start leaves it.
fn level() -> (State, World, Level) {
    let mut state = State {
        main_timeline_frame: FrameLabel::Gaming.frame(),
        system_non_stop: true,
        last_key_code: -1.0,
        gspeed: 1.0,
        playerstotal: 1.0,
        ..State::default()
    };
    state.main_timeline.mp_logs_shown = Some(false);
    create_menu_panel(&mut state);
    state.frame_close.menu_shown = false;
    state.esc_menu.pause_panel_shown = false;
    state.crosshair.alpha = 0.5;
    let world = World {
        mens: vec![Player {
            io: true,
            hea: 100.0,
            isplayer: true,
            curwea: -1.0,
            ..Player::default()
        }],
        ..World::default()
    };
    (state, world, Level::default())
}

/// Press Escape; the events it made.
fn escape(game: &mut (State, World, Level)) -> Events {
    let (state, world, level) = game;
    let mut events = Events::default();
    key_down(
        state,
        world,
        level,
        &mut events,
        &pb2_game::chat_input::KeyPress::code(ESCAPE),
        &mut || NOW,
    )
    .expect("escape");
    events
}

#[test]
fn escape_opens_the_menu_and_pauses_then_closes_it_and_resumes() {
    let mut game = level();
    game.0.main_timeline.level_start.stoped_by_focus = true;
    let events = escape(&mut game);
    let state = &game.0;
    assert!(state.frame_close.menu_shown);
    assert!(!state.system_non_stop);
    assert!(state.esc_menu.pause_panel_shown);
    assert!(!state.main_timeline.level_start.stoped_by_focus);
    assert_eq!(state.crosshair.alpha, 1.0);
    assert_eq!(state.crosshair.sprite.alpha, 1.0);
    assert!(state.main_timeline.momove);
    assert!(state.respawn.menu_timeouts.is_empty());
    assert!(
        events
            .0
            .contains(&Event::Screen(ScreenEvent::PausePanelShown(true)))
    );
    let events = escape(&mut game);
    let state = &game.0;
    assert!(!state.frame_close.menu_shown);
    assert!(state.system_non_stop);
    assert!(!state.esc_menu.pause_panel_shown);
    assert_eq!(state.fps_now, NOW);
    assert_eq!(state.fps_last, NOW);
    assert!(
        events
            .0
            .contains(&Event::Screen(ScreenEvent::PausePanelShown(false)))
    );
    assert!(
        !events
            .0
            .contains(&Event::Screen(ScreenEvent::ExitPointerLock))
    );
}

#[test]
fn a_dead_player_gets_no_pause_panel() {
    let mut game = level();
    game.1.mens[0].dead = true;
    let events = escape(&mut game);
    assert!(game.0.frame_close.menu_shown && !game.0.system_non_stop);
    assert!(!game.0.esc_menu.pause_panel_shown);
    assert!(
        !events
            .0
            .iter()
            .any(|event| matches!(event, Event::Screen(ScreenEvent::PausePanelShown(_))))
    );
}

#[test]
fn escape_hides_hud_root_before_it_closes_the_menu() {
    let mut game = level();
    escape(&mut game);
    game.0.esc_menu.hud_root_shown = true;
    escape(&mut game);
    assert!(!game.0.esc_menu.hud_root_shown);
    assert!(game.0.frame_close.menu_shown && !game.0.system_non_stop);
    escape(&mut game);
    assert!(!game.0.frame_close.menu_shown && game.0.system_non_stop);
}

#[test]
fn escape_closes_the_log_panel_then_the_settings_first() {
    let mut game = level();
    game.0.main_timeline.mp_logs_shown = Some(true);
    let events = escape(&mut game);
    assert_eq!(game.0.main_timeline.mp_logs_shown, Some(false));
    assert!(
        events
            .0
            .contains(&Event::Screen(ScreenEvent::ClearLogPanel))
    );
    assert!(!game.0.frame_close.menu_shown);
    game.0.respawn.settings_shown = true;
    game.0.esc_menu.settings_kind = Some(SettingsKind::Window);
    let events = escape(&mut game);
    assert!(!game.0.respawn.settings_shown);
    assert!(events.0.contains(&Event::SaveGame));
    assert!(game.0.frame_close.menu_shown);
    assert!(game.0.system_non_stop);
}

#[test]
fn escape_without_a_log_panel_stops() {
    let mut game = level();
    game.0.main_timeline.mp_logs_shown = None;
    let (state, world, level) = &mut game;
    let mut events = Events::default();
    assert!(
        key_down(
            state,
            world,
            level,
            &mut events,
            &pb2_game::chat_input::KeyPress::code(ESCAPE),
            &mut || NOW
        )
        .is_none()
    );
}

#[test]
fn the_variables_panel_runs_its_loop_while_the_menu_shows() {
    let mut game = level();
    game.0.def_login = "Tester".to_owned();
    game.0.map_id = "tester-arena".to_owned();
    create_menu_panel(&mut game.0);
    game.0.frame_close.menu_shown = false;
    assert!(game.0.esc_menu.has_variables_panel);
    escape(&mut game);
    let panel = game.0.esc_menu.panel;
    let entry = game.0.respawn.menu_timeouts[0];
    assert_eq!(entry.call, TimeoutCall::MenuVariables(panel));
    assert_eq!(entry.time, NOW + 16.0);
    let mut events = Events::default();
    variables_loop(&mut game.0, &mut events, panel, &mut || NOW);
    assert!(
        events
            .0
            .contains(&Event::Screen(ScreenEvent::MenuVariablesText))
    );
    assert_eq!(game.0.respawn.menu_timeouts.len(), 2);
    game.0.frame_close.menu_shown = false;
    variables_loop(&mut game.0, &mut Events::default(), panel, &mut || NOW);
    assert!(!game.0.esc_menu.variables_loop_running);
    assert_eq!(game.0.respawn.menu_timeouts.len(), 2);
}

#[test]
fn another_players_map_has_no_variables_panel() {
    let mut state = State {
        def_login: "Tester".to_owned(),
        map_id: "someone-arena".to_owned(),
        ..State::default()
    };
    create_menu_panel(&mut state);
    assert!(!state.esc_menu.has_variables_panel);
    state.def_login = "Eric Gurt".to_owned();
    create_menu_panel(&mut state);
    assert!(state.esc_menu.has_variables_panel);
}
