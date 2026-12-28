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

pub mod achievements_screen;
pub mod campaign_screen;
pub mod confirm_screen;
pub mod credits_screen;
pub mod custom_map_screen;
pub mod difficulty_screen;
pub mod equipment_screen;
pub mod events;
pub mod game_scene;
pub mod level_start;
pub mod loading_screen;
pub mod menu_screen;
pub mod name_prompt_screen;
pub mod page;
pub mod screens;
pub mod settings_screen;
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
    /// The anonymous function of the name prompt, set 0 milliseconds
    /// ahead, translated as
    /// [`crate::main_timeline::name_prompt_screen::finish_name_prompt`].
    NamePromptDone,
    /// The main menu's one-millisecond timeout that releases a pressed
    /// button, translated as
    /// [`crate::main_timeline::menu_screen::release_menu_button`].
    MenuReleaseButton,
    /// The main menu's zero-delay timeout that opens its `map` query,
    /// translated as
    /// [`crate::main_timeline::menu_screen::open_menu_map`].
    MenuMapRedirect,
    /// The main menu's 1500-millisecond timeout that clears its hue
    /// readout, translated as
    /// [`crate::main_timeline::menu_screen::clear_menu_hue_text`].
    MenuHueTextReset,
    /// The export tab's three-second timeout that clears its status,
    /// translated as
    /// [`crate::main_timeline::settings_screen::clear_settings_export_status`].
    SettingsExportStatusReset,
    /// The clear-save countdown's one-second timeout, translated as
    /// [`crate::main_timeline::settings_screen::advance_settings_clear_countdown`].
    SettingsClearCountdown,
    /// The anonymous function of `QuickSave.save`, set 0 milliseconds
    /// ahead, translated as [`crate::quick_save::save_now`].
    QuickSave,
    /// The anonymous function of `QuickSave.load`, set 500 milliseconds
    /// ahead, translated as [`crate::page::quick_load::load_now`].
    QuickLoad,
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
    /// `globalThis.camp_score.visible`, the campaign screen's score panel
    /// (Flash `camp_score`), which the keys Escape, Space, Enter and R
    /// read: `None` while the global is `undefined`, before the first
    /// campaign screen.
    pub camp_score_shown: Option<bool>,
    /// `globalThis.char1` exists: the second hero's name text, made by the
    /// first campaign screen built with 30 levels passed and read.
    pub has_char1: bool,
    /// The page's custom-map id parameter, read by the custom map screen;
    /// `None` where the parameter is undefined.
    pub custom_map_parameter: Option<alloc::string::String>,
    /// The page's login parameter, read by the name prompt; `None` where
    /// the parameter is undefined.
    pub login_parameter: Option<alloc::string::String>,
    /// The name prompt's candidate, kept between its asynchronous answers.
    pub name_prompt_candidate: alloc::string::String,
    /// `mp_nick`, the multiplayer nickname; `"me"` where it is declared.
    pub mp_nick: alloc::string::String,
    /// The credits screen's scroll and link closure state.
    pub credits: crate::main_timeline::credits_screen::Credits,
    /// The hero the equipment screen shows, 0 or 1.
    pub equipment_hero: f64,
    /// The main menu's animation and pointer closure state.
    pub menu: crate::main_timeline::menu_screen::Menu,
    /// The settings screen's selected tab, toggle memory and export state.
    pub settings: crate::main_timeline::settings_screen::Settings,
    /// The alert or prompt clip's text, input and return label.
    pub confirm: crate::main_timeline::confirm_screen::Confirm,
    /// The page's `map` query value, read by the main menu's zero-delay
    /// redirect; `None` where it is absent.
    pub menu_map_parameter: Option<alloc::string::String>,
    /// Whether the loader's map parameter still has to open a map from the
    /// main menu; `false` where the page sets it up without the parameter.
    pub menu_parameter_pending: bool,
    /// `this.loaderInfo.url.indexOf(".plazmaburst2.com")!==-1`: the menu
    /// keeps its official-website button on the game's own site.
    pub menu_official_site: bool,
    /// The page keeps the official-website button even away
    /// from the game's own site.
    pub menu_force_official_button: bool,
    /// The game's own cursor follows the mouse.
    pub custom_cursor: bool,
    /// `get_tries`, the number of times the current map load was tried.
    pub map_tries: f64,
    /// Saving to the server failed.
    pub save_sync_failed: bool,
    /// The save was loaded or stored by hand.
    pub save_sync_manual: bool,
    /// The save synchronization retry count.
    pub save_sync_retries: f64,
    /// Whether the campaign's final-assault action is unlocked.
    pub final_assault_unlocked: bool,
    /// Whether the page exposes its redirect tester.
    pub redirect_tester_available: bool,
    /// `skin_color_head`: the heroes' head colors, an index of `clrs`
    /// each, from the save.
    pub skin_color_head: Vec<crate::script_value::ScriptValue>,
    /// `skin_color_body`.
    pub skin_color_body: Vec<crate::script_value::ScriptValue>,
    /// `skin_color_arms`.
    pub skin_color_arms: Vec<crate::script_value::ScriptValue>,
    /// `skin_color_legs`.
    pub skin_color_legs: Vec<crate::script_value::ScriptValue>,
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
            camp_score_shown: None,
            has_char1: false,
            custom_map_parameter: None,
            login_parameter: None,
            name_prompt_candidate: String::new(),
            mp_nick: String::from(
                crate::main_timeline::name_prompt_screen::INITIAL_MULTIPLAYER_NICKNAME,
            ),
            credits: crate::main_timeline::credits_screen::Credits::default(),
            equipment_hero: 0.0,
            menu: crate::main_timeline::menu_screen::Menu::default(),
            settings: crate::main_timeline::settings_screen::Settings::default(),
            confirm: crate::main_timeline::confirm_screen::Confirm::default(),
            menu_map_parameter: None,
            menu_parameter_pending: false,
            menu_official_site: false,
            menu_force_official_button: false,
            custom_cursor: true,
            map_tries: 0.0,
            save_sync_failed: false,
            save_sync_manual: false,
            save_sync_retries: 0.0,
            final_assault_unlocked: false,
            redirect_tester_available: true,
            skin_color_head: Vec::new(),
            skin_color_body: Vec::new(),
            skin_color_arms: Vec::new(),
            skin_color_legs: Vec::new(),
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
/// - on entering `difch`, `custom`, `eq`, `eq2`, `achiv`, `name_prompt`,
///   `menu`, `options`, `MPLobby` or `MPCreateMatch`, its
///   `HUD.Create…Screen` or `HUD.CreateSettings`;
/// - on leaving `custom`, `menu`, `options`, `MPLobby` or `MPCreateMatch`,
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
            crate::main_timeline::loading_screen::create_loading_screen(events);
            crate::main_timeline::screens::start_loading_screen(
                state, world, level, events, clock,
            )?;
        }
        if previous == PreviousLabel::Label(FrameLabel::Loading) {
            crate::main_timeline::loading_screen::dispose_loading_screen(events);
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
            crate::main_timeline::difficulty_screen::create_difficulty_screen(
                state, world, level, events, clock,
            )?;
        }
        if previous == PreviousLabel::Label(FrameLabel::Difficulty) {
            crate::main_timeline::difficulty_screen::dispose_difficulty_screen(events);
        }
        if current == Some(FrameLabel::Main) {
            crate::main_timeline::screens::create_mission_failed_screen(
                state, world, level, events, clock,
            )?;
        }
        if previous == PreviousLabel::Label(FrameLabel::Main) {
            events.push(Event::Screen(ScreenEvent::DisposeMissionFailedScreen));
        }
        change_menu_screens(state, world, level, events, current, previous, clock)?;
        if current == Some(FrameLabel::Credits) {
            crate::main_timeline::screens::create_credits_screen(
                state, world, level, events, clock,
            )?;
        }
        if previous == PreviousLabel::Label(FrameLabel::Credits) {
            crate::main_timeline::credits_screen::dispose_credits_screen(events);
        }
        if let Some(label) = current {
            let is_alert_label = label == FrameLabel::LoginForm
                || label == FrameLabel::NoLoginForm
                || label == FrameLabel::Controls;
            if is_alert_label {
                let text = alloc::format!("Screen \"{}\" is not re-implemented yet", label.name());
                let return_label = match previous {
                    PreviousLabel::Label(previous) => Some(previous),
                    PreviousLabel::Placeholder | PreviousLabel::Undefined => None,
                };
                crate::main_timeline::confirm_screen::create_alert_screen(
                    state,
                    events,
                    text,
                    return_label,
                );
            }
        }
        mouse_move_handler(state);
        state.main_timeline.previous_frame = state.main_timeline_frame;
        state.main_timeline.previous_frame_label = PreviousLabel::from_current(current);
        state.main_timeline.frame_change_locked = false;
    }
    Some(())
}

/// The screens of the labels `custom` to `MPCreateMatch`, between the
/// mission failed screen and the credits.
fn change_menu_screens(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    current: Option<FrameLabel>,
    previous: PreviousLabel,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    if current == Some(FrameLabel::Custom) {
        crate::main_timeline::custom_map_screen::create_custom_map_screen(
            state, world, level, events, clock,
        )?;
    }
    if previous == PreviousLabel::Label(FrameLabel::Custom) {
        crate::main_timeline::custom_map_screen::dispose_custom_map_screen(events);
    }
    if current == Some(FrameLabel::Equipment) {
        crate::main_timeline::equipment_screen::create_equipment_screen(
            state, world, level, events, clock, 0.0,
        )?;
    }
    if previous == PreviousLabel::Label(FrameLabel::Equipment) {
        crate::main_timeline::equipment_screen::dispose_equipment_screen(events);
    }
    if current == Some(FrameLabel::SecondEquipment) {
        crate::main_timeline::equipment_screen::create_equipment_screen(
            state, world, level, events, clock, 1.0,
        )?;
    }
    if previous == PreviousLabel::Label(FrameLabel::SecondEquipment) {
        crate::main_timeline::equipment_screen::dispose_equipment_screen(events);
    }
    if current == Some(FrameLabel::Achievements) {
        crate::main_timeline::achievements_screen::create_achievements_screen(
            state, world, level, events, clock,
        )?;
    }
    if previous == PreviousLabel::Label(FrameLabel::Achievements) {
        crate::main_timeline::achievements_screen::dispose_achievements_screen(events);
    }
    if current == Some(FrameLabel::NamePrompt) {
        crate::main_timeline::name_prompt_screen::create_name_prompt_screen(state, events);
    }
    if previous == PreviousLabel::Label(FrameLabel::NamePrompt) {
        crate::main_timeline::name_prompt_screen::dispose_name_prompt_screen(events);
    }
    if current == Some(FrameLabel::Menu) {
        crate::main_timeline::menu_screen::create_menu_screen(state, world, level, events, clock)?;
    }
    if previous == PreviousLabel::Label(FrameLabel::Menu) {
        crate::main_timeline::menu_screen::dispose_menu_screen(state, events);
    }
    if current == Some(FrameLabel::Options) {
        crate::main_timeline::settings_screen::create_settings(
            state,
            events,
            crate::esc_menu::SettingsKind::Screen,
            None,
        )?;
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
