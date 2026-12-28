//! The credits screen's scrolling, links and back action. The credits text
//! itself is a display event; the scroll state, campaign pointer and final
//! assault request are translated.
use crate::atom::World;
use crate::contact::{Event, Events, State};
use crate::main_timeline::events::ScreenEvent;
use crate::map_load::level::Level;
use alloc::string::String;
use pb2_js_number::js_floor;

/// The logo's vertical scale.
const LOGO_SCALE: f64 = 288.0 / 611.0;

/// The logo's offset before its scale and the gap after it.
const LOGO_OFFSET: (f64, f64) = (171.0, 30.0);

/// The number of ordinary credit lines and their height.
const CREDIT_LINES: (f64, f64) = (147.0, 12.0);

/// The gap between the ordinary credits and the final section.
const SECTION_GAP: f64 = 200.0;

/// The final section's ordinary and linked line counts and heights.
const FINAL_LINES: (f64, f64, f64, f64) = (8.0, 12.0, 2.0, 28.0);

/// The gap after the final section and the visible height above the bottom.
const END_GAP: (f64, f64) = (20.0, 260.0);

/// The content's initial and maximum vertical positions.
const CONTENT_VERTICAL: (f64, f64) = (380.0, 388.8);

/// Milliseconds per credits frame step and the auto-scroll speed.
const FRAME_SCROLL: (f64, f64) = (32.0, 0.5);

/// The share of the current position kept while easing to the wheel target.
const SCROLL_KEEP: f64 = 0.7;

/// Frames the wheel pauses auto-scrolling for.
const WHEEL_DELAY: f64 = 30.0;

/// The minimum time between two link opens, in milliseconds.
const LINK_DELAY: f64 = 32.0;

/// The hovered and unhovered text opacities.
const HOVER_ALPHA: (f64, f64) = (1.0, 0.5);

/// The last campaign level and the map the final assault loads.
const FINAL_LEVEL: f64 = 41.0;

/// The map id of the final assault.
const FINAL_MAP: &str = "c41a";

/// The credits screen's closure state.
#[derive(Debug, Clone, PartialEq)]
pub struct Credits {
    /// The content clip's vertical position.
    pub position_vertical: f64,
    /// The vertical position the wheel asks the content to reach.
    pub target_vertical: f64,
    /// The auto-scroll timer, in frame steps.
    pub auto_scroll_timer: f64,
    /// Whether the credits scroll themselves.
    pub auto_scroll: bool,
    /// `Date.now()` of the previous enter-frame callback.
    pub last_frame_time: f64,
    /// The text field hovered by the previous enter-frame callback.
    pub hovered_text: Option<f64>,
    /// The content's lowest vertical position.
    pub minimum_vertical: f64,
    /// The content's highest vertical position.
    pub maximum_vertical: f64,
    /// `Date.now()` of the last opened link.
    pub last_link_time: f64,
}

impl Default for Credits {
    /// The closure state before a credits screen is built.
    fn default() -> Self {
        Self {
            position_vertical: CONTENT_VERTICAL.0,
            target_vertical: 0.0,
            auto_scroll_timer: 0.0,
            auto_scroll: true,
            last_frame_time: 0.0,
            hovered_text: None,
            minimum_vertical: 0.0,
            maximum_vertical: CONTENT_VERTICAL.1,
            last_link_time: 0.0,
        }
    }
}

impl Credits {
    /// The closure state after the credits text is laid out, at `now`.
    #[must_use]
    pub fn new(now: f64) -> Self {
        let (logo_offset, logo_gap) = LOGO_OFFSET;
        let mut offset = js_floor(logo_offset * LOGO_SCALE) + logo_gap;
        let (credit_lines, line_height) = CREDIT_LINES;
        offset += credit_lines * line_height;
        offset += SECTION_GAP;
        let (ordinary_lines, ordinary_height, linked_lines, linked_height) = FINAL_LINES;
        offset += ordinary_lines * ordinary_height + linked_lines * linked_height;
        let (end_gap, visible_height) = END_GAP;
        offset += end_gap;
        Self {
            last_frame_time: now,
            minimum_vertical: visible_height - offset,
            ..Self::default()
        }
    }
}

/// The credits screen's enter-frame callback: auto-scroll or ease to the
/// wheel target, then restore the previous hover and fade the current one.
/// The original's frame-label guard contains only a literal expression, so
/// it does not stop the callback on another label.
pub fn credits_enter_frame(
    state: &mut State,
    events: &mut Events,
    now: f64,
    page_visible: bool,
    current_hover: Option<f64>,
) {
    let credits = &mut state.main_timeline.credits;
    let (frame_milliseconds, scroll_speed) = FRAME_SCROLL;
    let elapsed = (now - credits.last_frame_time) / frame_milliseconds;
    credits.last_frame_time = now;
    let previous_vertical = credits.position_vertical;
    let mut moved = false;
    if credits.auto_scroll {
        credits.auto_scroll_timer -= elapsed;
        if credits.auto_scroll_timer <= 0.0 {
            if page_visible && credits.position_vertical > credits.minimum_vertical {
                credits.position_vertical -= scroll_speed * elapsed;
                if credits.position_vertical < credits.minimum_vertical {
                    credits.position_vertical = credits.minimum_vertical;
                }
                credits.target_vertical = credits.position_vertical;
                moved = true;
            }
        } else {
            credits.position_vertical = crate::bone::morph_with_time_scale(
                credits.position_vertical,
                credits.target_vertical,
                SCROLL_KEEP,
                elapsed,
            );
            moved = true;
        }
    }
    if moved && credits.position_vertical != previous_vertical {
        events.push(Event::Screen(ScreenEvent::CreditsScroll(
            credits.position_vertical,
        )));
    }
    if let Some(previous) = credits.hovered_text {
        events.push(Event::Screen(ScreenEvent::CreditsTextAlpha(
            previous,
            HOVER_ALPHA.0,
        )));
    }
    if let Some(current) = current_hover {
        events.push(Event::Screen(ScreenEvent::CreditsTextAlpha(
            current,
            HOVER_ALPHA.1,
        )));
    }
    credits.hovered_text = current_hover;
}

/// The credits screen's mouse-wheel callback: move the target, clamp it to
/// the content's bounds and pause auto-scrolling for thirty frame steps.
pub fn credits_mouse_wheel(state: &mut State, wheel_delta: f64) {
    let credits = &mut state.main_timeline.credits;
    credits.target_vertical += wheel_delta;
    if credits.target_vertical < credits.minimum_vertical {
        credits.target_vertical = credits.minimum_vertical;
    }
    if credits.target_vertical > credits.maximum_vertical {
        credits.target_vertical = credits.maximum_vertical;
    }
    credits.auto_scroll_timer = WHEEL_DELAY;
}

/// A credits link's click callback: ignore repeated clicks and clicks whose
/// text is no longer hovered, then ask the page to open the link.
pub fn credits_link_clicked(
    state: &mut State,
    events: &mut Events,
    link: String,
    now: f64,
    is_hovered: bool,
) {
    let credits = &mut state.main_timeline.credits;
    if now < credits.last_link_time + LINK_DELAY || !is_hovered {
        return;
    }
    credits.last_link_time = now;
    events.push(Event::Screen(ScreenEvent::CreditsLink(link)));
}

/// The Move to the Final Assault action: point at level 42 and ask the page
/// to load its map.
pub fn credits_final_assault(state: &mut State, events: &mut Events) {
    state.campaign.level_pointer = FINAL_LEVEL;
    state.campaign.cmpg_this_level = FINAL_LEVEL;
    events.push(Event::Screen(ScreenEvent::CreditsFinalAssault(FINAL_MAP)));
}

/// The credits back action: load the final assault after the campaign is
/// beaten, else return to the menu. `None` where the frame change does.
pub fn credits_back(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    if state.campaign.game_beaten {
        credits_final_assault(state, events);
        return Some(());
    }
    crate::main_timeline::go_to_and_stop(
        state,
        world,
        level,
        events,
        crate::main_timeline::FrameLabel::Menu,
        clock,
    )
}

/// `HUD.DisposeCreditsScreen()`: the credits clip leaves the stage.
pub fn dispose_credits_screen(events: &mut Events) {
    events.push(Event::Screen(ScreenEvent::DisposeCreditsScreen));
}
