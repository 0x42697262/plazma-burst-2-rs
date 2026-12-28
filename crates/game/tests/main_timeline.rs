//! Hand-built checks of the main timeline's frame change
//! `stage._onFrameChanged` for the labels a level end reaches, of
//! `StopGame` and its callees, the loading screen, the mission failed
//! screen, the campaign screen, the credits, `ResetVol` and the cursor's
//! `gotoAndStop`. No capture reaches a level end, so each expected value
//! is the original's code written out.
#![cfg(feature = "physics")]
#![expect(
    clippy::float_cmp,
    clippy::field_reassign_with_default,
    clippy::indexing_slicing,
    reason = "Hand-built states set field by field and compared exactly as the original computes"
)]

use pb2_game::atom::World;
use pb2_game::contact::{Event, Events, State, StrValue};
use pb2_game::main_timeline::achievements_screen::AchievementRow;
use pb2_game::main_timeline::campaign_screen::{LevelButton, LevelColors};
use pb2_game::main_timeline::credits_screen::{
    credits_back, credits_enter_frame, credits_final_assault, credits_link_clicked,
    credits_mouse_wheel,
};
use pb2_game::main_timeline::difficulty_screen::create_difficulty_screen;
use pb2_game::main_timeline::equipment_screen::{
    create_equipment_screen, equipment_done, equipment_row_clicked, set_equipment_battlesuit,
    set_equipment_campaign_ability,
};
use pb2_game::main_timeline::events::ScreenEvent;
use pb2_game::main_timeline::loading_screen::{create_loading_screen, dispose_loading_screen};
use pb2_game::main_timeline::name_prompt_screen::{
    create_name_prompt_screen, name_prompt_response,
};
use pb2_game::main_timeline::screens::{
    CursorFrame, cursor_go_to_and_stop, reset_vol, start_level_after_loading,
};
use pb2_game::main_timeline::stop_game::update_pointer_lock;
use pb2_game::main_timeline::{
    FrameLabel, PageTimeout, PageTimeoutCall, PreviousLabel, StageListeners, go_to_and_stop,
    on_frame_changed,
};
use pb2_game::map_load::character::CharacterValue;
use pb2_game::map_load::level::Level;
use pb2_game::map_load::song::CustomSong;
use pb2_game::region::UseTarget;
use pb2_game::script_value::ScriptValue;

/// Every listener of a level, as `StartGame` and `StartGameTimer` leave
/// them.
const ALL_LISTENERS: StageListeners = StageListeners {
    mouse_down: true,
    mouse_up: true,
    mouse_wheel: true,
    mouse_over: true,
    activate: true,
    deactivate: true,
    enter_frame: true,
    right_mouse_down: true,
};

/// A level playing at `gaming` (frame 18) after a frame change to it,
/// with its listeners, the sticker panel, the white flash, the fade
/// clip and the death screen shown, and sound off, so `ResetVol` and
/// `UpdateGravitatorVol` return at once.
fn playing() -> State {
    let mut state = State::default();
    state.main_timeline_frame = 18.0;
    state.main_timeline.previous_frame = 18.0;
    state.main_timeline.previous_frame_label = PreviousLabel::Label(FrameLabel::Gaming);
    state.main_timeline.listeners = ALL_LISTENERS;
    state.main_timeline.mp_level_started = true;
    state.main_timeline.sticker_panel = Some(true);
    state.main_timeline.mp_logs_shown = Some(false);
    state.sound_mix.nonmute = false;
    state.whitness_alpha = 0.7;
    state.respawn.fade_alpha = 0.4;
    state.darkness_visible = true;
    state.darkness_alpha = 1.0;
    state
}

/// A custom song that has started playing, so it has a channel.
fn playing_song() -> CustomSong {
    CustomSong {
        url: String::from("https://example.invalid/song.mp3"),
        volume: 1.0,
        target_volume: 1.0,
        callback: UseTarget::default(),
        registered: 0.0,
        looping: false,
        has_channel: true,
    }
}

/// Go to `label` in `level` with a clock at 0.
fn go_in(state: &mut State, level: &mut Level, label: FrameLabel) -> (Option<()>, Events) {
    let mut events = Events::default();
    let mut world = World::default();
    let result = go_to_and_stop(state, &mut world, level, &mut events, label, &mut || 0.0);
    (result, events)
}

/// Go to `label` in a level with no custom song, with a clock at 0.
fn go(state: &mut State, label: FrameLabel) -> (Option<()>, Events) {
    go_in(state, &mut Level::default(), label)
}

/// The events of `StopGame` with no custom song left:
/// `HUD.dispose_game_screen`, then `update_pointer_lock`, which releases
/// the lock because the label is no longer `gaming`.
fn stop_game_events() -> [Event; 5] {
    [
        Event::Screen(ScreenEvent::RemoveStickerPanel),
        Event::Screen(ScreenEvent::RemoveGameHud),
        Event::HideHealHint,
        Event::Screen(ScreenEvent::HideNewActive),
        Event::Screen(ScreenEvent::ExitPointerLock),
    ]
}

/// What `StopGame` leaves in the state: no song, no listener, no
/// sticker panel and a transparent flash and fade clip.
fn assert_stopped(state: &State) {
    assert_eq!(state.main_timeline.listeners, StageListeners::default());
    assert!(!state.main_timeline.mp_level_started);
    assert_eq!(state.main_timeline.sticker_panel, None);
    assert_eq!(state.whitness_alpha, 0.0);
    assert_eq!(state.respawn.fade_alpha, 0.0);
}

/// `currentFrameLabel` inverts the label table; frame 19 has no label.
/// Each label's text is its key there.
#[test]
fn the_label_of_a_frame() {
    assert_eq!(FrameLabel::Campaign.name(), "campaign");
    assert_eq!(FrameLabel::MultiplayerLobby.name(), "MPLobby");
    assert_eq!(FrameLabel::SecondEquipment.name(), "eq2");
    assert_eq!(FrameLabel::from_frame(18.0), Some(FrameLabel::Gaming));
    assert_eq!(
        FrameLabel::from_frame(25.0),
        Some(FrameLabel::MultiplayerLobby)
    );
    assert_eq!(
        FrameLabel::from_frame(100.0),
        Some(FrameLabel::AbsolutelyNothing)
    );
    assert_eq!(FrameLabel::from_frame(19.0), None);
    assert_eq!(FrameLabel::Main.frame(), 5.0);
}

/// The loading screen's two display calls keep their source order.
#[test]
fn the_loading_screen_is_created_then_disposed() {
    let mut events = Events::default();
    create_loading_screen(&mut events);
    dispose_loading_screen(&mut events);
    assert_eq!(
        events.0,
        [
            Event::Screen(ScreenEvent::CreateLoadingScreen),
            Event::Screen(ScreenEvent::DisposeLoadingScreen),
        ]
    );
}

/// A failure leaves `gaming` for `main`: the game stops (only the custom songs
/// that have a channel are stopped), then the mission failed screen hides the
/// death screen, clears `LAST_ERROR` and picks the tip
/// `i=Math.floor(0.37*20)=7`.
#[test]
fn a_failure_stops_the_game_and_shows_the_mission_failed_screen() {
    let mut state = playing();
    state.force_custom_map = true;
    state.draws.push_back(0.37);
    let mut level = Level::default();
    let unplayed = CustomSong {
        has_channel: false,
        ..playing_song()
    };
    level.custom_songs = vec![playing_song(), unplayed, playing_song()];
    let (result, events) = go_in(&mut state, &mut level, FrameLabel::Main);
    assert!(level.custom_songs.is_empty());
    assert_eq!(result, Some(()));
    let mut expected = vec![
        Event::Screen(ScreenEvent::LayersVisible(false)),
        Event::Screen(ScreenEvent::StopCustomSong(0.0)),
        Event::Screen(ScreenEvent::StopCustomSong(2.0)),
    ];
    expected.extend(stop_game_events());
    expected.extend([
        Event::Screen(ScreenEvent::CreateMissionFailedScreen),
        Event::Screen(ScreenEvent::HideLevelTitle),
        Event::Screen(ScreenEvent::RewindLevelTitle),
        Event::Screen(ScreenEvent::StageScaleShowAll),
        Event::Screen(ScreenEvent::StageAlignDefault),
        Event::Screen(ScreenEvent::StageQualityHigh),
        Event::Screen(ScreenEvent::StageFocus),
        Event::Screen(ScreenEvent::MissionFailedCaption(true)),
        Event::LastError(""),
        Event::Screen(ScreenEvent::MissionFailedRetryButtons),
        Event::Screen(ScreenEvent::MissionFailedTip(7.0)),
        Event::Screen(ScreenEvent::MissionFailedOtherButtons),
    ]);
    assert_eq!(events.0, expected);
    assert_stopped(&state);
    assert!(!state.darkness_visible);
    assert_eq!(state.darkness_alpha, 0.0);
    assert_eq!(state.loop_index, 7.0);
    assert!(state.main_timeline.momove);
    assert!(!state.main_timeline.game_visible);
    assert!(!state.main_timeline.frame_change_locked);
    assert_eq!(state.main_timeline.previous_frame, 5.0);
    assert_eq!(
        state.main_timeline.previous_frame_label,
        PreviousLabel::Label(FrameLabel::Main)
    );
}

/// The mission failed screen needs a draw for `Math.random()`.
#[test]
fn the_mission_failed_screen_needs_a_draw() {
    let mut state = playing();
    let (result, _) = go(&mut state, FrameLabel::Main);
    assert_eq!(result, None);
}

/// A multiplayer completion leaves for `channel`, which has no screen:
/// only the game stops.
#[test]
fn a_multiplayer_completion_only_stops_the_game() {
    let mut state = playing();
    let (result, events) = go(&mut state, FrameLabel::Channel);
    assert_eq!(result, Some(()));
    let mut expected = vec![Event::Screen(ScreenEvent::LayersVisible(false))];
    expected.extend(stop_game_events());
    assert_eq!(events.0, expected);
    assert_stopped(&state);
    assert_eq!(state.main_timeline.previous_frame, 15.0);
    assert_eq!(
        state.main_timeline.previous_frame_label,
        PreviousLabel::Label(FrameLabel::Channel)
    );
}

/// A restart leaves for `loading`: the game stops, the loading screen is
/// built, the cursor takes frame 6 and stops at full size and opacity,
/// and the level start waits 40 milliseconds.
#[test]
fn a_restart_builds_the_loading_screen_and_schedules_the_level() {
    let mut state = playing();
    state.crosshair.sprite.alpha = 0.3;
    state.crosshair.sprite.scale_x = 2.0;
    state.crosshair.sprite.scale_y = 2.0;
    let (result, events) = go(&mut state, FrameLabel::Loading);
    assert_eq!(result, Some(()));
    let mut expected = vec![Event::Screen(ScreenEvent::LayersVisible(false))];
    expected.extend(stop_game_events());
    expected.extend([
        Event::Screen(ScreenEvent::CreateLoadingScreen),
        Event::Screen(ScreenEvent::StageScaleShowAll),
        Event::Screen(ScreenEvent::StageAlignDefault),
        Event::Screen(ScreenEvent::HideLevelTitle),
        Event::Screen(ScreenEvent::RewindLevelTitle),
        Event::Screen(ScreenEvent::StageQualityHigh),
        Event::LastError(""),
        Event::Screen(ScreenEvent::CursorTextVisible(false)),
    ]);
    assert_eq!(events.0, expected);
    assert_stopped(&state);
    assert!(!state.darkness_visible);
    assert_eq!(state.darkness_alpha, 0.0);
    assert_eq!(state.crosshair.current_frame, 6.0);
    assert_eq!(state.crosshair.sprite.current_frame, 6.0);
    assert!(!state.crosshair.is_playing);
    assert_eq!(state.crosshair.sprite.scale_x, 1.0);
    assert_eq!(state.crosshair.sprite.scale_y, 1.0);
    assert_eq!(state.crosshair.sprite.alpha, 1.0);
    assert_eq!(
        state.main_timeline.page_timeouts,
        [PageTimeout {
            call: PageTimeoutCall::StartLevelAfterLoading,
            delay: 40.0,
        }]
    );
    assert_eq!(
        state.main_timeline.previous_frame_label,
        PreviousLabel::Label(FrameLabel::Loading)
    );
}

/// The loading screen's timeout: outside a level `VarChangePreventStart`
/// returns at once, then the frame change to `gaming` shows the layers
/// and runs `StartGame`, here on a map text that is not a map: `LoadMap`
/// reports the error and returns `false`, so the level stops again and
/// the timeout that sends the player back is set. The frame change then
/// ends.
#[test]
fn the_loading_timeout_starts_the_level() {
    let mut state = State::default();
    state.main_timeline_frame = 17.0;
    state.main_timeline.previous_frame = 17.0;
    state.main_timeline.previous_frame_label = PreviousLabel::Label(FrameLabel::Loading);
    state.main_timeline.mp_logs_shown = Some(false);
    let mut events = Events::default();
    let mut world = World::default();
    let mut level = Level::default();
    let result =
        start_level_after_loading(&mut state, &mut world, &mut level, &mut events, &mut || 0.0);
    assert_eq!(result, Some(()));
    assert_eq!(state.main_timeline_frame, 18.0);
    assert!(state.main_timeline.game_visible);
    assert!(!state.main_timeline.frame_change_locked);
    assert_eq!(
        events.0.first(),
        Some(&Event::Screen(ScreenEvent::LayersVisible(true)))
    );
    assert!(
        events
            .0
            .contains(&Event::Screen(ScreenEvent::DisposeLoadingScreen))
    );
    assert_eq!(
        state
            .main_timeline
            .page_timeouts
            .last()
            .map(|timeout| timeout.call),
        Some(PageTimeoutCall::LeaveFailedLevel)
    );
    assert_eq!(state.main_timeline.listeners, StageListeners::default());
}

/// The credits after the last level: the game stops, then the credits are
/// built.
#[test]
fn the_credits_stop_the_game_and_build_their_screen() {
    let mut state = playing();
    let (result, events) = go(&mut state, FrameLabel::Credits);
    assert_eq!(result, Some(()));
    let mut expected = vec![Event::Screen(ScreenEvent::LayersVisible(false))];
    expected.extend(stop_game_events());
    expected.push(Event::Screen(ScreenEvent::CreateCreditsScreen));
    expected.push(Event::Screen(ScreenEvent::CreditsFinalAssaultAvailable(
        false,
    )));
    assert_eq!(events.0, expected);
    assert_stopped(&state);
}

/// The credits start at the position computed from their laid-out text and
/// auto-scroll by half a pixel per frame step while the page is visible.
#[test]
fn the_credits_layout_and_auto_scroll_follow_the_original() {
    let mut state = playing();
    let (result, _) = go(&mut state, FrameLabel::Credits);
    assert_eq!(result, Some(()));
    assert_eq!(state.main_timeline.credits.position_vertical, 380.0);
    assert_eq!(state.main_timeline.credits.minimum_vertical, -1986.0);
    assert_eq!(state.main_timeline.credits.maximum_vertical, 388.8);
    assert_eq!(state.main_timeline.credits.last_frame_time, 0.0);

    let mut events = Events::default();
    credits_enter_frame(&mut state, &mut events, 64.0, true, None);
    assert_eq!(state.main_timeline.credits.position_vertical, 379.0);
    assert_eq!(state.main_timeline.credits.target_vertical, 379.0);
    assert_eq!(state.main_timeline.credits.last_frame_time, 64.0);
    assert_eq!(events.0, [Event::Screen(ScreenEvent::CreditsScroll(379.0))]);

    let mut events = Events::default();
    credits_enter_frame(&mut state, &mut events, 128.0, false, None);
    assert_eq!(state.main_timeline.credits.position_vertical, 379.0);
    assert!(events.0.is_empty());
}

/// The wheel clamps its target and pauses auto-scroll; the next frame eases
/// toward that target and restores the previous hover before fading the new
/// one.
#[test]
fn the_credits_wheel_and_hover_follow_the_original() {
    let mut state = State::default();
    state.main_timeline.credits.position_vertical = 380.0;
    state.main_timeline.credits.target_vertical = 0.0;
    state.main_timeline.credits.minimum_vertical = -1986.0;
    state.main_timeline.credits.maximum_vertical = 388.8;
    state.main_timeline.credits.hovered_text = Some(4.0);
    credits_mouse_wheel(&mut state, 500.0);
    assert_eq!(state.main_timeline.credits.target_vertical, 388.8);
    assert_eq!(state.main_timeline.credits.auto_scroll_timer, 30.0);
    credits_mouse_wheel(&mut state, -5000.0);
    assert_eq!(state.main_timeline.credits.target_vertical, -1986.0);
    assert_eq!(state.main_timeline.credits.auto_scroll_timer, 30.0);

    state.main_timeline.credits.target_vertical = 0.0;
    let mut events = Events::default();
    credits_enter_frame(&mut state, &mut events, 32.0, true, Some(7.0));
    assert_eq!(state.main_timeline.credits.auto_scroll_timer, 29.0);
    assert!((state.main_timeline.credits.position_vertical - 266.0).abs() < 1e-9);
    assert_eq!(state.main_timeline.credits.hovered_text, Some(7.0));
    assert_eq!(
        events.0,
        [
            Event::Screen(ScreenEvent::CreditsScroll(
                state.main_timeline.credits.position_vertical,
            )),
            Event::Screen(ScreenEvent::CreditsTextAlpha(4.0, 1.0)),
            Event::Screen(ScreenEvent::CreditsTextAlpha(7.0, 0.5)),
        ]
    );
}

/// A credits link opens only while hovered and at most once every 32 ms.
#[test]
fn the_credits_link_click_is_throttled_and_requires_hover() {
    let mut state = State::default();
    let mut events = Events::default();
    credits_link_clicked(
        &mut state,
        &mut events,
        String::from("https://example.invalid"),
        100.0,
        false,
    );
    assert!(events.0.is_empty());
    credits_link_clicked(
        &mut state,
        &mut events,
        String::from("https://example.invalid"),
        100.0,
        true,
    );
    assert_eq!(
        events.0,
        [Event::Screen(ScreenEvent::CreditsLink(String::from(
            "https://example.invalid"
        )))]
    );
    assert_eq!(state.main_timeline.credits.last_link_time, 100.0);
    credits_link_clicked(
        &mut state,
        &mut events,
        String::from("https://example.invalid"),
        131.0,
        true,
    );
    assert_eq!(events.0.len(), 1);
    credits_link_clicked(
        &mut state,
        &mut events,
        String::from("https://example.invalid"),
        132.0,
        true,
    );
    assert_eq!(events.0.len(), 2);
    assert_eq!(state.main_timeline.credits.last_link_time, 132.0);
}

/// After the campaign is beaten the back action points at the final level
/// and asks the page to load its map; otherwise it returns to the menu.
#[test]
fn the_credits_back_action_loads_the_final_assault_or_the_menu() {
    let mut state = State::default();
    state.campaign.game_beaten = true;
    state.main_timeline.final_assault_unlocked = true;
    let mut events = Events::default();
    let mut world = World::default();
    let mut level = Level::default();
    let result = credits_back(&mut state, &mut world, &mut level, &mut events, &mut || 0.0);
    assert_eq!(result, Some(()));
    assert_eq!(state.campaign.level_pointer, 41.0);
    assert_eq!(state.campaign.cmpg_this_level, 41.0);
    assert_eq!(
        events.0,
        [Event::Screen(ScreenEvent::CreditsFinalAssault("c41a"))]
    );

    let mut events = Events::default();
    credits_final_assault(&mut state, &mut events);
    assert_eq!(
        events.0,
        [Event::Screen(ScreenEvent::CreditsFinalAssault("c41a"))]
    );

    state.campaign.game_beaten = false;
    state.main_timeline.final_assault_unlocked = false;
    state.main_timeline_frame = 9.0;
    state.main_timeline.previous_frame = 9.0;
    state.main_timeline.previous_frame_label = PreviousLabel::Label(FrameLabel::Credits);
    state.sound_mix.nonmute = false;
    for _ in 0..31 {
        state.draws.push_back(0.5);
    }
    let mut events = Events::default();
    let result = credits_back(&mut state, &mut world, &mut level, &mut events, &mut || 0.0);
    assert_eq!(result, Some(()));
    assert!(
        events
            .0
            .contains(&Event::Screen(ScreenEvent::DisposeCreditsScreen))
    );
    assert!(
        events
            .0
            .contains(&Event::Screen(ScreenEvent::CreateMenuScreen))
    );
}

/// Entering the marine's equipment screen shows the nickname, the credit
/// count and fifteen shop rows twice: the first redraw attaches listeners.
#[test]
fn entering_the_marine_equipment_screen_redraws_the_shop() {
    let mut state = playing();
    state.main_timeline.load_input.nickname = String::from("Hero");
    state.campaign.cmpg_money = 1000.0;
    state.sound_mix.nonmute = false;
    let mut events = Events::default();
    let mut world = World::default();
    let mut level = Level::default();
    let result = create_equipment_screen(
        &mut state,
        &mut world,
        &mut level,
        &mut events,
        &mut || 0.0,
        0.0,
    );
    assert_eq!(result, Some(()));
    assert_eq!(
        events.0[0],
        Event::Screen(ScreenEvent::CreateEquipmentScreen {
            hero: 0.0,
            name: String::from("%HERO_NAME%'s equipment"),
            battlesuit: Some(false),
            campaign_ability: Some(1.0),
        })
    );
    assert!(
        events
            .0
            .contains(&Event::Screen(ScreenEvent::EquipmentHeroName(
                String::from("Hero's equipment")
            )))
    );
    let rows = events
        .0
        .iter()
        .filter_map(|event| match event {
            Event::Screen(ScreenEvent::EquipmentRow(row)) => Some(row),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(rows.len(), 30);
    assert_eq!(rows[0].model, "gun_pistol");
    assert_eq!(rows[0].cost, 800.0);
    assert_eq!(rows[0].costupg, 200.0);
    assert!(!rows[0].owned);
    assert_eq!(rows[0].title_alpha, 0.6);
    assert_eq!(
        rows[0].price_text,
        "<font color='#83EC7D'>Buy for $ 800</font>"
    );
    assert!(rows[0].listeners);
    assert!(!rows[15].listeners);
    assert!(!state.firstframe);
}

/// Noir Lime's screen uses the second inventory and shop, shows Proxy's
/// name and has no marine-only controls.
#[test]
fn entering_noirs_equipment_screen_uses_the_second_shop() {
    let mut state = State::default();
    state.sound_mix.nonmute = false;
    let mut events = Events::default();
    let mut world = World::default();
    let mut level = Level::default();
    let result = create_equipment_screen(
        &mut state,
        &mut world,
        &mut level,
        &mut events,
        &mut || 0.0,
        1.0,
    );
    assert_eq!(result, Some(()));
    assert_eq!(
        events.0[0],
        Event::Screen(ScreenEvent::CreateEquipmentScreen {
            hero: 1.0,
            name: String::from("%HERO_NAME%'s equipment"),
            battlesuit: None,
            campaign_ability: None,
        })
    );
    assert!(
        events
            .0
            .contains(&Event::Screen(ScreenEvent::EquipmentHeroName(
                String::from("PROXY's equipment")
            )))
    );
    let rows = events
        .0
        .iter()
        .filter_map(|event| match event {
            Event::Screen(ScreenEvent::EquipmentRow(row)) => Some(row),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(rows.len(), 24);
    assert_eq!(rows[0].model, "gun_pistol2");
}

/// Buying a pistol spends its price and adds it to the marine's inventory;
/// the redraw then shows it as owned.
#[test]
fn buying_equipment_spends_credits_and_adds_the_model() {
    let mut state = State::default();
    state.sound_mix.nonmute = false;
    state.campaign.cmpg_money = 1000.0;
    let mut events = Events::default();
    let mut world = World::default();
    let mut level = Level::default();
    create_equipment_screen(
        &mut state,
        &mut world,
        &mut level,
        &mut events,
        &mut || 0.0,
        0.0,
    );
    let mut purchase_events = Events::default();
    assert_eq!(
        equipment_row_clicked(&mut state, &mut purchase_events, 0.0),
        Some(())
    );
    assert_eq!(state.campaign.cmpg_money, 200.0);
    assert_eq!(state.campaign.inventory_a.len(), 1);
    assert_eq!(state.campaign.inventory_a[0].model, "gun_pistol");
    assert!(purchase_events.0.iter().any(|event| {
        matches!(event, Event::Screen(ScreenEvent::EquipmentRow(row)) if row.owned)
    }));
}

/// An owned model upgrades once per click while credits and upgrades last.
#[test]
fn upgrading_equipment_spends_the_upgrade_price() {
    let mut state = State::default();
    state.sound_mix.nonmute = false;
    state.campaign.cmpg_money = 1000.0;
    state
        .campaign
        .inventory_a
        .push(pb2_game::campaign::InventoryItem {
            model: String::from("gun_pistol"),
            upg: ScriptValue::Number(1.0),
        });
    let mut events = Events::default();
    let mut world = World::default();
    let mut level = Level::default();
    create_equipment_screen(
        &mut state,
        &mut world,
        &mut level,
        &mut events,
        &mut || 0.0,
        0.0,
    );
    let mut upgrade_events = Events::default();
    assert_eq!(
        equipment_row_clicked(&mut state, &mut upgrade_events, 0.0),
        Some(())
    );
    assert_eq!(state.campaign.cmpg_money, 800.0);
    assert_eq!(state.campaign.inventory_a[0].upg, ScriptValue::Number(2.0));
    assert!(
        upgrade_events
            .0
            .contains(&Event::Trace(String::from("OK!")))
    );
}

/// Buying a model trades in the last owned model of the same weapon slot.
#[test]
fn buying_equipment_trades_in_the_same_weapon_slot() {
    let mut state = State::default();
    state.sound_mix.nonmute = false;
    state.campaign.cmpg_money = 1000.0;
    state
        .campaign
        .inventory_a
        .push(pb2_game::campaign::InventoryItem {
            model: String::from("gun_pistol"),
            upg: ScriptValue::Number(0.0),
        });
    let mut events = Events::default();
    let mut world = World::default();
    let mut level = Level::default();
    create_equipment_screen(
        &mut state,
        &mut world,
        &mut level,
        &mut events,
        &mut || 0.0,
        0.0,
    );
    let mut purchase_events = Events::default();
    assert_eq!(
        equipment_row_clicked(&mut state, &mut purchase_events, 1.0),
        Some(())
    );
    assert_eq!(state.campaign.cmpg_money, 1050.0);
    assert_eq!(state.campaign.inventory_a.len(), 1);
    assert_eq!(state.campaign.inventory_a[0].model, "gun_pistol2");
    assert!(
        purchase_events
            .0
            .contains(&Event::Trace(String::from("Collision")))
    );
}

/// The battlesuit control saves only when it changes the marine's model;
/// the campaign-ability control always saves.
#[test]
fn the_equipment_controls_save_their_changes() {
    let mut state = State::default();
    state.main_timeline.load_input.skin_model = vec![CharacterValue::number(40.0)];
    let mut level = Level::default();
    let mut events = Events::default();
    assert_eq!(
        set_equipment_battlesuit(&mut state, &mut level, &mut events, false),
        Some(())
    );
    assert!(events.0.is_empty());
    assert_eq!(
        set_equipment_battlesuit(&mut state, &mut level, &mut events, true),
        Some(())
    );
    assert_eq!(events.0, [Event::SaveGame]);
    assert!(level.protected_arrays_open);
    assert_eq!(
        state.main_timeline.load_input.skin_model,
        vec![CharacterValue::number(49.0)]
    );
    let mut events = Events::default();
    set_equipment_campaign_ability(&mut state, &mut events, 2.0);
    assert_eq!(state.frame_rate.campaign_ability, 2.0);
    assert_eq!(events.0, [Event::SaveGame]);
}

/// The Done button plays the click sound and returns to the campaign.
#[test]
fn the_equipment_done_button_returns_to_the_campaign() {
    let mut state = State::default();
    state.sound_mix.nonmute = false;
    state.main_timeline_frame = 7.0;
    state.main_timeline.previous_frame = 7.0;
    state.main_timeline.previous_frame_label = PreviousLabel::Label(FrameLabel::Equipment);
    let mut events = Events::default();
    let mut world = World::default();
    let mut level = Level::default();
    let result = equipment_done(&mut state, &mut world, &mut level, &mut events, &mut || 0.0);
    assert_eq!(result, Some(()));
    assert_eq!(events.0[0], Event::Screen(ScreenEvent::InfoActSound));
    assert_eq!(state.main_timeline_frame, 6.0);
    assert_eq!(
        state.main_timeline.previous_frame_label,
        PreviousLabel::Label(FrameLabel::Campaign)
    );
}

/// Entering the achievements screen stops the game, hides the death
/// screen and makes one row per badge. A reached badge counts once, a
/// positive count is in progress and every other badge is locked.
#[test]
fn entering_achievements_builds_a_row_for_every_badge() {
    let mut state = playing();
    state.badges.badge_reached[0] = true;
    state.badges.badge_stat[0] = state.badges.badge_stat_max[0];
    state.badges.badge_stat[1] = 5.0;
    state.fun_time_spend = 123.0;
    state.darkness_visible = true;
    state.darkness_alpha = 1.0;
    let (result, events) = go(&mut state, FrameLabel::Achievements);
    assert_eq!(result, Some(()));
    let rows = events
        .0
        .iter()
        .filter_map(|event| match event {
            Event::Screen(ScreenEvent::AchievementsRow(row)) => Some(row),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(rows.len(), 25);
    assert_eq!(
        rows[0],
        &AchievementRow {
            index: 0.0,
            vertical: 0.0,
            title: String::from("Kill 100 enemies"),
            count: String::from("100 / 100"),
            frame: 1.0,
            status_color: "#00FF00",
            status_text: "Unlocked",
        }
    );
    assert_eq!(
        rows[1],
        &AchievementRow {
            index: 1.0,
            vertical: 32.0,
            title: String::from("Kill 30 enemies using swords"),
            count: String::from("5 / 30"),
            frame: 3.0,
            status_color: "#FFFF00",
            status_text: "In progress",
        }
    );
    assert_eq!(
        rows[2],
        &AchievementRow {
            index: 2.0,
            vertical: 64.0,
            title: String::from("Do 40 headshots"),
            count: String::from("0 / 40"),
            frame: 2.0,
            status_color: "#FF0000",
            status_text: "Locked",
        }
    );
    let mut expected = vec![Event::Screen(ScreenEvent::LayersVisible(false))];
    expected.extend(stop_game_events());
    expected.extend([
        Event::Screen(ScreenEvent::CreateAchievementsScreen),
        Event::Screen(ScreenEvent::StageQualityHigh),
        Event::Screen(ScreenEvent::AchievementsCount(String::from(
            "Achievements (unlocked 1 of 25)",
        ))),
        Event::Screen(ScreenEvent::AchievementsButtons),
    ]);
    assert_eq!(
        events
            .0
            .iter()
            .filter(|event| !matches!(event, Event::Screen(ScreenEvent::AchievementsRow(_))))
            .collect::<Vec<_>>(),
        expected.iter().collect::<Vec<_>>()
    );
    assert_stopped(&state);
    assert!(!state.darkness_visible);
    assert_eq!(state.darkness_alpha, 0.0);
    assert_eq!(state.fun_time_spend, 0.0);
    assert_eq!(state.i4, 1.0);
    assert_eq!(state.loop_index, 25.0);
    assert_eq!(
        state.main_timeline.previous_frame_label,
        PreviousLabel::Label(FrameLabel::Achievements)
    );
}

/// Leaving the achievements screen for a label with no screen disposes of
/// its clip and runs no `StopGame`.
#[test]
fn leaving_achievements_disposes_of_its_screen() {
    let mut state = State::default();
    state.main_timeline_frame = 22.0;
    state.main_timeline.previous_frame = 22.0;
    state.main_timeline.previous_frame_label = PreviousLabel::Label(FrameLabel::Achievements);
    let (result, events) = go(&mut state, FrameLabel::Channel);
    assert_eq!(result, Some(()));
    assert_eq!(
        events.0,
        [
            Event::Screen(ScreenEvent::LayersVisible(false)),
            Event::Screen(ScreenEvent::DisposeAchievementsScreen),
        ]
    );
}

/// Entering the difficulty screen stops the game, points at the level just
/// played, hides the death screen and names the level and current
/// difficulty.
#[test]
fn entering_difficulty_points_at_the_level_and_shows_its_hint() {
    let mut state = playing();
    state.campaign.cmpg_this_level = 4.0;
    state.campaign.level_pointer = 1.0;
    state.fun_time_spend = 123.0;
    state.mp_spectator = true;
    state.darkness_visible = true;
    state.darkness_alpha = 1.0;
    let (result, events) = go(&mut state, FrameLabel::Difficulty);
    assert_eq!(result, Some(()));
    let mut expected = vec![Event::Screen(ScreenEvent::LayersVisible(false))];
    expected.extend(stop_game_events());
    expected.extend([
        Event::Screen(ScreenEvent::CreateDifficultyScreen),
        Event::Screen(ScreenEvent::StageQualityHigh),
        Event::Screen(ScreenEvent::StageFocus),
        Event::Screen(ScreenEvent::DifficultyTitle(String::from("LEVEL 5"))),
        Event::Screen(ScreenEvent::DifficultyHint(String::from(
            "PRESS \"SPACE\" BUTTON TO CONTINUE WITH \"NORMAL\" LEVEL OF DIFFICULTY",
        ))),
        Event::Screen(ScreenEvent::DifficultyButtons),
    ]);
    assert_eq!(events.0, expected);
    assert_stopped(&state);
    assert_eq!(state.campaign.level_pointer, 4.0);
    assert_eq!(state.fun_time_spend, 0.0);
    assert!(!state.mp_spectator);
    assert!(!state.darkness_visible);
    assert_eq!(state.darkness_alpha, 0.0);
    assert_eq!(
        state.main_timeline.previous_frame_label,
        PreviousLabel::Label(FrameLabel::Difficulty)
    );
}

/// The difficulty hint gives impossible priority over easy and hard, then
/// easy over hard. A forced custom map keeps the old level pointer and
/// takes its title from the map id.
#[test]
fn the_difficulty_hint_and_custom_map_title_follow_the_modes() {
    let cases = [
        (true, true, true, "\"IMPOSSIBLE\""),
        (false, true, true, "\"EASY\""),
        (false, false, true, "\"HARD\""),
        (false, false, false, "\"NORMAL\""),
    ];
    for (low_hps, easy_mode, pro_bots, difficulty) in cases {
        let mut state = State::default();
        state.sound_mix.nonmute = false;
        state.low_hps = low_hps;
        state.easy_mode = easy_mode;
        state.pro_bots = pro_bots;
        let mut events = Events::default();
        let mut world = World::default();
        let mut level = Level::default();
        let result =
            create_difficulty_screen(&mut state, &mut world, &mut level, &mut events, &mut || 0.0);
        assert_eq!(result, Some(()));
        assert_eq!(
            events.0.iter().find_map(|event| match event {
                Event::Screen(ScreenEvent::DifficultyHint(hint)) => Some(hint),
                _ => None,
            }),
            Some(&format!(
                "PRESS \"SPACE\" BUTTON TO CONTINUE WITH {difficulty} LEVEL OF DIFFICULTY"
            ))
        );
    }

    let mut state = State::default();
    state.sound_mix.nonmute = false;
    state.force_custom_map = true;
    state.map_id = String::from("example-map");
    state.campaign.cmpg_this_level = -1.0;
    state.campaign.level_pointer = 7.0;
    let mut events = Events::default();
    let mut world = World::default();
    let mut level = Level::default();
    let result =
        create_difficulty_screen(&mut state, &mut world, &mut level, &mut events, &mut || 0.0);
    assert_eq!(result, Some(()));
    assert_eq!(state.campaign.level_pointer, 7.0);
    assert!(
        events
            .0
            .contains(&Event::Screen(ScreenEvent::DifficultyTitle(String::from(
                "MAP example-map"
            ))))
    );
}

/// Leaving the difficulty screen for a label with no screen disposes of its
/// clip and runs no `StopGame`.
#[test]
fn leaving_difficulty_disposes_of_its_screen() {
    let mut state = State::default();
    state.main_timeline_frame = 20.0;
    state.main_timeline.previous_frame = 20.0;
    state.main_timeline.previous_frame_label = PreviousLabel::Label(FrameLabel::Difficulty);
    let (result, events) = go(&mut state, FrameLabel::Channel);
    assert_eq!(result, Some(()));
    assert_eq!(
        events.0,
        [
            Event::Screen(ScreenEvent::LayersVisible(false)),
            Event::Screen(ScreenEvent::DisposeDifficultyScreen),
        ]
    );
}

/// Entering the custom map screen stops the game, forces custom-map mode,
/// hides the death screen and fills the map-id field from the page's
/// parameter.
#[test]
fn entering_the_custom_map_screen_uses_the_page_parameter() {
    let mut state = playing();
    state.main_timeline.custom_map_parameter = Some(String::from("example-map"));
    state.fun_time_spend = 123.0;
    state.darkness_visible = true;
    state.darkness_alpha = 1.0;
    let (result, events) = go(&mut state, FrameLabel::Custom);
    assert_eq!(result, Some(()));
    let mut expected = vec![Event::Screen(ScreenEvent::LayersVisible(false))];
    expected.extend(stop_game_events());
    expected.extend([
        Event::Screen(ScreenEvent::CreateCustomMapScreen),
        Event::Screen(ScreenEvent::StageQualityHigh),
        Event::Screen(ScreenEvent::CustomMapInput(String::from("example-map"))),
        Event::Screen(ScreenEvent::CustomMapButtons),
        Event::Screen(ScreenEvent::CustomMapInputFocus),
    ]);
    assert_eq!(events.0, expected);
    assert_stopped(&state);
    assert!(state.force_custom_map);
    assert_eq!(state.fun_time_spend, 0.0);
    assert!(!state.darkness_visible);
    assert_eq!(state.darkness_alpha, 0.0);
    assert_eq!(
        state.main_timeline.previous_frame_label,
        PreviousLabel::Label(FrameLabel::Custom)
    );
}

/// Without a page parameter the custom map screen starts with an empty
/// map-id field.
#[test]
fn the_custom_map_screen_defaults_to_an_empty_map_id() {
    let mut state = State::default();
    state.sound_mix.nonmute = false;
    let mut events = Events::default();
    let mut world = World::default();
    let mut level = Level::default();
    let result = pb2_game::main_timeline::custom_map_screen::create_custom_map_screen(
        &mut state,
        &mut world,
        &mut level,
        &mut events,
        &mut || 0.0,
    );
    assert_eq!(result, Some(()));
    assert!(
        events
            .0
            .contains(&Event::Screen(ScreenEvent::CustomMapInput(String::new())))
    );
}

/// Leaving the custom map screen for a label with no screen disposes of its
/// clip and alert screen and runs no `StopGame`.
#[test]
fn leaving_the_custom_map_screen_disposes_of_it() {
    let mut state = State::default();
    state.main_timeline_frame = 21.0;
    state.main_timeline.previous_frame = 21.0;
    state.main_timeline.previous_frame_label = PreviousLabel::Label(FrameLabel::Custom);
    let (result, events) = go(&mut state, FrameLabel::Channel);
    assert_eq!(result, Some(()));
    assert_eq!(
        events.0,
        [
            Event::Screen(ScreenEvent::LayersVisible(false)),
            Event::Screen(ScreenEvent::DisposeCustomMapScreen),
        ]
    );
}

/// Entering the name prompt without a nickname asks for one and keeps the
/// empty candidate as the input's initial value.
#[test]
fn entering_the_name_prompt_requests_an_empty_name() {
    let mut state = State::default();
    let (result, events) = go(&mut state, FrameLabel::NamePrompt);
    assert_eq!(result, Some(()));
    assert_eq!(
        events.0,
        [
            Event::Screen(ScreenEvent::LayersVisible(false)),
            Event::Screen(ScreenEvent::CreateNamePromptScreen),
            Event::Screen(ScreenEvent::NamePromptRequest(
                "Enter your name:",
                String::new(),
            )),
        ]
    );
    assert!(state.main_timeline.load_input.nickname.is_empty());
    assert!(state.main_timeline.name_prompt_candidate.is_empty());
    assert!(state.main_timeline.page_timeouts.is_empty());
}

/// A nonempty login parameter fills the nickname and skips the request,
/// leaving a zero-delay timeout to open the menu.
#[test]
fn the_name_prompt_uses_the_login_parameter() {
    let mut state = State::default();
    state.main_timeline.login_parameter = Some(String::from("Alice"));
    let (result, events) = go(&mut state, FrameLabel::NamePrompt);
    assert_eq!(result, Some(()));
    assert_eq!(
        events.0,
        [
            Event::Screen(ScreenEvent::LayersVisible(false)),
            Event::Screen(ScreenEvent::CreateNamePromptScreen),
        ]
    );
    assert_eq!(state.main_timeline.load_input.nickname, "Alice");
    assert_eq!(
        state.main_timeline.page_timeouts,
        [PageTimeout {
            call: PageTimeoutCall::NamePromptDone,
            delay: 0.0,
        }]
    );
}

/// Placeholder answers advance through the suggestions to a random name;
/// accepting that name sets both nicknames, saves and schedules the menu.
#[test]
fn the_name_prompt_advances_placeholders_and_accepts_a_random_name() {
    let mut state = State::default();
    let mut events = Events::default();
    create_name_prompt_screen(&mut state, &mut events);
    let suggestions = [
        "Type Your Name Here",
        "Type Your Name Here!",
        "Type Your Name Here!!",
        "Type Your Name Here!!!",
    ];
    for (index, suggestion) in suggestions.iter().enumerate() {
        let answer = if index == 0 {
            String::new()
        } else {
            String::from(suggestions[index - 1])
        };
        let mut answer_events = Events::default();
        assert_eq!(
            name_prompt_response(&mut state, &mut answer_events, Some(answer)),
            Some(())
        );
        assert_eq!(
            answer_events.0,
            [Event::Screen(ScreenEvent::NamePromptRequest(
                "Enter your name:",
                String::from(*suggestion),
            ))]
        );
    }
    state.draws.push_back(0.0);
    let mut random_events = Events::default();
    assert_eq!(
        name_prompt_response(
            &mut state,
            &mut random_events,
            Some(String::from(suggestions[3])),
        ),
        Some(())
    );
    assert_eq!(
        random_events.0,
        [Event::Screen(ScreenEvent::NamePromptRequest(
            "Enter your name:",
            String::from("The Quantum Quokka"),
        ))]
    );
    let mut accepted_events = Events::default();
    assert_eq!(
        name_prompt_response(
            &mut state,
            &mut accepted_events,
            Some(String::from("The Quantum Quokka")),
        ),
        Some(())
    );
    assert_eq!(accepted_events.0, [Event::SaveGame]);
    assert_eq!(state.main_timeline.mp_nick, "The Quantum Quokka");
    assert_eq!(
        state.main_timeline.load_input.nickname,
        "The Quantum Quokka"
    );
    assert_eq!(
        state.main_timeline.page_timeouts,
        [PageTimeout {
            call: PageTimeoutCall::NamePromptDone,
            delay: 0.0,
        }]
    );
}

/// Cancelling the name request opens the menu without saving, and accepting
/// the current nickname changes only the multiplayer nickname.
#[test]
fn the_name_prompt_cancel_and_unchanged_name_do_not_save() {
    let mut state = State::default();
    let mut events = Events::default();
    assert_eq!(
        name_prompt_response(&mut state, &mut events, None),
        Some(())
    );
    assert!(events.0.is_empty());
    assert_eq!(
        state.main_timeline.page_timeouts,
        [PageTimeout {
            call: PageTimeoutCall::NamePromptDone,
            delay: 0.0,
        }]
    );

    state.main_timeline.page_timeouts.clear();
    state.main_timeline.load_input.nickname = String::from("Alice");
    let mut events = Events::default();
    assert_eq!(
        name_prompt_response(&mut state, &mut events, Some(String::from("Alice"))),
        Some(())
    );
    assert!(events.0.is_empty());
    assert_eq!(state.main_timeline.mp_nick, "Alice");
    assert_eq!(state.main_timeline.load_input.nickname, "Alice");
    assert_eq!(
        state.main_timeline.page_timeouts,
        [PageTimeout {
            call: PageTimeoutCall::NamePromptDone,
            delay: 0.0,
        }]
    );
}

/// The fourth placeholder needs a random draw; without one the original
/// stops.
#[test]
fn the_name_prompt_needs_a_draw_after_the_last_placeholder() {
    let mut state = State::default();
    state.main_timeline.name_prompt_candidate = String::from("Type Your Name Here!!!");
    let mut events = Events::default();
    assert_eq!(
        name_prompt_response(
            &mut state,
            &mut events,
            Some(String::from("Type Your Name Here!!!")),
        ),
        None
    );
    assert!(events.0.is_empty());
    assert!(state.main_timeline.page_timeouts.is_empty());
}

/// Leaving the name prompt for a label with no screen disposes of its clip
/// and runs no `StopGame`.
#[test]
fn leaving_the_name_prompt_disposes_of_it() {
    let mut state = State::default();
    state.main_timeline_frame = 3.0;
    state.main_timeline.previous_frame = 3.0;
    state.main_timeline.previous_frame_label = PreviousLabel::Label(FrameLabel::NamePrompt);
    let (result, events) = go(&mut state, FrameLabel::Channel);
    assert_eq!(result, Some(()));
    assert_eq!(
        events.0,
        [
            Event::Screen(ScreenEvent::LayersVisible(false)),
            Event::Screen(ScreenEvent::DisposeNamePromptScreen),
        ]
    );
}

/// Leaving the credits for `main`: the mission failed screen is made
/// before the credits are disposed of, and no `StopGame` runs.
#[test]
fn leaving_the_credits_disposes_of_them_after_the_new_screen() {
    let mut state = State::default();
    state.sound_mix.nonmute = false;
    state.main_timeline_frame = 9.0;
    state.main_timeline.previous_frame = 9.0;
    state.main_timeline.previous_frame_label = PreviousLabel::Label(FrameLabel::Credits);
    state.draws.push_back(0.999);
    let (result, events) = go(&mut state, FrameLabel::Main);
    assert_eq!(result, Some(()));
    assert_eq!(
        events.0.first(),
        Some(&Event::Screen(ScreenEvent::LayersVisible(false)))
    );
    assert_eq!(
        events.0.get(1),
        Some(&Event::Screen(ScreenEvent::CreateMissionFailedScreen))
    );
    assert_eq!(
        events.0.last(),
        Some(&Event::Screen(ScreenEvent::DisposeCreditsScreen))
    );
    assert_eq!(state.loop_index, 19.0);
}

/// Without an earlier frame change the previous label is `'?'`, so
/// leaving `gaming` that way runs no `StopGame`.
#[test]
fn the_first_frame_change_runs_no_stop_game() {
    let mut state = State::default();
    state.main_timeline_frame = 18.0;
    state.main_timeline.listeners = ALL_LISTENERS;
    let (result, events) = go(&mut state, FrameLabel::Channel);
    assert_eq!(result, Some(()));
    assert_eq!(events.0, [Event::Screen(ScreenEvent::LayersVisible(false))]);
    assert_eq!(state.main_timeline.listeners, ALL_LISTENERS);
}

/// The events of the campaign screen that are not level buttons.
fn without_level_buttons(events: &Events) -> Vec<&Event> {
    events
        .0
        .iter()
        .filter(|event| !matches!(event, Event::Screen(ScreenEvent::CampaignLevelButton(_))))
        .collect()
}

/// The level button of index `level` among the events.
fn level_button(events: &Events, level: f64) -> Option<LevelButton> {
    events.0.iter().find_map(|event| match event {
        Event::Screen(ScreenEvent::CampaignLevelButton(button)) if button.level == level => {
            Some(*button)
        }
        _ => None,
    })
}

/// A campaign completion after 30 levels passed: the game stops, the 42
/// level buttons are made in rows of 21, both heroes' panels show with the
/// first hero's model 52 wrapped to 40, the second's 59 to 61 (67–79) and
/// the head colors 9 and -1 to 0 and 8, then the score of a level of 3032.1
/// ticks shows: `Math.ceil(3032.1/30)=102`, so `str` is `"0:01:42"`; the
/// accuracy `Math.round(7/28*1000)/10=25` (597); the money
/// `Math.ceil((16*8+1)+(1252/347.4)*80)=418` (612), awarded, so the game is
/// saved (625) and saved again at the end.
#[test]
fn a_campaign_completion_shows_the_score() {
    let mut state = playing();
    state.campaign.levels_passed = 30.0;
    state.campaign.cmpg_this_level = 8.0;
    state.campaign.cmpg_money = 100.0;
    state.campaign.award = true;
    state.main_timeline.load_input.nickname = String::from("Hero");
    state.main_timeline.load_input.skin_model =
        vec![CharacterValue::number(52.0), CharacterValue::number(59.0)];
    state.main_timeline.skin_color_head = vec![ScriptValue::Number(9.0), ScriptValue::Number(-1.0)];
    state.fun_time_spend = 3032.1;
    state.fun_eliminated = 16.0;
    state.fun_headshots_made = 1.0;
    state.fun_damage_taken = 347.4;
    state.fun_damage_made = 1252.0;
    state.fun_spent_bullets = 28.0;
    state.fun_nice_bullets = 7.0;
    state.is_fire_held = true;
    state.mp_mode = true;
    let (result, events) = go(&mut state, FrameLabel::Campaign);
    assert_eq!(result, Some(()));
    let buttons = events
        .0
        .iter()
        .filter(|event| matches!(event, Event::Screen(ScreenEvent::CampaignLevelButton(_))))
        .count();
    assert_eq!(buttons, 42);
    assert_eq!(
        level_button(&events, 21.0),
        Some(LevelButton {
            level: 21.0,
            colors: LevelColors::Blue,
            is_open: true,
            horizontal: 0.0,
            vertical: 35.0,
            alpha: 1.0,
        })
    );
    assert_eq!(
        level_button(&events, 41.0),
        Some(LevelButton {
            level: 41.0,
            colors: LevelColors::Green,
            is_open: false,
            horizontal: 700.0,
            vertical: 35.0,
            alpha: 0.5 - 6.0 * 0.1,
        })
    );
    let mut expected = vec![Event::Screen(ScreenEvent::LayersVisible(false))];
    expected.extend(stop_game_events());
    expected.extend([
        Event::Screen(ScreenEvent::CreateCampaignScreen),
        Event::Screen(ScreenEvent::CampaignTexts),
        Event::Screen(ScreenEvent::CampaignHeroPanel(0.0)),
        Event::Screen(ScreenEvent::CampaignHeroFrames {
            hero: 0.0,
            head: CharacterValue::number(40.0),
            body: CharacterValue::number(1.0),
        }),
        Event::Screen(ScreenEvent::CampaignHeroFilters {
            hero: 0.0,
            head: ScriptValue::Number(0.0),
            body: ScriptValue::Undefined,
            arms: ScriptValue::Undefined,
            legs: ScriptValue::Undefined,
        }),
        Event::Screen(ScreenEvent::CampaignHeroPanel(1.0)),
        Event::Screen(ScreenEvent::CampaignHeroFrames {
            hero: 1.0,
            head: CharacterValue::number(61.0),
            body: CharacterValue::number(3.0),
        }),
        Event::Screen(ScreenEvent::CampaignHeroFilters {
            hero: 1.0,
            head: ScriptValue::Number(8.0),
            body: ScriptValue::Undefined,
            arms: ScriptValue::Undefined,
            legs: ScriptValue::Undefined,
        }),
        Event::Screen(ScreenEvent::CampaignButtons),
        Event::Screen(ScreenEvent::CreateCampaignScore),
        Event::Screen(ScreenEvent::HideLevelTitle),
        Event::Screen(ScreenEvent::RewindLevelTitle),
        Event::Screen(ScreenEvent::StageScaleShowAll),
        Event::Screen(ScreenEvent::StageAlignDefault),
        Event::Screen(ScreenEvent::StageQualityHigh),
        Event::Screen(ScreenEvent::StageFocus),
        Event::SaveGame,
        Event::Screen(ScreenEvent::CampaignScoreText(String::from(
            "0:01:42\n\n16\n\n1\n\n347\n\n1252\n\n28\n\n25 %\n\n$418 ",
        ))),
        Event::Screen(ScreenEvent::CampaignScoreCaption(8.0)),
        Event::Screen(ScreenEvent::CampaignHeroName(0.0, String::from("Hero"))),
        Event::Screen(ScreenEvent::CampaignHeroName(1.0, String::from("PROXY"))),
        Event::Screen(ScreenEvent::CampaignMoneyText(100.0)),
        Event::Screen(ScreenEvent::CampaignScoreButtons),
        Event::SaveGame,
    ]);
    assert_eq!(
        without_level_buttons(&events),
        expected.iter().collect::<Vec<_>>()
    );
    assert_stopped(&state);
    assert_eq!(
        state.main_timeline.load_input.skin_model,
        vec![CharacterValue::number(40.0), CharacterValue::number(61.0)]
    );
    assert_eq!(
        state.main_timeline.skin_color_head,
        vec![ScriptValue::Number(0.0), ScriptValue::Number(8.0)]
    );
    assert_eq!(state.xx, 102.0);
    assert_eq!(
        state.str_value,
        Some(StrValue::Text(String::from("0:01:42")))
    );
    assert_eq!(state.i4, 418.0);
    assert!(!state.campaign.award);
    assert!(state.main_timeline.has_char1);
    assert_eq!(state.main_timeline.camp_score_shown, Some(true));
    assert!(!state.is_fire_held);
    assert!(!state.mp_mode);
    assert_eq!(
        state.main_timeline.load_input.match_settings,
        "singleplayer-custom-map"
    );
    assert!(!state.darkness_visible);
    assert_eq!(
        state.main_timeline.previous_frame_label,
        PreviousLabel::Label(FrameLabel::Campaign)
    );
}

/// A level of under 3 ticks hides the score panel and leaves `xx`,
/// `str` and `i4`; with 5 levels passed only the first hero shows,
/// level 7 is locked at half opacity and level 12 fades by one step
/// (296). A level already finished gives no money: shots and damage
/// taken still become 1.
#[test]
fn a_short_level_hides_the_score() {
    let mut state = playing();
    state.campaign.levels_passed = 5.0;
    state.fun_time_spend = 2.0;
    state.xx = 7.0;
    state.i4 = 3.0;
    let (result, events) = go(&mut state, FrameLabel::Campaign);
    assert_eq!(result, Some(()));
    assert_eq!(
        level_button(&events, 5.0).map(|button| button.alpha),
        Some(1.0)
    );
    assert_eq!(
        level_button(&events, 6.0).map(|button| button.alpha),
        Some(0.5)
    );
    assert_eq!(
        level_button(&events, 11.0).map(|button| button.alpha),
        Some(0.5 - 0.1)
    );
    let panels = events
        .0
        .iter()
        .filter(|event| matches!(event, Event::Screen(ScreenEvent::CampaignHeroPanel(_))))
        .count();
    assert_eq!(panels, 1);
    assert!(
        !events
            .0
            .iter()
            .any(|event| matches!(event, Event::Screen(ScreenEvent::CampaignScoreText(_))))
    );
    assert_eq!(state.main_timeline.camp_score_shown, Some(false));
    assert!(!state.main_timeline.has_char1);
    assert_eq!(state.xx, 7.0);
    assert_eq!(state.i4, 3.0);
    assert_eq!(state.fun_spent_bullets, 0.0);

    let mut finished = playing();
    finished.fun_time_spend = 90.0;
    let (result, events) = go(&mut finished, FrameLabel::Campaign);
    assert_eq!(result, Some(()));
    assert_eq!(finished.i4, 0.0);
    assert_eq!(finished.fun_spent_bullets, 1.0);
    assert_eq!(finished.fun_damage_taken, 1.0);
    assert!(
        events
            .0
            .contains(&Event::Screen(ScreenEvent::CampaignScoreText(
                String::from("0:00:03\n\n0\n\n0\n\n0\n\n0\n\n0\n\n0 %\n\n$0 (finished before)")
            )))
    );
}

/// Going to the frame it is at changes nothing (the `debugger`
/// branch).
#[test]
fn the_same_frame_changes_nothing() {
    let mut state = playing();
    let mut events = Events::default();
    let mut world = World::default();
    let mut level = Level::default();
    let result = on_frame_changed(&mut state, &mut world, &mut level, &mut events, &mut || 0.0);
    assert_eq!(result, Some(()));
    assert!(events.0.is_empty());
    assert_eq!(state.main_timeline.listeners, ALL_LISTENERS);
}

/// A frame change inside a frame change throws.
#[test]
fn a_frame_change_inside_a_frame_change_throws() {
    let mut state = playing();
    state.main_timeline.frame_change_locked = true;
    let (result, events) = go(&mut state, FrameLabel::Channel);
    assert_eq!(result, None);
    assert!(events.0.is_empty());
    assert_eq!(state.main_timeline.listeners, ALL_LISTENERS);
}

/// `update_pointer_lock` in a level: `LOCK_CURSOR` 2 asks for
/// unadjusted movement, 1 for a plain lock, 0 for none; an open menu
/// releases the lock; a missing log panel throws only where it is
/// read.
#[test]
fn the_pointer_lock_follows_the_level() {
    let mut state = State::default();
    state.main_timeline_frame = 18.0;
    state.main_timeline.mp_logs_shown = Some(false);
    let cases = [
        (
            2.0,
            vec![Event::Screen(ScreenEvent::RequestPointerLock(true))],
        ),
        (
            1.0,
            vec![Event::Screen(ScreenEvent::RequestPointerLock(false))],
        ),
        (0.0, vec![]),
    ];
    for (lock_cursor, expected) in cases {
        state.main_timeline.lock_cursor = lock_cursor;
        let mut events = Events::default();
        assert_eq!(update_pointer_lock(&state, &mut events), Some(()));
        assert_eq!(events.0, expected);
    }
    state.frame_close.menu_shown = true;
    let mut events = Events::default();
    assert_eq!(update_pointer_lock(&state, &mut events), Some(()));
    assert_eq!(events.0, [Event::Screen(ScreenEvent::ExitPointerLock)]);
    state.frame_close.menu_shown = false;
    state.main_timeline.mp_logs_shown = None;
    assert_eq!(update_pointer_lock(&state, &mut Events::default()), None);
    state.main_timeline_frame = 5.0;
    let mut events = Events::default();
    assert_eq!(update_pointer_lock(&state, &mut events), Some(()));
    assert_eq!(events.0, [Event::Screen(ScreenEvent::ExitPointerLock)]);
}

/// `ResetVol` copies the settings into the transforms while sound is on.
#[test]
fn reset_vol_copies_the_settings_while_sound_is_on() {
    let mut state = State::default();
    state.sound_mix.fx_volume = 0.3;
    state.sound_mix.music_volume = 0.6;
    state.sound_mix.custom_music_volume = 0.9;
    state.sound_mix.master_volume = 0.1;
    state.sound_mix.nonmute = false;
    reset_vol(&mut state);
    assert_eq!(state.sound_mix.master_volume, 0.1);
    assert_eq!(state.sound_mix.vol2_volume, 0.5);
    assert_eq!(state.sound_mix.vol2_custom_volume, 0.5);
    state.sound_mix.nonmute = true;
    reset_vol(&mut state);
    assert_eq!(state.sound_mix.master_volume, 0.3);
    assert_eq!(state.sound_mix.vol2_volume, 0.6);
    assert_eq!(state.sound_mix.vol2_custom_volume, 0.9);
}

/// The cursor's `gotoAndStop` with numbers: from frame 7 on the text shows
/// and the opacity stays; the clip keeps its frame within its 9 frames
/// while the cursor keeps the number.
#[test]
fn the_cursor_goes_to_a_numbered_frame() {
    let mut state = State::default();
    state.crosshair.sprite.alpha = 0.3;
    let mut events = Events::default();
    cursor_go_to_and_stop(&mut state, &mut events, CursorFrame::Number(12.0));
    assert_eq!(state.crosshair.current_frame, 12.0);
    assert_eq!(state.crosshair.sprite.current_frame, 9.0);
    assert_eq!(state.crosshair.sprite.alpha, 0.3);
    cursor_go_to_and_stop(&mut state, &mut events, CursorFrame::Gaming);
    assert_eq!(state.crosshair.current_frame, 7.0);
    assert_eq!(state.crosshair.sprite.current_frame, 7.0);
    assert_eq!(
        events.0,
        [
            Event::Screen(ScreenEvent::CursorTextVisible(true)),
            Event::Screen(ScreenEvent::CursorTextVisible(true)),
        ]
    );
}
