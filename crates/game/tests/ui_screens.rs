//! Focused checks of the main menu and settings screen translations.
#![cfg(feature = "physics")]
#![expect(
    clippy::float_cmp,
    reason = "Hand-built states set fields directly and compare the original's exact values"
)]

use pb2_game::atom::World;
use pb2_game::contact::{Event, Events, State};
use pb2_game::esc_menu::SettingsKind;
use pb2_game::main_timeline::achievements_screen::{
    hover_achievements_done, press_achievements_done,
};
use pb2_game::main_timeline::confirm_screen::{
    ConfirmMode, confirm_cancel, confirm_ok, create_alert_screen, create_default_prompt_screen,
    set_confirm_input,
};
use pb2_game::main_timeline::credits_screen::{CREDITS, FINAL_CREDITS};
use pb2_game::main_timeline::custom_map_screen::play_custom_map;
use pb2_game::main_timeline::difficulty_screen::{Difficulty, choose_difficulty};
use pb2_game::main_timeline::events::ScreenEvent;
use pb2_game::main_timeline::menu_screen::{
    create_menu_screen, menu_click, menu_embed_allowed, menu_enter_frame, menu_mouse_down,
    menu_mouse_wheel,
};
use pb2_game::main_timeline::settings_screen::{
    SettingKey, advance_settings_clear_countdown, apply_settings_game_state, create_settings,
    decode_export_text, prepare_settings_export, set_setting, set_setting_slider,
    start_settings_clear_countdown, toggle_setting,
};
use pb2_game::main_timeline::{FrameLabel, PreviousLabel, go_to_and_stop};
use pb2_game::map_load::level::Level;

/// A state whose sound is off, so screen creation does not mix channels.
fn quiet_state() -> State {
    let mut state = State::default();
    state.sound_mix.nonmute = false;
    state
}

/// Build the main menu with one deterministic draw.
fn menu() -> (State, World, Level, Events) {
    let mut state = quiet_state();
    state.main_timeline.load_input.nickname = String::from("A B");
    for _ in 0..31 {
        state.draws.push_back(0.5);
    }
    let mut world = World::default();
    let mut level = Level::default();
    let mut events = Events::default();
    assert_eq!(
        create_menu_screen(&mut state, &mut world, &mut level, &mut events, &mut || 0.0,),
        Some(())
    );
    (state, world, level, events)
}

/// The menu keeps the five visible buttons in their original order.
#[test]
fn menu_creation_preserves_button_order_and_hidden_entries() {
    let (state, _, _, events) = menu();
    assert!(state.main_timeline.menu.shown);
    assert_eq!(state.main_timeline.menu.visible_count, 5.0);
    let visible: Vec<_> = state
        .main_timeline
        .menu
        .buttons
        .iter()
        .filter(|button| button.visible)
        .map(|button| (button.index, button.text.as_str(), button.vertical))
        .collect();
    assert_eq!(
        visible,
        vec![
            (0.0, "CAMPAIGN", 0.0),
            (1.0, "FAQ", 20.0),
            (2.0, "SETTINGS & PERFORMANCE", 40.0),
            (3.0, "MULTIPLAYER", 60.0),
            (5.0, "CREDITS", 80.0),
        ]
    );
    assert_eq!(state.main_timeline.menu.title_text, "Welcome back, A B!");
    assert!(
        state
            .main_timeline
            .menu
            .particles
            .iter()
            .all(|particle| particle.animation_delay == 5.0)
    );
    assert!(state.draws.is_empty());
    assert!(
        events
            .0
            .contains(&Event::Screen(ScreenEvent::CreateMenuScreen))
    );
    assert!(
        events
            .0
            .contains(&Event::Screen(ScreenEvent::MenuWheelListener))
    );
}

/// A click on the FAQ button opens its URL and plays the click sound.
#[test]
fn menu_click_runs_the_button_action_and_sound() {
    let (mut state, mut world, mut level, _) = menu();
    state.main_timeline.menu.pressed = 1.0;
    state.main_timeline.menu.pointer_horizontal = 100.0;
    state.main_timeline.menu.pointer_vertical = 30.0;
    let mut events = Events::default();
    assert_eq!(
        menu_click(&mut state, &mut world, &mut level, &mut events, &mut || 0.0,),
        Some(())
    );
    assert_eq!(
        events.0,
        vec![
            Event::Screen(ScreenEvent::MenuNavigate(
                "https://www.plazmaburst2.com/index.php?s=3"
            )),
            Event::Screen(ScreenEvent::InfoActSound),
        ]
    );
}

/// Pressing a menu button schedules its one-millisecond release.
#[test]
fn menu_mouse_down_schedules_the_release() {
    let (mut state, _, _, _) = menu();
    state.main_timeline.menu.pointer_horizontal = 100.0;
    state.main_timeline.menu.pointer_vertical = 10.0;
    let mut events = Events::default();
    menu_mouse_down(&mut state, &mut events);
    assert_eq!(state.main_timeline.menu.pressed, 0.0);
    assert_eq!(
        state.main_timeline.page_timeouts,
        vec![pb2_game::main_timeline::PageTimeout {
            call: pb2_game::main_timeline::PageTimeoutCall::MenuReleaseButton,
            delay: 1.0,
        }]
    );
    assert_eq!(events.0, vec![Event::Screen(ScreenEvent::InfoDownSound)]);
}

/// Forced ships consume three draws each and start in the same frame.
#[test]
fn menu_frame_starts_every_ship_with_three_draws() {
    let (mut state, _, _, _) = menu();
    state.main_timeline.menu.force_particles = true;
    for _ in 0..90 {
        state.draws.push_back(0.25);
    }
    let mut events = Events::default();
    assert_eq!(
        menu_enter_frame(&mut state, &mut events, 32.0, 0.0),
        Some(())
    );
    assert!(
        state
            .main_timeline
            .menu
            .particles
            .iter()
            .all(|particle| particle.started)
    );
    assert_eq!(
        events
            .0
            .iter()
            .filter(|event| matches!(event, Event::Screen(ScreenEvent::MenuParticle(_))))
            .count(),
        30
    );
}

/// The hue wheel wraps at both ends and clears its readout later.
#[test]
fn menu_wheel_wraps_and_schedules_its_reset() {
    let (mut state, _, _, _) = menu();
    let mut events = Events::default();
    menu_mouse_wheel(&mut state, &mut events, -1000.0);
    assert_eq!(state.main_timeline.menu.hue, 150.0);
    menu_mouse_wheel(&mut state, &mut events, -1000.0);
    assert_eq!(state.main_timeline.menu.hue, -180.0);
    assert_eq!(
        state.main_timeline.cleared_timeouts,
        vec![pb2_game::main_timeline::PageTimeoutCall::MenuHueTextReset]
    );
    assert!(
        events
            .0
            .contains(&Event::Screen(ScreenEvent::MenuHueText(Some(-180.0))))
    );
}

/// The graphics tab is built first and a second settings screen is refused.
#[test]
fn settings_creation_builds_the_graphics_tab_once() {
    let mut state = quiet_state();
    let mut events = Events::default();
    assert_eq!(
        create_settings(&mut state, &mut events, SettingsKind::Screen, None),
        Some(())
    );
    assert!(state.respawn.settings_shown);
    let tab = events.0.iter().find_map(|event| match event {
        Event::Screen(ScreenEvent::SettingsTab(tab)) => Some(tab),
        _ => None,
    });
    assert!(tab.is_some());
    if let Some(tab) = tab {
        assert_eq!(tab.selected, 0.0);
        assert_eq!(tab.sections.len(), 5);
        assert_eq!(tab.controls.len(), 12);
    }
    assert_eq!(
        create_settings(&mut state, &mut events, SettingsKind::Screen, None),
        None
    );
}

/// A choice remembers its last nonzero value and restores it.
#[test]
fn settings_toggle_remembers_the_last_nonzero_value() {
    let mut state = quiet_state();
    let mut world = World::default();
    let mut level = Level::default();
    let mut events = Events::default();
    assert_eq!(
        set_setting(
            &mut state,
            &mut world,
            &mut level,
            &mut events,
            SettingKey::ScreenEffects,
            1.0,
            &mut || 0.0,
        ),
        Some(())
    );
    assert!(state.screen_effects);
    assert_eq!(
        toggle_setting(
            &mut state,
            &mut world,
            &mut level,
            &mut events,
            SettingKey::ScreenEffects,
            &mut || 0.0,
        ),
        Some(())
    );
    assert!(!state.screen_effects);
    assert_eq!(
        toggle_setting(
            &mut state,
            &mut world,
            &mut level,
            &mut events,
            SettingKey::ScreenEffects,
            &mut || 0.0,
        ),
        Some(())
    );
    assert!(state.screen_effects);
}

/// A slider clamps its fraction and rounds to hundredths.
#[test]
fn settings_slider_clamps_and_rounds() {
    let mut state = quiet_state();
    let mut world = World::default();
    let mut level = Level::default();
    let mut events = Events::default();
    assert_eq!(
        set_setting_slider(
            &mut state,
            &mut world,
            &mut level,
            &mut events,
            SettingKey::CursorSensitivity,
            0.456,
            1.0,
            &mut || 0.0,
        ),
        Some(())
    );
    assert_eq!(state.main_timeline.settings.cursor_sensitivity, 0.46);
}

/// Export text round-trips, and the clear-save countdown reaches zero.
#[test]
fn settings_export_round_trips_and_counts_down() {
    let mut state = quiet_state();
    prepare_settings_export(&mut state, "abc");
    assert_eq!(
        decode_export_text(&state.main_timeline.settings.export_text).as_deref(),
        Some("abc")
    );
    state.main_timeline.settings.selected_tab = 4.0;
    state.main_timeline.settings.export_shown = true;
    let mut events = Events::default();
    start_settings_clear_countdown(&mut state, &mut events);
    for _ in 0..5 {
        advance_settings_clear_countdown(&mut state, &mut events);
    }
    assert_eq!(state.main_timeline.settings.clear_countdown, 0.0);
    assert!(
        events
            .0
            .contains(&Event::Screen(ScreenEvent::SettingsClearSaveData))
    );
    assert!(
        events
            .0
            .contains(&Event::Screen(ScreenEvent::SettingsReload))
    );
}

/// Applying an exported state imports it, saves and reports success.
#[test]
fn settings_apply_imports_saves_and_reports_success() {
    let mut state = quiet_state();
    let encoded = pb2_game::main_timeline::settings_screen::encode_export_text("abc");
    assert!(encoded.is_some());
    let Some(encoded) = encoded else {
        return;
    };
    let mut events = Events::default();
    assert_eq!(
        apply_settings_game_state(&mut state, &mut events, &encoded),
        Some(())
    );
    assert!(
        events
            .0
            .contains(&Event::Screen(ScreenEvent::SettingsImportGameState(
                String::from("abc")
            )))
    );
    assert!(events.0.contains(&Event::SaveGame));
    assert_eq!(state.main_timeline.settings.export_status, Some("Success!"));
}

/// The embed redirect test allows the game's own pages and refuses others.
#[test]
fn menu_embed_test_allows_only_the_game_pages() {
    assert!(menu_embed_allowed(
        "normal",
        "https://www.plazmaburst2.com/index.php"
    ));
    assert!(!menu_embed_allowed("normal", "https://example.invalid/"));
}

/// The credits arrays hold every line used by the layout calculation.
#[test]
fn credits_arrays_match_the_layout_counts() {
    assert_eq!(CREDITS.len(), 147);
    assert_eq!(FINAL_CREDITS.len(), 10);
    assert_eq!(
        CREDITS.first(),
        Some(&"Director & Development: | Eric Gurt")
    );
    assert_eq!(
        FINAL_CREDITS.get(9),
        Some(&"https://www.PlazmaBurst2.com|www.PlazmaBurst2.com")
    );
}

/// Difficulty clicks set all three flags and load the matching map.
#[test]
fn difficulty_clicks_set_modes_and_load_maps() {
    let mut state = quiet_state();
    state.force_custom_map = true;
    state.map_id = String::from("custom-map");
    let mut events = Events::default();
    choose_difficulty(&mut state, &mut events, Difficulty::Impossible);
    assert!(state.low_hps);
    assert!(state.pro_bots);
    assert!(!state.easy_mode);
    assert_eq!(
        events.0,
        vec![
            Event::Screen(ScreenEvent::InfoActSound),
            Event::Screen(ScreenEvent::PageLoadMap(String::from("custom-map"))),
        ]
    );

    state.force_custom_map = false;
    state.campaign.cmpg_this_level = 4.0;
    let mut events = Events::default();
    choose_difficulty(&mut state, &mut events, Difficulty::Easy);
    assert!(state.easy_mode);
    assert!(!state.pro_bots);
    assert!(!state.low_hps);
    assert_eq!(
        events.0,
        vec![
            Event::Screen(ScreenEvent::InfoActSound),
            Event::SaveGame,
            Event::Screen(ScreenEvent::PageLoadMap(String::from("c4a"))),
        ]
    );
}

/// An empty custom-map id is refused before the click sound or map load.
#[test]
fn custom_map_play_refuses_an_empty_id() {
    let mut state = quiet_state();
    let mut world = World::default();
    let mut level = Level::default();
    let mut events = Events::default();
    assert_eq!(
        play_custom_map(
            &mut state,
            &mut world,
            &mut level,
            &mut events,
            "",
            &mut || 0.0,
        ),
        Some(())
    );
    assert!(
        !events
            .0
            .iter()
            .any(|event| matches!(event, Event::Screen(ScreenEvent::PageLoadMap(_))))
    );
}

/// A valid custom map is normalized for the recent list and kept verbatim
/// as the current map before the difficulty screen opens.
#[test]
fn custom_map_play_normalizes_the_recent_id() {
    let mut state = quiet_state();
    let mut world = World::default();
    let mut level = Level::default();
    let mut events = Events::default();
    assert_eq!(
        play_custom_map(
            &mut state,
            &mut world,
            &mut level,
            &mut events,
            "A&B=C,D",
            &mut || 0.0,
        ),
        Some(())
    );
    assert_eq!(state.map_id, "A&B=C,D");
    assert!(
        events
            .0
            .contains(&Event::Screen(ScreenEvent::RememberCustomMap(
                String::from("abc+d")
            )))
    );
}

/// The achievements Done button keeps its two original sounds.
#[test]
fn achievements_done_keeps_its_button_sounds() {
    let mut events = Events::default();
    hover_achievements_done(&mut events);
    press_achievements_done(&mut events);
    assert_eq!(
        events.0,
        vec![
            Event::Screen(ScreenEvent::InfoOverSound),
            Event::Screen(ScreenEvent::InfoDownSound),
        ]
    );
}

/// The effects-quality choice also writes the ragdoll-collision setting.
#[test]
fn settings_effects_quality_sets_ragdoll_collisions() {
    let mut state = quiet_state();
    let mut world = World::default();
    let mut level = Level::default();
    let mut events = Events::default();
    assert_eq!(
        set_setting(
            &mut state,
            &mut world,
            &mut level,
            &mut events,
            SettingKey::EffectsQuality,
            0.0,
            &mut || 0.0,
        ),
        Some(())
    );
    assert!(!state.super_computer);
    assert!(!state.ragdoll_collide);
}

/// An alert opens once, answers without a value and closes in source order.
#[test]
fn confirm_alert_opens_answers_and_closes() {
    let mut state = quiet_state();
    let mut world = World::default();
    let mut level = Level::default();
    let mut events = Events::default();
    create_alert_screen(&mut state, &mut events, String::from("Alert"), None);
    assert!(state.esc_menu.confirm_shown);
    create_alert_screen(&mut state, &mut events, String::from("Ignored"), None);
    assert_eq!(state.main_timeline.confirm.text, "Alert");
    assert_eq!(
        confirm_ok(&mut state, &mut world, &mut level, &mut events, &mut || 0.0),
        Some(())
    );
    assert!(!state.esc_menu.confirm_shown);
    assert_eq!(
        events.0,
        vec![
            Event::Screen(ScreenEvent::CreateConfirmScreen {
                text: String::from("Alert"),
                ok_text: String::from("Ok"),
                cancel_text: String::new(),
                has_input: false,
                mode: ConfirmMode::Alert,
                initial_value: String::new(),
                return_label: None,
            }),
            Event::Screen(ScreenEvent::CloseConfirm),
            Event::Screen(ScreenEvent::ConfirmAnswered(None)),
        ]
    );
}

/// A prompt keeps its input and returns it from the OK action.
#[test]
fn confirm_prompt_returns_its_input() {
    let mut state = quiet_state();
    let mut world = World::default();
    let mut level = Level::default();
    let mut events = Events::default();
    create_default_prompt_screen(&mut state, &mut events, String::from("first"), None);
    set_confirm_input(&mut state, &mut events, String::from("second"));
    assert_eq!(
        confirm_ok(&mut state, &mut world, &mut level, &mut events, &mut || 0.0),
        Some(())
    );
    assert!(
        events
            .0
            .contains(&Event::Screen(ScreenEvent::ConfirmInput(String::from(
                "second"
            ))))
    );
    assert!(
        events
            .0
            .contains(&Event::Screen(ScreenEvent::ConfirmAnswered(Some(
                String::from("second")
            ))))
    );
}

/// The Cancel action closes the prompt and reports no answer.
#[test]
fn confirm_cancel_closes_without_an_answer() {
    let mut state = quiet_state();
    let mut events = Events::default();
    create_default_prompt_screen(&mut state, &mut events, String::new(), None);
    confirm_cancel(&mut state, &mut events);
    assert!(!state.esc_menu.confirm_shown);
    assert_eq!(
        events.0,
        vec![
            Event::Screen(ScreenEvent::CreateConfirmScreen {
                text: String::from("PASSWORD:"),
                ok_text: String::from("Join"),
                cancel_text: String::from("Cancel"),
                has_input: true,
                mode: ConfirmMode::Password,
                initial_value: String::new(),
                return_label: None,
            }),
            Event::Screen(ScreenEvent::CloseConfirm),
            Event::Screen(ScreenEvent::ConfirmCancelled),
        ]
    );
}

/// The unimplemented alert labels build a confirm screen and keep the
/// previous label as the OK action's return target.
#[test]
fn alert_frame_labels_build_a_confirm_screen() {
    let mut state = quiet_state();
    state.main_timeline_frame = FrameLabel::Menu.frame();
    state.main_timeline.previous_frame = FrameLabel::Menu.frame();
    state.main_timeline.previous_frame_label = PreviousLabel::Label(FrameLabel::Menu);
    let mut world = World::default();
    let mut level = Level::default();
    let mut events = Events::default();
    assert_eq!(
        go_to_and_stop(
            &mut state,
            &mut world,
            &mut level,
            &mut events,
            FrameLabel::Controls,
            &mut || 0.0,
        ),
        Some(())
    );
    assert!(state.esc_menu.confirm_shown);
    assert!(
        events
            .0
            .contains(&Event::Screen(ScreenEvent::CreateConfirmScreen {
                text: String::from("Screen \"controls\" is not re-implemented yet"),
                ok_text: String::from("Ok"),
                cancel_text: String::new(),
                has_input: false,
                mode: ConfirmMode::Alert,
                initial_value: String::new(),
                return_label: Some(FrameLabel::Menu),
            }))
    );
}
