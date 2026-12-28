//! The main menu: its backdrop, buttons, drifting ships and pointer
//! handlers. The clips are display events; the menu's closure state, hue,
//! map redirects and frame changes are translated.
#![expect(
    clippy::float_cmp,
    reason = "The original compares menu indices and timers exactly"
)]
#![expect(clippy::collapsible_if, reason = "Keep the original nested menu tests")]
use crate::atom::World;
use crate::contact::{Event, Events, State};
use crate::main_timeline::events::ScreenEvent;
use crate::main_timeline::{FrameLabel, PageTimeout, PageTimeoutCall, go_to_and_stop};
use crate::map_load::level::Level;
use alloc::string::String;
use alloc::vec::Vec;
use pb2_js_number::{js_cos, js_floor, js_round, js_sin};

/// The eight buttons and thirty ships the menu makes.
const BUTTON_COUNT: usize = 8;
/// The thirty ships the menu makes.
const PARTICLE_COUNT: usize = 30;

/// The same counts where the original compares them as numbers.
/// The eight buttons as a number.
const BUTTON_COUNT_NUMBER: f64 = 8.0;
/// The thirty ships as a number.
const PARTICLE_COUNT_NUMBER: f64 = 30.0;

/// A button's hit rectangle and the distance between two buttons.
const BUTTON_LAYOUT: (f64, f64, f64) = (200.0, 20.0, 20.0);

/// The panel's scale and its resting opacity.
const PANEL_LAYOUT: (f64, f64) = (1.5, 0.5);

/// Milliseconds per menu frame and the auto-scroll's frame divisor.
const FRAME_MILLISECONDS: f64 = 32.0;

/// The ship delay's base, per-ship step and frame range.
const SHIP_TIMING: (f64, f64, f64) = (17720.0, 100.0, 60.0);

/// The ship animation's delay range, in seconds.
const SHIP_ANIMATION_SECONDS: f64 = 10.0;

/// The title's blink starts here, blinks at twenty and resets past forty.
const TITLE_TIMING: (f64, f64, f64) = (-100.0, 20.0, 40.0);

/// The hue wheel's scale, limit and readout timeout.
const HUE_TIMING: (f64, f64, f64) = (0.15, 180.0, 1500.0);

/// The welcome, copyright and terminal prompt texts.
const MENU_TEXTS: (&str, &str, &str, &str, &str, &str) = (
    "Plazma Burst 2 (January 22, 2026 version)\n",
    "(C) 2010 - 2026 by .:Eric Gurt:.\n",
    "All rights reserved",
    "Welcome back, ",
    "!",
    "@localhost:~$ ",
);

/// The menu button captions in their original order.
const BUTTON_TEXTS: [&str; 8] = [
    "CAMPAIGN",
    "FAQ",
    "SETTINGS & PERFORMANCE",
    "MULTIPLAYER",
    "OLD MULTIPLAYER",
    "CREDITS",
    "OFFICIAL WEBSITE",
    "PLAY COOLBUDDY GAMES",
];

/// The URLs the FAQ, official website and `CoolBuddy` buttons open.
const MENU_URLS: (&str, &str, &str) = (
    "https://www.plazmaburst2.com/index.php?s=3",
    "https://www.plazmaburst2.com",
    "http://www.coolbuddy.com",
);

/// The text of a failed save synchronization.
const SAVE_SYNC_ERROR: &str = "Warning: Unable to complete synchronization for saved data. Can't connect to server.\n\nUsing saved data from computer.";

/// Characters kept in the terminal form of the player's name, and the
/// characters that replace a space or are removed from it.
const NAME_FILTER: (&str, &str, &str) = ("!@#$%^&*()+=|/\\№;%:?*[];',.<>{}~`\"", " ", "_");

/// One main-menu button and the ghost that follows the pointer.
#[derive(Debug, Clone, PartialEq)]
pub struct MenuButton {
    /// The button's original index.
    pub index: f64,
    /// `txt.text`.
    pub text: String,
    /// `visible`.
    pub visible: bool,
    /// `y`.
    pub vertical: f64,
    /// `alpha`.
    pub alpha: f64,
    /// The highlight overlay's opacity.
    pub highlight_alpha: f64,
    /// `ghost.alpha`.
    pub ghost_alpha: f64,
    /// `ghost.z`, eased toward the pointer.
    pub ghost_layer: f64,
    /// `ghost.x`.
    pub ghost_horizontal: f64,
    /// `ghost.y`.
    pub ghost_vertical: f64,
    /// `z`.
    pub layer: f64,
}

/// One drifting ship behind the menu.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MenuParticle {
    /// The ship's original index.
    pub index: f64,
    /// Whether its animation has started.
    pub started: bool,
    /// `x`.
    pub horizontal: f64,
    /// `y`.
    pub vertical: f64,
    /// `scaleX` and `scaleY`.
    pub scale: f64,
    /// The ship clip's animation frame.
    pub frame: f64,
    /// The ship animation's initial delay, in seconds.
    pub animation_delay: f64,
}

/// The menu panel's current display state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MenuPanel {
    /// The ship panel's horizontal position.
    pub horizontal: f64,
    /// The ship panel's vertical position.
    pub vertical: f64,
    /// The ship panel's uniform scale.
    pub scale: f64,
    /// The ship panel's rotation, in degrees.
    pub rotation: f64,
    /// The button panel's opacity.
    pub alpha: f64,
    /// The title's opacity.
    pub title_alpha: f64,
    /// The subtitle's opacity.
    pub subtitle_alpha: f64,
}

/// The main menu's closure state.
#[derive(Debug, Clone, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Each flag is a closure variable of the original"
)]
pub struct Menu {
    /// Whether the menu's clip exists.
    pub shown: bool,
    /// The eight button clips.
    pub buttons: Vec<MenuButton>,
    /// The thirty ship clips.
    pub particles: Vec<MenuParticle>,
    /// The panel's display state.
    pub panel: MenuPanel,
    /// The number of visible buttons.
    pub visible_count: f64,
    /// The hovered button, or -1.
    pub hovered: f64,
    /// The hovered button of the previous frame.
    pub previous_hovered: f64,
    /// The pressed button, or -1.
    pub pressed: f64,
    /// Whether the next layout writes the button texts.
    pub first_layout: bool,
    /// The panel animation's phase.
    pub phase: f64,
    /// The ghost animation's phase.
    pub cursor_cycle: f64,
    /// The title blink's frame counter.
    pub title_timer: f64,
    /// `Date.now()` of the previous frame.
    pub last_frame_time: f64,
    /// `menu_hue`, the ships' hue in degrees.
    pub hue: f64,
    /// The title's HTML text.
    pub title_text: String,
    /// The subtitle's HTML text.
    pub subtitle_text: String,
    /// The sanitized name in the terminal prompt.
    pub terminal_prompt: String,
    /// Whether the hue readout timeout is pending.
    pub hue_timeout_pending: bool,
    /// When the menu music started, or infinity before it.
    pub particle_start_time: f64,
    /// The debug flag that starts every ship at once.
    pub force_particles: bool,
    /// The pointer's horizontal position in the menu panel.
    pub pointer_horizontal: f64,
    /// The pointer's vertical position in the menu panel.
    pub pointer_vertical: f64,
}

impl Default for Menu {
    /// The closure state before the first menu is built.
    fn default() -> Self {
        let buttons = (0..BUTTON_COUNT)
            .map(|index| {
                let index = crate::atom::index_value(index).unwrap_or(f64::NAN);
                MenuButton {
                    index,
                    text: String::new(),
                    visible: true,
                    vertical: index * BUTTON_LAYOUT.2,
                    alpha: 1.0,
                    highlight_alpha: 1.0,
                    ghost_alpha: 1.0,
                    ghost_layer: 117.0,
                    ghost_horizontal: 0.0,
                    ghost_vertical: 0.0,
                    layer: 0.0,
                }
            })
            .collect();
        let particles = (0..PARTICLE_COUNT)
            .map(|index| MenuParticle {
                index: crate::atom::index_value(index).unwrap_or(f64::NAN),
                started: false,
                horizontal: 0.0,
                vertical: 0.0,
                scale: 1.0,
                frame: 1.0,
                animation_delay: 0.0,
            })
            .collect();
        Self {
            shown: false,
            buttons,
            particles,
            panel: MenuPanel {
                horizontal: 400.0,
                vertical: 200.0,
                scale: 1.0,
                rotation: 0.0,
                alpha: PANEL_LAYOUT.1,
                title_alpha: PANEL_LAYOUT.1 * 1.3,
                subtitle_alpha: PANEL_LAYOUT.1 * 0.7,
            },
            visible_count: BUTTON_COUNT_NUMBER,
            hovered: -1.0,
            previous_hovered: -1.0,
            pressed: -1.0,
            first_layout: true,
            phase: 0.0,
            cursor_cycle: 0.0,
            title_timer: TITLE_TIMING.0,
            last_frame_time: 0.0,
            hue: 0.0,
            title_text: String::new(),
            subtitle_text: String::new(),
            terminal_prompt: String::new(),
            hue_timeout_pending: false,
            particle_start_time: f64::INFINITY,
            force_particles: false,
            pointer_horizontal: 0.0,
            pointer_vertical: 0.0,
        }
    }
}

/// `HUD.CreateMenuScreen()`: the menu is built and laid out, its start
/// routine runs, the redirect tester runs and a `map` query is scheduled.
/// `None` where the start routine has no random draw left.
pub fn create_menu_screen(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    let hue = state.main_timeline.menu.hue;
    let particle_start_time = state.main_timeline.menu.particle_start_time;
    let force_particles = state.main_timeline.menu.force_particles;
    state.main_timeline.menu = Menu::default();
    state.main_timeline.menu.hue = hue;
    state.main_timeline.menu.particle_start_time = particle_start_time;
    state.main_timeline.menu.force_particles = force_particles;
    state.main_timeline.menu.shown = true;
    state.main_timeline.menu.last_frame_time = clock();
    events.push(Event::Screen(ScreenEvent::MenuStartAudio));
    events.push(Event::Screen(ScreenEvent::SkyVisible(false)));
    events.push(Event::Screen(ScreenEvent::CreateMenuScreen));
    events.push(Event::Screen(ScreenEvent::MenuShips));
    events.push(Event::Screen(ScreenEvent::MenuPointerListeners));
    events.push(Event::Screen(ScreenEvent::MenuButtons));
    let mut particle_index = 0;
    while particle_index < state.main_timeline.menu.particles.len() {
        let delay = state.random()? * SHIP_ANIMATION_SECONDS;
        if let Some(particle) = state.main_timeline.menu.particles.get_mut(particle_index) {
            particle.animation_delay = delay;
        }
        particle_index += 1;
    }
    redraw_menu_layout(state, events);
    show_menu(state, world, level, events, clock)?;
    events.push(Event::Screen(ScreenEvent::MenuLayersVisible(false)));
    events.push(Event::Screen(ScreenEvent::MenuRedirectTest));
    if state.main_timeline.menu_map_parameter.is_some() {
        state.main_timeline.page_timeouts.push(PageTimeout {
            call: PageTimeoutCall::MenuMapRedirect,
            delay: 0.0,
        });
    }
    Some(())
}

/// Write the button texts on the first pass, then every
/// button's opacity, place and ghost to its display elements.
fn redraw_menu_layout(state: &mut State, events: &mut Events) {
    let menu = &mut state.main_timeline.menu;
    for button in &menu.buttons {
        if menu.first_layout && !button.visible {
            events.push(Event::Screen(ScreenEvent::MenuButton(button.clone())));
        }
        if button.visible {
            events.push(Event::Screen(ScreenEvent::MenuButton(button.clone())));
        }
    }
    menu.first_layout = false;
}

/// The menu's start routine resets the stage and darkness,
/// mixes the volumes, installs the pointer handlers, writes the button
/// captions, removes the hidden entries and starts the frame and wheel
/// listeners. `None` where the original has no random draw left.
fn show_menu(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    crate::main_timeline::screens::stop_timeline();
    events.push(Event::Screen(ScreenEvent::StageScaleShowAll));
    events.push(Event::Screen(ScreenEvent::StageAlignDefault));
    state.darkness_visible = true;
    state.darkness_alpha = 1.0;
    events.push(Event::Screen(ScreenEvent::MenuDarknessAlpha(1.0)));
    events.push(Event::Screen(ScreenEvent::HideLevelTitle));
    events.push(Event::Screen(ScreenEvent::RewindLevelTitle));
    state.main_timeline.final_assault_unlocked = false;
    state.main_timeline.menu.visible_count = BUTTON_COUNT_NUMBER;
    crate::main_timeline::screens::reset_vol(state);
    if crate::gravitator_sound::update_gravitator_vol(state, world, level, events, clock).is_none()
    {
        state.sound_mix.nonmute = false;
    }
    events.push(Event::Screen(ScreenEvent::StageQualityHigh));
    state.fun_time_spend = 0.0;
    if state.main_timeline.custom_cursor {
        events.push(Event::Screen(ScreenEvent::MenuCursorHidden(true)));
    }
    if state.main_timeline.save_sync_failed && !state.main_timeline.save_sync_manual {
        state.main_timeline.save_sync_failed = false;
        state.main_timeline.save_sync_retries = 0.0;
        events.push(Event::LastError(SAVE_SYNC_ERROR));
    }
    state.main_timeline.menu.panel.scale = PANEL_LAYOUT.0;
    state.main_timeline.menu.panel.alpha = PANEL_LAYOUT.1;
    events.push(Event::Screen(ScreenEvent::MenuPointerListeners));
    for (button, text) in state
        .main_timeline
        .menu
        .buttons
        .iter_mut()
        .zip(BUTTON_TEXTS)
    {
        button.text = String::from(text);
        button.ghost_alpha = 0.0;
    }
    remove_menu_item(state, 4.0);
    if !state.main_timeline.menu_official_site && !state.main_timeline.menu_force_official_button {
        remove_menu_item(state, 6.0);
    }
    remove_menu_item(state, 7.0);
    for button in &state.main_timeline.menu.buttons {
        events.push(Event::Screen(ScreenEvent::MenuButton(button.clone())));
    }
    state.main_timeline.menu.panel.rotation = (state.random()? - 0.5) * 0.3;
    let nickname = state.main_timeline.load_input.nickname.clone();
    let terminal_name = terminal_name(&nickname);
    let (version, copyright, rights, welcome, bang, prompt) = MENU_TEXTS;
    state.main_timeline.menu.title_text = String::from(welcome) + &nickname + bang;
    state.main_timeline.menu.subtitle_text = String::from(version) + copyright + rights;
    let _unused_alternate_prompt = terminal_name.clone() + "@localhost:~$ ";
    state.main_timeline.menu.terminal_prompt =
        String::from(prompt) + &terminal_name + "@localhost:/# ";
    events.push(Event::Screen(ScreenEvent::MenuText(
        state.main_timeline.menu.title_text.clone(),
        state.main_timeline.menu.subtitle_text.clone(),
    )));
    state.main_timeline.menu.title_timer = TITLE_TIMING.0;
    for particle in &mut state.main_timeline.menu.particles {
        particle.started = false;
    }
    state.main_timeline.menu.cursor_cycle = 0.0;
    state.main_timeline.menu.last_frame_time = clock();
    events.push(Event::Screen(ScreenEvent::MenuWheelListener));
    events.push(Event::Screen(ScreenEvent::MenuHue(
        state.main_timeline.menu.hue,
    )));
    events.push(Event::Screen(ScreenEvent::MenuPanel(
        state.main_timeline.menu.panel,
    )));
    if state.main_timeline.menu_parameter_pending {
        state.main_timeline.menu_parameter_pending = false;
        state.main_timeline.map_tries = 0.0;
        if let Some(parameter) = state.main_timeline.custom_map_parameter.clone() {
            events.push(Event::Screen(ScreenEvent::PageLoadMap(parameter)));
        }
        state.darkness_alpha = 1.0;
        state.darkness_visible = true;
    }
    if state.main_timeline.redirect_tester_available {
        events.push(Event::Screen(ScreenEvent::MenuRedirectTest));
    }
    Some(())
}

/// Hide a button and move every later button up one row.
fn remove_menu_item(state: &mut State, index: f64) {
    let menu = &mut state.main_timeline.menu;
    if let Some(slot) = crate::atom::slot(index) {
        if let Some(button) = menu.buttons.get_mut(slot) {
            button.visible = false;
        }
    }
    menu.visible_count -= 1.0;
    let mut later = index;
    while later < BUTTON_COUNT_NUMBER {
        if let Some(slot) = crate::atom::slot(later) {
            if let Some(button) = menu.buttons.get_mut(slot) {
                button.vertical -= BUTTON_LAYOUT.2;
            }
        }
        later += 1.0;
    }
}

/// The terminal form of a player's name: lower case, with a space kept as
/// an underscore and every character in the original's forbidden set
/// left alone.
fn terminal_name(nickname: &str) -> String {
    let (forbidden, space, replacement) = NAME_FILTER;
    let mut terminal = String::new();
    for character in nickname.to_lowercase().chars() {
        match (
            !forbidden.contains(character),
            character == space.chars().next().unwrap_or(' '),
        ) {
            (true, true) => terminal.push_str(replacement),
            (true, false) | (false, _) => terminal.push(character),
        }
    }
    terminal
}

/// The empty action shared by the menu buttons.
fn menu_before_action() {}

/// Whether an embedded page may redirect. It is defined but
/// never called by the menu, so it remains a dead candidate.
#[must_use]
pub fn menu_embed_allowed(embed: &str, url: &str) -> bool {
    if embed != "normal" && embed != "null" {
        return false;
    }
    let lower = url.to_lowercase();
    lower.contains("plazmaburst2.com")
        || url.contains("WebServers/home/")
        || url.contains("WebServers/home/")
        || url.contains("Projects Flash")
        || url.contains("Projects%20Fl")
}

/// Whether the pointer is inside a visible button's hit rectangle.
fn contains_button(menu: &Menu, index: f64) -> bool {
    let Some(slot) = crate::atom::slot(index) else {
        return false;
    };
    let Some(button) = menu.buttons.get(slot) else {
        return false;
    };
    button.visible
        && menu.pointer_horizontal > 0.0
        && menu.pointer_horizontal < BUTTON_LAYOUT.0
        && menu.pointer_vertical > button.vertical
        && menu.pointer_vertical < button.vertical + BUTTON_LAYOUT.1
}

/// The pointer layer's move handler: leave the panel outside its hit area,
/// else run the menu's mouse-move handler.
pub fn menu_pointer_move(state: &mut State, _events: &mut Events, horizontal: f64, vertical: f64) {
    state.main_timeline.menu.pointer_horizontal = horizontal;
    state.main_timeline.menu.pointer_vertical = vertical;
    if horizontal > BUTTON_LAYOUT.0
        || vertical > state.main_timeline.menu.visible_count * BUTTON_LAYOUT.1
    {
        menu_mouse_out(state);
        return;
    }
    menu_mouse_move(state);
}

/// Raise the highlight of every visible button under the
/// pointer.
pub fn menu_mouse_move(state: &mut State) {
    let mut index = 0.0;
    while index < BUTTON_COUNT_NUMBER {
        if contains_button(&state.main_timeline.menu, index) {
            let menu = &mut state.main_timeline.menu;
            menu.hovered = index;
            if let Some(slot) = crate::atom::slot(index) {
                if let Some(button) = menu.buttons.get_mut(slot) {
                    button.highlight_alpha =
                        crate::contact::js_min(button.highlight_alpha + 0.5, 1.0);
                }
            }
        }
        index += 1.0;
    }
}

/// The panel's mouse-out handler: forget the hovered button.
pub fn menu_mouse_out(state: &mut State) {
    state.main_timeline.menu.hovered = -1.0;
}

/// The panel's mouse-down handler: press the visible button under the
/// pointer, play its sound and schedule the one-millisecond release.
pub fn menu_mouse_down(state: &mut State, events: &mut Events) {
    let mut index = 0.0;
    while index < BUTTON_COUNT_NUMBER {
        let contains = contains_button(&state.main_timeline.menu, index);
        let menu = &mut state.main_timeline.menu;
        if let Some(slot) = crate::atom::slot(index) {
            if let Some(button) = menu.buttons.get_mut(slot) {
                if button.visible {
                    if contains {
                        menu.hovered = index;
                        menu.pressed = index;
                        button.highlight_alpha = 0.0;
                        button.ghost_alpha = 1.0;
                        button.layer = 5.0;
                        events.push(Event::Screen(ScreenEvent::InfoDownSound));
                    } else {
                        button.layer = 0.0;
                    }
                }
            }
        }
        index += 1.0;
    }
    state.main_timeline.page_timeouts.push(PageTimeout {
        call: PageTimeoutCall::MenuReleaseButton,
        delay: 1.0,
    });
}

/// The menu's one-millisecond timeout: release the pressed button.
pub fn release_menu_button(state: &mut State) {
    let menu = &mut state.main_timeline.menu;
    if menu.pressed != -1.0 {
        if let Some(slot) = crate::atom::slot(menu.pressed) {
            if let Some(button) = menu.buttons.get_mut(slot) {
                button.layer = 0.0;
            }
        }
        menu.pressed = -1.0;
    }
}

/// The panel's click handler: run the pressed button's action, then play
/// the click sound. `None` where a frame change does.
pub fn menu_click(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    let mut index = 0.0;
    let mut clicked = None;
    while index < BUTTON_COUNT_NUMBER {
        let contains = contains_button(&state.main_timeline.menu, index);
        let menu = &mut state.main_timeline.menu;
        if let Some(slot) = crate::atom::slot(index) {
            if let Some(button) = menu.buttons.get_mut(slot) {
                if button.visible {
                    button.layer = 0.0;
                    if menu.pressed == index && contains {
                        button.layer = 0.0;
                        menu.pressed = -1.0;
                        menu.hovered = index;
                        clicked = Some(index);
                        break;
                    }
                }
            }
        }
        index += 1.0;
    }
    let Some(index) = clicked else {
        return Some(());
    };
    match index {
        0.0 => {
            menu_before_action();
            go_to_and_stop(state, world, level, events, FrameLabel::Campaign, clock)?;
        }
        1.0 => events.push(Event::Screen(ScreenEvent::MenuNavigate(MENU_URLS.0))),
        2.0 => {
            menu_before_action();
            go_to_and_stop(state, world, level, events, FrameLabel::Options, clock)?;
        }
        3.0 | 4.0 => {
            state.mp_favor_the_shooter = index == 3.0;
            menu_before_action();
            events.push(Event::Screen(ScreenEvent::MenuStartMultiplayer));
        }
        5.0 => {
            menu_before_action();
            go_to_and_stop(state, world, level, events, FrameLabel::Credits, clock)?;
        }
        6.0 => events.push(Event::Screen(ScreenEvent::MenuNavigate(MENU_URLS.1))),
        7.0 => events.push(Event::Screen(ScreenEvent::MenuNavigate(MENU_URLS.2))),
        _ => {}
    }
    events.push(Event::Screen(ScreenEvent::InfoActSound));
    Some(())
}

/// Advance the ships, title blink, panel, darkness and
/// button ghosts, then redraw the menu. `None` where a ship has no random
/// draw left.
pub fn menu_enter_frame(
    state: &mut State,
    events: &mut Events,
    now: f64,
    timer: f64,
) -> Option<()> {
    let mut menu = state.main_timeline.menu.clone();
    let result = (|| {
        let elapsed = (now - menu.last_frame_time) / FRAME_MILLISECONDS;
        menu.last_frame_time = now;
        let (ship_delay, ship_step, ship_frames) = SHIP_TIMING;
        let mut index = 0.0;
        while index < PARTICLE_COUNT_NUMBER {
            let slot = crate::atom::slot(index)?;
            let particle = menu.particles.get_mut(slot)?;
            if !particle.started
                && (timer > menu.particle_start_time + ship_delay + index * ship_step
                    || menu.force_particles)
            {
                particle.started = true;
                particle.frame = 1.0 + js_floor(state.random()? * ship_frames);
                let angle = state.random()? * core::f64::consts::PI * 2.0;
                let distance = state.random()? * 200.0;
                particle.horizontal = js_sin(angle) * distance - 100.0;
                particle.vertical = js_cos(angle) * distance + js_sin(angle) * distance + 20.0;
                particle.scale = 2.5 + js_cos(angle);
            }
            events.push(Event::Screen(ScreenEvent::MenuParticle(*particle)));
            index += 1.0;
        }
        let (_title_start, title_blink, title_reset) = TITLE_TIMING;
        if menu.title_timer == title_blink {
            menu.title_text = menu.terminal_prompt.clone() + "█";
            events.push(Event::Screen(ScreenEvent::MenuText(
                menu.title_text.clone(),
                menu.subtitle_text.clone(),
            )));
        }
        menu.title_timer += 1.0;
        if menu.title_timer > title_reset {
            menu.title_text.clone_from(&menu.terminal_prompt);
            menu.title_timer = 0.0;
            events.push(Event::Screen(ScreenEvent::MenuText(
                menu.title_text.clone(),
                menu.subtitle_text.clone(),
            )));
        }
        menu.panel.horizontal =
            400.0 + js_sin(menu.phase * 0.25) * js_cos(menu.phase * 0.7) * 100.0;
        menu.panel.vertical = 200.0 + js_cos(menu.phase) * js_sin(menu.phase * 0.6) * 50.0;
        menu.panel.scale = 1.0 + js_sin(menu.phase * 0.15) * js_cos(menu.phase * 0.2) * 0.1;
        menu.phase += 0.01 * elapsed;
        if state.darkness_alpha > 0.0 {
            state.darkness_alpha -= 0.1 * elapsed;
        } else {
            state.darkness_visible = false;
        }
        events.push(Event::Screen(ScreenEvent::MenuDarknessAlpha(
            state.darkness_alpha,
        )));
        menu.cursor_cycle += 0.01 * elapsed;
        if menu.cursor_cycle > core::f64::consts::PI * 4.0 {
            menu.cursor_cycle -= core::f64::consts::PI * 4.0;
        }
        if menu.hovered == -1.0 {
            if menu.panel.alpha > PANEL_LAYOUT.1 {
                menu.panel.alpha -= 0.1 * elapsed;
            }
        } else if menu.panel.alpha < 1.0 {
            menu.panel.alpha += 0.4 * elapsed;
        }
        menu.panel.title_alpha = menu.panel.alpha * 1.3;
        menu.panel.subtitle_alpha = menu.panel.alpha * 0.7;
        if menu.hovered != menu.previous_hovered {
            events.push(Event::Screen(ScreenEvent::InfoOverSound));
        }
        menu.previous_hovered = menu.hovered;
        index = 0.0;
        while index < BUTTON_COUNT_NUMBER {
            let slot = crate::atom::slot(index)?;
            let button = menu.buttons.get_mut(slot)?;
            if (menu.hovered == index && menu.pressed == -1.0) || menu.pressed == index {
                button.alpha = 1.0;
                button.highlight_alpha = crate::contact::js_min(button.highlight_alpha + 0.5, 1.0);
            } else {
                if button.highlight_alpha > 0.0 {
                    button.highlight_alpha -= 0.1 * elapsed;
                }
                button.alpha = 0.5;
            }
            button.ghost_alpha =
                button.highlight_alpha * (0.3 + js_sin(menu.cursor_cycle * 4.0) * 0.1);
            button.ghost_layer = crate::bone::morph_with_time_scale(
                button.ghost_layer,
                -crate::contact::js_max(button.highlight_alpha, 0.0) * 100.0,
                0.5,
                elapsed,
            );
            button.ghost_horizontal = js_sin(menu.cursor_cycle) * 20.0;
            button.ghost_vertical = js_cos(menu.cursor_cycle * 2.0) * 10.0;
            events.push(Event::Screen(ScreenEvent::MenuButton(button.clone())));
            index += 1.0;
        }
        events.push(Event::Screen(ScreenEvent::MenuPanel(menu.panel)));
        Some(())
    })();
    state.main_timeline.menu = menu;
    result
}

/// Turn the wheel into a wrapped menu hue and schedule the
/// readout's reset.
pub fn menu_mouse_wheel(state: &mut State, events: &mut Events, delta_vertical: f64) {
    let had_timeout = state.main_timeline.menu.hue_timeout_pending;
    let menu = &mut state.main_timeline.menu;
    let delta = -delta_vertical;
    if (menu.hue < 0.0 && menu.hue + delta > 0.0) || (menu.hue > 0.0 && menu.hue + delta < 0.0) {
        menu.hue = 0.0;
    } else {
        menu.hue += js_round(delta * HUE_TIMING.0);
    }
    if menu.hue > HUE_TIMING.1 {
        menu.hue = -HUE_TIMING.1;
    }
    if menu.hue < -HUE_TIMING.1 {
        menu.hue = HUE_TIMING.1;
    }
    events.push(Event::Screen(ScreenEvent::MenuHue(menu.hue)));
    events.push(Event::Screen(ScreenEvent::MenuHueText(Some(menu.hue))));
    menu.hue_timeout_pending = true;
    if had_timeout {
        state
            .main_timeline
            .cleared_timeouts
            .push(PageTimeoutCall::MenuHueTextReset);
    }
    state.main_timeline.page_timeouts.push(PageTimeout {
        call: PageTimeoutCall::MenuHueTextReset,
        delay: HUE_TIMING.2,
    });
}

/// The menu's 1500-millisecond timeout: clear the hue readout.
pub fn clear_menu_hue_text(state: &mut State, events: &mut Events) {
    state.main_timeline.menu.hue_timeout_pending = false;
    events.push(Event::Screen(ScreenEvent::MenuHueText(None)));
}

/// The menu's zero-delay `map` timeout: force the custom map and open the
/// difficulty screen. `None` where the frame change does.
pub fn open_menu_map(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    let Some(map) = state.main_timeline.menu_map_parameter.take() else {
        return Some(());
    };
    state.force_custom_map = true;
    state.map_id.clone_from(&map);
    go_to_and_stop(state, world, level, events, FrameLabel::Difficulty, clock)
}

/// `HUD.DisposeMenuScreen()`: remove the menu and its pointer layer, show
/// the sky and remove its frame and wheel listeners.
pub fn dispose_menu_screen(state: &mut State, events: &mut Events) {
    state.main_timeline.menu.shown = false;
    events.push(Event::Screen(ScreenEvent::SkyVisible(true)));
    events.push(Event::Screen(ScreenEvent::MenuCursorHidden(false)));
    events.push(Event::Screen(ScreenEvent::DisposeMenuScreen));
}
