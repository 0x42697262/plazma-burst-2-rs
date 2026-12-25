//! The main timeline's frame change `stage._onFrameChanged`
//! (game/scripts/flash.js:3414–3559): each `gotoAndStop` of the stage to
//! a label stops the game when it leaves `gaming`, then builds the screen
//! of the new label and disposes of the old one. The globals it and its
//! callees write that [`State`] did not hold are in [`MainTimeline`]; what
//! they show is [`crate::main_timeline::events::ScreenEvent`].
use crate::atom::World;
use crate::contact::{Event, Events, State};
use crate::main_timeline::events::ScreenEvent;
use crate::map_load::level::Level;
use alloc::vec::Vec;

pub mod campaign_screen;
pub mod events;
pub mod game_scene;
pub mod level_start;
pub mod page;
pub mod screens;
pub mod start_game;
pub mod stop_game;

/// A label of the main timeline, a key of `frame_to_label`, which the
/// stage's `label_to_frame` is.
///
/// Original: literals, game/scripts/flash.js:3383–3412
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
    /// Every label, in the order of flash.js:3384–3409.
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
    ///
    /// Original: `frame_to_label`, game/scripts/flash.js:3384–3409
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
    ///
    /// Original: `frame_to_label`, game/scripts/flash.js:3384–3409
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
    /// `frame_to_label` (flash.js:954–961); no two labels share a frame.
    ///
    /// Original: `get currentFrameLabel`, game/scripts/flash.js:952–967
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
    /// `'?'` (flash.js:3419).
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

/// Which listeners of the level are registered: none at page load; the
/// level start `StartGame` adds the six of the stage
/// (game/scripts/frame18.js:1740–1748, [`crate::main_timeline::start_game`])
/// and `StartGameTimer` (`$НОHAM`, frame2.js:1028–1041,
/// [`crate::map_load::finish`]) the frame handler and the right button.
/// [`crate::main_timeline::stop_game`] removes them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Each flag is one listener of the original"
)]
pub struct StageListeners {
    /// `MOUSE_DOWN` with `$1ТoОH` (frame2.js:27839).
    pub mouse_down: bool,
    /// `MOUSE_UP` with `m_release` (`$МAсAT`, frame2.js:28108).
    pub mouse_up: bool,
    /// `MOUSE_WHEEL` with `$ТeMeI` (frame2.js:27625).
    pub mouse_wheel: bool,
    /// `MOUSE_OVER` with `mov2` (`$AА1Нl`, frame2.js:28113).
    pub mouse_over: bool,
    /// `ACTIVATE` with `mouse_move_listener` (`$eTОрH`, frame2.js:28146).
    pub activate: bool,
    /// `DEACTIVATE` with `mouse_leave_listener` (`$pрOсО`, frame2.js:28120).
    pub deactivate: bool,
    /// The root's `ENTER_FRAME` with the frame handler `on_enter_frame`
    /// (`$cHIIH`): whether the page runs [`crate::frame::on_enter_frame`].
    pub enter_frame: bool,
    /// The stage's `RIGHT_MOUSE_DOWN` with `r_down` (`$TМpc0`).
    pub right_mouse_down: bool,
}

/// A function the page's `setTimeout` runs later.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageTimeoutCall {
    /// The anonymous function of game/scripts/frame17.js:31–39, translated
    /// as [`crate::main_timeline::screens::start_level_after_loading`].
    StartLevelAfterLoading,
    /// The anonymous function of game/scripts/frame18.js:1113–1117, which
    /// a level start without screen fade effects sets 100 milliseconds
    /// ahead: [`crate::main_timeline::events::ScreenEvent::DarknessShrunk`].
    ShrinkDarkness,
    /// The anonymous function of frame18.js:1757–1767, which a level that
    /// did not load sets 0 milliseconds ahead, translated as
    /// [`crate::main_timeline::start_game::leave_failed_level`].
    LeaveFailedLevel,
    /// The anonymous function of frame2.js:10597–10607, which every map
    /// load sets 2 seconds ahead, translated as
    /// [`crate::badge::award_level_badge`].
    AwardLevelBadge,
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
    /// `stage.props.__previousFrame`: -1 where it is set up
    /// (flash.js:3418), then the frame of the last frame change.
    pub previous_frame: f64,
    /// `stage.props.____previousFrameLabel`.
    pub previous_frame_label: PreviousLabel,
    /// `frame_change_locked`: `false` where it is declared (flash.js:3421),
    /// `true` while a frame change runs.
    pub frame_change_locked: bool,
    /// `game.visible`, read by the sound code (frame2.js:3655, 3726): a
    /// display object starts shown (flash.js:666).
    pub game_visible: bool,
    /// `momove` (`$AlОIО`): the mouse moved since the stage's frame
    /// listener last looked (frame2.js:3878–3880); `false` where it is
    /// declared (3807).
    pub momove: bool,
    /// The level's listeners.
    pub listeners: StageListeners,
    /// `$1IHOН`: a multiplayer level started, so the position reports of
    /// game/scripts/libs/flash.js:441 are sent; `false` where it is
    /// declared (frame2.js:10514), `true` at 14374.
    pub mp_level_started: bool,
    /// `globalThis.$Teрр0`, the sticker panel the Alt key shows
    /// (frame2.js:26150–26153, GameScene.js:256–303): `None` while it is
    /// `undefined` or `null`, else its `visible`.
    pub sticker_panel: Option<bool>,
    /// `globalThis.$сcТAс.visible`, the multiplayer log panel
    /// (GameScene.js:594–595, 163): `None` while the global is
    /// `undefined`, before the level's HUD is made.
    pub mp_logs_shown: Option<bool>,
    /// The setting `LOCK_CURSOR`: 0 where it is declared (frame2.js:1144).
    pub lock_cursor: f64,
    /// The page's pending `setTimeout` calls.
    pub page_timeouts: Vec<PageTimeout>,
    /// The globals the level start writes that no other field holds.
    pub level_start: crate::main_timeline::level_start::LevelStart,
    /// The globals `LoadMap` reads that no other field holds, which the
    /// level start passes it.
    pub load_input: crate::map_load::LoadInput,
    /// `globalThis.$cМТpТо.visible`, the campaign screen's score panel
    /// (Flash `camp_score`), which the keys Escape, Space, Enter and R read
    /// (game/scripts/main.js:1415, 1440): `None` while the global is
    /// `undefined`, before the first campaign screen
    /// (screens/Campaign.js:472).
    pub camp_score_shown: Option<bool>,
    /// `globalThis.char1` exists: the second hero's name text, made by the
    /// first campaign screen built with 30 levels passed
    /// (screens/Campaign.js:364, 430) and read at Campaign.js:710.
    pub has_char1: bool,
    /// `skin_color_head` (frame2.js:2476): the heroes' head colors, an
    /// index of `clrs` each, from the save (2902).
    pub skin_color_head: Vec<crate::script_value::ScriptValue>,
    /// `skin_color_body` (frame2.js:2477).
    pub skin_color_body: Vec<crate::script_value::ScriptValue>,
    /// `skin_color_arms` (frame2.js:2478).
    pub skin_color_arms: Vec<crate::script_value::ScriptValue>,
    /// `skin_color_legs` (frame2.js:2479).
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
            level_start: crate::main_timeline::level_start::LevelStart::default(),
            load_input: crate::map_load::LoadInput::default(),
            camp_score_shown: None,
            has_char1: false,
            skin_color_head: Vec::new(),
            skin_color_body: Vec::new(),
            skin_color_arms: Vec::new(),
            skin_color_legs: Vec::new(),
        }
    }
}

/// `stage.props.__previousFrame` before any frame change.
///
/// Original: literal, game/scripts/flash.js:3418–3418
const NO_PREVIOUS_FRAME: f64 = -1.0;

/// `gotoAndStop(label)` of the stage: it takes the label's frame, then
/// runs its frame change. `clock` is `getTimer()`.
///
/// Original: `MovieClip.gotoAndStop`, game/scripts/flash.js:993–1007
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
/// Original: `stage._onFrameChanged`, game/scripts/flash.js:3423–3559
///
/// # Incomplete
/// Not translated, so this returns `None` where the original reaches
/// them (none on leaving `gaming` for `main`, `channel`, `loading` or
/// `credits`):
/// - on entering `startup`, `onFrame1` (flash.js:3435);
/// - on entering `gaming`, the parts of `StartGame` (frame18.js:11–1773)
///   [`crate::main_timeline::start_game::start_game`] does not translate;
/// - on entering `difch`, `custom`, `eq`, `eq2`, `achiv`, `name_prompt`,
///   `menu`, `options`, `MPLobby` or `MPCreateMatch`, its
///   `HUD.Create…Screen` or `HUD.CreateSettings`;
/// - on leaving `custom`, `menu`, `options`, `MPLobby` or `MPCreateMatch`,
///   its `HUD.Dispose…Screen` or `HUD.DisposeSettings`, which close the
///   alert screen (`HUD.$ТTTсH1`), save the settings or remove listeners;
/// - on entering `loginform`, `nologinform` or `controls`,
///   `HUD.CreateAlertScreen` (screens/Confirm.js:19–130).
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
            return None;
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
        change_menu_screens(events, current, previous)?;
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

/// The screens of the labels `custom` to `MPCreateMatch`, between the
/// mission failed screen and the credits.
///
/// Original: block in `stage._onFrameChanged`, game/scripts/flash.js:3467–3510
fn change_menu_screens(
    events: &mut Events,
    current: Option<FrameLabel>,
    previous: PreviousLabel,
) -> Option<()> {
    if current == Some(FrameLabel::Custom) {
        return None;
    }
    if previous == PreviousLabel::Label(FrameLabel::Custom) {
        return None;
    }
    if current == Some(FrameLabel::Equipment) {
        return None;
    }
    if previous == PreviousLabel::Label(FrameLabel::Equipment) {
        events.push(Event::Screen(ScreenEvent::DisposeEquipmentScreen));
    }
    if current == Some(FrameLabel::SecondEquipment) {
        return None;
    }
    if previous == PreviousLabel::Label(FrameLabel::SecondEquipment) {
        events.push(Event::Screen(ScreenEvent::DisposeEquipmentScreen));
    }
    if current == Some(FrameLabel::Achievements) {
        return None;
    }
    if previous == PreviousLabel::Label(FrameLabel::Achievements) {
        events.push(Event::Screen(ScreenEvent::DisposeAchievementsScreen));
    }
    if current == Some(FrameLabel::NamePrompt) {
        return None;
    }
    if previous == PreviousLabel::Label(FrameLabel::NamePrompt) {
        events.push(Event::Screen(ScreenEvent::DisposeNamePromptScreen));
    }
    if current == Some(FrameLabel::Menu) {
        return None;
    }
    if previous == PreviousLabel::Label(FrameLabel::Menu) {
        return None;
    }
    if current == Some(FrameLabel::Options) {
        return None;
    }
    if previous == PreviousLabel::Label(FrameLabel::Options) {
        return None;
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
///
/// Original: `mouseMoveHandler`, game/scripts/frame2.js:3808–3811
/// Flash: `mouseMoveHandler`
pub fn mouse_move_handler(state: &mut State) {
    state.main_timeline.momove = true;
}
