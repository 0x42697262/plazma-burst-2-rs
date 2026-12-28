//! The campaign difficulty screen: its backdrop, level title, description,
//! four difficulty buttons and Cancel button. The buttons are display
//! events; the level pointer, modes, death screen and play time are
//! translated.
use crate::atom::World;
use crate::contact::{Event, Events, State};
use crate::main_timeline::events::ScreenEvent;
use crate::map_load::level::Level;
use crate::number_text::number_to_string;
use alloc::string::String;

/// The text before a campaign level number or custom map id.
const TITLE_PARTS: (&str, &str) = ("LEVEL ", "MAP ");

/// The text before and after the chosen difficulty's name.
const HINT_PARTS: (&str, &str) = (
    "PRESS \"SPACE\" BUTTON TO CONTINUE WITH ",
    " LEVEL OF DIFFICULTY",
);

/// The four names of the difficulty, from impossible to easy.
const DIFFICULTY_NAMES: (&str, &str, &str, &str) =
    ("\"IMPOSSIBLE\"", "\"HARD\"", "\"NORMAL\"", "\"EASY\"");

/// The four difficulty buttons, in their original order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Difficulty {
    /// Impossible.
    Impossible,
    /// Hard.
    Hard,
    /// Normal.
    Normal,
    /// Easy.
    Easy,
}

/// The text a difficulty button shows while hovered.
const DIFFICULTY_DESCRIPTIONS: (&str, &str, &str, &str) = (
    "IMPOSSIBLE - JUST LIKE OLD TIMES.",
    "HARD - ENEMIES HAVE A REGENERATION MODULE, MORE HEALTH AT THE FIRST\nMISSIONS, THEY ARE MUCH SMARTER, THEY CAN SEE YOU THROUGH WALLS AND THEY\nNEVER FIGHT THEIR OWN TEAMMATES.",
    "NORMAL - ENEMIES ACT LIKE REAL HUMANS, WHICH DO NOT HAVE DEVICES WHICH\nLET THEM SEE THEIR ENEMIES THROUGH WALLS.",
    "EASY - ENOUGH TO TEST YOUR SKILLS! CHOOSE THIS DIFFICULTY IF IT'S FIRST\nTIME YOU PLAYING A SHOOTER GAME.",
);

/// `HUD.CreateDifficultyScreen()`: the screen is built, then its level
/// title, difficulty hint and button listeners show. `None` where
/// [`show_difficulty`] returns `None`.
pub fn create_difficulty_screen(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    events.push(Event::Screen(ScreenEvent::CreateDifficultyScreen));
    show_difficulty(state, world, level, events, clock)
}

/// `HUD.DisposeDifficultyScreen()`: the difficulty clip leaves the stage.
pub fn dispose_difficulty_screen(events: &mut Events) {
    events.push(Event::Screen(ScreenEvent::DisposeDifficultyScreen));
}

/// The difficulty screen's start: the campaign pointer follows the level
/// just played, the death screen hides, the volumes reset, the stage takes
/// high quality and focus, the play time and spectator flag start over,
/// the title names the level or map, the hint names the current difficulty
/// and the buttons take their listeners. `None` where the original throws.
fn show_difficulty(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    if state.campaign.cmpg_this_level >= 0.0 {
        state.campaign.level_pointer = state.campaign.cmpg_this_level;
    }
    crate::main_timeline::screens::stop_timeline();
    state.darkness_visible = false;
    state.darkness_alpha = 0.0;
    crate::main_timeline::screens::reset_vol(state);
    crate::gravitator_sound::update_gravitator_vol(state, world, level, events, clock)?;
    events.push(Event::Screen(ScreenEvent::StageQualityHigh));
    events.push(Event::Screen(ScreenEvent::StageFocus));
    state.fun_time_spend = 0.0;
    state.mp_spectator = false;
    let title = if state.force_custom_map {
        String::from(TITLE_PARTS.1) + &state.map_id
    } else {
        String::from(TITLE_PARTS.0) + &number_to_string(state.campaign.cmpg_this_level + 1.0)
    };
    events.push(Event::Screen(ScreenEvent::DifficultyTitle(title)));
    let (impossible, hard, normal, easy) = DIFFICULTY_NAMES;
    let difficulty = match (state.low_hps, state.easy_mode, state.pro_bots) {
        (true, _, _) => impossible,
        (false, true, _) => easy,
        (false, false, true) => hard,
        (false, false, false) => normal,
    };
    let hint = String::from(HINT_PARTS.0) + difficulty + HINT_PARTS.1;
    events.push(Event::Screen(ScreenEvent::DifficultyHint(hint)));
    events.push(Event::Screen(ScreenEvent::DifficultyButtons));
    Some(())
}

/// A difficulty button's click: play its sound, set the three difficulty
/// flags, then load the custom map or save and load the campaign level.
/// The map load itself is a page event.
pub fn choose_difficulty(state: &mut State, events: &mut Events, difficulty: Difficulty) {
    events.push(Event::Screen(ScreenEvent::InfoActSound));
    state.easy_mode = difficulty == Difficulty::Easy;
    state.pro_bots = matches!(difficulty, Difficulty::Impossible | Difficulty::Hard);
    state.low_hps = difficulty == Difficulty::Impossible;
    state.main_timeline.map_tries = 0.0;
    if state.force_custom_map {
        events.push(Event::Screen(ScreenEvent::PageLoadMap(
            state.map_id.clone(),
        )));
        return;
    }
    events.push(Event::SaveGame);
    let map = alloc::format!("c{}a", number_to_string(state.campaign.cmpg_this_level));
    events.push(Event::Screen(ScreenEvent::PageLoadMap(map)));
}

/// The difficulty screen's Cancel button.
pub fn cancel_difficulty(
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
        crate::main_timeline::FrameLabel::Campaign,
        clock,
    )
}

/// A difficulty button's mouse-over sound and description.
pub fn hover_difficulty(events: &mut Events, difficulty: Difficulty) {
    events.push(Event::Screen(ScreenEvent::InfoOverSound));
    let description = match difficulty {
        Difficulty::Impossible => DIFFICULTY_DESCRIPTIONS.0,
        Difficulty::Hard => DIFFICULTY_DESCRIPTIONS.1,
        Difficulty::Normal => DIFFICULTY_DESCRIPTIONS.2,
        Difficulty::Easy => DIFFICULTY_DESCRIPTIONS.3,
    };
    events.push(Event::Screen(ScreenEvent::DifficultyHint(String::from(
        description,
    ))));
}

/// A difficulty button's mouse-down sound.
pub fn press_difficulty(events: &mut Events) {
    events.push(Event::Screen(ScreenEvent::InfoDownSound));
}

/// A difficulty button's mouse-out clears its description.
pub fn leave_difficulty(events: &mut Events) {
    events.push(Event::Screen(ScreenEvent::DifficultyHint(String::new())));
}
