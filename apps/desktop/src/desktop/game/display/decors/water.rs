//! The water clips (`water`) shown at the bottom of `graphics_3d_front`
//! (after `shadowbmp`, in reverse order of `WaterShown`, since each is
//! added at index 0) and the interpolation samples of the visible doors'
//! `texture_front0` surface links (`surf_lnk`).
//!
//! Each shown water clip draws a 100 by 100 rectangle scaled to the water
//! area's size: acid (frame 1) in `#91fa0c` with overlay blending, plain
//! water (frame 2) in `#CBE6EE` with multiply blending, or a custom color
//! (frame 3) in `#ffffffcc` with its first seven characters replaced by
//! the map's seven-character color text, with overlay blending.
use crate::desktop::game::display::decors::{InterpolationSample, add_sample, interpolated};
use crate::desktop::game::display::{Blending, Clip, Operation, ShapeRectangle};
use pb2_game::level_variables::VariableValue;
use pb2_game::map_load::level::{TextureClip, WaterClipState};
use std::collections::BTreeMap;

/// The side of the square a `water` clip draws.
const WATER_SIDE: f64 = 100.0;

/// Acid frame (`currentFrame === 1`).
const ACID_FRAME: f64 = 1.0;

/// Plain water frame (`currentFrame === 2`).
const PLAIN_FRAME: f64 = 2.0;

/// Recolored water frame (`currentFrame === 3`).
const RECOLORED_FRAME: f64 = 3.0;

/// Acid fill color, `#91fa0c`.
const ACID_COLOR: [u8; 4] = [0x91, 0xFA, 0x0C, 0xFF];

/// Plain water fill color, `#CBE6EE`.
const PLAIN_COLOR: [u8; 4] = [0xCB, 0xE6, 0xEE, 0xFF];

/// Default recolored water fill color, `#ffffffcc`.
const RECOLORED_COLOR: [u8; 4] = [0xFF, 0xFF, 0xFF, 0xCC];

/// Alpha byte of a recolored water fill (`cc`).
const RECOLORED_ALPHA: u8 = 0xCC;

/// Parse a seven-character `#RRGGBB` color string with alpha `0xCC`;
/// falls back to `#ffffffcc` where the string does not parse.
fn parse_recolored(text: &str) -> [u8; 4] {
    let hex = |range: std::ops::Range<usize>| {
        text.get(range)
            .and_then(|digits| u8::from_str_radix(digits, 16).ok())
    };
    let (Some(red), Some(green), Some(blue)) = (hex(1..3), hex(3..5), hex(5..7)) else {
        return RECOLORED_COLOR;
    };
    [red, green, blue, RECOLORED_ALPHA]
}

/// Color and blend mode for one shown water clip's look; `None` for
/// frames other than 1, 2 or 3.
fn water_style(look: &pb2_game::map_load::level::WaterClipLook) -> Option<([u8; 4], Blending)> {
    if look.frame == ACID_FRAME {
        return Some((ACID_COLOR, Blending::Overlay));
    }
    if look.frame == PLAIN_FRAME {
        return Some((PLAIN_COLOR, Blending::Multiply));
    }
    if look.frame == RECOLORED_FRAME {
        let color = look
            .color
            .as_deref()
            .map_or(RECOLORED_COLOR, parse_recolored);
        return Some((color, Blending::Overlay));
    }
    None
}

/// The clip of one shown water area from `record`; `None` where the
/// loader did not show it or its frame is none of 1, 2 or 3.
pub(crate) fn water_clip(record: &WaterClipState) -> Option<Clip> {
    let look = record.look.as_ref()?;
    let (color, blending) = water_style(look)?;
    Some(Clip {
        horizontal: record.position_horizontal,
        vertical: record.position_vertical,
        scale_x: look.scale_x,
        scale_y: look.scale_y,
        blending,
        graphics: Some(vec![Operation::Shape(ShapeRectangle {
            rectangle: (0.0, 0.0, WATER_SIDE, WATER_SIDE),
            fill: color,
            stroke: None,
        })]),
        ..Clip::default()
    })
}

/// The interpolation samples of the visible doors' surface link clips
/// (`surf_lnk`), taken by `PlaceSurfaceLink`.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct SurfaceLinkSamples {
    /// Samples by surface link index, newest first.
    samples: BTreeMap<usize, Vec<InterpolationSample>>,
    /// Pending `PlaceSurfaceLink` samples queued during a tick.
    pending: Vec<(usize, (f64, f64), f64)>,
}

impl SurfaceLinkSamples {
    /// Queue a sample of surface link `index` at `place` and `time`.
    pub(crate) fn queue(&mut self, index: usize, place: (f64, f64), time: f64) {
        self.pending.push((index, place, time));
    }

    /// Apply queued samples when `is_unlimited` is enabled, dropping
    /// them otherwise as `SetMCInterpolationData` does.
    pub(crate) fn read_samples(&mut self, is_unlimited: bool) {
        let pending = std::mem::take(&mut self.pending);
        if !is_unlimited {
            return;
        }
        for (index, place, time) in pending {
            let data = self.samples.entry(index).or_default();
            add_sample(data, time, (place, 0.0));
        }
    }

    /// Clear all samples.
    pub(crate) fn clear(&mut self) {
        self.samples.clear();
        self.pending.clear();
    }

    /// The position of surface link `index` at `moment` when
    /// `is_interpolated`, else `fallback`.
    pub(crate) fn position(
        &self,
        index: usize,
        fallback: (f64, f64),
        moment: f64,
        is_interpolated: bool,
    ) -> (f64, f64) {
        if !is_interpolated {
            return fallback;
        }
        let Some(data) = self.samples.get(&index) else {
            return fallback;
        };
        let (place, _) = interpolated(data, moment, (fallback, &VariableValue::Number(0.0)));
        place
    }

    /// The position of surface link `index` for `texture` and `door` at
    /// `moment`.
    pub(crate) fn door_position(
        &self,
        index: usize,
        texture: &TextureClip,
        door: Option<(f64, f64)>,
        (moment, is_interpolated): (f64, bool),
    ) -> (f64, f64) {
        let fallback = door.unwrap_or((texture.position_horizontal, texture.position_vertical));
        self.position(index, fallback, moment, is_interpolated)
    }
}
