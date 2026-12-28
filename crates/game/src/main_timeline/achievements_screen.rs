//! The achievements screen: its backdrop and button, one row per badge
//! with its title, count and state, the unlocked count and the button's
//! listeners. The rows are display events; the globals later code reads
//! are translated.
use crate::atom::{World, slot};
use crate::contact::{Event, Events, State};
use crate::main_timeline::events::ScreenEvent;
use crate::map_load::level::Level;
use crate::number_text::number_to_string;
use alloc::string::String;

/// The distance between two achievement rows.
const ROW_VERTICAL_STEP: f64 = 32.0;

/// The text between a badge's count and the count that reaches it.
const COUNT_SEPARATOR: &str = " / ";

/// The text before and after the unlocked count in the screen's title.
const TITLE_PARTS: (&str, &str, &str) = ("Achievements (unlocked ", " of ", ")");

/// The row frame, status color and status text of a reached badge.
const REACHED_STATUS: (f64, &str, &str) = (1.0, "#00FF00", "Unlocked");

/// The row frame, status color and status text of a badge in progress.
const IN_PROGRESS_STATUS: (f64, &str, &str) = (3.0, "#FFFF00", "In progress");

/// The row frame, status color and status text of a locked badge.
const LOCKED_STATUS: (f64, &str, &str) = (2.0, "#FF0000", "Locked");

/// The text of an array entry that is past the end.
const UNDEFINED_TEXT: &str = "undefined";

/// One achievement row, `temp` in the original: its place, title, count
/// and the frame, color and text of its state.
#[derive(Debug, Clone, PartialEq)]
pub struct AchievementRow {
    /// The badge's index.
    pub index: f64,
    /// The row's vertical position in the list.
    pub vertical: f64,
    /// `badge_title[index]`.
    pub title: String,
    /// `badge_stat[index] + " / " + badge_stat_max[index]`.
    pub count: String,
    /// The row clip's frame for its state.
    pub frame: f64,
    /// The status text's color.
    pub status_color: &'static str,
    /// The status text.
    pub status_text: &'static str,
}

/// `HUD.CreateAchievementsScreen()`: the backdrop, title, panel and Done
/// button are built, then the rows and their count show. `None` where
/// [`show_achievements`] returns `None`.
pub fn create_achievements_screen(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    events.push(Event::Screen(ScreenEvent::CreateAchievementsScreen));
    show_achievements(state, world, level, events, clock)
}

/// `HUD.DisposeAchievementsScreen()`: the achievements clip leaves the
/// stage.
pub fn dispose_achievements_screen(events: &mut Events) {
    events.push(Event::Screen(ScreenEvent::DisposeAchievementsScreen));
}

/// The Done button: play its click sound and return to the campaign.
pub fn achievements_done(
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

/// The Done button's mouse-over sound.
pub fn hover_achievements_done(events: &mut Events) {
    events.push(Event::Screen(ScreenEvent::InfoOverSound));
}

/// The Done button's mouse-down sound.
pub fn press_achievements_done(events: &mut Events) {
    events.push(Event::Screen(ScreenEvent::InfoDownSound));
}

/// The achievements screen's start: the death screen hides, the volumes
/// reset, the stage takes high quality, the play time and unlocked count
/// start over, each badge becomes a row, the count shows and the Done
/// button takes its listeners. `None` where the original throws.
fn show_achievements(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    crate::main_timeline::screens::stop_timeline();
    state.darkness_visible = false;
    state.darkness_alpha = 0.0;
    crate::main_timeline::screens::reset_vol(state);
    crate::gravitator_sound::update_gravitator_vol(state, world, level, events, clock)?;
    events.push(Event::Screen(ScreenEvent::StageQualityHigh));
    state.fun_time_spend = 0.0;
    state.i4 = 0.0;
    state.loop_index = 0.0;
    while state.loop_index < state.badges.badges_total {
        let index = slot(state.loop_index)?;
        let reached = state
            .badges
            .badge_reached
            .get(index)
            .copied()
            .unwrap_or(false);
        let count = state.badges.badge_stat.get(index).copied();
        let maximum = state.badges.badge_stat_max.get(index).copied();
        let title = state
            .badges
            .badge_title
            .get(index)
            .cloned()
            .unwrap_or_else(|| String::from(UNDEFINED_TEXT));
        let count_text = number_text(count) + COUNT_SEPARATOR + &number_text(maximum);
        let mut status = LOCKED_STATUS;
        if reached {
            state.i4 += 1.0;
            status = REACHED_STATUS;
        }
        if !reached && count.is_some_and(|value| value > 0.0) {
            status = IN_PROGRESS_STATUS;
        }
        events.push(Event::Screen(ScreenEvent::AchievementsRow(
            AchievementRow {
                index: state.loop_index,
                vertical: state.loop_index * ROW_VERTICAL_STEP,
                title,
                count: count_text,
                frame: status.0,
                status_color: status.1,
                status_text: status.2,
            },
        )));
        state.loop_index += 1.0;
    }
    let (before, of, after) = TITLE_PARTS;
    let title = alloc::format!(
        "{before}{}{of}{}{after}",
        number_to_string(state.i4),
        number_to_string(state.badges.badges_total)
    );
    events.push(Event::Screen(ScreenEvent::AchievementsCount(title)));
    events.push(Event::Screen(ScreenEvent::AchievementsButtons));
    Some(())
}

/// `String(value)` of a badge counter, or `"undefined"` past the end.
fn number_text(value: Option<f64>) -> String {
    match value {
        Some(value) => number_to_string(value),
        None => String::from(UNDEFINED_TEXT),
    }
}
