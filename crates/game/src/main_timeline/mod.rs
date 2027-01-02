//! The main timeline's frame change `stage._onFrameChanged`: each
//! `gotoAndStop` of the stage to a label stops the game when it leaves
//! `gaming`, then builds the screen of the new label and disposes of the
//! old one. The globals it and its callees write that [`State`] did not
//! hold are in [`MainTimeline`]; what they show is
//! [`crate::main_timeline::events::ScreenEvent`].
use crate::atom::World;
use crate::contact::{Event, Events, State};
use crate::main_timeline::events::ScreenEvent;
use crate::map_load::level::Level;
use alloc::string::String;
use alloc::vec::Vec;

pub mod campaign_screen;
pub mod events;
pub mod game_scene;
pub mod level_start;
pub mod menu_screens;
pub mod page;
pub mod screens;
pub mod start_game;
pub mod stop_game;

/// A label of the main timeline, a key of `frame_to_label`, which the
/// stage's `label_to_frame` is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameLabel {
    /// `startup`, frame 1.
    Startup,
    /// `intro`, frame 2.
    Intro,
    /// `name_prompt`, frame 3.
    NamePrompt,
    /// `menu`, frame 4.
    Menu,
    /// `main`, frame 5: the mission failed screen.
    Main,
    /// `campaign`, frame 6.
    Campaign,
    /// `eq`, frame 7.
    Equipment,
    /// `eq2`, frame 8.
    SecondEquipment,
    /// `credits`, frame 9.
    Credits,
    /// `nologinform`, frame 10.
    NoLoginForm,
    /// `loginform`, frame 11.
    LoginForm,
    /// `controls`, frame 12.
    Controls,
    /// `options`, frame 13.
    Options,
    /// `mp_root`, frame 14.
    MultiplayerRoot,
    /// `channel`, frame 15.
    Channel,
    /// `room`, frame 16.
    Room,
    /// `loading`, frame 17.
    Loading,
    /// `gaming`, frame 18: a level plays.
    Gaming,
    /// `difch`, frame 20.
    Difficulty,
    /// `custom`, frame 21.
    Custom,
    /// `achiv`, frame 22.
    Achievements,
    /// `ads`, frame 23.
    Ads,
    /// `export_progress`, frame 24.
    ExportProgress,
    /// `MPLobby`, frame 25.
    MultiplayerLobby,
    /// `MPCreateMatch`, frame 26.
    MultiplayerCreateMatch,
    /// `absolutely_nothing`, frame 100.
    AbsolutelyNothing,
}

impl FrameLabel {
    /// Every label, in the order of `FrameLabel::frame`.
    const ALL: [Self; 26] = [
        Self::Startup,
        Self::Intro,
        Self::NamePrompt,
        Self::Menu,
        Self::Main,
        Self::Campaign,
        Self::Equipment,
        Self::SecondEquipment,
        Self::Credits,
        Self::NoLoginForm,
        Self::LoginForm,
        Self::Controls,
        Self::Options,
        Self::MultiplayerRoot,
        Self::Channel,
        Self::Room,
        Self::Loading,
        Self::Gaming,
        Self::Difficulty,
        Self::Custom,
        Self::Achievements,
        Self::Ads,
        Self::ExportProgress,
        Self::MultiplayerLobby,
        Self::MultiplayerCreateMatch,
        Self::AbsolutelyNothing,
    ];

    /// `label_to_frame[label]`.
    #[must_use]
    pub fn frame(self) -> f64 {
        match self {
            Self::Startup => 1.0,
            Self::Intro => 2.0,
            Self::NamePrompt => 3.0,
            Self::Menu => 4.0,
            Self::Main => 5.0,
            Self::Campaign => 6.0,
            Self::Equipment => 7.0,
            Self::SecondEquipment => 8.0,
            Self::Credits => 9.0,
            Self::NoLoginForm => 10.0,
            Self::LoginForm => 11.0,
            Self::Controls => 12.0,
            Self::Options => 13.0,
            Self::MultiplayerRoot => 14.0,
            Self::Channel => 15.0,
            Self::Room => 16.0,
            Self::Loading => 17.0,
            Self::Gaming => 18.0,
            Self::Difficulty => 20.0,
            Self::Custom => 21.0,
            Self::Achievements => 22.0,
            Self::Ads => 23.0,
            Self::ExportProgress => 24.0,
            Self::MultiplayerLobby => 25.0,
            Self::MultiplayerCreateMatch => 26.0,
            Self::AbsolutelyNothing => 100.0,
        }
    }

    /// The label's text, the key of `frame_to_label`, which
    /// `stage.currentFrameLabel` returns.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Startup => "startup",
            Self::Intro => "intro",
            Self::NamePrompt => "name_prompt",
            Self::Menu => "menu",
            Self::Main => "main",
            Self::Campaign => "campaign",
            Self::Equipment => "eq",
            Self::SecondEquipment => "eq2",
            Self::Credits => "credits",
            Self::NoLoginForm => "nologinform",
            Self::LoginForm => "loginform",
            Self::Controls => "controls",
            Self::Options => "options",
            Self::MultiplayerRoot => "mp_root",
            Self::Channel => "channel",
            Self::Room => "room",
            Self::Loading => "loading",
            Self::Gaming => "gaming",
            Self::Difficulty => "difch",
            Self::Custom => "custom",
            Self::Achievements => "achiv",
            Self::Ads => "ads",
            Self::ExportProgress => "export_progress",
            Self::MultiplayerLobby => "MPLobby",
            Self::MultiplayerCreateMatch => "MPCreateMatch",
            Self::AbsolutelyNothing => "absolutely_nothing",
        }
    }

    /// `stage.currentFrameLabel`: the label whose frame is `frame`, `None`
    /// for `undefined`. The getter inverts `label_to_frame` once into
    /// `frame_to_label`; no two labels share a frame.
    #[must_use]
    #[expect(clippy::float_cmp, reason = "A property key matches exactly")]
    pub fn from_frame(frame: f64) -> Option<Self> {
        Self::ALL.into_iter().find(|label| label.frame() == frame)
    }
}

/// `stage.props.____previousFrameLabel`: `'?'` where it is set up, then
/// the `currentFrameLabel` of the last frame change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PreviousLabel {
    /// `'?'`.
    #[default]
    Placeholder,
    /// `undefined`: the frame had no label.
    Undefined,
    /// A label.
    Label(FrameLabel),
}

impl PreviousLabel {
    /// The value `stage.currentFrameLabel` stores.
    fn from_current(label: Option<FrameLabel>) -> Self {
        match label {
            None => Self::Undefined,
            Some(found) => Self::Label(found),
        }
    }
}

/// Which listeners of the level are registered: none at page load; the level
/// start `StartGame` adds the six of the stage
/// ([`crate::main_timeline::start_game`]) and `StartGameTimer`
/// ([`crate::map_load::finish`]) the frame handler and the right button.
/// [`crate::main_timeline::stop_game`] removes them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Each flag is one listener of the original"
)]
pub struct StageListeners {
    /// `MOUSE_DOWN` with `mouse_down`.
    pub mouse_down: bool,
    /// `MOUSE_UP` with `m_release`.
    pub mouse_up: bool,
    /// `MOUSE_WHEEL` with `mouse_wheel`.
    pub mouse_wheel: bool,
    /// `MOUSE_OVER` with `mov2`.
    pub mouse_over: bool,
    /// `ACTIVATE` with `mouse_move_listener`.
    pub activate: bool,
    /// `DEACTIVATE` with `mouse_leave_listener`.
    pub deactivate: bool,
    /// The root's `ENTER_FRAME` with the frame handler `on_enter_frame`:
    /// whether the page runs [`crate::frame::on_enter_frame`].
    pub enter_frame: bool,
    /// The stage's `RIGHT_MOUSE_DOWN` with `r_down`.
    pub right_mouse_down: bool,
}

/// A function the page's `setTimeout` runs later.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageTimeoutCall {
    /// The anonymous function of `start_level_after_loading`, translated
    /// as [`crate::main_timeline::screens::start_level_after_loading`].
    StartLevelAfterLoading,
    /// The anonymous function of `start_game`, which a level start without
    /// screen fade effects sets 100 milliseconds ahead:
    /// [`crate::main_timeline::events::ScreenEvent::DarknessShrunk`].
    ShrinkDarkness,
    /// The anonymous function of `start_game`, which a level that did not
    /// load sets 0 milliseconds ahead, translated as
    /// [`crate::main_timeline::start_game::leave_failed_level`].
    LeaveFailedLevel,
    /// The anonymous function of `award_level_badge`, which every map
    /// load sets 2 seconds ahead, translated as
    /// [`crate::badge::award_level_badge`].
    AwardLevelBadge,
    /// The anonymous function of `QuickSave.save`, set 0 milliseconds
    /// ahead, translated as [`crate::quick_save::save_now`].
    QuickSave,
    /// The anonymous function of `QuickSave.load`, set 500 milliseconds
    /// ahead, translated as [`crate::page::quick_load::load_now`].
    QuickLoad,
    /// The function `custom_song_play` gives `setInterval` every 16
    /// milliseconds, with the closure of this handle
    /// ([`crate::custom_song::SongFade`]), translated as
    /// [`crate::custom_song::fade_tick`]. It runs again until it clears
    /// its interval.
    SongFade(u32),
    /// The anonymous function of `upload_screenshot`, set `delay`
    /// milliseconds ahead when a screenshot is taken, translated as
    /// [`crate::screenshot::screenshot_ready`].
    ScreenshotReady,
    /// The anonymous function of `maybe_info_update_for`, set 3 seconds
    /// ahead with the index of a character, translated as
    /// [`crate::experience::forget_player_info`].
    ForgetPlayerInfo(usize),
    /// The 0 ms timeout after the name prompt screen completes, transitioning
    /// to the main menu.
    NamePromptContinue,
}

impl PageTimeoutCall {
    /// Whether the page runs it again every `delay` milliseconds
    /// (`setInterval`) instead of once.
    #[must_use]
    pub fn is_interval(self) -> bool {
        match self {
            Self::SongFade(_) => true,
            Self::StartLevelAfterLoading
            | Self::ShrinkDarkness
            | Self::LeaveFailedLevel
            | Self::AwardLevelBadge
            | Self::ScreenshotReady
            | Self::ForgetPlayerInfo(_)
            | Self::QuickSave
            | Self::QuickLoad
            | Self::NamePromptContinue => false,
        }
    }
}

/// One pending `setTimeout(f, delay)` of the page. The page runs `f` as
/// its own task once `delay` milliseconds have passed; the caller does
/// so and removes the entry.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageTimeout {
    /// `f`.
    pub call: PageTimeoutCall,
    /// `delay`, in milliseconds.
    pub delay: f64,
}

/// The globals of the frame change and its callees that no other field
/// of [`State`] holds.
#[derive(Debug, Clone, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Each flag is a global of the original"
)]
pub struct MainTimeline {
    /// `stage.props.__previousFrame`: -1 where it is set up, then
    /// the frame of the last frame change.
    pub previous_frame: f64,
    /// `stage.props.____previousFrameLabel`.
    pub previous_frame_label: PreviousLabel,
    /// `frame_change_locked`: `false` where it is declared, `true` while a
    /// frame change runs.
    pub frame_change_locked: bool,
    /// `game.visible`, read by the sound code: a display object starts
    /// shown.
    pub game_visible: bool,
    /// `momove`: the mouse moved since the stage's frame listener last
    /// looked; `false` where it is declared.
    pub momove: bool,
    /// The level's listeners.
    pub listeners: StageListeners,
    /// `mp_level_started`: a multiplayer level started, so the position
    /// reports of the original are sent; `false` where it is declared,
    /// `true` at 14374.
    pub mp_level_started: bool,
    /// `globalThis.sticker_panel`, the sticker panel the Alt key shows:
    /// `None` while it is `undefined` or `null`, else its `visible`.
    pub sticker_panel: Option<bool>,
    /// `globalThis.log_panel.visible`, the multiplayer log panel:
    /// `None` while the global is `undefined`, before the level's
    /// HUD is made.
    pub mp_logs_shown: Option<bool>,
    /// The setting `LOCK_CURSOR`: 0 where it is declared.
    pub lock_cursor: f64,
    /// The page's pending `setTimeout` calls.
    pub page_timeouts: Vec<PageTimeout>,
    /// The page's timeouts `clearTimeout` cancelled since the page last
    /// took them ([`crate::page::Game::take_timeouts`]).
    pub cleared_timeouts: Vec<PageTimeoutCall>,
    /// The page guard was set up again by a quick load: the function
    /// `restart_page_guard` of `globalThis` is the one whose `Restart` is
    /// `null`. `false` from the page's load, where `Restart` is the
    /// guard's setup.
    pub page_guard_restarted: bool,
    /// The guard's closure variable `last_scan`: `Date.now()` where the
    /// guard was last set up; 0 here before the first quick load, as the
    /// page's own setup is not translated.
    pub page_guard_started_at: f64,
    /// The globals the level start writes that no other field holds.
    pub level_start: crate::main_timeline::level_start::LevelStart,
    /// The globals `LoadMap` reads that no other field holds, which the
    /// level start passes it.
    pub load_input: crate::map_load::LoadInput,
    /// Whether the shared map loader has its completion and failure listeners.
    pub map_request_listening: bool,
    /// The optional map name in the page's loader parameters.
    pub custom_map_parameter: Option<String>,
    /// The map field of the current custom map screen, absent after disposal.
    pub custom_map_input: Option<String>,
    /// `globalThis.camp_score.visible`, the campaign screen's score panel
    /// (Flash `camp_score`), which the keys Escape, Space, Enter and R
    /// read: `None` while the global is `undefined`, before the first
    /// campaign screen.
    pub camp_score_shown: Option<bool>,
    /// `globalThis.char1` exists: the second hero's name text, made by the
    /// first campaign screen built with 30 levels passed and read.
    pub has_char1: bool,
    /// `skin_color_head`: the heroes' head colors, an index of `clrs`
    /// each, from the save.
    pub skin_color_head: Vec<crate::script_value::ScriptValue>,
    /// `skin_color_body`.
    pub skin_color_body: Vec<crate::script_value::ScriptValue>,
    /// `skin_color_arms`.
    pub skin_color_arms: Vec<crate::script_value::ScriptValue>,
    /// `skin_color_legs`.
    pub skin_color_legs: Vec<crate::script_value::ScriptValue>,
    /// Main menu background hue rotation angle in degrees (`-180..=180`).
    pub menu_hue: f64,
    /// Active hero index on the equipment screen (`0.0` or `1.0`).
    pub active_equipment_hero: f64,
    /// Current text inside the name prompt dialog while open.
    pub name_prompt_input: Option<String>,
    /// Sanitized terminal prompt line displayed on the main menu.
    pub menu_prompt_text: String,
    /// Selected custom map identifier passed from custom map to difficulty.
    pub custom_map_name: String,
    /// Active tab index (`0..5`) on the settings screen.
    pub settings_tab: usize,
    /// Performance overlay mode (`1 = no`, `2 = only in demo`, `3 = yes`).
    pub show_performance_information: f64,
    /// Fullscreen preference (`0 = F11`, `1 = never`, `2 = always`).
    pub fullscreen_mode: f64,
    /// Sprite detail setting (`0 = 25%`, `1 = 100%`, `2 = 200%`, `3 = 400%`).
    pub sprite_details: f64,
    /// Whether the death beep plays.
    pub beep_on_death: bool,
    /// Whether the low health beep plays.
    pub beep_on_low_health: bool,
    /// Hit sound mode (`0 = off`, `1 = on`).
    pub hit_sounds: f64,
    /// Whether mouse wheel weapon switching is enabled.
    pub mouse_wheel_enabled: bool,
    /// Whether mouse wheel weapon switching is rate-limited.
    pub overscroll: bool,
    /// Multiplayer connection server selector (`1 = main`, `2 = alt`).
    pub connection_server_id: f64,
    /// Whether multiplayer chat censorship is enabled.
    pub censorship: bool,
}

impl Default for MainTimeline {
    fn default() -> Self {
        Self {
            previous_frame: NO_PREVIOUS_FRAME,
            previous_frame_label: PreviousLabel::Placeholder,
            frame_change_locked: false,
            game_visible: true,
            momove: false,
            listeners: StageListeners::default(),
            mp_level_started: false,
            sticker_panel: None,
            mp_logs_shown: None,
            lock_cursor: 0.0,
            page_timeouts: Vec::new(),
            cleared_timeouts: Vec::new(),
            page_guard_restarted: false,
            page_guard_started_at: 0.0,
            level_start: crate::main_timeline::level_start::LevelStart::default(),
            load_input: crate::map_load::LoadInput::default(),
            map_request_listening: false,
            custom_map_parameter: None,
            custom_map_input: None,
            camp_score_shown: None,
            has_char1: false,
            skin_color_head: Vec::new(),
            skin_color_body: Vec::new(),
            skin_color_arms: Vec::new(),
            skin_color_legs: Vec::new(),
            menu_hue: 0.0,
            active_equipment_hero: 0.0,
            name_prompt_input: None,
            menu_prompt_text: String::new(),
            custom_map_name: String::new(),
            settings_tab: 0,
            show_performance_information: 2.0,
            fullscreen_mode: 0.0,
            sprite_details: 2.0,
            beep_on_death: true,
            beep_on_low_health: true,
            hit_sounds: 0.0,
            mouse_wheel_enabled: true,
            overscroll: false,
            connection_server_id: 1.0,
            censorship: false,
        }
    }
}

/// `stage.props.__previousFrame` before any frame change.
const NO_PREVIOUS_FRAME: f64 = -1.0;

/// `gotoAndStop(label)` of the stage: it takes the label's frame, then
/// runs its frame change. `clock` is `getTimer()`.
///
/// # Incomplete
/// See [`on_frame_changed`].
pub fn go_to_and_stop(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    label: FrameLabel,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    state.main_timeline_frame = label.frame();
    on_frame_changed(state, world, level, events, clock)
}

/// The stage's frame change: when the frame differs from the last one, it
/// stops the game on leaving `gaming`, makes the new label's screen and
/// disposes of the old one's, then marks the mouse as moved. `None` where
/// the original throws: a frame change inside a frame change.
///
/// # Incomplete
/// Not translated, so this returns `None` where the original reaches
/// them (none on leaving `gaming` for `main`, `channel`, `loading` or
/// `credits`):
/// - on entering `startup`, `onFrame1`;
/// - on entering `gaming`, the parts of `StartGame`
///   [`crate::main_timeline::start_game::start_game`] does not translate;
/// - on entering `difch`, `eq`, `eq2`, `achiv`, `name_prompt`,
///   `menu`, `options`, `MPLobby` or `MPCreateMatch`, its
///   `HUD.Create…Screen` or `HUD.CreateSettings`;
/// - on leaving `menu`, `options`, `MPLobby` or `MPCreateMatch`,
///   its `HUD.Dispose…Screen` or `HUD.DisposeSettings`, which close the
///   alert screen, save the settings or remove listeners;
/// - on entering `loginform`, `nologinform` or `controls`,
///   `HUD.CreateAlertScreen`.
#[expect(clippy::float_cmp, reason = "The original compares with `!==`")]
pub fn on_frame_changed(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    if state.main_timeline.previous_frame != state.main_timeline_frame {
        if state.main_timeline.frame_change_locked {
            return None;
        }
        state.main_timeline.frame_change_locked = true;
        let current = FrameLabel::from_frame(state.main_timeline_frame);
        let previous = state.main_timeline.previous_frame_label;
        let is_gaming = current == Some(FrameLabel::Gaming);
        events.push(Event::Screen(ScreenEvent::LayersVisible(is_gaming)));
        state.main_timeline.game_visible = is_gaming;
        if current == Some(FrameLabel::Startup) {
            return None;
        }
        if current == Some(FrameLabel::Gaming) {
            crate::main_timeline::start_game::start_game(state, world, level, events, clock)
                .ok()?;
        }
        if previous == PreviousLabel::Label(FrameLabel::Gaming) {
            crate::main_timeline::stop_game::stop_game(state, level, events)?;
        }
        if current == Some(FrameLabel::Loading) {
            events.push(Event::Screen(ScreenEvent::CreateLoadingScreen));
            crate::main_timeline::screens::start_loading_screen(
                state, world, level, events, clock,
            )?;
        }
        if previous == PreviousLabel::Label(FrameLabel::Loading) {
            events.push(Event::Screen(ScreenEvent::DisposeLoadingScreen));
        }
        if current == Some(FrameLabel::Campaign) {
            crate::main_timeline::campaign_screen::create_campaign_screen(
                state, world, level, events, clock,
            )?;
        }
        if previous == PreviousLabel::Label(FrameLabel::Campaign) {
            events.push(Event::Screen(ScreenEvent::DisposeCampaignScreen));
        }
        if current == Some(FrameLabel::Difficulty) {
            crate::main_timeline::menu_screens::create_difficulty_screen(
                state, world, level, events, clock,
            )?;
        }
        if previous == PreviousLabel::Label(FrameLabel::Difficulty) {
            events.push(Event::Screen(ScreenEvent::DisposeDifficultyScreen));
        }
        if current == Some(FrameLabel::Main) {
            crate::main_timeline::screens::create_mission_failed_screen(
                state, world, level, events, clock,
            )?;
        }
        if previous == PreviousLabel::Label(FrameLabel::Main) {
            events.push(Event::Screen(ScreenEvent::DisposeMissionFailedScreen));
        }
        if current == Some(FrameLabel::Custom) {
            crate::main_timeline::screens::create_custom_map_screen(
                state, world, level, events, clock,
            )?;
        }
        if previous == PreviousLabel::Label(FrameLabel::Custom) {
            events.push(Event::Screen(ScreenEvent::DisposeCustomMapScreen));
            state.main_timeline.custom_map_input = None;
        }
        change_menu_screens(state, world, level, events, current, previous, clock)?;
        if current == Some(FrameLabel::Credits) {
            crate::main_timeline::screens::create_credits_screen(
                state, world, level, events, clock,
            )?;
        }
        if previous == PreviousLabel::Label(FrameLabel::Credits) {
            events.push(Event::Screen(ScreenEvent::DisposeCreditsScreen));
        }
        let is_alert_label = current == Some(FrameLabel::LoginForm)
            || current == Some(FrameLabel::NoLoginForm)
            || current == Some(FrameLabel::Controls);
        if is_alert_label {
            return None;
        }
        mouse_move_handler(state);
        state.main_timeline.previous_frame = state.main_timeline_frame;
        state.main_timeline.previous_frame_label = PreviousLabel::from_current(current);
        state.main_timeline.frame_change_locked = false;
    }
    Some(())
}

/// The screens of the labels `eq` to `MPCreateMatch`, between the
/// custom map screen and the credits.
fn change_menu_screens(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    current: Option<FrameLabel>,
    previous: PreviousLabel,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    if current == Some(FrameLabel::Equipment) {
        crate::main_timeline::menu_screens::create_equipment_screen(
            state, world, level, events, 0.0, clock,
        )?;
    }
    if previous == PreviousLabel::Label(FrameLabel::Equipment) {
        events.push(Event::Screen(ScreenEvent::DisposeEquipmentScreen));
    }
    if current == Some(FrameLabel::SecondEquipment) {
        crate::main_timeline::menu_screens::create_equipment_screen(
            state, world, level, events, 1.0, clock,
        )?;
    }
    if previous == PreviousLabel::Label(FrameLabel::SecondEquipment) {
        events.push(Event::Screen(ScreenEvent::DisposeEquipmentScreen));
    }
    if current == Some(FrameLabel::Achievements) {
        crate::main_timeline::menu_screens::create_achievements_screen(
            state, world, level, events, clock,
        )?;
    }
    if previous == PreviousLabel::Label(FrameLabel::Achievements) {
        events.push(Event::Screen(ScreenEvent::DisposeAchievementsScreen));
    }
    if current == Some(FrameLabel::NamePrompt) {
        crate::main_timeline::menu_screens::create_name_prompt_screen(state, events)?;
    }
    if previous == PreviousLabel::Label(FrameLabel::NamePrompt) {
        events.push(Event::Screen(ScreenEvent::DisposeNamePromptScreen));
    }
    if current == Some(FrameLabel::Menu) {
        crate::main_timeline::menu_screens::create_menu_screen(state, world, level, events, clock)?;
    }
    if previous == PreviousLabel::Label(FrameLabel::Menu) {
        crate::main_timeline::menu_screens::dispose_menu_screen(events);
    }
    if current == Some(FrameLabel::Options) {
        crate::main_timeline::menu_screens::create_settings_screen(state, events)?;
    }
    if previous == PreviousLabel::Label(FrameLabel::Options) {
        crate::esc_menu::dispose_settings(state, events, clock)?;
    }
    if current == Some(FrameLabel::MultiplayerLobby) {
        return None;
    }
    if previous == PreviousLabel::Label(FrameLabel::MultiplayerLobby) {
        return None;
    }
    if current == Some(FrameLabel::MultiplayerCreateMatch) {
        return None;
    }
    if previous == PreviousLabel::Label(FrameLabel::MultiplayerCreateMatch) {
        return None;
    }
    Some(())
}

/// `mouseMoveHandler()`: the mouse counts as moved.
pub fn mouse_move_handler(state: &mut State) {
    state.main_timeline.momove = true;
}
