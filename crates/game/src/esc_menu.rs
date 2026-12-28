//! The in-level menu Escape opens: the menu panel `menu_panel` of the
//! level's HUD, its open and close, the pause panel it shows in single
//! player, the panel `hud_root` Escape hides first, the multiplayer log
//! panel and the settings screen Escape closes before it, and the menu's
//! panel of the level's variables, whose loop rewrites its text while the
//! menu shows.
use crate::atom::{World, slot};
use crate::contact::{Event, Events, State};
use crate::main_timeline::events::ScreenEvent;
use crate::respawn::{Timeout, TimeoutCall};

/// `def_login` with which every map's menu has the variables panel.
const AUTHOR_LOGIN: &str = "Eric Gurt";

/// What follows the login at the start of the id of a map its author
/// made.
const LOGIN_SEPARATOR: &str = "-";

/// Milliseconds between two runs of the variables panel's loop.
const VARIABLES_LOOP_DELAY: f64 = 16.0;

/// The menu and the panels around it, as far as the keys and the level
/// read them. The menu panel's `visible` is
/// [`crate::frame_close::FrameClose::menu_shown`], the log panel's
/// [`crate::main_timeline::MainTimeline::mp_logs_shown`] and the settings
/// screen's `HUD.settings_open`
/// [`crate::respawn::Respawn::settings_shown`].
#[derive(Debug, Clone, Default, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Each flag is a global or a closure variable of the original"
)]
pub struct EscMenu {
    /// Which menu panel `menu_panel` is: the count of the menu panels the
    /// level's HUD made, so that a loop of an earlier panel knows its panel
    /// is gone.
    pub panel: u32,
    /// `menu_panel.isRemoved`: the HUD left the stage with it.
    pub panel_removed: bool,
    /// The menu panel's local `variables_panel` is not `null`: the menu
    /// shows the level's variables, on a map whose id starts with the
    /// player's login and a dash, or for the game's author.
    pub has_variables_panel: bool,
    /// The menu panel's local `variables_loop_running`: the loop of its
    /// variables panel is scheduled.
    pub variables_loop_running: bool,
    /// `globalThis.hud_root.visible`: shown where the HUD makes it,
    /// hidden at a level start, by its button and by Escape.
    pub hud_root_shown: bool,
    /// `globalThis.pause_panel.visible`, the panel "paused" of single
    /// player: shown where the HUD makes it, hidden at a level start.
    pub pause_panel_shown: bool,
    /// `HUD.confirm_open`: a confirm dialog shows; `false` where it is
    /// declared, and the dialog, which sets it, is not translated.
    pub confirm_shown: bool,
    /// The settings screen's local `settings_kind`: the kind of the last
    /// settings screen made, `null` (`None`) before the first.
    pub settings_kind: Option<SettingsKind>,
}

/// The kinds of the settings screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsKind {
    /// `"screen"`: the settings of the main menu, a screen of its own.
    Screen,
    /// `"window"`: the settings opened from the in-level menu, which
    /// hide it while they show.
    Window,
}

/// `HUD.create_esc_menu()` as the level's HUD makes it: a new menu panel,
/// shown, whose variables panel exists where the map's id, lower case,
/// starts with the player's login, lower case, and a dash, or where the
/// login is the author's; its loop is not running.
pub fn create_menu_panel(state: &mut State) {
    let menu = &mut state.esc_menu;
    menu.panel = menu.panel.wrapping_add(1);
    menu.panel_removed = false;
    state.frame_close.menu_shown = true;
    let mut own_prefix = state.def_login.to_lowercase();
    own_prefix.push_str(LOGIN_SEPARATOR);
    let is_own_map = state.map_id.to_lowercase().starts_with(&own_prefix);
    let menu = &mut state.esc_menu;
    menu.has_variables_panel = is_own_map || state.def_login == AUTHOR_LOGIN;
    menu.variables_loop_running = false;
}

/// `menu_panel.on_open()`: with a variables panel whose loop is not
/// running, the loop starts, its first run 16 ms from `getTimer()`.
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub fn on_open(state: &mut State, clock: &mut impl FnMut() -> f64) {
    let menu = &mut state.esc_menu;
    if menu.has_variables_panel {
        if !menu.variables_loop_running {
            menu.variables_loop_running = true;
            let call = TimeoutCall::MenuVariables(menu.panel);
            pause_timeout(state, call, VARIABLES_LOOP_DELAY, clock);
        }
    }
}

/// One run of the variables panel's loop `f` of the menu panel `panel`:
/// a hidden or removed panel ends the loop; else the panel's text is
/// written anew from the level's variables, the copied variables and the
/// error log ([`ScreenEvent::MenuVariablesText`]), and the loop runs again
/// 16 ms from `getTimer()`.
///
/// # Quirk
/// A menu panel is replaced only by the level start's HUD, after the
/// level's end removed the HUD with it: a loop of an earlier panel finds
/// it removed and ends, clearing its own flag, which no later panel
/// reads.
pub fn variables_loop(
    state: &mut State,
    events: &mut Events,
    panel: u32,
    clock: &mut impl FnMut() -> f64,
) {
    let is_current = panel == state.esc_menu.panel;
    if !is_current {
        return;
    }
    let menu = &mut state.esc_menu;
    if !state.frame_close.menu_shown || menu.panel_removed {
        menu.variables_loop_running = false;
        return;
    }
    events.push(Event::Screen(ScreenEvent::MenuVariablesText));
    pause_timeout(
        state,
        TimeoutCall::MenuVariables(panel),
        VARIABLES_LOOP_DELAY,
        clock,
    );
}

/// `pause_timeout(f, t)`: `call` runs once `getTimer()` reaches `t`
/// milliseconds from now, from the timer list `pause_timeouts`.
///
/// # Quirk
/// In a multiplayer match the original first looks for a cheat tool in
/// the page's call stack (`new Error().stack`), which this crate has no
/// equivalent of: the test never finds it.
pub fn pause_timeout(
    state: &mut State,
    call: TimeoutCall,
    delay: f64,
    clock: &mut impl FnMut() -> f64,
) {
    let time = clock() + delay;
    state.respawn.menu_timeouts.push(Timeout { call, time });
}

/// `close_menu()`, the menu's resume: in single player the game runs
/// again, its frame clock restarts and the pause panel hides where the
/// local player is in play and alive; the menu hides and the pointer lock
/// follows. `None` where the local player is missing or the original
/// throws in the pointer lock's test.
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub fn close_menu(
    state: &mut State,
    world: &World,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    if !state.mp_mode {
        state.system_non_stop = true;
        crate::map_load::finish::start_frame_clock(state, &mut *clock);
        if state.mp_myid < state.playerstotal {
            if !world.mens.get(slot(state.mp_myid)?)?.dead {
                state.esc_menu.pause_panel_shown = false;
                events.push(Event::Screen(ScreenEvent::PausePanelShown(false)));
                events.push(Event::Screen(ScreenEvent::UpdateGlobalVolume));
            }
        }
    }
    state.frame_close.menu_shown = false;
    crate::main_timeline::stop_game::update_pointer_lock(state, events)
}

/// Escape in a level: the log panel closes if it shows, else the settings
/// screen if it shows, else the menu opens if it is hidden (in single
/// player pausing the game, with the pause panel where the local player
/// is in play and alive), else `hud_root` hides if it shows, else the
/// menu closes ([`close_menu`]). The mouse then counts as moved. `None`
/// where the original throws (the log panel or the local player is
/// missing) or reaches the settings save, not translated.
#[expect(
    clippy::collapsible_if,
    clippy::collapsible_else_if,
    reason = "Keep the original nested tests"
)]
pub fn escape(
    state: &mut State,
    world: &World,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    if state.main_timeline.mp_logs_shown? {
        close_logs(state, events);
    } else if dispose_settings(state, events, clock)? {
    } else if !state.frame_close.menu_shown {
        if !state.mp_mode {
            state.system_non_stop = false;
            if state.mp_myid < state.playerstotal {
                if !world.mens.get(slot(state.mp_myid)?)?.dead {
                    state.esc_menu.pause_panel_shown = true;
                    events.push(Event::Screen(ScreenEvent::PausePanelShown(true)));
                    events.push(Event::Screen(ScreenEvent::UpdateGlobalVolume));
                }
            }
            state.main_timeline.level_start.stoped_by_focus = false;
        }
        state.frame_close.menu_shown = true;
        on_open(state, clock);
        crate::crosshair::set_cursor_alpha(&mut state.crosshair, 1.0);
    } else {
        if state.esc_menu.hud_root_shown {
            state.esc_menu.hud_root_shown = false;
        } else {
            close_menu(state, world, events, clock)?;
        }
    }
    crate::main_timeline::mouse_move_handler(state);
    Some(())
}

/// `HUD.close_logs()`: the log panel's lines and its details clip leave
/// ([`ScreenEvent::ClearLogPanel`]) and the panel hides.
pub fn close_logs(state: &mut State, events: &mut Events) {
    events.push(Event::Screen(ScreenEvent::ClearLogPanel));
    state.main_timeline.mp_logs_shown = Some(false);
}

/// `HUD.DisposeSettings()`: `false` where the settings screen is not
/// open; else the settings are saved ([`Event::SaveGame`]), the screen is
/// closed and leaves the stage ([`ScreenEvent::DisposeSettings`]), and
/// settings opened from the menu show the menu again
/// ([`on_open`]); `true`.
pub fn dispose_settings(
    state: &mut State,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<bool> {
    if !state.respawn.settings_shown {
        return Some(false);
    }
    events.push(Event::SaveGame);
    state.respawn.settings_shown = false;
    state.main_timeline.settings.export_shown = false;
    events.push(Event::Screen(ScreenEvent::DisposeSettings));
    if state.esc_menu.settings_kind == Some(SettingsKind::Window) {
        state.frame_close.menu_shown = true;
        on_open(state, clock);
    }
    Some(true)
}
