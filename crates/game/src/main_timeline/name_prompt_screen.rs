//! The name prompt: its backdrop and input request, the placeholder and
//! random-name suggestions, and the timeout that opens the menu. The
//! prompt is a display event; the nickname, multiplayer nickname and save
//! are translated.
use crate::atom::{World, slot};
use crate::contact::{Event, Events, State};
use crate::main_timeline::events::ScreenEvent;
use crate::map_load::level::Level;
use alloc::string::String;
use pb2_js_number::js_floor;

/// The prompt's text.
const PROMPT_TEXT: &str = "Enter your name:";

/// The placeholder names, in the order the prompt suggests them.
const PLACEHOLDERS: (&str, &str, &str, &str) = (
    "Type Your Name Here",
    "Type Your Name Here!",
    "Type Your Name Here!!",
    "Type Your Name Here!!!",
);

/// The names the prompt chooses from after its placeholders.
const RANDOM_NAMES: [&str; 23] = [
    "The Quantum Quokka",
    "Chromatic Chaos",
    "The Rubber Chicken Overlord",
    "The Digital Dandelion",
    "Agent Time Paradox",
    "The Echo Engineer",
    "The Phantom Protocol",
    "The Banana Scout",
    "The Cardboard Crusader",
    "The Magnetic Muffin",
    "Phase Shifter",
    "Dimensional Drifter",
    "The Chosen Twice",
    "The Recurrent Hero",
    "Teddy Bear of Destruction",
    "Mad Toaster",
    "Cuddles the Conqueror",
    "The Plush Punisher",
    "Agent Formal",
    "Pillow Puff Punisher",
    "The Gummy Guardian",
    "Coral Commander",
    "Super Butterfly",
];

/// The initial multiplayer nickname.
pub(crate) const INITIAL_MULTIPLAYER_NICKNAME: &str = "me";

/// `HUD.CreateNamePromptScreen()`: the backdrop is built, the page's login
/// parameter fills an empty nickname, then either the name request shows or
/// the menu opens after a zero-delay timeout.
pub fn create_name_prompt_screen(state: &mut State, events: &mut Events) {
    events.push(Event::Screen(ScreenEvent::CreateNamePromptScreen));
    if let Some(login) = state
        .main_timeline
        .login_parameter
        .as_ref()
        .filter(|login| !login.is_empty())
    {
        state.main_timeline.load_input.nickname.clone_from(login);
    }
    if state.main_timeline.load_input.nickname.is_empty() {
        state.main_timeline.name_prompt_candidate = String::new();
        request_name_prompt(state, events);
    } else {
        schedule_name_prompt_done(state);
    }
}

/// `HUD.DisposeNamePromptScreen()`: the name prompt clip leaves the stage.
pub fn dispose_name_prompt_screen(events: &mut Events) {
    events.push(Event::Screen(ScreenEvent::DisposeNamePromptScreen));
}

/// The name prompt's zero-delay timeout: the protected values are checked,
/// the stage goes to `menu`, and they are stored again. `None` where the
/// frame change does.
pub fn finish_name_prompt(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    crate::frame::var_change_prevent_start(state, world)?;
    crate::main_timeline::go_to_and_stop(
        state,
        world,
        level,
        events,
        crate::main_timeline::FrameLabel::Menu,
        clock,
    )?;
    crate::frame::var_change_prevent_end(state, world, level, events)
}

/// Schedule the name prompt's zero-delay timeout.
fn schedule_name_prompt_done(state: &mut State) {
    state
        .main_timeline
        .page_timeouts
        .push(crate::main_timeline::PageTimeout {
            call: crate::main_timeline::PageTimeoutCall::NamePromptDone,
            delay: 0.0,
        });
}

/// Show the name request with the current candidate as its initial value.
fn request_name_prompt(state: &State, events: &mut Events) {
    events.push(Event::Screen(ScreenEvent::NamePromptRequest(
        PROMPT_TEXT,
        state.main_timeline.name_prompt_candidate.clone(),
    )));
}

/// Advance a placeholder to the next suggestion, then to a random name.
/// A name that is not a placeholder returns `false`. `None` where the
/// original has no random draw left.
fn advance_name_prompt_candidate(state: &mut State) -> Option<bool> {
    let (first, second, third, fourth) = PLACEHOLDERS;
    let random_draw = if state.main_timeline.name_prompt_candidate == fourth {
        Some(state.random()?)
    } else {
        None
    };
    let candidate = &mut state.main_timeline.name_prompt_candidate;
    if candidate.is_empty() {
        *candidate = String::from(first);
    } else if candidate == first {
        *candidate = String::from(second);
    } else if candidate == second {
        *candidate = String::from(third);
    } else if candidate == third {
        *candidate = String::from(fourth);
    } else if candidate == fourth {
        let index = slot(js_floor(
            random_draw? * crate::atom::index_value(RANDOM_NAMES.len())?,
        ))?;
        *candidate = String::from(*RANDOM_NAMES.get(index)?);
    } else {
        return Some(false);
    }
    Some(true)
}

/// The name request's callback: cancel opens the menu, a placeholder asks
/// again with the next suggestion, and any other name becomes the
/// multiplayer nickname and the player's saved name before the menu opens.
/// `None` where the original has no random draw left.
pub fn name_prompt_response(
    state: &mut State,
    events: &mut Events,
    response: Option<String>,
) -> Option<()> {
    let Some(response) = response else {
        schedule_name_prompt_done(state);
        return Some(());
    };
    state.main_timeline.name_prompt_candidate = response;
    if advance_name_prompt_candidate(state)? {
        request_name_prompt(state, events);
        return Some(());
    }
    state
        .main_timeline
        .mp_nick
        .clone_from(&state.main_timeline.name_prompt_candidate);
    if state.main_timeline.load_input.nickname != state.main_timeline.name_prompt_candidate {
        state
            .main_timeline
            .load_input
            .nickname
            .clone_from(&state.main_timeline.name_prompt_candidate);
        events.push(Event::SaveGame);
    }
    schedule_name_prompt_done(state);
    Some(())
}
