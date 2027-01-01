//! The barrel clips (`AssembleBarrelMovieClip`): orange (`bar_orange`),
//! blue (`bar_blue`) and red (`bar_red`) barrels in the `game` layer.
//!
//! Each barrel clip has ten glass debris children (`g0` to `g9`, part
//! `g3`) followed by two broken-half children (`b1` and `b2`, part
//! `partofbarrel`, `partofbarrel copy` or `partofbarrel copy 2`). On
//! frames 1 to 4 the barrel draws its body part (`barrel`, `barrel2` or
//! `barrel3`); on frame 5 its body graphics clear and the debris and
//! halves show at the places and turns the barrel loop updates.
//!
//! With an unlimited refresh rate `SetMCInterpolationDataRecursively`
//! samples the barrel and all twelve of its children at the end of each
//! tick they run.
use crate::desktop::game::display::Clip;
use crate::desktop::game::display::decors::effects::PartOf;
use crate::desktop::game::display::decors::{InterpolationSample, add_sample, interpolated};
use pb2_game::atom::BarrelClip;
use pb2_game::level_variables::VariableValue;
use pb2_game::page::Game;
use std::collections::BTreeMap;

/// The sprite sheet parts barrel clips draw.
pub(crate) const BARREL_PARTS: [&str; 7] = [
    "barrel",
    "partofbarrel",
    "barrel2",
    "partofbarrel copy",
    "barrel3",
    "partofbarrel copy 2",
    "g3",
];

/// Frame 5: the broken barrel clears its body graphics.
const BROKEN_FRAME: f64 = 5.0;

/// Initial frame set by `create_barrel`'s `gotoAndStop(2)`.
const INITIAL_FRAME: f64 = 2.0;

/// Total frames of a barrel body part.
const TOTAL_FRAMES: f64 = 5.0;

/// Glass debris part name (`glass part` is absent from the sheets, so
/// the assembly falls back to `g3`).
const GLASS_PART: &str = "g3";

/// Number of debris pieces `g0` to `g9`.
const DEBRIS_COUNT: usize = 10;

/// Body and broken-half sprite sheet part names for a barrel model.
fn model_parts(model: &str) -> Option<(&'static str, &'static str)> {
    match model {
        "bar_orange" => Some(("barrel", "partofbarrel")),
        "bar_blue" => Some(("barrel2", "partofbarrel copy")),
        "bar_red" => Some(("barrel3", "partofbarrel copy 2")),
        _ => None,
    }
}

/// Per-barrel display state and recursive interpolation samples.
#[derive(Debug, Clone, PartialEq)]
struct BarrelState {
    /// Current frame (1 to 5).
    frame: f64,
    /// Root clip interpolation samples, newest first.
    root: Vec<InterpolationSample>,
    /// Debris `g0` to `g9` interpolation samples.
    debris: [Vec<InterpolationSample>; DEBRIS_COUNT],
    /// Halves `b1` and `b2` interpolation samples.
    halves: [Vec<InterpolationSample>; 2],
}

impl Default for BarrelState {
    fn default() -> Self {
        Self {
            frame: INITIAL_FRAME,
            root: Vec::new(),
            debris: std::array::from_fn(|_| Vec::new()),
            halves: [Vec::new(), Vec::new()],
        }
    }
}

/// All barrel clips' display state and pending interpolation reads.
#[derive(Debug, Default)]
pub(crate) struct BarrelLooks {
    /// State by barrel index.
    barrels: BTreeMap<usize, BarrelState>,
    /// Pending `SampleBarrelClips` calls: `(barrel_index, time)`.
    pending: Vec<(usize, f64)>,
}

impl BarrelLooks {
    /// Register a new barrel clip at `slot`.
    pub(crate) fn insert(&mut self, slot: usize) {
        self.barrels.insert(slot, BarrelState::default());
    }

    /// Update barrel `slot`'s frame (`Event::BarrelFrame`).
    pub(crate) fn set_frame(&mut self, slot: usize, frame: f64) {
        let clamped = frame.clamp(1.0, TOTAL_FRAMES);
        self.barrels.entry(slot).or_default().frame = clamped;
    }

    /// Remove barrel `slot` and its samples (`Event::RemoveBarrelClip`).
    pub(crate) fn remove(&mut self, slot: usize) {
        self.barrels.remove(&slot);
        self.pending.retain(|(pending, _)| *pending != slot);
    }

    /// Queue a recursive interpolation sample for barrel `slot` at `time`.
    pub(crate) fn sample(&mut self, slot: usize, time: f64) {
        self.pending.push((slot, time));
    }

    /// Clear all interpolation samples (`Event::ClearInterpolatedClips`).
    pub(crate) fn clear_samples(&mut self) {
        for state in self.barrels.values_mut() {
            state.root.clear();
            for list in &mut state.debris {
                list.clear();
            }
            for list in &mut state.halves {
                list.clear();
            }
        }
        self.pending.clear();
    }

    /// Read all pending barrel samples from `game`'s current world state.
    pub(crate) fn read_samples(&mut self, game: &Game) {
        let pending = std::mem::take(&mut self.pending);
        if !game.state.unlimited_screen_refresh_rate {
            return;
        }
        for (slot, time) in pending {
            let Some(barrel) = game.world.barrels.get(slot) else {
                continue;
            };
            let entry = self.barrels.entry(slot).or_default();
            add_sample(
                &mut entry.root,
                time,
                (
                    (barrel.position_horizontal, barrel.position_vertical),
                    barrel.rotation,
                ),
            );
            for (piece, samples) in barrel.debris.iter().zip(entry.debris.iter_mut()) {
                add_sample(
                    samples,
                    time,
                    (
                        (piece.position_horizontal, piece.position_vertical),
                        piece.rotation,
                    ),
                );
            }
            for (half, samples) in [&barrel.b1, &barrel.b2]
                .into_iter()
                .zip(entry.halves.iter_mut())
            {
                add_sample(
                    samples,
                    time,
                    (
                        (half.position_horizontal, half.position_vertical),
                        half.rotation,
                    ),
                );
            }
        }
    }

    /// Build the display [`Clip`] for barrel `slot` at `moment`.
    pub(crate) fn clip(
        &self,
        game: &Game,
        slot: usize,
        (part_of, moment, is_interpolated): (&PartOf<'_>, f64, bool),
    ) -> Option<Clip> {
        let barrel = game.world.barrels.get(slot)?;
        let (body_name, half_name) = model_parts(&barrel.mdl)?;
        let state = self.barrels.get(&slot);
        let frame = state.map_or(INITIAL_FRAME, |found| found.frame);
        let root_samples = state
            .filter(|_| is_interpolated)
            .map_or(&[][..], |found| found.root.as_slice());
        let ((horizontal, vertical), turned) = interpolated(
            root_samples,
            moment,
            (
                (barrel.position_horizontal, barrel.position_vertical),
                &VariableValue::Number(barrel.rotation),
            ),
        );
        let graphics = if frame == BROKEN_FRAME {
            None
        } else {
            part_of(body_name).and_then(|part| part.frame_graphics(frame, 1.0))
        };
        let glass_graphics = part_of(GLASS_PART).and_then(|part| part.frame_graphics(1.0, 1.0));
        let half_graphics = part_of(half_name).and_then(|part| part.frame_graphics(1.0, 1.0));
        let mut children = Vec::with_capacity(DEBRIS_COUNT + 2);
        for (index, piece) in barrel.debris.iter().enumerate() {
            let samples = state
                .filter(|_| is_interpolated)
                .and_then(|found| found.debris.get(index))
                .map_or(&[][..], Vec::as_slice);
            children.push(child_clip(piece, samples, moment, glass_graphics.clone()));
        }
        for (index, half) in [&barrel.b1, &barrel.b2].into_iter().enumerate() {
            let samples = state
                .filter(|_| is_interpolated)
                .and_then(|found| found.halves.get(index))
                .map_or(&[][..], Vec::as_slice);
            children.push(child_clip(half, samples, moment, half_graphics.clone()));
        }
        Some(Clip {
            horizontal,
            vertical,
            rotation: turned.unwrap_or(barrel.rotation),
            visible: barrel.visible,
            graphics,
            children,
            ..Clip::default()
        })
    }
}

/// Build one child clip (`g0`..`g9`, `b1`, or `b2`) of a barrel.
fn child_clip(
    part: &BarrelClip,
    samples: &[InterpolationSample],
    moment: f64,
    graphics: Option<Vec<crate::desktop::game::display::Operation>>,
) -> Clip {
    let ((horizontal, vertical), turned) = interpolated(
        samples,
        moment,
        (
            (part.position_horizontal, part.position_vertical),
            &VariableValue::Number(part.rotation),
        ),
    );
    Clip {
        horizontal,
        vertical,
        rotation: turned.unwrap_or(part.rotation),
        alpha: part.alpha,
        visible: part.visible,
        graphics,
        ..Clip::default()
    }
}
