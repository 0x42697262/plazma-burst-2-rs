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
//! The plasma bar, plasma and BFG explosions are drawn through the color
//! transform their assembly gives them, `ColorTransform(2,2,2)` with an
//! extra filter (a saturation and a hue rotation), unless the effect loop
//! tinted the clip, which replaces the transform.
//!
//! The bloodless blood (`altblood`, shown when `violence` is off) adds a
//! child `cross` of four diagonal white strokes (`0.4` units wide, from
//! `4.7` to `10` in each quadrant) whose scale grows from 1 to 1.83 and
//! whose opacity fades from 1 to 0.5 across its 10 frames.
//!
//! A trigger's spawn text over a character (`SpawnText`, kind 20) draws
//! a rounded dark speech bubble with a bottom pointer triangle and a
//! child text field in Arial scaled to a third, dimmed to half opacity
//! when its character is dead.
use crate::desktop::game::display::color::{ColorFunction, ColorTransform, ExtraFilter};
use crate::desktop::game::display::decors::{
    DecorLook, FrontChild, GameChild, InterpolationSample, add_sample, interpolated,
};
use crate::desktop::game::display::sheet::Part;
use crate::desktop::game::display::{
    Blending, Clip, DrawImage, Operation, ShapePolygon, ShapeRoundRect, StrokeSegments,
};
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

/// The multipliers of the explosions' color transform.
const EXPLOSION_MULTIPLIERS: [f64; 3] = [2.0, 2.0, 2.0];

/// `altblood`'s cross stroke width, `setStokeStyle(0.4, '#ffffff')`.
const ALT_BLOOD_WIDTH: f64 = 0.4;

/// `altblood`'s cross stroke color, `#ffffff`.
const ALT_BLOOD_COLOR: [u8; 4] = [0xFF, 0xFF, 0xFF, 0xFF];

/// `altblood`'s four diagonal arms: `x*(4.7), y*(4.7)` to
/// `x*(4.7+5.3), y*(4.7+5.3)` for `x, y` in `{-1, 1}`.
const ALT_BLOOD_SEGMENTS: [crate::desktop::game::display::Segment; 4] = [
    ((-4.7, -4.7), (-(4.7 + 5.3), -(4.7 + 5.3))),
    ((-4.7, 4.7), (-(4.7 + 5.3), 4.7 + 5.3)),
    ((4.7, -4.7), (4.7 + 5.3, -(4.7 + 5.3))),
    ((4.7, 4.7), (4.7 + 5.3, 4.7 + 5.3)),
];

/// How much `altblood`'s `cross` grows and fades across its frames.
const ALT_BLOOD_FRAME_DELTA: (f64, f64) = (0.83, 0.5);

/// Fill color of a spawn text bubble and pointer (`#000000cc`).
const SPAWN_TEXT_FILL: [u8; 4] = [0, 0, 0, 0xCC];

/// Vertical top, height and corner radius of a spawn text rounded bubble.
const SPAWN_TEXT_BUBBLE: (f64, f64, f64) = (-15.0, 15.0, 3.25);

/// Horizontal half-width padding added around a spawn text field.
const SPAWN_TEXT_PADDING: f64 = 4.4;

/// Pointer triangle below a spawn text bubble.
const SPAWN_TEXT_POINTER: [(f64, f64); 3] = [(-4.0, 0.0), (4.0, 0.0), (0.0, 5.0)];

/// Text scale of a spawn text field (`1 / text_quality_scale`).
const SPAWN_TEXT_SCALE: f64 = 1.0 / 3.0;

/// Vertical position of a spawn text field (`-7.5 + round(11 / 2 * 0.8)`).
const SPAWN_TEXT_VERTICAL: f64 = -3.5;

/// Precached `htmlText` field of a spawn text effect.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SpawnTextImage {
    /// Precached bitmap (`None` when the text is empty).
    pub(crate) image: Option<DrawImage>,
    /// Unrounded right bound `graphics.bounds.x2` used to center the text
    /// and size the rounded bubble.
    pub(crate) bounds_right: f64,
}

/// `explosion_plasma_bar`'s extra filter.
const PLASMA_BAR_FILTER: ExtraFilter = ExtraFilter {
    text: "saturate(1)hue-rotate(164deg)",
    functions: &[
        ColorFunction::Saturate(1.0),
        ColorFunction::HueRotate(164.0),
    ],
};

/// `explosion_plasma`'s extra filter.
const PLASMA_FILTER: ExtraFilter = ExtraFilter {
    text: "saturate(0.5)hue-rotate(-178deg)",
    functions: &[
        ColorFunction::Saturate(0.5),
        ColorFunction::HueRotate(-178.0),
    ],
};

/// `explosion_bfg`'s extra filter.
const BFG_FILTER: ExtraFilter = ExtraFilter {
    text: "hue-rotate(100deg)",
    functions: &[ColorFunction::HueRotate(100.0)],
};

/// The color transform `AssembleEffectMovieClip` gives a clip of `class`:
/// the three colored explosions', none for the others.
pub(crate) fn assembled_transform(class: EffectClass) -> Option<ColorTransform> {
    let extra = match class {
        EffectClass::PlasmaBarExplosion => PLASMA_BAR_FILTER,
        EffectClass::PlasmaExplosion => PLASMA_FILTER,
        EffectClass::BfgExplosion => BFG_FILTER,
        EffectClass::Blood
        | EffectClass::Spark
        | EffectClass::FireExplosion
        | EffectClass::Bubble
        | EffectClass::Splash
        | EffectClass::Rail
        | EffectClass::RailTarget
        | EffectClass::FireSpark
        | EffectClass::Metal
        | EffectClass::BloodSprite
        | EffectClass::Cinetic
        | EffectClass::Teleport
        | EffectClass::UnderwaterExplosion
        | EffectClass::Rail2
        | EffectClass::AltBlood
        | EffectClass::Rail3
        | EffectClass::Rail4
        | EffectClass::Rail5
        | EffectClass::Rail6
        | EffectClass::SpawnText => return None,
    };
    Some(ColorTransform::of_numbers_with(
        EXPLOSION_MULTIPLIERS,
        extra,
    ))
}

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
    /// samples where `is_interpolated`), with the parts `part_of` gives
    /// and precached `spawn_texts`; `None` for an empty slot.
    pub(crate) fn effect_clip(
        &self,
        game: &Game,
        slot: usize,
        (part_of, spawn_texts): (&PartOf<'_>, Option<&BTreeMap<String, SpawnTextImage>>),
        (moment, is_interpolated): (f64, bool),
    ) -> Option<Clip> {
        let clip = game.state.ef.get(slot)?.as_ref()?;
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
        if clip.class == EffectClass::SpawnText {
            let entry = clip
                .text
                .as_ref()
                .and_then(|text| spawn_texts?.get(text).copied());
            let bounds_right = entry.map_or(0.0, |found| found.bounds_right);
            let half_width = bounds_right * SPAWN_TEXT_SCALE / 2.0 + SPAWN_TEXT_PADDING;
            let (bubble_top, bubble_height, bubble_radius) = SPAWN_TEXT_BUBBLE;
            let graphics = Some(vec![
                Operation::RoundRect(ShapeRoundRect {
                    rectangle: (-half_width, bubble_top, half_width * 2.0, bubble_height),
                    radius: bubble_radius,
                    fill: SPAWN_TEXT_FILL,
                }),
                Operation::Polygon(ShapePolygon {
                    points: &SPAWN_TEXT_POINTER,
                    fill: SPAWN_TEXT_FILL,
                }),
            ]);
            let text_child = Clip {
                horizontal: -bounds_right / 2.0 * SPAWN_TEXT_SCALE,
                vertical: SPAWN_TEXT_VERTICAL,
                scale_x: SPAWN_TEXT_SCALE,
                scale_y: SPAWN_TEXT_SCALE,
                alpha: clip.text_alpha,
                graphics: entry
                    .and_then(|found| found.image)
                    .map(|image| vec![Operation::Image(image)]),
                ..Clip::default()
            };
            return Some(Clip {
                horizontal,
                vertical,
                rotation: turned.unwrap_or(clip.rotation),
                scale_x: clip.scale_x,
                scale_y: clip.scale_y,
                alpha: clip.alpha,
                visible: clip.visible,
                blending: blending_of(clip),
                graphics,
                children: vec![text_child],
                ..Clip::default()
            });
        }
        let graphics = assembled_part(clip.class).and_then(|(name, resolution)| {
            part_of(name)?.frame_graphics(clip.current_frame, resolution)
        });
        let children = if clip.class == EffectClass::AltBlood {
            vec![alt_blood_cross(clip)]
        } else {
            Vec::new()
        };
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
            color_transform: clip
                .tint
                .map(ColorTransform::of_numbers)
                .or_else(|| assembled_transform(clip.class)),
            children,
            ..Clip::default()
        })
    }
}

/// The `cross` child `AssembleEffectMovieClip` adds to `altblood`: four
/// white diagonal segments scaled and faded by `currentFrame` across
/// `totalFrames`.
fn alt_blood_cross(clip: &EffectClip) -> Clip {
    let progress = (clip.current_frame - 1.0) / (clip.total_frames - 1.0);
    let (scale_growth, alpha_drop) = ALT_BLOOD_FRAME_DELTA;
    let scale = 1.0 + progress * scale_growth;
    let alpha = 1.0 - progress * alpha_drop;
    Clip {
        scale_x: scale,
        scale_y: scale,
        alpha,
        graphics: Some(vec![Operation::Segments(StrokeSegments {
            width: ALT_BLOOD_WIDTH,
            color: ALT_BLOOD_COLOR,
            segments: &ALT_BLOOD_SEGMENTS,
        })]),
        ..Clip::default()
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
