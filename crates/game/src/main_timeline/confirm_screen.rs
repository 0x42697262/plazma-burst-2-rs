//! The alert and prompt clip shared by the page's dialogs: its lifetime,
//! input value, OK and Cancel actions, and the label an alert returns to.
use crate::atom::World;
use crate::contact::{Event, Events, State};
use crate::main_timeline::FrameLabel;
use crate::main_timeline::events::ScreenEvent;
use crate::map_load::level::Level;
use alloc::string::String;

/// The default alert message and button captions.
pub const DEFAULT_ALERT_TEXT: &str = "Press OK I guess";
/// The default OK caption.
const DEFAULT_OK_TEXT: &str = "Ok";
/// The default Cancel caption.
const DEFAULT_CANCEL_TEXT: &str = "Cancel";
/// The default prompt message.
const DEFAULT_PROMPT_TEXT: &str = "PASSWORD:";
/// The default prompt OK caption.
const DEFAULT_PROMPT_OK_TEXT: &str = "Join";

/// The confirm clip's layout and input modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConfirmMode {
    /// A centered alert with no input.
    #[default]
    Alert,
    /// A left-aligned prompt with a normal input field.
    Input,
    /// A left-aligned prompt with a password input field.
    Password,
}

/// The alert or prompt clip's closure state.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Confirm {
    /// The message shown in the clip.
    pub text: String,
    /// The input's current value.
    pub value: String,
    /// Whether the clip has an input field.
    pub has_input: bool,
    /// The clip's layout and input mode.
    pub mode: ConfirmMode,
    /// The frame label the OK action returns to.
    pub return_label: Option<FrameLabel>,
}

/// Whether the alert or prompt clip exists.
#[must_use]
pub fn is_confirm_open(state: &State) -> bool {
    state.esc_menu.confirm_shown
}

/// Build an alert with one OK button and an optional return label.
pub fn create_alert_screen(
    state: &mut State,
    events: &mut Events,
    text: String,
    return_label: Option<FrameLabel>,
) {
    create_confirm_screen(
        state,
        events,
        text,
        String::from(DEFAULT_OK_TEXT),
        String::new(),
        ConfirmMode::Alert,
        String::new(),
        return_label,
    );
}

/// Build a prompt with an input, Join and Cancel buttons.
pub fn create_prompt_screen(
    state: &mut State,
    events: &mut Events,
    text: String,
    initial_value: String,
    return_label: Option<FrameLabel>,
) {
    create_confirm_screen(
        state,
        events,
        text,
        String::from(DEFAULT_PROMPT_OK_TEXT),
        String::from(DEFAULT_CANCEL_TEXT),
        ConfirmMode::Password,
        initial_value,
        return_label,
    );
}

/// Build a prompt with a normal input field.
pub fn create_input_screen(
    state: &mut State,
    events: &mut Events,
    text: String,
    initial_value: String,
    return_label: Option<FrameLabel>,
) {
    create_confirm_screen(
        state,
        events,
        text,
        String::from(DEFAULT_PROMPT_OK_TEXT),
        String::from(DEFAULT_CANCEL_TEXT),
        ConfirmMode::Input,
        initial_value,
        return_label,
    );
}

/// Build a prompt with the default password message.
pub fn create_default_prompt_screen(
    state: &mut State,
    events: &mut Events,
    initial_value: String,
    return_label: Option<FrameLabel>,
) {
    create_prompt_screen(
        state,
        events,
        String::from(DEFAULT_PROMPT_TEXT),
        initial_value,
        return_label,
    );
}

/// Build the shared alert or prompt clip, unless one already shows.
pub fn create_confirm_screen(
    state: &mut State,
    events: &mut Events,
    text: String,
    ok_text: String,
    cancel_text: String,
    mode: ConfirmMode,
    initial_value: String,
    return_label: Option<FrameLabel>,
) {
    if state.esc_menu.confirm_shown {
        return;
    }
    let has_input = mode != ConfirmMode::Alert;
    state.esc_menu.confirm_shown = true;
    state.main_timeline.confirm = Confirm {
        text: text.clone(),
        value: initial_value.clone(),
        has_input,
        mode,
        return_label,
    };
    events.push(Event::Screen(ScreenEvent::CreateConfirmScreen {
        text,
        ok_text,
        cancel_text,
        has_input,
        mode,
        initial_value,
        return_label,
    }));
}

/// The confirm input takes this text.
pub fn set_confirm_input(state: &mut State, events: &mut Events, value: String) {
    if !state.esc_menu.confirm_shown || !state.main_timeline.confirm.has_input {
        return;
    }
    state.main_timeline.confirm.value.clone_from(&value);
    events.push(Event::Screen(ScreenEvent::ConfirmInput(value)));
}

/// The OK button: read the input, close the clip, answer, then return to
/// the alert's label. `None` where that frame change does.
pub fn confirm_ok(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    if !state.esc_menu.confirm_shown {
        return Some(());
    }
    let value = if state.main_timeline.confirm.has_input {
        Some(state.main_timeline.confirm.value.clone())
    } else {
        None
    };
    let return_label = state.main_timeline.confirm.return_label;
    crate::quick_save::close_confirm(state, events);
    events.push(Event::Screen(ScreenEvent::ConfirmAnswered(value)));
    if let Some(label) = return_label {
        return crate::main_timeline::go_to_and_stop(state, world, level, events, label, clock);
    }
    Some(())
}

/// The Cancel button: close the clip and report the canceled answer.
pub fn confirm_cancel(state: &mut State, events: &mut Events) {
    if !state.esc_menu.confirm_shown {
        return;
    }
    crate::quick_save::close_confirm(state, events);
    events.push(Event::Screen(ScreenEvent::ConfirmCancelled));
}

/// Remove the alert or prompt clip and forget its input.
pub fn close_confirm_screen(state: &mut State, events: &mut Events) {
    crate::quick_save::close_confirm(state, events);
}
