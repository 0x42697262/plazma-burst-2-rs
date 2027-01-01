//! The lens flare clips (`lens_flare`) in `graphics_3d_front`, added at
//! each lamp with a flare.
//!
//! Each flare clip has six children (`f1` to `f6`) drawing the library
//! bitmaps `flare_1` to `flare_6` centered on their origins, blended
//! additively. The main flare `f1` stays at the lamp's position while
//! `f2` to `f6` move along the line toward the screen center and are
//! interpolated between ticks when the refresh rate is unlimited.
use crate::desktop::game::display::color::ColorTransform;
use crate::desktop::game::display::decors::{InterpolationSample, add_sample, interpolated};
use crate::desktop::game::display::{Blending, Clip, DrawImage, Operation};
use pb2_game::flare::GHOSTS;
use pb2_game::level_variables::VariableValue;
use pb2_game::page::Game;
use std::collections::BTreeMap;

/// The six library bitmap names of a `lens_flare` clip.
pub(crate) const FLARE_IMAGES: [&str; 6] = [
    "flare_1", "flare_2", "flare_3", "flare_4", "flare_5", "flare_6",
];

/// A loaded flare image: its texture index and `(width, height)`.
pub(crate) type FlareTexture = (usize, (f64, f64));

/// Per-flare display state and ghost interpolation samples.
#[derive(Debug, Clone, PartialEq)]
struct FlareState {
    /// `scaleX` (set to 0 when its lamp turns off, 1 when turned on).
    scale_x: f64,
    /// Tint applied to the six child clips (`TriggerEvent::FlareColor`).
    tint: Option<ColorTransform>,
    /// Interpolation samples of `f2` to `f6`.
    ghosts: [Vec<InterpolationSample>; GHOSTS],
}

impl Default for FlareState {
    fn default() -> Self {
        Self {
            scale_x: 1.0,
            tint: None,
            ghosts: std::array::from_fn(|_| Vec::new()),
        }
    }
}

/// All lens flares' display state and pending ghost interpolation reads.
#[derive(Debug, Default)]
pub(crate) struct FlareLooks {
    /// State by flare index.
    flares: BTreeMap<usize, FlareState>,
    /// Pending `FlareInterpolation` calls: `(flare_index, time)`.
    pending: Vec<(usize, f64)>,
}

impl FlareLooks {
    /// Register a new flare clip at `slot`.
    pub(crate) fn insert(&mut self, slot: usize) {
        self.flares.insert(slot, FlareState::default());
    }

    /// Set `scaleX` of flare `slot` (0 when hidden, 1 when shown).
    pub(crate) fn set_scale_x(&mut self, slot: usize, scale_x: f64) {
        self.flares.entry(slot).or_default().scale_x = scale_x;
    }

    /// Set the children's color transform (`TriggerEvent::FlareColor`).
    pub(crate) fn set_tint(&mut self, slot: usize, multipliers: [f64; 3]) {
        self.flares.entry(slot).or_default().tint = Some(ColorTransform::of_numbers(multipliers));
    }

    /// Queue ghost interpolation sampling for flare `slot` at `time`.
    pub(crate) fn sample(&mut self, slot: usize, time: f64) {
        self.pending.push((slot, time));
    }

    /// Clear all ghost interpolation samples.
    pub(crate) fn clear_samples(&mut self) {
        for state in self.flares.values_mut() {
            for list in &mut state.ghosts {
                list.clear();
            }
        }
        self.pending.clear();
    }

    /// Read all pending ghost samples from `game`'s current flare state.
    pub(crate) fn read_samples(&mut self, game: &Game) {
        let pending = std::mem::take(&mut self.pending);
        if !game.state.unlimited_screen_refresh_rate {
            return;
        }
        for (slot, time) in pending {
            let Some(flare) = game.world.flares.flare.get(slot) else {
                continue;
            };
            let entry = self.flares.entry(slot).or_default();
            for (ghost, samples) in flare.ghosts.iter().zip(entry.ghosts.iter_mut()) {
                add_sample(
                    samples,
                    time,
                    ((ghost.position_horizontal, ghost.position_vertical), 0.0),
                );
            }
        }
    }

    /// Build the display [`Clip`] for flare `slot` at `moment`.
    pub(crate) fn clip(
        &self,
        game: &Game,
        slot: usize,
        (textures, moment, is_interpolated): (&[Option<FlareTexture>; 6], f64, bool),
    ) -> Option<Clip> {
        let flare = game.world.flares.flare.get(slot)?;
        let state = self.flares.get(&slot);
        let scale_x = state.map_or(1.0, |found| found.scale_x);
        let tint = state.and_then(|found| found.tint.clone());
        let mut children = Vec::with_capacity(6);
        let image_op = |index: usize| {
            let (texture, (width, height)) = (*textures.get(index)?)?;
            Some(vec![Operation::Image(DrawImage {
                texture,
                source: (0.0, 0.0, width, height),
                destination: (-width / 2.0, -height / 2.0, width, height),
            })])
        };
        children.push(Clip {
            color_transform: tint.clone(),
            graphics: image_op(0),
            ..Clip::default()
        });
        for (ghost_index, ghost) in flare.ghosts.iter().enumerate() {
            let samples = state
                .filter(|_| is_interpolated)
                .and_then(|found| found.ghosts.get(ghost_index))
                .map_or(&[][..], Vec::as_slice);
            let ((horizontal, vertical), _) = interpolated(
                samples,
                moment,
                (
                    (ghost.position_horizontal, ghost.position_vertical),
                    &VariableValue::Number(0.0),
                ),
            );
            children.push(Clip {
                horizontal,
                vertical,
                visible: ghost.visible,
                color_transform: tint.clone(),
                graphics: image_op(ghost_index + 1),
                ..Clip::default()
            });
        }
        Some(Clip {
            horizontal: flare.position_horizontal,
            vertical: flare.position_vertical,
            scale_x,
            alpha: flare.alpha,
            visible: flare.visible,
            blending: Blending::Additive,
            children,
            ..Clip::default()
        })
    }
}
