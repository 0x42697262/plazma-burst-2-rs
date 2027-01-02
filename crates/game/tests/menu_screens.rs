//! Unit checks for the menu screen transitions, equipment shop economy,
//! difficulty selection, name prompt cycling, and settings encoding.
#![cfg(feature = "physics")]
#![expect(
    clippy::float_cmp,
    clippy::expect_used,
    clippy::indexing_slicing,
    reason = "Test assertions on known-valid fixtures"
)]

use pb2_game::atom::World;
use pb2_game::contact::{Events, State};
use pb2_game::main_timeline::menu_screens::{
    DifficultyChoice, SkinPart, apply_menu_save_defaults, campaign_click_level,
    campaign_next_level, campaign_step_skin, continue_after_name_prompt, credits_back,
    custom_map_play, decode_game_state, difficulty_hint_text, encode_game_state, equipment_catalog,
    equipment_click_item, equipment_set_battlesuit_heavy, menu_click_button, menu_scroll_hue,
    sanitize_menu_prompt, select_difficulty, submit_name_prompt,
};
use pb2_game::main_timeline::{FrameLabel, PageTimeoutCall, go_to_and_stop};
use pb2_game::map_load::level::Level;
use pb2_game::page::settings::SaveData;

/// Build a freshly declared game state with campaign save defaults.
fn fresh_menu_state() -> (State, World, Level) {
    let mut state = State::default();
    let mut world = World::default();
    let mut level = Level::default();
    for _ in 0..16 {
        state.draws.push_back(0.25);
    }
    state.sound_mix.nonmute = false;
    pb2_game::main_timeline::page::declare_page(&mut state, &mut world, &mut level, &mut || 0.0)
        .expect("declare page");
    state.sound_mix.nonmute = false;
    apply_menu_save_defaults(&mut state, &SaveData::new());
    (state, world, level)
}

/// Name prompt cycles through empty reminders and then enters the main menu.
#[test]
fn name_prompt_cycles_and_enters_main_menu() {
    let (mut state, mut world, mut level) = fresh_menu_state();
    let mut events = Events::default();
    assert!(
        go_to_and_stop(
            &mut state,
            &mut world,
            &mut level,
            &mut events,
            FrameLabel::NamePrompt,
            &mut || 0.0,
        )
        .is_some()
    );
    assert_eq!(state.main_timeline.name_prompt_input.as_deref(), Some(""));
    submit_name_prompt(&mut state, &mut events, "").expect("step 1");
    assert_eq!(
        state.main_timeline.name_prompt_input.as_deref(),
        Some("Type Your Name Here")
    );
    submit_name_prompt(&mut state, &mut events, "Type Your Name Here").expect("step 2");
    assert_eq!(
        state.main_timeline.name_prompt_input.as_deref(),
        Some("Type Your Name Here!")
    );
    submit_name_prompt(&mut state, &mut events, "Type Your Name Here!!!").expect("random");
    assert_eq!(
        state.main_timeline.name_prompt_input.as_deref(),
        Some("The Echo Engineer")
    );
    submit_name_prompt(&mut state, &mut events, "Observer").expect("accept");
    assert_eq!(state.main_timeline.load_input.nickname, "Observer");
    assert_eq!(
        state
            .main_timeline
            .page_timeouts
            .last()
            .map(|item| item.call),
        Some(PageTimeoutCall::NamePromptContinue)
    );
    assert!(
        continue_after_name_prompt(&mut state, &mut world, &mut level, &mut events, &mut || 0.0)
            .is_some()
    );
    assert_eq!(
        FrameLabel::from_frame(state.main_timeline_frame),
        Some(FrameLabel::Menu)
    );
    assert_eq!(
        state.main_timeline.menu_prompt_text,
        "observer@localhost:/# "
    );
    assert_eq!(sanitize_menu_prompt("A!B C"), "ab_c@localhost:/# ");
}

/// Menu navigation reaches every screen and returns cleanly.
#[test]
fn menu_navigation_reaches_every_screen() {
    let (mut state, mut world, mut level) = fresh_menu_state();
    state.main_timeline.load_input.nickname = String::from("Observer");
    let mut events = Events::default();
    let mut clock = || 0.0;
    assert!(
        go_to_and_stop(
            &mut state,
            &mut world,
            &mut level,
            &mut events,
            FrameLabel::Menu,
            &mut clock,
        )
        .is_some()
    );
    menu_scroll_hue(&mut state, &mut events, -200.0);
    assert_eq!(state.main_timeline.menu_hue, 30.0);
    menu_click_button(
        &mut state,
        &mut world,
        &mut level,
        &mut events,
        2,
        &mut clock,
    )
    .expect("options");
    assert_eq!(
        FrameLabel::from_frame(state.main_timeline_frame),
        Some(FrameLabel::Options)
    );
    assert!(state.respawn.settings_shown);
    assert_eq!(
        decode_game_state(&encode_game_state("{\"plays\":2}")),
        "{\"plays\":2}"
    );
    go_to_and_stop(
        &mut state,
        &mut world,
        &mut level,
        &mut events,
        FrameLabel::Menu,
        &mut clock,
    )
    .expect("back to menu");
    assert!(!state.respawn.settings_shown);

    menu_click_button(
        &mut state,
        &mut world,
        &mut level,
        &mut events,
        5,
        &mut clock,
    )
    .expect("credits");
    assert_eq!(
        FrameLabel::from_frame(state.main_timeline_frame),
        Some(FrameLabel::Credits)
    );
    credits_back(&mut state, &mut world, &mut level, &mut events, &mut clock)
        .expect("credits back");
    assert_eq!(
        FrameLabel::from_frame(state.main_timeline_frame),
        Some(FrameLabel::Menu)
    );

    menu_click_button(
        &mut state,
        &mut world,
        &mut level,
        &mut events,
        0,
        &mut clock,
    )
    .expect("campaign");
    assert_eq!(
        FrameLabel::from_frame(state.main_timeline_frame),
        Some(FrameLabel::Campaign)
    );
    campaign_step_skin(&mut state, &mut events, 0.0, SkinPart::Model, 1.0).expect("step skin");
    go_to_and_stop(
        &mut state,
        &mut world,
        &mut level,
        &mut events,
        FrameLabel::Achievements,
        &mut clock,
    )
    .expect("achievements");
    assert_eq!(state.i4, 0.0);
    go_to_and_stop(
        &mut state,
        &mut world,
        &mut level,
        &mut events,
        FrameLabel::Custom,
        &mut clock,
    )
    .expect("custom");
    state.main_timeline.custom_map_input = Some(String::from("my-map"));
    custom_map_play(&mut state, &mut world, &mut level, &mut events, &mut clock)
        .expect("custom play");
    assert_eq!(
        FrameLabel::from_frame(state.main_timeline_frame),
        Some(FrameLabel::Difficulty)
    );
    assert_eq!(state.main_timeline.custom_map_name, "my-map");
    assert_eq!(
        difficulty_hint_text(&state),
        "PRESS \"SPACE\" BUTTON TO CONTINUE WITH \"NORMAL\" LEVEL OF DIFFICULTY"
    );
    select_difficulty(
        &mut state,
        &mut world,
        &mut level,
        &mut events,
        DifficultyChoice::Hard,
        &mut clock,
    )
    .expect("select hard");
    assert!(state.pro_bots);
    assert!(!state.easy_mode);
    assert!(!state.low_hps);
    assert_eq!(
        FrameLabel::from_frame(state.main_timeline_frame),
        Some(FrameLabel::Loading)
    );
    assert_eq!(state.map_id, "my-map");
}

/// Equipment catalog reads prices from gun scripts and supports upgrading,
/// buying grenades, and switching battlesuit mode.
#[test]
fn equipment_shop_reads_exact_prices_and_upgrades() {
    let (mut state, mut world, mut level) = fresh_menu_state();
    let mut events = Events::default();
    let mut clock = || 0.0;
    go_to_and_stop(
        &mut state,
        &mut world,
        &mut level,
        &mut events,
        FrameLabel::Equipment,
        &mut clock,
    )
    .expect("equipment");
    let catalog = equipment_catalog(&state, 0.0);
    assert_eq!(catalog.len(), 15);
    assert_eq!(catalog[0].display_name, "Pistol C-01p");
    assert_eq!(catalog[0].cost, 800.0);
    assert_eq!(catalog[0].upgrade_cost, 200.0);
    assert!(catalog[0].owned);
    equipment_click_item(&mut state, &mut events, 0);
    assert_eq!(state.campaign.cmpg_money, 0.0);
    let updated = equipment_catalog(&state, 0.0);
    assert_eq!(updated[0].upgrade_level, 1.0);
    equipment_set_battlesuit_heavy(&mut state, &mut events, true);
    assert_eq!(
        state.main_timeline.load_input.skin_model[0].to_number(),
        49.0
    );
    go_to_and_stop(
        &mut state,
        &mut world,
        &mut level,
        &mut events,
        FrameLabel::Campaign,
        &mut clock,
    )
    .expect("campaign");
    campaign_click_level(
        &mut state,
        &mut world,
        &mut level,
        &mut events,
        0.0,
        &mut clock,
    )
    .expect("click level 0");
    assert_eq!(
        FrameLabel::from_frame(state.main_timeline_frame),
        Some(FrameLabel::Difficulty)
    );
    go_to_and_stop(
        &mut state,
        &mut world,
        &mut level,
        &mut events,
        FrameLabel::Campaign,
        &mut clock,
    )
    .expect("campaign again");
    campaign_next_level(&mut state, &mut world, &mut level, &mut events, &mut clock)
        .expect("next level");
    assert_eq!(
        FrameLabel::from_frame(state.main_timeline_frame),
        Some(FrameLabel::Difficulty)
    );
}
