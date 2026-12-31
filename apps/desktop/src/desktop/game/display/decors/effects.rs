//! The effects' clips (`ef`, [`pb2_game::effect`]): each new clip is added
//! at the top of `game` (blood, blood sprites, bubbles, splashes, the
//! spawn texts) or of `graphics_3d_front` (the others) and leaves its
//! layer when it is released or reaches its end. A clip shows the frame
//! `currentFrame` of the sprite sheet part its class assembles
//! ([`pb2_game::effect::assembled_part`]) at its place, turned, scaled,
//! faded and blended as the effect loop left it, through the color
//! transform of its tint (the bleeding character's blood color).
//!
//! With an unlimited refresh rate each clip keeps the samples of its
//! place the effect loop takes (`SetMCInterpolationData`) and is drawn
//! between its last two at the drawing's moment. The loop takes a sample
//! after it has moved the clip, so the sample is the clip's place at the
//! end of its frame, which the state holds at the next frame's start or
//! at the drawing: the samples are read then.
//!
//! # Incomplete
//! The bloodless blood's cross, the spawn text, the explosions' color
//! transforms and extra filters and their child `expl` are not drawn.
use crate::desktop::game::display::color::ColorTransform;
use crate::desktop::game::display::decors::{
    DecorLook, FrontChild, GameChild, InterpolationSample, add_sample, interpolated,
};
use crate::desktop::game::display::sheet::Part;
use crate::desktop::game::display::{Blending, Clip};
use pb2_game::effect::{EffectClass, EffectClip, assembled_part};
use pb2_game::level_variables::VariableValue;
use pb2_game::page::Game;
use std::collections::BTreeMap;

/// `Blending.ADDITIVE`, `MULTIPLY`, `OVERLAY` and `SCREEN`.
const BLENDINGS: [(f64, Blending); 4] = [
    (2.0, Blending::Additive),
    (3.0, Blending::Multiply),
    (4.0, Blending::Overlay),
    (5.0, Blending::Screen),
];

/// The part a clip's frame logic shows, by its name.
pub(crate) type PartOf<'parts> = dyn Fn(&str) -> Option<&'parts Part> + 'parts;

/// Whether a clip of `class` is added to `game` (else to
/// `graphics_3d_front`).
pub(crate) fn is_in_game(class: EffectClass) -> bool {
    match class {
        EffectClass::Blood
        | EffectClass::Bubble
        | EffectClass::Splash
        | EffectClass::BloodSprite
        | EffectClass::SpawnText => true,
        EffectClass::Spark
        | EffectClass::FireExplosion
        | EffectClass::Rail
        | EffectClass::RailTarget
        | EffectClass::FireSpark
        | EffectClass::Metal
        | EffectClass::BfgExplosion
        | EffectClass::Cinetic
        | EffectClass::Teleport
        | EffectClass::UnderwaterExplosion
        | EffectClass::PlasmaExplosion
        | EffectClass::Rail2
        | EffectClass::PlasmaBarExplosion
        | EffectClass::AltBlood
        | EffectClass::Rail3
        | EffectClass::Rail4
        | EffectClass::Rail5
        | EffectClass::Rail6 => false,
    }
}

/// The interpolation samples of the effects' clips.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct EffectSamples {
    /// The samples taken, by slot, the newest first.
    taken: BTreeMap<usize, Vec<InterpolationSample>>,
    /// The samples the loop asked for whose places are still to be read:
    /// slot and time.
    pending: Vec<(usize, f64)>,
}

impl DecorLook {
    /// `ef[nextef]=layer.addChild(new class)`: the clip of `slot` at the
    /// top of its layer.
    pub(crate) fn place_effect(&mut self, slot: usize, class: EffectClass) {
        self.remove_effect(slot);
        if is_in_game(class) {
            self.game_layer.push(GameChild::Effect(slot));
        } else {
            self.front_layer.push(FrontChild::Effect(slot));
        }
    }

    /// The clip of `slot` leaves its layer, with its samples.
    pub(crate) fn remove_effect(&mut self, slot: usize) {
        self.game_layer
            .retain(|child| *child != GameChild::Effect(slot));
        self.front_layer
            .retain(|child| *child != FrontChild::Effect(slot));
        self.effect_samples.taken.remove(&slot);
        self.effect_samples
            .pending
            .retain(|(pending, _)| *pending != slot);
    }

    /// `SetMCInterpolationData(time)` of the clip of `slot`, its place to
    /// be read ([`DecorLook::read_effect_samples`]).
    pub(crate) fn sample_effect(&mut self, slot: usize, time: f64) {
        self.effect_samples.pending.push((slot, time));
    }

    /// The places of the samples asked for, read from the effects'
    /// clips in `game`'s state; none is kept without an unlimited refresh
    /// rate (`UNLIMITED_SCREEN_REFRESH_RATE`).
    pub(crate) fn read_effect_samples(&mut self, game: &Game) {
        let pending = std::mem::take(&mut self.effect_samples.pending);
        if !game.state.unlimited_screen_refresh_rate {
            return;
        }
        for (slot, time) in pending {
            let Some(clip) = game.state.ef.get(slot).and_then(Option::as_ref) else {
                continue;
            };
            let data = self.effect_samples.taken.entry(slot).or_default();
            add_sample(
                data,
                time,
                (
                    (clip.position_horizontal, clip.position_vertical),
                    clip.rotation,
                ),
            );
        }
    }

    /// The clip of the effect in `slot` drawn at `moment` (between its
    /// samples where `is_interpolated`), with the parts `part_of` gives;
    /// `None` for an empty slot.
    pub(crate) fn effect_clip(
        &self,
        game: &Game,
        slot: usize,
        (part_of, moment, is_interpolated): (&PartOf<'_>, f64, bool),
    ) -> Option<Clip> {
        let clip = game.state.ef.get(slot)?.as_ref()?;
        let graphics = assembled_part(clip.class).and_then(|(name, resolution)| {
            part_of(name)?.frame_graphics(clip.current_frame, resolution)
        });
        let data = self
            .effect_samples
            .taken
            .get(&slot)
            .filter(|_| is_interpolated)
            .map_or(&[][..], Vec::as_slice);
        let ((horizontal, vertical), turned) = interpolated(
            data,
            moment,
            (
                (clip.position_horizontal, clip.position_vertical),
                &VariableValue::Number(clip.rotation),
            ),
        );
        Some(Clip {
            horizontal,
            vertical,
            rotation: turned.unwrap_or(clip.rotation),
            scale_x: clip.scale_x,
            scale_y: clip.scale_y,
            alpha: clip.alpha,
            visible: clip.visible,
            blending: blending_of(clip),
            graphics,
            color_transform: clip.tint.map(ColorTransform::of_numbers),
            ..Clip::default()
        })
    }
}

/// The blending of a clip's `blending`: `Blending.NORMAL` and a value of
/// no mode keep the context's.
fn blending_of(clip: &EffectClip) -> Blending {
    #[expect(clippy::float_cmp, reason = "The page compares with `case`")]
    let found = BLENDINGS
        .iter()
        .find(|(value, _)| *value == clip.blending)
        .map(|(_, mode)| *mode);
    found.unwrap_or(Blending::Normal)
}
