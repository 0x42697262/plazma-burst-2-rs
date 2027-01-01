//! The page's key and mouse handlers. Each runs the stage's listeners of
//! its event at once, as the browser dispatches it: between two ticks,
//! never inside one.
use crate::contact::Events;
use crate::page::{Page, PageHost, PageStop};

/// `keydown` of the window: the stage's key down listeners (the game's
/// key handler) get the key's `keyCode` alone ([`key_press`]).
///
/// # Errors
/// As [`key_press`].
pub fn key_down(page: &mut Page, host: &mut impl PageHost, key_code: u32) -> Result<(), PageStop> {
    key_press(page, host, &crate::chat_input::KeyPress::code(key_code))
}

/// `keydown` of the window: the stage's key down listeners (the game's
/// key handler) get the key's `keyCode`, its text `key` and `ctrlKey`.
/// The browser repeats it while the key is held. Where the handler
/// throws, the page reports the error and goes on.
///
/// # Errors
/// [`PageStop::KeyHandler`] where the game's handler returns `None`
/// without an exception.
///
/// A host that has the physical key code can pass it to [`keyboard_event`].
pub fn key_press(
    page: &mut Page,
    host: &mut impl PageHost,
    press: &crate::chat_input::KeyPress,
) -> Result<(), PageStop> {
    keyboard_event(page, host, press, None)
}

/// Dispatch the stage listener before inspecting the menu and HUD. The
/// window's physical code is independent of the numeric key code.
///
/// # Errors
/// As [`key_press`]. A thrown stage handler skips the window shortcuts.
pub fn keyboard_event(
    page: &mut Page,
    host: &mut impl PageHost,
    press: &crate::chat_input::KeyPress,
    physical_code: Option<&str>,
) -> Result<(), PageStop> {
    let mut events = Events::default();
    host.supply(&mut page.game.state);
    let game = &mut page.game;
    let handled = crate::key_handlers::key_down(
        &mut game.state,
        &mut game.world,
        &mut game.level,
        &mut events,
        press,
        &mut || host.date_now(),
    );
    let is_page_error = handled.is_none() && crate::thrown::catch(&mut page.game.state).is_some();
    if handled.is_none() && !is_page_error {
        return Err(PageStop::KeyHandler(press.code, events));
    }
    if !is_page_error && let Some(window) = &mut page.window {
        let state = &page.game.state;
        let context = MenuKeyContext {
            label: crate::main_timeline::FrameLabel::from_frame(state.main_timeline_frame),
            is_settings_open: state.respawn.settings_shown,
            is_quick_panel_visible: window.quick_panel_visible,
            is_camp_score_visible: state.main_timeline.camp_score_shown == Some(true),
        };
        for action in page_key_shortcuts(press.code, physical_code, context) {
            if action == PageKeyAction::HideQuickPanel {
                window.quick_panel_visible = false;
            }
            if action == PageKeyAction::DismissCampScore {
                page.game.state.main_timeline.camp_score_shown = Some(false);
            }
            page.actions.push(crate::page::PageAction::Keyboard(action));
        }
    }
    page.game.take_timeouts(host);
    Ok(())
}

/// `keyup` of the window: the stage's key up listeners.
///
/// # Errors
/// [`PageStop::KeyHandler`] where the game's handler returns `None`.
pub fn key_up(page: &mut Page, host: &mut impl PageHost, key_code: u32) -> Result<(), PageStop> {
    let mut events = Events::default();
    host.supply(&mut page.game.state);
    let game = &mut page.game;
    let handled = crate::key_handlers::key_up(
        &mut game.state,
        &mut game.world,
        &mut game.level,
        &mut events,
        key_code,
        &mut || host.date_now(),
    );
    if handled.is_none() {
        return Err(PageStop::KeyHandler(key_code, events));
    }
    page.game.take_timeouts(host);
    Ok(())
}

/// `mousedown` of the window, for any button: the stage's mouse down
/// listeners (the game's fire button handler, while a level registers
/// it).
///
/// # Errors
/// [`PageStop::MouseHandler`] where the game's handler returns `None`.
///
/// Browser hosts call [`window_mouse_down`] for the actions around this
/// listener, including focus and the debug drag.
pub fn mouse_down(page: &mut Page) -> Result<(), PageStop> {
    if page.game.state.main_timeline.listeners.mouse_down {
        let mut events = Events::default();
        let game = &mut page.game;
        let handled =
            crate::key_handlers::mouse_down(&mut game.state, &game.world, &game.level, &mut events);
        if handled.is_none() {
            return Err(PageStop::MouseHandler);
        }
    }
    Ok(())
}

/// `mouseup` of the window, for any button: the stage's mouse up
/// listeners (while a level registers them), then its click listeners
/// (buttons of the screens).
///
/// Browser hosts dispatch the display listeners through [`window_mouse_up`].
pub fn mouse_up(page: &mut Page) {
    if page.game.state.main_timeline.listeners.mouse_up {
        crate::key_handlers::mouse_up(&mut page.game.state);
    }
}

/// A locked pointer reports relative motion instead of page coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PointerMotion {
    /// Window position in CSS pixels.
    Absolute(f64, f64),
    /// Relative motion and body bounds in CSS pixels.
    Locked {
        /// The event's movement, horizontal then vertical.
        movement: (f64, f64),
        /// Body client width and height, not the canvas dimensions.
        body_size: (f64, f64),
    },
}

/// The unadjusted input setting scales sensitivity to a reference width.
const RAW_POINTER_MODE: f64 = 2.0;

/// Reference width and height used only for unadjusted pointer motion.
const POINTER_REFERENCE: (f64, f64) = (2750.0, 2750.0 / 2.0);

/// `pointermove` of the page's body: relative movement changes the kept
/// position immediately, but stage listeners wait for a tick or drawing.
pub fn pointer_motion(page: &mut Page, motion: PointerMotion) {
    let (horizontal, vertical) = match motion {
        PointerMotion::Absolute(horizontal, vertical) => (horizontal, vertical),
        PointerMotion::Locked {
            movement,
            body_size,
        } => {
            let mut multiplier = page.settings.cursor_sensitivity;
            if page.settings.lock_cursor == RAW_POINTER_MODE {
                let (width, height) = page.layout.inner_size;
                let scale = crate::contact::js_min(
                    width / POINTER_REFERENCE.0,
                    height / POINTER_REFERENCE.1,
                );
                multiplier *= scale;
            }
            let (left, top) = page.pointer.page_position;
            (
                crate::physics::limit(0.0, left + movement.0 * multiplier, body_size.0),
                crate::physics::limit(0.0, top + movement.1 * multiplier, body_size.1),
            )
        }
    };
    page.pointer.move_to(horizontal, vertical);
}

/// An unlocked pointer reports the new position directly.
pub fn pointer_move(page: &mut Page, page_horizontal: f64, page_vertical: f64) {
    pointer_motion(
        page,
        PointerMotion::Absolute(page_horizontal, page_vertical),
    );
}

/// `resize` of the window ([`crate::page::pointer::Layout::resize`]).
pub fn resize(page: &mut Page, inner_width: f64, inner_height: f64) {
    page.layout
        .resize(page.game.state.render_resolution, inner_width, inner_height);
}

/// Keyboard code that triggers global audio volume refresh (`KeyP`).
const MUTE_KEY_CODE: &str = "KeyP";

/// Key codes handled by the page's menu shortcuts: Escape, Space, Enter,
/// R and Tab.
const KEY_ESCAPE: u32 = 27;

/// Space bar key code.
const KEY_SPACE: u32 = 32;

/// Enter key code.
const KEY_ENTER: u32 = 13;

/// R key code.
const KEY_R: u32 = 82;

/// Tab key code.
const KEY_TAB: u32 = 9;

/// Right mouse button index (`e.button === 2`).
const RIGHT_MOUSE_BUTTON: u32 = 2;

/// Primary mouse button `which` value (`e.which === 1`).
const PRIMARY_MOUSE_WHICH: u32 = 1;

/// Screen state read by the page's `keydown` shortcuts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MenuKeyContext {
    /// Current main-timeline frame label.
    pub label: Option<crate::main_timeline::FrameLabel>,
    /// Whether the HUD settings panel is open.
    pub is_settings_open: bool,
    /// Whether the quick-panel popup is visible.
    pub is_quick_panel_visible: bool,
    /// Whether the campaign score popup is visible.
    pub is_camp_score_visible: bool,
}

/// One host action produced by the page's `keydown` handler after the
/// stage's own key listeners run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageKeyAction {
    /// Refresh global audio volume (`KeyP`).
    UpdateGlobalVolume,
    /// Click the HUD settings close button.
    ClickSettingsClose,
    /// Hide the quick-panel popup.
    HideQuickPanel,
    /// Click the back button of the active menu screen.
    ClickScreenBack(crate::main_timeline::FrameLabel),
    /// Click the campaign score popup's close button.
    ClickCampScoreClose,
    /// Close the credits screen.
    CloseCredits,
    /// Click the HUD settings confirm button.
    ClickSettingsConfirm,
    /// Play info sound and hide the campaign score popup.
    DismissCampScore,
    /// Launch the selected campaign level.
    LaunchCampaign,
    /// Start the level from the difficulty screen (`goto_map`).
    StartDifficultyMap,
    /// Leave the main screen for `loading`.
    StartFromMain,
    /// Suppress browser default Tab focus movement.
    PreventDefault,
}

/// Evaluate the page-level `keydown` shortcuts for `key_code` and
/// optional physical `code` in `context`.
#[must_use]
pub fn page_key_shortcuts(
    key_code: u32,
    code: Option<&str>,
    context: MenuKeyContext,
) -> alloc::vec::Vec<PageKeyAction> {
    use crate::main_timeline::FrameLabel;
    let mut actions = alloc::vec::Vec::new();
    if code == Some(MUTE_KEY_CODE) {
        actions.push(PageKeyAction::UpdateGlobalVolume);
    }
    if key_code == KEY_ESCAPE {
        if context.is_settings_open {
            actions.push(PageKeyAction::ClickSettingsClose);
        } else if context.is_quick_panel_visible {
            actions.push(PageKeyAction::HideQuickPanel);
        } else if let Some(label) = context.label {
            match label {
                FrameLabel::Custom
                | FrameLabel::Achievements
                | FrameLabel::Options
                | FrameLabel::Equipment
                | FrameLabel::SecondEquipment
                | FrameLabel::Difficulty
                | FrameLabel::Main => {
                    actions.push(PageKeyAction::ClickScreenBack(label));
                }
                FrameLabel::Campaign => {
                    if context.is_camp_score_visible {
                        actions.push(PageKeyAction::ClickCampScoreClose);
                    } else {
                        actions.push(PageKeyAction::ClickScreenBack(FrameLabel::Campaign));
                    }
                }
                FrameLabel::Credits => {
                    actions.push(PageKeyAction::CloseCredits);
                }
                _ => {}
            }
        }
    } else if key_code == KEY_SPACE || key_code == KEY_ENTER || key_code == KEY_R {
        if (key_code == KEY_SPACE || key_code == KEY_ENTER) && context.is_settings_open {
            actions.push(PageKeyAction::ClickSettingsConfirm);
        } else {
            match context.label {
                Some(FrameLabel::Campaign) => {
                    if context.is_camp_score_visible {
                        actions.push(PageKeyAction::DismissCampScore);
                    } else {
                        actions.push(PageKeyAction::LaunchCampaign);
                    }
                }
                Some(FrameLabel::Difficulty) => {
                    actions.push(PageKeyAction::StartDifficultyMap);
                }
                Some(FrameLabel::Main) => {
                    actions.push(PageKeyAction::StartFromMain);
                }
                _ => {}
            }
        }
    }
    if key_code == KEY_TAB {
        actions.push(PageKeyAction::PreventDefault);
    }
    actions
}

/// Right-click debug teleport from the page's `mousedown` handler: when
/// `button == 2`, debug builds are enabled, not in multiplayer,
/// `main_debug_mode` is set, and the local player exists, shifts all
/// eight body atoms and the player's position to `(tarx, tary)`.
pub fn debug_teleport_local_player(
    state: &crate::contact::State,
    world: &mut crate::atom::World,
    is_debug: bool,
    button: u32,
) -> bool {
    if button != RIGHT_MOUSE_BUTTON || !is_debug || state.mp_mode || !state.main_debug_mode {
        return false;
    }
    let Some(my_slot) = crate::atom::slot(state.mp_myid) else {
        return false;
    };
    let Some(player) = world.mens.get(my_slot) else {
        return false;
    };
    let toe_slot = player.b_toe.and_then(crate::atom::slot);
    let Some(toe_index) = toe_slot else {
        return false;
    };
    let toe_horizontal = world.atoms.ax.get(toe_index).copied().unwrap_or(f64::NAN);
    let toe_vertical = world.atoms.ay.get(toe_index).copied().unwrap_or(f64::NAN);
    let delta_horizontal = player.tarx - toe_horizontal;
    let delta_vertical = player.tary - toe_vertical;
    let atom_ids = [
        player.b_body,
        player.b_toe,
        player.b_arm1,
        player.b_arm2,
        player.b_leg1,
        player.b_leg2,
        player.b_head_start,
        player.b_head_end,
    ];
    for atom_id in atom_ids {
        if let Some(atom_slot) = atom_id.and_then(crate::atom::slot) {
            if let Some(horizontal) = world.atoms.ax.get_mut(atom_slot) {
                *horizontal += delta_horizontal;
            }
            if let Some(vertical) = world.atoms.ay.get_mut(atom_slot) {
                *vertical += delta_vertical;
            }
        }
    }
    if let Some(player) = world.mens.get_mut(my_slot) {
        player.position_horizontal += delta_horizontal;
        player.position_vertical += delta_vertical;
    }
    true
}

/// Whether the page's `mousedown` handler calls `preventDefault` before
/// replacing it with a no-op: only when the target is `document.body`
/// and the page is not inside a parent frame.
#[must_use]
pub const fn should_prevent_mouse_down_default(
    target_is_body: bool,
    has_parent_window: bool,
) -> bool {
    target_is_body && !has_parent_window
}

/// Whether the page's `mouseup` handler calls `preventDefault`
/// (`e.which === 1`).
#[must_use]
pub const fn should_prevent_mouse_up_default(which: u32) -> bool {
    which == PRIMARY_MOUSE_WHICH
}

/// Effects of the page's `onfocus` / `onblur` handlers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FocusOutcome {
    /// Hide the context dropdown clip if it exists.
    pub hide_dropdown: bool,
    /// Stage event dispatched (`Activate` on focus, `Deactivate` on
    /// blur).
    pub stage_event: crate::page::stage_api::StageEventId,
    /// Refresh global audio volume.
    pub update_global_volume: bool,
}

/// Page `onfocus` (`activated = true`) and `onblur` (`activated = false`)
/// outcome.
#[must_use]
pub const fn focus_change(activated: bool) -> FocusOutcome {
    if activated {
        return FocusOutcome {
            hide_dropdown: true,
            stage_event: crate::page::stage_api::StageEventId::Activate,
            update_global_volume: true,
        };
    }
    FocusOutcome {
        hide_dropdown: true,
        stage_event: crate::page::stage_api::StageEventId::Deactivate,
        update_global_volume: true,
    }
}

/// Browser effects around a stage pointer event. The host applies these
/// synchronously: focusing the release target reads the clip chosen by
/// the preceding mouse-down listeners.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerAction {
    /// Resume the browser's suspended audio context.
    ResumeAudio,
    /// Reconcile the fullscreen setting with the browser's current state.
    UpdateFullscreen,
    /// Request or exit pointer lock according to the current screen.
    UpdatePointerLock,
    /// Cancel this browser event's default action.
    PreventDefault,
    /// Replace the mouse event's cancellation method with an empty call.
    DisablePrevention,
    /// Dispatch to the display listeners of the stage.
    Stage(crate::page::stage_api::StageEventId),
    /// Give focus to the clip chosen on mouse down.
    FocusReleaseTarget,
}

/// Browser properties read by the mouse-down handler.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MousePress {
    /// Zero-based button index.
    pub button: u32,
    /// The document currently has a pointer lock element.
    pub pointer_locked: bool,
    /// The original event targeted the page body.
    pub target_is_body: bool,
    /// The browser exposes a parent window.
    pub has_parent: bool,
}

/// Dispatch the page's press, including the game's registered fire
/// listener and the debug gesture after focus has changed.
///
/// # Errors
/// The game's mouse-down handler stopped before assigning stage focus.
pub fn window_mouse_down(
    page: &mut Page,
    press: MousePress,
    debug_build: bool,
    mut apply: impl FnMut(&mut Page, PointerAction),
) -> Result<(), PageStop> {
    apply(page, PointerAction::ResumeAudio);
    apply(page, PointerAction::UpdateFullscreen);
    let lock = page.settings.lock_cursor;
    if lock != 0.0 && !lock.is_nan() && !press.pointer_locked {
        apply(page, PointerAction::UpdatePointerLock);
    }
    if should_prevent_mouse_down_default(press.target_is_body, press.has_parent) {
        apply(page, PointerAction::PreventDefault);
    }
    apply(page, PointerAction::DisablePrevention);
    apply(
        page,
        PointerAction::Stage(crate::page::stage_api::StageEventId::MouseDown),
    );
    mouse_down(page)?;
    apply(page, PointerAction::FocusReleaseTarget);
    debug_teleport_local_player(
        &page.game.state,
        &mut page.game.world,
        debug_build,
        press.button,
    );
    Ok(())
}

/// Release the mouse, including clicks outside the pressed object. Only
/// primary releases suppress the default browser action.
pub fn window_mouse_up(
    page: &mut Page,
    which: u32,
    mut apply: impl FnMut(&mut Page, PointerAction),
) {
    use crate::page::stage_api::StageEventId;
    apply(page, PointerAction::Stage(StageEventId::MouseUp));
    mouse_up(page);
    apply(page, PointerAction::Stage(StageEventId::MouseUpAnywhere));
    apply(page, PointerAction::Stage(StageEventId::Click));
    if should_prevent_mouse_up_default(which) {
        apply(page, PointerAction::PreventDefault);
    }
}

/// The non-passive document wheel handler cancels the default action
/// before the event bubbles to the window's stage listener.
pub fn wheel(page: &mut Page, mut apply: impl FnMut(&mut Page, PointerAction)) {
    apply(page, PointerAction::PreventDefault);
    apply(
        page,
        PointerAction::Stage(crate::page::stage_api::StageEventId::MouseWheel),
    );
}
