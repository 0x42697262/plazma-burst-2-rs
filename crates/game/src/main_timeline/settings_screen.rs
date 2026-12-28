//! The settings screen: its five tabs, controls, export helpers and
//! clear-save countdown. The clips are display events; the settings,
//! selected tab, toggle memory and export state are translated.
#![expect(
    clippy::float_cmp,
    reason = "The original compares tab and setting numbers exactly"
)]
#![expect(
    clippy::struct_excessive_bools,
    reason = "Each flag is a closure variable of the original"
)]
use crate::atom::World;
use crate::contact::{Event, Events, State};
use crate::esc_menu::SettingsKind;
use crate::main_timeline::events::ScreenEvent;
use crate::main_timeline::{PageTimeout, PageTimeoutCall};
use crate::map_load::level::Level;
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;
use pb2_js_number::js_round;

/// The five settings tabs, in their original order.
pub const TAB_TITLES: [&str; 5] = [
    "GRAPHICS & PERFORMANCE",
    "AUDIO",
    "GAMEPLAY & MULTIPLAYER",
    "CONTROLS OVERVIEW",
    "EXPORT GAME STATE",
];

/// The warning above the export controls.
const EXPORT_WARNING: &str = "WARNING: \"Apply game state\" will override any settings as well as game progress and achievements.\n\n#########This can not be reverted unless you save current game state somewhere.\n#########Press Ctrl+C / Ctrl+V to copy and paste game state text between game instances.";

/// The export status texts.
/// The success line.
const EXPORT_SUCCESS: &str = "Success!";
/// The failure line.
const EXPORT_ERROR: &str = "Error has occoured";
/// The encoding failure line.
const EXPORT_ENCODING_ERROR: &str = "Error: Encoding failed";

/// The clear-save countdown's start and delay.
/// The countdown's first value.
const CLEAR_COUNTDOWN: (f64, f64) = (6.0, 1000.0);

/// The export status timeout.
/// Milliseconds before the status line clears.
const EXPORT_STATUS_DELAY: f64 = 3000.0;

/// The settings screen's closure state.
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// The selected tab's index.
    pub selected_tab: f64,
    /// The value a toggle held before its last change.
    pub previous_values: BTreeMap<String, f64>,
    /// `TRACK_MP_LOGS`.
    pub track_mp_logs: bool,
    /// `SHOW_PERFORMANCE_INFORMATION`.
    pub show_performance_information: f64,
    /// `FULLSCREEN`.
    pub fullscreen: f64,
    /// `SPRITE_DETAILS`.
    pub sprite_details: f64,
    /// `CONNECTION_SERVER_ID`.
    pub connection_server_id: f64,
    /// `MOUSE_WHEEL`.
    pub mouse_wheel: bool,
    /// `OVERSCROLL`.
    pub overscroll: bool,
    /// `framerate`, mirrored for the settings controls.
    pub framerate: f64,
    /// `RENDER_RESOLUTION`, mirrored for the settings controls.
    pub render_resolution: f64,
    /// `CURSOR_SENSITIVITY`, mirrored for the settings controls.
    pub cursor_sensitivity: f64,
    /// The export tab's encoded game-state text.
    pub export_text: String,
    /// The page's current game-state text before export encoding.
    pub game_state_text: String,
    /// The export tab's current status line.
    pub export_status: Option<&'static str>,
    /// Whether the export tab is currently built.
    pub export_shown: bool,
    /// The clear-save countdown's remaining seconds.
    pub clear_countdown: f64,
    /// Whether a clear-save countdown timeout is pending.
    pub clear_timeout_pending: bool,
    /// Whether an export-status timeout is pending.
    pub status_timeout_pending: bool,
}

impl Default for Settings {
    /// The settings state before the first screen is built.
    fn default() -> Self {
        Self {
            selected_tab: 0.0,
            previous_values: BTreeMap::new(),
            track_mp_logs: false,
            show_performance_information: 2.0,
            fullscreen: 0.0,
            sprite_details: 2.0,
            connection_server_id: 1.0,
            mouse_wheel: true,
            overscroll: false,
            framerate: 3.0,
            render_resolution: 2.0,
            cursor_sensitivity: 1.0,
            export_text: String::new(),
            game_state_text: String::new(),
            export_status: None,
            export_shown: false,
            clear_countdown: 0.0,
            clear_timeout_pending: false,
            status_timeout_pending: false,
        }
    }
}

/// One setting a controls row reads or writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingKey {
    /// The screen-flash effect.
    ScreenEffects,
    /// The display quality.
    DisplayQuality,
    /// The effects quality.
    EffectsQuality,
    /// Ragdoll collisions.
    RagdollCollide,
    /// Screen fade effects.
    ScreenFadeEffects,
    /// Multiplayer log tracking.
    TrackMpLogs,
    /// The performance display.
    PerformanceInformation,
    /// Fullscreen mode.
    Fullscreen,
    /// Physics quality.
    LitePhys,
    /// The game logic rate.
    Framerate,
    /// Unlimited screen refresh.
    UnlimitedScreenRefreshRate,
    /// Render resolution.
    RenderResolution,
    /// Sprite detail.
    SpriteDetails,
    /// Sound-effect volume.
    FxVolume,
    /// Music volume.
    MusicVolume,
    /// Custom music volume.
    CustomMusicVolume,
    /// The death beep.
    BeepOnDeath,
    /// The low-health beep.
    BeepOnLowHealth,
    /// Hit sounds.
    HitSounds,
    /// Always use the new weapon.
    AutoPickNewWeps,
    /// Camera movement.
    CameraMovement,
    /// Violence.
    Violence,
    /// Mouse wheel.
    MouseWheel,
    /// Overscroll.
    Overscroll,
    /// Connection method.
    ConnectionServerId,
    /// The game's own cursor.
    CustomCursor,
    /// Quick saving.
    QuickSaveEnabled,
    /// Cursor lock.
    LockCursor,
    /// Tooltips.
    Tooltips,
    /// Hints.
    Hints,
    /// Incoming damage display.
    IncomingDamage,
    /// Chat display.
    DisplayChat,
    /// Multiplayer censorship.
    Censorship,
    /// Cursor sensitivity.
    CursorSensitivity,
    /// Enter-key action.
    EnterKeyAction,
    /// T-key action.
    TKeyAction,
    /// Q-key action.
    QKeyAction,
}

/// One control shown in a settings tab.
#[derive(Debug, Clone, PartialEq)]
pub enum SettingsControl {
    /// A row of choices.
    Choice {
        /// The row's title.
        title: String,
        /// The setting it changes.
        key: SettingKey,
        /// The choice captions.
        labels: Vec<&'static str>,
        /// The choice values.
        values: Vec<f64>,
        /// The setting's current value.
        value: f64,
    },
    /// A slider.
    Slider {
        /// The slider's title.
        title: String,
        /// The setting it changes.
        key: SettingKey,
        /// The slider's maximum.
        maximum: f64,
        /// The setting's current value.
        value: f64,
    },
    /// A read-only label and value.
    Label {
        /// The label.
        title: String,
        /// The value.
        value: String,
    },
}

/// One settings tab as the screen builds it.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsTab {
    /// The selected tab's index.
    pub selected: f64,
    /// Every section heading, including the unselected tabs' headings.
    pub sections: Vec<String>,
    /// The selected tab's controls, in source order.
    pub controls: Vec<SettingsControl>,
}

/// `HUD.CreateSettings(type, tab)`: refuse a second open screen or an
/// unknown kind, else build the requested tab and its buttons.
pub fn create_settings(
    state: &mut State,
    events: &mut Events,
    kind: SettingsKind,
    requested_tab: Option<&str>,
) -> Option<()> {
    if state.respawn.settings_shown {
        return None;
    }
    state.respawn.settings_shown = true;
    state.esc_menu.settings_kind = Some(kind);
    if kind == SettingsKind::Window {
        state.frame_close.menu_shown = false;
    }
    events.push(Event::Screen(ScreenEvent::CreateSettings(kind)));
    let selected = state.main_timeline.settings.selected_tab;
    state.main_timeline.settings.export_shown = selected == 4.0;
    prepare_export_for_tab(state, selected);
    events.push(Event::Screen(ScreenEvent::SettingsTab(build_settings_tab(
        state, selected,
    ))));
    push_export_text(state, events, selected);
    if let Some(requested) = requested_tab {
        if let Some(index) = TAB_TITLES.iter().position(|title| *title == requested) {
            state.main_timeline.settings.selected_tab =
                crate::atom::index_value(index).unwrap_or(f64::NAN);
            state.main_timeline.settings.export_shown =
                state.main_timeline.settings.selected_tab == 4.0;
            prepare_export_for_tab(state, state.main_timeline.settings.selected_tab);
            events.push(Event::Screen(ScreenEvent::SettingsTab(build_settings_tab(
                state,
                state.main_timeline.settings.selected_tab,
            ))));
            push_export_text(state, events, state.main_timeline.settings.selected_tab);
            state.main_timeline.settings.selected_tab = selected;
            state.main_timeline.settings.export_shown = selected == 4.0;
        } else {
            state.main_timeline.settings.selected_tab = -1.0;
            state.main_timeline.settings.export_shown = false;
            events.push(Event::Screen(ScreenEvent::SettingsTab(build_settings_tab(
                state, -1.0,
            ))));
            state.main_timeline.settings.selected_tab = selected;
            state.main_timeline.settings.export_shown = selected == 4.0;
        }
    }
    events.push(Event::Screen(ScreenEvent::SettingsButtons));
    Some(())
}

/// The full-screen settings Done button: play its sound and open the menu.
pub fn settings_done(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    events.push(Event::Screen(ScreenEvent::InfoActSound));
    crate::main_timeline::go_to_and_stop(
        state,
        world,
        level,
        events,
        crate::main_timeline::FrameLabel::Menu,
        clock,
    )
}

/// The in-level settings Back button: save and close the screen.
pub fn settings_back(
    state: &mut State,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<bool> {
    crate::esc_menu::dispose_settings(state, events, clock)
}

/// Select a tab by index and rebuild its controls.
pub fn select_settings_tab(state: &mut State, events: &mut Events, index: f64) -> Option<()> {
    if index < 0.0 || index >= crate::atom::index_value(TAB_TITLES.len())? {
        return Some(());
    }
    if state.main_timeline.settings.selected_tab == index {
        return Some(());
    }
    state.main_timeline.settings.selected_tab = index;
    state.main_timeline.settings.export_shown = index == 4.0;
    prepare_export_for_tab(state, index);
    events.push(Event::Screen(ScreenEvent::SettingsTab(build_settings_tab(
        state, index,
    ))));
    push_export_text(state, events, index);
    Some(())
}

/// Add one section heading and, when selected, build its controls.
fn add_section<Build>(tab: &mut SettingsTab, title: &str, selected: bool, build: Build)
where
    Build: FnOnce(&mut SettingsTab),
{
    if !tab.sections.iter().any(|existing| existing == title) {
        tab.sections.push(String::from(title));
    }
    if selected {
        build(tab);
    }
}

/// Add one choice row.
fn add_choice(
    tab: &mut SettingsTab,
    title: &str,
    key: SettingKey,
    labels: &[&'static str],
    values: &[f64],
) {
    tab.controls.push(SettingsControl::Choice {
        title: String::from(title),
        key,
        labels: labels.to_vec(),
        values: values.to_vec(),
        value: 0.0,
    });
}

/// Add one slider row.
fn add_slider(tab: &mut SettingsTab, title: &str, key: SettingKey, maximum: f64) {
    tab.controls.push(SettingsControl::Slider {
        title: String::from(title),
        key,
        maximum,
        value: 0.0,
    });
}

/// Add one read-only label.
fn add_label(tab: &mut SettingsTab, title: &str, value: &str) {
    tab.controls.push(SettingsControl::Label {
        title: String::from(title),
        value: String::from(value),
    });
}

/// The original's column-width setter changes only clip layout.
fn set_settings_column(_width: f64, _split: f64) {}

/// The original's row advance changes only clip layout.
fn advance_settings_row() {}

/// The original's fractional row advance changes only clip layout.
fn advance_settings_spacing(_amount: f64) {}

/// Build the selected tab's controls in the original's call order.
fn build_settings_tab(state: &State, selected: f64) -> SettingsTab {
    let mut tab = SettingsTab {
        selected,
        sections: TAB_TITLES
            .iter()
            .map(|title| String::from(*title))
            .collect(),
        controls: Vec::new(),
    };
    let Some(index) = crate::atom::slot(selected) else {
        return tab;
    };
    match index {
        0 => build_graphics_tab(&mut tab),
        1 => build_audio_tab(&mut tab),
        2 => build_gameplay_tab(state, &mut tab),
        3 => build_controls_tab(state, &mut tab),
        _ => build_export_tab(state, &mut tab),
    }
    for control in &mut tab.controls {
        match control {
            SettingsControl::Choice { key, value, .. }
            | SettingsControl::Slider { key, value, .. } => *value = read_setting(state, *key),
            SettingsControl::Label { .. } => {}
        }
    }
    tab
}

/// The graphics and performance tab.
fn build_graphics_tab(tab: &mut SettingsTab) {
    add_section(tab, TAB_TITLES[0], true, |tab| {
        add_choice(
            tab,
            "SCREEN FLASH EFFECT",
            SettingKey::ScreenEffects,
            &["NO", "YES"],
            &[0.0, 1.0],
        );
        add_choice(
            tab,
            "DISPLAY QUALITY",
            SettingKey::DisplayQuality,
            &["LOW", "HIGH"],
            &[0.0, 1.0],
        );
        add_choice(
            tab,
            "EFFECTS QUALITY",
            SettingKey::EffectsQuality,
            &["LOW", "HIGH"],
            &[0.0, 1.0],
        );
        add_choice(
            tab,
            "SCREEN FADE EFFECT",
            SettingKey::ScreenFadeEffects,
            &["NO", "YES"],
            &[0.0, 1.0],
        );
        add_choice(
            tab,
            "TRACK MULTIPLAYER LOGS",
            SettingKey::TrackMpLogs,
            &["NO", "YES"],
            &[0.0, 1.0],
        );
        advance_settings_row();
        advance_settings_row();
        add_choice(
            tab,
            "PERFORMANCE INFORMATION",
            SettingKey::PerformanceInformation,
            &["NO", "ONLY IN DEMO", "YES"],
            &[1.0, 2.0, 3.0],
        );
        add_choice(
            tab,
            "FULLSCREEN",
            SettingKey::Fullscreen,
            &["F11", "NEVER", "ALWAYS"],
            &[0.0, 1.0, 2.0],
        );
        set_settings_column(280.0, 0.0);
        add_choice(
            tab,
            "PHYSICS QUALITY",
            SettingKey::LitePhys,
            &["LOW", "HIGH"],
            &[1.0, 0.0],
        );
        add_choice(
            tab,
            "GAME LOGIC RATE",
            SettingKey::Framerate,
            &["20", "30", "60"],
            &[1.0, 2.0, 3.0],
        );
        add_choice(
            tab,
            "SCREEN REFRESH RATE",
            SettingKey::UnlimitedScreenRefreshRate,
            &["MATCH LOGIC", "UNLIMITED"],
            &[0.0, 1.0],
        );
        advance_settings_row();
        add_choice(
            tab,
            "RENDER RESOLUTION",
            SettingKey::RenderResolution,
            &["25%", "100%", "200%"],
            &[1.0, 2.0, 3.0],
        );
        add_choice(
            tab,
            "SPRITE DETAILS",
            SettingKey::SpriteDetails,
            &["25%", "100%", "200%", "400%"],
            &[0.0, 1.0, 2.0, 3.0],
        );
    });
}

/// The audio tab.
fn build_audio_tab(tab: &mut SettingsTab) {
    add_section(tab, TAB_TITLES[1], true, |tab| {
        add_slider(tab, "SOUND FX VOLUME", SettingKey::FxVolume, 1.0);
        add_slider(tab, "MUSIC VOLUME", SettingKey::MusicVolume, 1.0);
        add_slider(
            tab,
            "CUSTOM MUSIC VOLUME",
            SettingKey::CustomMusicVolume,
            1.0,
        );
        add_choice(
            tab,
            "BEEP ON DEATH",
            SettingKey::BeepOnDeath,
            &["NO", "YES"],
            &[0.0, 1.0],
        );
        add_choice(
            tab,
            "BEEP ON LOW HEALTH",
            SettingKey::BeepOnLowHealth,
            &["NO", "YES"],
            &[0.0, 1.0],
        );
        add_choice(
            tab,
            "HIT SOUND",
            SettingKey::HitSounds,
            &["0", "1"],
            &[0.0, 1.0],
        );
    });
}

/// The gameplay and multiplayer tab.
fn build_gameplay_tab(state: &State, tab: &mut SettingsTab) {
    add_section(tab, TAB_TITLES[2], true, |tab| {
        add_choice(
            tab,
            "ALWAYS USE NEW WEAPON",
            SettingKey::AutoPickNewWeps,
            &["NO", "YES"],
            &[0.0, 1.0],
        );
        add_choice(
            tab,
            "CAMERA MOVEMENT",
            SettingKey::CameraMovement,
            &["FAST", "SOFT"],
            &[0.0, 1.0],
        );
        add_choice(
            tab,
            "VIOLENCE",
            SettingKey::Violence,
            &["NO", "YES"],
            &[0.0, 1.0],
        );
        advance_settings_row();
        add_choice(
            tab,
            "MOUSE WHEEL",
            SettingKey::MouseWheel,
            &["NO", "YES"],
            &[0.0, 1.0],
        );
        add_choice(
            tab,
            "RATE-LIMIT MOUSE WHEEL",
            SettingKey::Overscroll,
            &["NO", "YES"],
            &[0.0, 1.0],
        );
        add_choice(
            tab,
            "CONNECTION METHOD",
            SettingKey::ConnectionServerId,
            &["MAIN", "ALT"],
            &[1.0, 2.0],
        );
        add_choice(
            tab,
            "CURSOR/CROSSHAIR",
            SettingKey::CustomCursor,
            &["NO", "YES"],
            &[0.0, 1.0],
        );
        add_choice(
            tab,
            "ENABLE QUICK SAVING",
            SettingKey::QuickSaveEnabled,
            &["NO", "YES"],
            &[1.0, 2.0],
        );
        advance_settings_row();
        add_choice(
            tab,
            "LOCK CURSOR",
            SettingKey::LockCursor,
            &["NO", "YES", "RAW MOUSE INPUT"],
            &[0.0, 1.0, 2.0],
        );
        set_settings_column(350.0, 0.0);
        add_choice(
            tab,
            "TOOLTIPS",
            SettingKey::Tooltips,
            &["NO", "YES"],
            &[0.0, 1.0],
        );
        add_choice(tab, "HINTS", SettingKey::Hints, &["NO", "YES"], &[0.0, 1.0]);
        add_choice(
            tab,
            "INCOMING DAMAGE",
            SettingKey::IncomingDamage,
            &["BARS", "EDGES", "FULL"],
            &[1.0, 3.0, 2.0],
        );
        advance_settings_row();
        add_choice(
            tab,
            "DISPLAY CHAT",
            SettingKey::DisplayChat,
            &["NO", "MIN", "FULL"],
            &[0.0, 1.0, 2.0],
        );
        add_choice(
            tab,
            "MULTIPLAYER CENSORSHIP",
            SettingKey::Censorship,
            &["NO", "YES"],
            &[0.0, 1.0],
        );
        add_choice(
            tab,
            "BEEP ON DEATH",
            SettingKey::BeepOnDeath,
            &["NO", "YES"],
            &[0.0, 1.0],
        );
        add_choice(
            tab,
            "BEEP ON LOW HEALTH",
            SettingKey::BeepOnLowHealth,
            &["NO", "YES"],
            &[0.0, 1.0],
        );
        add_choice(
            tab,
            "HIT SOUND",
            SettingKey::HitSounds,
            &["0", "1"],
            &[0.0, 1.0],
        );
        advance_settings_row();
        add_slider(tab, "SENSITIVITY", SettingKey::CursorSensitivity, 1.0);
        let _ = state;
    });
}

/// The controls overview tab.
fn build_controls_tab(state: &State, tab: &mut SettingsTab) {
    add_section(tab, TAB_TITLES[3], true, |tab| {
        add_label(tab, "BASIC MOVEMENT", "");
        add_label(tab, "A", "MOVE LEFT");
        add_label(tab, "D", "MOVE RIGHT");
        add_label(tab, "W", "JUMP");
        add_label(tab, "S", "CROUCH");
        advance_settings_spacing(1.0 / 3.0);
        add_label(tab, "INTERFACE", "");
        add_label(tab, "ESC", "SHOW MENU");
        add_label(tab, "SPACE", "PROCEED");
        add_label(tab, "F11", "TOGGLE FULLSCREEN");
        advance_settings_spacing(1.0 / 3.0);
        let saved_row = state.main_timeline.settings.selected_tab;
        let _ = saved_row;
        set_settings_column(110.0, 27.0);
        add_choice(
            tab,
            "ENTER KEY ACTION",
            SettingKey::EnterKeyAction,
            &["NONE", "TEAM CHAT", "MATCH CHAT"],
            &[1.0, 2.0, 3.0],
        );
        add_choice(
            tab,
            "T KEY ACTION",
            SettingKey::TKeyAction,
            &["NONE", "TEAM CHAT", "MATCH CHAT"],
            &[1.0, 2.0, 3.0],
        );
        set_settings_column(170.0, 85.0);
        add_choice(
            tab,
            "Q KEY ACTION",
            SettingKey::QKeyAction,
            &["LAST SLOT", "LAST WEAPON"],
            &[1.0, 2.0],
        );
        add_label(tab, "COMBAT & ACTIONS", "");
        add_label(tab, "MOUSE WHEEL UP", "NEXT WEAPON");
        add_label(tab, "MOUSE WHEEL DOWN", "PREVIOUS WEAPON");
        add_label(tab, "CHANGE WEAPON", "~,0,1,2,3...");
        add_label(tab, "V", "DROP CURRENT WEAPON");
        let q_value = if state.q_key_action == 2.0 {
            "LAST USED WEAPON"
        } else {
            "LAST SLOT"
        };
        add_label(tab, "Q", q_value);
        add_label(tab, "X", "FALL");
        add_label(tab, "MOUSE CLICK", "SHOOT");
        add_label(tab, "E", "USE");
        add_label(tab, "SINGLEPLAYER", "");
        let console_key = match (
            state.chat_input.enter_key_action == 3.0,
            state.chat_input.t_key_action == 3.0,
        ) {
            (true, _) => "ENTER",
            (false, true) => "T",
            (false, false) => "?",
        };
        add_label(tab, console_key, "CONSOLE / TALK");
        add_label(tab, "TAB", "CHANGE ACTIVE HERO");
        add_label(tab, "Z", "TIME WARP");
        add_label(tab, "C", "KINETIC MODULE");
        add_label(tab, "G", "GRENADE");
        add_label(tab, "F5", "QUICK SAVE");
        add_label(tab, "F9", "QUICK LOAD");
        add_label(tab, "MULTIPLAYER", "");
        if state.chat_input.enter_key_action > 1.0 {
            add_label(
                tab,
                "ENTER",
                action_label(state.chat_input.enter_key_action),
            );
        }
        if state.chat_input.t_key_action > 1.0 {
            add_label(tab, "T", action_label(state.chat_input.t_key_action));
        }
        add_label(tab, "TAB", "SCOREBOARD");
        add_label(tab, "Z", "SHIELD NADE");
        add_label(tab, "C", "TELEPORT NADE");
        add_label(tab, "G", "HE GRENADE");
        add_label(tab, "ALT", "SEND/INSERT EMOJI");
    });
}

/// The caption of a chat-key action.
fn action_label(action: f64) -> &'static str {
    let index = crate::atom::slot(action).unwrap_or(0);
    match index {
        2 => "TEAM CHAT",
        3 => "CHAT",
        _ => "?",
    }
}

/// The export tab's warning, state text, status and buttons.
fn build_export_tab(state: &State, tab: &mut SettingsTab) {
    add_section(tab, TAB_TITLES[4], true, |tab| {
        add_label(tab, "WARNING", EXPORT_WARNING);
        add_label(tab, "GAME STATE", &state.main_timeline.settings.export_text);
        if let Some(status) = state.main_timeline.settings.export_status {
            add_label(tab, "STATUS", status);
        }
    });
}

/// The encoded export text, or `None` where a code unit is not a Unicode
/// scalar value.
#[must_use]
pub fn encode_export_text(text: &str) -> Option<String> {
    let mut encoded = String::new();
    for unit in text.encode_utf16() {
        let shifted = unit.wrapping_add(1);
        encoded.push(char::from_u32(u32::from(shifted))?);
    }
    Some(encoded)
}

/// Decode export text by reversing [`encode_export_text`].
#[must_use]
pub fn decode_export_text(text: &str) -> Option<String> {
    let mut decoded = String::new();
    for character in text.chars() {
        let unit = u32::from(character);
        if unit > u32::from(u16::MAX) {
            return None;
        }
        let value = u16::try_from(unit).ok()?.wrapping_sub(1);
        decoded.push(char::from_u32(u32::from(value))?);
    }
    Some(decoded)
}

/// Fill the export tab's text from the page's game-state string.
pub fn prepare_settings_export(state: &mut State, game_state: &str) {
    let mut tested = String::from(game_state);
    let round_trip = decode_export_text(&encode_export_text(&tested).unwrap_or_default());
    if round_trip.as_deref() != Some(tested.as_str()) {
        tested = String::from(EXPORT_ENCODING_ERROR);
    }
    state.main_timeline.settings.export_text = encode_export_text(&tested).unwrap_or_default();
}

/// Prepare the export text when its tab is built.
fn prepare_export_for_tab(state: &mut State, selected: f64) {
    if selected == 4.0 {
        let game_state = state.main_timeline.settings.game_state_text.clone();
        prepare_settings_export(state, &game_state);
    }
}

/// Push the export text event when the export tab is built.
fn push_export_text(state: &State, events: &mut Events, selected: f64) {
    if selected == 4.0 {
        events.push(Event::Screen(ScreenEvent::SettingsExportText(
            state.main_timeline.settings.export_text.clone(),
        )));
    }
}

/// Read a setting as the number its control shows.
fn read_setting(state: &State, key: SettingKey) -> f64 {
    match key {
        SettingKey::ScreenEffects => f64::from(u8::from(state.screen_effects)),
        SettingKey::DisplayQuality => f64::from(u8::from(state.hq)),
        SettingKey::EffectsQuality => f64::from(u8::from(state.super_computer)),
        SettingKey::RagdollCollide => f64::from(u8::from(state.ragdoll_collide)),
        SettingKey::ScreenFadeEffects => f64::from(u8::from(state.hud.screen_fade_effects)),
        SettingKey::TrackMpLogs => f64::from(u8::from(state.main_timeline.settings.track_mp_logs)),
        SettingKey::PerformanceInformation => {
            state.main_timeline.settings.show_performance_information
        }
        SettingKey::Fullscreen => state.main_timeline.settings.fullscreen,
        SettingKey::LitePhys => f64::from(u8::from(state.lite_phys)),
        SettingKey::Framerate => state.main_timeline.settings.framerate,
        SettingKey::UnlimitedScreenRefreshRate => {
            f64::from(u8::from(state.unlimited_screen_refresh_rate))
        }
        SettingKey::RenderResolution => state.main_timeline.settings.render_resolution,
        SettingKey::SpriteDetails => state.main_timeline.settings.sprite_details,
        SettingKey::FxVolume => state.sound_mix.fx_volume,
        SettingKey::MusicVolume => state.sound_mix.music_volume,
        SettingKey::CustomMusicVolume => state.sound_mix.custom_music_volume,
        SettingKey::BeepOnDeath => f64::from(u8::from(state.hurt_feedback.beep_on_death)),
        SettingKey::BeepOnLowHealth => f64::from(u8::from(state.hurt_feedback.beep_on_low_health)),
        SettingKey::HitSounds => state.hit_sound.hit_sounds,
        SettingKey::AutoPickNewWeps => f64::from(u8::from(state.auto_pick_new_weps)),
        SettingKey::CameraMovement => f64::from(u8::from(state.soft_screen)),
        SettingKey::Violence => f64::from(u8::from(state.violence)),
        SettingKey::MouseWheel => f64::from(u8::from(state.main_timeline.settings.mouse_wheel)),
        SettingKey::Overscroll => f64::from(u8::from(state.main_timeline.settings.overscroll)),
        SettingKey::ConnectionServerId => state.main_timeline.settings.connection_server_id,
        SettingKey::CustomCursor => f64::from(u8::from(state.main_timeline.custom_cursor)),
        SettingKey::QuickSaveEnabled => state.quick_save_enabled,
        SettingKey::LockCursor => state.main_timeline.lock_cursor,
        SettingKey::Tooltips => f64::from(u8::from(state.tooltips)),
        SettingKey::Hints => f64::from(u8::from(state.hints)),
        SettingKey::IncomingDamage => state.hurt_feedback.psychoblood_mode,
        SettingKey::DisplayChat => state.chat.display_chat,
        SettingKey::Censorship => f64::from(u8::from(state.censoreship)),
        SettingKey::CursorSensitivity => state.main_timeline.settings.cursor_sensitivity,
        SettingKey::EnterKeyAction => state.chat_input.enter_key_action,
        SettingKey::TKeyAction => state.chat_input.t_key_action,
        SettingKey::QKeyAction => state.q_key_action,
    }
}

/// The save key a choice's toggle memory uses.
fn key_text(key: SettingKey) -> &'static str {
    match key {
        SettingKey::ScreenEffects => "screen_effects",
        SettingKey::DisplayQuality => "hq",
        SettingKey::EffectsQuality => "super_computer",
        SettingKey::RagdollCollide => "ragdoll_collide",
        SettingKey::ScreenFadeEffects => "SCREEN_FADE_EFFECTS",
        SettingKey::TrackMpLogs => "TRACK_MP_LOGS",
        SettingKey::PerformanceInformation => "SHOW_PERFORMANCE_INFORMATION",
        SettingKey::Fullscreen => "FULLSCREEN",
        SettingKey::LitePhys => "lite_phys",
        SettingKey::Framerate => "framerate",
        SettingKey::UnlimitedScreenRefreshRate => "UNLIMITED_SCREEN_REFRESH_RATE",
        SettingKey::RenderResolution => "RENDER_RESOLUTION",
        SettingKey::SpriteDetails => "SPRITE_DETAILS",
        SettingKey::FxVolume => "fx_volume",
        SettingKey::MusicVolume => "music_volume",
        SettingKey::CustomMusicVolume => "CUSTOM_MUSIC_VOLUME",
        SettingKey::BeepOnDeath => "BEEP_ON_DEATH",
        SettingKey::BeepOnLowHealth => "BEEP_ON_LOW_HEALTH",
        SettingKey::HitSounds => "HIT_SOUNDS",
        SettingKey::AutoPickNewWeps => "auto_pick_new_weps",
        SettingKey::CameraMovement => "soft_screen",
        SettingKey::Violence => "VIOLENCE",
        SettingKey::MouseWheel => "MOUSE_WHEEL",
        SettingKey::Overscroll => "OVERSCROLL",
        SettingKey::ConnectionServerId => "CONNECTION_SERVER_ID",
        SettingKey::CustomCursor => "altcur",
        SettingKey::QuickSaveEnabled => "QUICK_SAVE_ENABLED",
        SettingKey::LockCursor => "LOCK_CURSOR",
        SettingKey::Tooltips => "tooltips",
        SettingKey::Hints => "hints",
        SettingKey::IncomingDamage => "psychoblood_mode",
        SettingKey::DisplayChat => "display_chat",
        SettingKey::Censorship => "censoreship",
        SettingKey::CursorSensitivity => "CURSOR_SENSITIVITY",
        SettingKey::EnterKeyAction => "ENTER_KEY_ACTION",
        SettingKey::TKeyAction => "T_KEY_ACTION",
        SettingKey::QKeyAction => "Q_KEY_ACTION",
    }
}

/// Write a setting and run the callback its row gives it. `None` where
/// the physics or volume callback does.
pub fn set_setting(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    key: SettingKey,
    value: f64,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    match key {
        SettingKey::ScreenEffects => state.screen_effects = value != 0.0,
        SettingKey::DisplayQuality => state.hq = value != 0.0,
        SettingKey::EffectsQuality => {
            state.super_computer = value != 0.0;
            state.ragdoll_collide = value != 0.0;
        }
        SettingKey::RagdollCollide => state.ragdoll_collide = value != 0.0,
        SettingKey::ScreenFadeEffects => state.hud.screen_fade_effects = value != 0.0,
        SettingKey::TrackMpLogs => {
            state.main_timeline.settings.track_mp_logs = value != 0.0;
            state.main_timeline.mp_logs_shown = Some(value != 0.0);
            events.push(Event::Screen(ScreenEvent::SettingsLogsVisible(
                value != 0.0,
            )));
        }
        SettingKey::PerformanceInformation => {
            state.main_timeline.settings.show_performance_information = value;
        }
        SettingKey::Fullscreen => {
            state.main_timeline.settings.fullscreen = value;
            events.push(Event::Screen(ScreenEvent::SettingsFullscreen(value)));
        }
        SettingKey::LitePhys => {
            crate::page::settings::choose_lite_phys(state, world, value != 0.0)?;
        }
        SettingKey::Framerate => state.main_timeline.settings.framerate = value,
        SettingKey::UnlimitedScreenRefreshRate => {
            state.unlimited_screen_refresh_rate = value != 0.0;
        }
        SettingKey::RenderResolution => {
            state.main_timeline.settings.render_resolution = value;
            events.push(Event::Screen(ScreenEvent::SettingsResize));
            events.push(Event::Screen(ScreenEvent::SettingsTab(build_settings_tab(
                state,
                state.main_timeline.settings.selected_tab,
            ))));
        }
        SettingKey::SpriteDetails => {
            state.main_timeline.settings.sprite_details = value;
            events.push(Event::Screen(ScreenEvent::SettingsSpriteDetails(value)));
            events.push(Event::Screen(ScreenEvent::SettingsTab(build_settings_tab(
                state,
                state.main_timeline.settings.selected_tab,
            ))));
            if value == 3.0 {
                crate::chat_message::chat_new_message(
                    state,
                    events,
                    "Note: 400% sprite details may cause occasional stuttering in current rendering implementation",
                )?;
            }
        }
        SettingKey::FxVolume => {
            state.sound_mix.fx_volume = value;
            crate::main_timeline::screens::reset_vol(state);
            crate::gravitator_sound::update_gravitator_vol(state, world, level, events, clock)?;
            events.push(Event::Screen(ScreenEvent::UpdateGlobalVolume));
        }
        SettingKey::MusicVolume => {
            state.sound_mix.music_volume = value;
            crate::main_timeline::screens::reset_vol(state);
            crate::gravitator_sound::update_gravitator_vol(state, world, level, events, clock)?;
            events.push(Event::Screen(ScreenEvent::UpdateGlobalVolume));
        }
        SettingKey::CustomMusicVolume => {
            state.sound_mix.custom_music_volume = value;
            crate::main_timeline::screens::reset_vol(state);
            crate::gravitator_sound::update_gravitator_vol(state, world, level, events, clock)?;
            events.push(Event::Screen(ScreenEvent::UpdateGlobalVolume));
        }
        SettingKey::BeepOnDeath => state.hurt_feedback.beep_on_death = value != 0.0,
        SettingKey::BeepOnLowHealth => state.hurt_feedback.beep_on_low_health = value != 0.0,
        SettingKey::HitSounds => state.hit_sound.hit_sounds = value,
        SettingKey::AutoPickNewWeps => state.auto_pick_new_weps = value != 0.0,
        SettingKey::CameraMovement => state.soft_screen = value != 0.0,
        SettingKey::Violence => state.violence = value != 0.0,
        SettingKey::MouseWheel => state.main_timeline.settings.mouse_wheel = value != 0.0,
        SettingKey::Overscroll => state.main_timeline.settings.overscroll = value != 0.0,
        SettingKey::ConnectionServerId => {
            state.main_timeline.settings.connection_server_id = value;
            crate::chat_message::chat_new_message(
                state,
                events,
                "<font color=\"#ffff00\">This option can help getting rid of connection issues. Does not affect connection to player-hosted matches</font>",
            )?;
            if state.mp_mode {
                crate::chat_message::chat_new_message(
                    state,
                    events,
                    "<font color=\"#ffff00\">Changes will apply next time you join match</font>",
                )?;
            }
        }
        SettingKey::CustomCursor => {
            state.main_timeline.custom_cursor = value != 0.0;
            if state.main_timeline.lock_cursor > 0.0 && value == 0.0 {
                state.main_timeline.lock_cursor = 0.0;
            }
        }
        SettingKey::QuickSaveEnabled => state.quick_save_enabled = value,
        SettingKey::LockCursor => {
            state.main_timeline.lock_cursor = value;
            if value > 0.0 && !state.main_timeline.custom_cursor {
                state.main_timeline.custom_cursor = true;
            }
        }
        SettingKey::Tooltips => state.tooltips = value != 0.0,
        SettingKey::Hints => state.hints = value != 0.0,
        SettingKey::IncomingDamage => state.hurt_feedback.psychoblood_mode = value,
        SettingKey::DisplayChat => state.chat.display_chat = value,
        SettingKey::Censorship => state.censoreship = value != 0.0,
        SettingKey::CursorSensitivity => state.main_timeline.settings.cursor_sensitivity = value,
        SettingKey::EnterKeyAction => state.chat_input.enter_key_action = value,
        SettingKey::TKeyAction => state.chat_input.t_key_action = value,
        SettingKey::QKeyAction => state.q_key_action = value,
    }
    Some(())
}

/// A choice button's action: return to its first value, or restore the
/// last non-first value the button remembered.
pub fn toggle_setting(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    key: SettingKey,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    let current = read_setting(state, key);
    let mut next = 0.0;
    if current == 0.0 {
        if let Some(previous) = state
            .main_timeline
            .settings
            .previous_values
            .get(key_text(key))
        {
            next = *previous;
        }
    } else {
        state
            .main_timeline
            .settings
            .previous_values
            .insert(String::from(key_text(key)), current);
    }
    set_setting(state, world, level, events, key, next, clock)
}

/// A slider's mouse action: clamp its fraction, round it to hundredths of
/// its maximum and write the setting.
pub fn set_setting_slider(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    key: SettingKey,
    fraction: f64,
    maximum: f64,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    let clamped = crate::contact::js_max(0.0, crate::contact::js_min(1.0, fraction));
    let value = js_round(clamped * maximum * 100.0) / 100.0;
    set_setting(state, world, level, events, key, value, clock)
}

/// Show an export status line and schedule its three-second reset.
pub fn show_settings_export_status(state: &mut State, events: &mut Events, status: &'static str) {
    if state.main_timeline.settings.status_timeout_pending {
        state
            .main_timeline
            .cleared_timeouts
            .push(PageTimeoutCall::SettingsExportStatusReset);
    }
    state.main_timeline.settings.export_status = Some(status);
    state.main_timeline.settings.status_timeout_pending = true;
    events.push(Event::Screen(ScreenEvent::SettingsExportStatus(Some(
        status,
    ))));
    state.main_timeline.page_timeouts.push(PageTimeout {
        call: PageTimeoutCall::SettingsExportStatusReset,
        delay: EXPORT_STATUS_DELAY,
    });
}

/// The export status's three-second timeout: clear its text.
pub fn clear_settings_export_status(state: &mut State, events: &mut Events) {
    let is_shown = state.main_timeline.settings.export_shown;
    state.main_timeline.settings.export_status = None;
    state.main_timeline.settings.status_timeout_pending = false;
    if is_shown {
        events.push(Event::Screen(ScreenEvent::SettingsExportStatus(None)));
    }
}

/// The clear-save button: replace a running countdown and start at six.
pub fn start_settings_clear_countdown(state: &mut State, events: &mut Events) {
    events.push(Event::Screen(ScreenEvent::InfoActSound));
    if state.main_timeline.settings.clear_timeout_pending {
        state
            .main_timeline
            .cleared_timeouts
            .push(PageTimeoutCall::SettingsClearCountdown);
    }
    state.main_timeline.settings.clear_countdown = CLEAR_COUNTDOWN.0;
    state.main_timeline.settings.clear_timeout_pending = true;
    advance_settings_clear_countdown(state, events);
}

/// One second of the clear-save countdown. The last second asks the page
/// to clear its save and reload the settings.
pub fn advance_settings_clear_countdown(state: &mut State, events: &mut Events) {
    if !state.main_timeline.settings.export_shown {
        state.main_timeline.settings.clear_timeout_pending = false;
        return;
    }
    state.main_timeline.settings.clear_countdown -= 1.0;
    events.push(Event::Screen(ScreenEvent::SettingsClearCountdown(
        state.main_timeline.settings.clear_countdown,
    )));
    if state.main_timeline.settings.clear_countdown > 0.0 {
        state.main_timeline.page_timeouts.push(PageTimeout {
            call: PageTimeoutCall::SettingsClearCountdown,
            delay: CLEAR_COUNTDOWN.1,
        });
        return;
    }
    state.main_timeline.settings.clear_timeout_pending = false;
    events.push(Event::Screen(ScreenEvent::SettingsClearSaveData));
    events.push(Event::Screen(ScreenEvent::SettingsReload));
}

/// The apply button: decode the pasted state, ask the page to import it,
/// reload and save the settings, then show success or the original error.
pub fn apply_settings_game_state(state: &mut State, events: &mut Events, text: &str) -> Option<()> {
    events.push(Event::Screen(ScreenEvent::InfoActSound));
    let Some(decoded) = decode_export_text(text) else {
        show_settings_export_status(state, events, EXPORT_ERROR);
        return Some(());
    };
    events.push(Event::Screen(ScreenEvent::SettingsImportGameState(decoded)));
    events.push(Event::Screen(ScreenEvent::SettingsReload));
    events.push(Event::SaveGame);
    show_settings_export_status(state, events, EXPORT_SUCCESS);
    Some(())
}
