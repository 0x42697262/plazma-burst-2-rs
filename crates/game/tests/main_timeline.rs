//! Hand-built checks of the main timeline's frame change
//! `stage._onFrameChanged` (game/scripts/flash.js:3423–3559) for the
//! labels a level end reaches, of `StopGame` (frame18.js:1775–1794) and
//! its callees, the loading screen (frame17.js:2–46), the mission failed
//! screen (screens/MissionFailed.js:7–332), the campaign screen
//! (screens/Campaign.js:43–156, 165–537, 543–1075), the credits
//! (screens/Credits.js:181–503), `ResetVol` (frame2.js:43769–43777) and
//! the cursor's `gotoAndStop` (ui.js:501–528). No capture reaches a level
//! end, so each expected value is the original's code written out.
#![cfg(feature = "physics")]
#![expect(
    clippy::float_cmp,
    clippy::field_reassign_with_default,
    reason = "Hand-built states set field by field and compared exactly as the original computes"
)]

use pb2_game::atom::World;
use pb2_game::contact::{Event, Events, State, StrValue};
use pb2_game::main_timeline::campaign_screen::{LevelButton, LevelColors};
use pb2_game::main_timeline::events::ScreenEvent;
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
/// them (frame18.js:1740–1748, frame2.js:1030, 1040).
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
/// with its listeners, the sticker panel, the white
/// flash, the fade clip and the death screen shown, and sound off, so
/// `ResetVol` and `UpdateGravitatorVol` return at once
/// (frame2.js:43771, 43215).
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

/// A custom song that has started playing, so it has a channel
/// (frame2.js:940).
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

/// The events of `StopGame` with no custom song left: `HUD.$сОplp`
/// (GameScene.js:869, 872–909, 919, 920), then `$MМc1Т`, which releases
/// the lock because the label is no longer `gaming` (frame2.js:5499, 5508).
fn stop_game_events() -> [Event; 5] {
    [
        Event::Screen(ScreenEvent::RemoveStickerPanel),
        Event::Screen(ScreenEvent::RemoveGameHud),
        Event::HideHealHint,
        Event::Screen(ScreenEvent::HideNewActive),
        Event::Screen(ScreenEvent::ExitPointerLock),
    ]
}

/// What `StopGame` leaves in the state: no song, no listener
/// (frame2.js:1018–1026, frame18.js:1779–1789), no sticker panel and a
/// transparent flash and fade clip (GameScene.js:870, 916–917).
fn assert_stopped(state: &State) {
    assert_eq!(state.main_timeline.listeners, StageListeners::default());
    assert!(!state.main_timeline.mp_level_started);
    assert_eq!(state.main_timeline.sticker_panel, None);
    assert_eq!(state.whitness_alpha, 0.0);
    assert_eq!(state.respawn.fade_alpha, 0.0);
}

/// `currentFrameLabel` inverts the label table; frame 19 has no label.
/// Each label's text is its key there (flash.js:3384–3409).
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

/// A failure leaves `gaming` for `main`: the game stops (only the custom
/// songs that have a channel are stopped, frame2.js:1013–1016), then the mission
/// failed screen hides the death screen, clears `LAST_ERROR` and picks the
/// tip `i=Math.floor(0.37*20)=7` (MissionFailed.js:160).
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
/// built, the cursor takes frame 6 (ui.js:505–506) and stops at full
/// size and opacity, and the level start waits 40 milliseconds.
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
/// returns at once (frame2.js:38012), then the frame change to `gaming`
/// shows the layers and runs `StartGame`, here on a map text that is not
/// a map: `LoadMap` reports the error and returns `false`, so the level
/// stops again and the timeout that sends the player back is set
/// (frame18.js:1753–1767). The frame change then ends.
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
    assert_eq!(events.0, expected);
    assert_stopped(&state);
}

/// Leaving the credits for `main`: the mission failed screen is made
/// (flash.js:3462) before the credits are disposed of (3514), and no
/// `StopGame` runs.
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

/// Without an earlier frame change the previous label is `'?'`
/// (flash.js:3419), so leaving `gaming` that way runs no `StopGame`.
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
/// level buttons are made in rows of 21 (Campaign.js:298–303), both heroes'
/// panels show (430–431) with the first hero's model 52 wrapped to 40, the
/// second's 59 to 61 (67–79) and the head colors 9 and -1 to 0 and 8
/// (116–119), then the score of a level of 3032.1 ticks shows:
/// `Math.ceil(3032.1/30)=102`, so `str` is `"0:01:42"` (573–585); the
/// accuracy `Math.round(7/28*1000)/10=25` (597); the money
/// `Math.ceil((16*8+1)+(1252/347.4)*80)=418` (612), awarded, so the game is
/// saved (625) and saved again at the end (1074).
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

/// A level of under 3 ticks hides the score panel (Campaign.js:567–568)
/// and leaves `xx`, `str` and `i4`; with 5 levels passed only the first
/// hero shows, level 7 is locked at half opacity and level 12 fades by
/// one step (296). A level already finished gives no money: shots and
/// damage taken still become 1 (605–609).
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

/// Going to the frame it is at changes nothing (the `debugger` branch,
/// flash.js:3555–3558).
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

/// A frame change inside a frame change throws (flash.js:3427–3428).
#[test]
fn a_frame_change_inside_a_frame_change_throws() {
    let mut state = playing();
    state.main_timeline.frame_change_locked = true;
    let (result, events) = go(&mut state, FrameLabel::Channel);
    assert_eq!(result, None);
    assert!(events.0.is_empty());
    assert_eq!(state.main_timeline.listeners, ALL_LISTENERS);
}

/// `$MМc1Т` in a level: `LOCK_CURSOR` 2 asks for unadjusted movement,
/// 1 for a plain lock, 0 for none; an open menu releases the lock; a
/// missing log panel throws only where it is read.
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
