//! `upload_screenshot`, the function the level start defines on the page:
//! a screenshot of the level at the cursor (the F keys) or of a region
//! (trigger case 243), drawn into a bitmap and sent to the screenshot
//! page. While it draws it hides the characters' and vehicles' labels and
//! the hand holders, censors the decorations' texts, shows the lens flares
//! at their power and folds the spawn texts; it puts all of them back but
//! the flares after. Two locals of the level start's block keep whether a
//! screenshot may be taken and how long the next one waits
//! ([`ScreenshotUpload`]).
use crate::atom::{World, slot};
use crate::contact::{Event, State};
use crate::effect::EffectClass;
use crate::map_load::level::Level;
use crate::region::Region;
use crate::site::Site;
use alloc::string::String;
use alloc::vec::Vec;

/// The locals the level start's block gives `upload_screenshot`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScreenshotUpload {
    /// A screenshot may be taken: `true` where it is declared, `false`
    /// until the wait after the last one is over.
    pub ready: bool,
    /// Milliseconds the next screenshot waits: 1000 where it is declared;
    /// the page's answer sets it.
    pub delay: f64,
}

impl Default for ScreenshotUpload {
    fn default() -> Self {
        Self {
            ready: true,
            delay: FIRST_DELAY,
        }
    }
}

/// `delay` where it is declared, and after a shown screenshot.
const FIRST_DELAY: f64 = 1000.0;

/// `delay` after the page refused a screenshot (`"."`).
const REFUSED_DELAY: f64 = 30000.0;

/// `delay` after the request failed.
const FAILED_DELAY: f64 = 10000.0;

/// The page's answer that refuses a screenshot.
const REFUSED: &str = ".";

/// `kind` of a screenshot at the cursor; any other is of a region.
const AT_CURSOR: f64 = 0.0;

/// The width of the screenshot, which a region's longer side scales to.
const SCREENSHOT_WIDTH: f64 = 400.0;

/// What `upload_screenshot` hands to the display and the network.
#[derive(Debug, Clone, PartialEq)]
pub enum ScreenshotEvent {
    /// The characters' and vehicles' labels (`gui.visible`) and the hand
    /// holders (vehicles of kind 6, `visible`) are kept and hidden.
    HideLabels,
    /// The level is drawn into the screenshot's bitmap: at the cursor
    /// with this scale, or from this corner of a region with this scale.
    Draw {
        /// The scale.
        scale: f64,
        /// The region's corner, `None` at the cursor.
        corner: Option<(f64, f64)>,
    },
    /// The labels and the hand holders take back what
    /// [`ScreenshotEvent::HideLabels`] kept.
    RestoreLabels,
    /// The bitmap, as a JPEG, goes to the screenshot page with the map's
    /// id and this login; the host adds the password, which the state
    /// does not keep, and answers with [`answer_screenshot_upload`].
    Upload {
        /// `map_id`, `MP_map_name`.
        map_id: String,
        /// `l`, `def_login`, where it is not empty.
        login: Option<String>,
    },
    /// The page took the screenshot: it shows on the stage for a second.
    ShowPreview,
}

/// The page's answer to an upload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UploadAnswer {
    /// `Event.COMPLETE` with the page's text.
    Data(String),
    /// `IOErrorEvent.IO_ERROR`.
    InputError,
}

/// `upload_screenshot(kind, scale, region)`. Nothing happens unless
/// screenshots are allowed, every requested custom image has loaded and
/// the wait after the last one is over; then the wait starts again, a
/// page timeout of `delay` milliseconds
/// ([`crate::main_timeline::PageTimeoutCall::ScreenshotReady`]). The labels are hidden, each
/// decoration's text censored (`censored(text,true)`), each flare shown at
/// its power, each spawn text folded to scale 0; for a region the scale
/// becomes 400 over its longer side, where a region that does not exist
/// throws, leaving all of it so. After the drawing the labels and texts
/// are put back, the spawn texts unfolded to scale 1, and the bitmap sent.
/// `None` where the original throws ([`crate::thrown`]): a character,
/// decoration or flare that does not exist, or the region.
///
/// # Quirk
/// A decoration's text that is `undefined` is censored as `"undefined"`
/// and not put back, as only a kept text that is not `null` is.
pub fn upload_screenshot(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut crate::contact::Events,
    (kind, scale, region): (f64, f64, Option<Region>),
) -> Option<()> {
    if !state.main_timeline.level_start.allow_screenshoting {
        return Some(());
    }
    if level.custom_images_requested > state.main_timeline.level_start.images_loaded {
        return Some(());
    }
    if state.screenshot.ready {
        state.screenshot.ready = false;
        let delay = state.screenshot.delay;
        state
            .main_timeline
            .page_timeouts
            .push(crate::main_timeline::PageTimeout {
                call: crate::main_timeline::PageTimeoutCall::ScreenshotReady,
                delay,
            });
    } else {
        return Some(());
    }
    let mut index = 0.0;
    while index < state.playerstotal {
        if slot(index).and_then(|at| world.mens.get(at)).is_none() {
            return crate::thrown::throw(state, Site::UploadScreenshot1);
        }
        index += 1.0;
    }
    let mut index = 0.0;
    while index < state.vehiclestotal {
        if slot(index).and_then(|at| world.vehicles.get(at)).is_none() {
            return crate::thrown::throw(state, Site::UploadScreenshot5);
        }
        index += 1.0;
    }
    events.push(Event::Screenshot(ScreenshotEvent::HideLabels));
    let mut kept: Vec<Option<Option<String>>> = Vec::new();
    let mut index = 0.0;
    while index < level.decorstotal {
        let Some(record) = slot(index).and_then(|at| level.decors.get(at)) else {
            return crate::thrown::throw(state, Site::UploadScreenshot2);
        };
        if record.has_text_field {
            let text = record.text.clone();
            let shown = text.clone().unwrap_or_else(|| String::from("undefined"));
            let censored = crate::censor::censored(state, &shown, true);
            let record = slot(index).and_then(|at| level.decors.get_mut(at))?;
            crate::map_load::decor::set_field_text(record, Some(censored));
            kept.push(Some(text));
        } else {
            kept.push(None);
        }
        index += 1.0;
    }
    let mut index = 0.0;
    while index < world.flares.flarestotal {
        let at = slot(index)?;
        let power = world.flares.flare_power.get(at).copied();
        let Some(flare) = world.flares.flare.get_mut(at) else {
            return crate::thrown::throw(state, Site::UploadScreenshot3);
        };
        flare.alpha = power.unwrap_or(crate::script_value::UNDEFINED_NUMBER);
        flare.visible = true;
        index += 1.0;
    }
    fold_spawn_texts(state, 0.0);
    if kind == AT_CURSOR {
        events.push(Event::Screenshot(ScreenshotEvent::Draw {
            scale,
            corner: None,
        }));
    } else {
        let Some(place) = region else {
            return crate::thrown::throw(state, Site::UploadScreenshot4);
        };
        let longer = crate::contact::js_max(place.width, place.height);
        let scale = SCREENSHOT_WIDTH / crate::physics::math_abs(longer);
        events.push(Event::Screenshot(ScreenshotEvent::Draw {
            scale,
            corner: Some((place.position_horizontal, place.position_vertical)),
        }));
    }
    events.push(Event::Screenshot(ScreenshotEvent::RestoreLabels));
    for (at, text) in kept.into_iter().enumerate() {
        if let (Some(Some(text)), Some(record)) = (text, level.decors.get_mut(at)) {
            crate::map_load::decor::set_field_text(record, Some(text));
        }
    }
    fold_spawn_texts(state, 1.0);
    let login = Some(state.def_login.clone()).filter(|login| !login.is_empty());
    events.push(Event::Screenshot(ScreenshotEvent::Upload {
        map_id: state.mp_map_name.clone(),
        login,
    }));
    Some(())
}

/// `ef[i].scaleX=ef[i].scaleY=scale` for each spawn text, whose clip has
/// the text field `msgtext`.
fn fold_spawn_texts(state: &mut State, scale: f64) {
    for clip in state.ef.iter_mut().flatten() {
        if clip.class == EffectClass::SpawnText {
            clip.scale_y = scale;
            clip.scale_x = scale;
        }
    }
}

/// The function `setTimeout` runs after the wait: a screenshot may be
/// taken again.
pub fn screenshot_ready(state: &mut State) {
    state.screenshot.ready = true;
}

/// The listeners of the upload: a text other than `"."` is a chat line
/// (`ChatNewMsg`), the screenshot shows for a second and the next waits
/// 1000 ms; `"."` makes it wait 30000 ms, a failed request 10000 ms.
/// `None` where the chat line stops.
pub fn answer_screenshot_upload(
    state: &mut State,
    events: &mut crate::contact::Events,
    answer: UploadAnswer,
) -> Option<()> {
    match answer {
        UploadAnswer::Data(text) => {
            if text == REFUSED {
                state.screenshot.delay = REFUSED_DELAY;
            } else {
                crate::chat_message::chat_new_message(state, events, &text)?;
                events.push(Event::Screenshot(ScreenshotEvent::ShowPreview));
                state.screenshot.delay = FIRST_DELAY;
            }
        }
        UploadAnswer::InputError => state.screenshot.delay = FAILED_DELAY,
    }
    Some(())
}
