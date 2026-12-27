//! What the page changes on the stage's sky clip besides its frame: its
//! color transform, which the level start sets to `new ColorTransform(1,1,1)`
//! and trigger actions to their multipliers, and its `visible`, which the
//! `render` chat command sets. The frame handler sends both as events.
//!
//! # Incomplete
//! The `render` chat command runs in the key handler, whose events the
//! page does not hand to the window: the sky's visibility follows only the
//! frame handler's events.
use crate::desktop::game::display::color::ColorTransform;
use pb2_game::contact::{Event, Events};
use pb2_game::main_timeline::events::ScreenEvent;
use pb2_game::trigger::events::TriggerEvent;

/// The multipliers of `new ColorTransform(1,1,1)`.
const UNTINTED: [f64; 3] = [1.0, 1.0, 1.0];

/// The sky clip's color transform and visibility.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SkyLook {
    /// `transform.colorTransform`, `None` until one is set.
    pub(crate) color_transform: Option<ColorTransform>,
    /// `visible`.
    pub(crate) visible: bool,
}

impl Default for SkyLook {
    fn default() -> Self {
        Self {
            color_transform: None,
            visible: true,
        }
    }
}

impl SkyLook {
    /// Follow a frame handler's events in order.
    pub(crate) fn follow(&mut self, events: &Events) {
        for event in &events.0 {
            match event {
                Event::Screen(ScreenEvent::SkyColorReset) => {
                    self.color_transform = Some(ColorTransform::of_numbers(UNTINTED));
                }
                Event::Screen(ScreenEvent::SkyVisible(visible)) => self.visible = *visible,
                Event::Trigger(TriggerEvent::SkyColor(red, green, blue)) => {
                    self.color_transform = Some(ColorTransform::of_numbers([*red, *green, *blue]));
                }
                Event::Trigger(TriggerEvent::SkyMultipliers(multipliers)) => {
                    self.color_transform = Some(ColorTransform::of_variables(multipliers));
                }
                _ => {}
            }
        }
    }
}
