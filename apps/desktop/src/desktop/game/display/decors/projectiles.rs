//! The projectiles' clips (`puls`, `new lazer`): each is added at the top
//! or the bottom of `game` or `graphics_3d_front` as the page asks
//! ([`Event::AddProjectileClip`]) and leaves it when the projectile goes;
//! its assembly (`AssembleProjectileMovieClip`) first adds a glow
//! (`rot_glow`, part `rot glow`, additive) at the top of
//! `graphics_3d_front`, hidden by `new_bullet` and shown for a plasma
//! shot, which takes the clip's place and scale in its stage frame
//! listener ([`DecorLook::follow_projectile_glows`]) and when a shot
//! runs it ([`Event::PlaceProjectileGlow`]), and leaves with the clip.
//! The clip shows frame `currentFrame` of the part `lazer copy` (the
//! projectile's kind) at its place between its interpolation samples,
//! turned and scaled as the projectile holds it, transparent from a shot
//! until its first step shows it.
//!
//! Each frame change runs the frame's script
//! ([`DecorLook::change_projectile_frame`]): first the base a frame 21
//! made leaves `graphics_3d_front`; at frames 8, 11, 14, 17, 25, 43, 45
//! and 54 the clip's own drawing is cleared and a child showing the part
//! `projectile <frame>` is added, which its stage frame listener animates
//! by `gspeed` (three times as fast at 43 and 54) while the clip stays at
//! that frame, and removes once it does not; at frame 21 a base of two
//! clips of the part `base` (the first screen blended) is added at the
//! top of `graphics_3d_front`, which follows the clip's place.
//!
//! A listener added while the stage's listeners run (the game's frame
//! handler makes the clips) is pushed past the count the dispatch took
//! at its start: it first runs at the next frame
//! ([`DecorLook::follow_projectile_glows`]). A base made then is drawn at
//! `(0, 0)` until its listener runs.
//!
//! # Incomplete
//! The child a listener works on is the one the clip's property names
//! last: where it names none (a second animated frame's listener after
//! the first removed the new child), the page throws in the listener and
//! the display leaves the listener out.
//!
//! [`Event::PlaceProjectileGlow`]: pb2_game::contact::Event::PlaceProjectileGlow
//!
//! [`Event::AddProjectileClip`]: pb2_game::contact::Event::AddProjectileClip
use crate::desktop::game::display::decors::effects::PartOf;
use crate::desktop::game::display::decors::{
    DecorLook, FrontChild, GameChild, InterpolationSample, add_sample, interpolated, js_max,
    js_min, to_int32,
};
use crate::desktop::game::display::{Blending, Clip};
use pb2_game::level_variables::VariableValue;
use pb2_game::page::Game;
use pb2_game::projectile::{ChildPlace, ClipLayer};
use std::collections::BTreeMap;

/// The part a projectile's clip shows.
const PROJECTILE_PART: &str = "lazer copy";

/// The part its glow shows, at its first frame.
const GLOW_PART: (&str, f64) = ("rot glow", 1.0);

/// The frames whose script adds an animated child, and how many times
/// `gspeed` each frame listener moves it by.
const ANIMATED_FRAMES: [(f64, f64); 8] = [
    (8.0, 1.0),
    (11.0, 1.0),
    (14.0, 1.0),
    (17.0, 1.0),
    (25.0, 1.0),
    (43.0, 3.0),
    (45.0, 1.0),
    (54.0, 3.0),
];

/// The frame whose script adds a base.
const BASE_FRAME: f64 = 21.0;

/// The part the base's two clips show, and their frames.
const BASE_PART: (&str, f64, f64) = ("base", 1.0, 2.0);

/// The prefix of an animated child's part, before its frame.
const ANIMATED_PART_PREFIX: &str = "projectile ";

/// An animated child of a projectile's clip (`mc.addChild(new
/// MovieClip())` in a frame script).
#[derive(Debug, Clone, PartialEq)]
struct AnimatedChild {
    /// The frame whose script added it, its part's number.
    kind: f64,
    /// `float_frame`, `undefined` until a listener sets it.
    float_frame: Option<f64>,
    /// `currentFrame`.
    current_frame: f64,
    /// `totalFrames`, its part's frame count.
    total_frames: f64,
    /// It is still the clip's child.
    attached: bool,
    /// Its frame listener has been in a dispatch of the stage's
    /// listeners since it was added.
    listening: bool,
}

/// The animated children of a projectile's clip.
#[derive(Debug, Clone, Default, PartialEq)]
struct Animated {
    /// The children added, in order, removed ones kept for their
    /// listeners' order.
    children: Vec<AnimatedChild>,
    /// The child the clip's property names, `None` once a listener
    /// removed it.
    named: Option<usize>,
}

/// What the page's events set of the projectiles' clips.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct ProjectileLooks {
    /// The clips made transparent until their first step, by slot.
    hidden: BTreeMap<usize, bool>,
    /// The interpolation samples taken, by slot, the newest first.
    taken: BTreeMap<usize, Vec<InterpolationSample>>,
    /// The samples asked for whose places are still to be read.
    pending: Vec<(usize, f64)>,
    /// Each glow's `x`, `y`, `scaleX` and `scaleY` as its listener last
    /// set them, by slot; a glow not in it is at its clip's start.
    glows: BTreeMap<usize, GlowPlace>,
    /// Each clip's animated children, by slot.
    animated: BTreeMap<usize, Animated>,
    /// Each base's place, `x` and `y`, as its listener last set it, by
    /// slot: a base made is at `(0, 0)` until then.
    bases: BTreeMap<usize, (f64, f64)>,
    /// The glows and bases added since the last dispatch of the stage's
    /// listeners, whose listeners it did not count.
    fresh: Vec<FrontChild>,
}

/// A glow's place, `(x, y)`, and its scales, `(scaleX, scaleY)`.
type GlowPlace = ((f64, f64), (f64, f64));

impl DecorLook {
    /// `puls[i]=layer.addChildAt(new lazer, place)`: the glow at the top
    /// of `graphics_3d_front`, then the clip of `slot` in its layer.
    pub(crate) fn add_projectile(&mut self, slot: usize, (layer, place): (ClipLayer, ChildPlace)) {
        self.remove_projectile(slot);
        self.front_layer.push(FrontChild::ProjectileGlow(slot));
        self.projectiles
            .fresh
            .push(FrontChild::ProjectileGlow(slot));
        match (layer, place) {
            (ClipLayer::Game, ChildPlace::Top) => self.game_layer.push(GameChild::Projectile(slot)),
            (ClipLayer::Game, ChildPlace::Bottom) => {
                self.game_layer.insert(0, GameChild::Projectile(slot));
            }
            (ClipLayer::Front, ChildPlace::Top) => {
                self.front_layer.push(FrontChild::Projectile(slot));
            }
            (ClipLayer::Front, ChildPlace::Bottom) => {
                self.front_layer.insert(0, FrontChild::Projectile(slot));
            }
        }
    }

    /// The clip of `slot` and its glow leave their layers (`onRemove`).
    pub(crate) fn remove_projectile(&mut self, slot: usize) {
        self.game_layer
            .retain(|child| *child != GameChild::Projectile(slot));
        self.front_layer.retain(|child| {
            *child != FrontChild::Projectile(slot) && *child != FrontChild::ProjectileGlow(slot)
        });
        self.projectiles.hidden.remove(&slot);
        self.projectiles.taken.remove(&slot);
        self.projectiles.glows.remove(&slot);
        self.projectiles.animated.remove(&slot);
        self.remove_projectile_base(slot);
        self.projectiles
            .pending
            .retain(|(pending, _)| *pending != slot);
    }

    /// `alpha` of the clip of `slot`: 0 where `hidden`, else 1.
    pub(crate) fn hide_projectile(&mut self, slot: usize, hidden: bool) {
        self.projectiles.hidden.insert(slot, hidden);
    }

    /// `SetMCInterpolationData(time)` of the clip of `slot`, its place to
    /// be read ([`DecorLook::read_projectile_samples`]).
    pub(crate) fn sample_projectile(&mut self, slot: usize, time: f64) {
        self.projectiles.pending.push((slot, time));
    }

    /// `clearMCInterpolationData()` of the clip of `slot`.
    pub(crate) fn clear_projectile_samples(&mut self, slot: usize) {
        self.read_pending_of(slot);
        self.projectiles.taken.remove(&slot);
    }

    /// Nothing: the samples of `slot` asked for before a clearing are
    /// dropped with it.
    fn read_pending_of(&mut self, slot: usize) {
        self.projectiles
            .pending
            .retain(|(pending, _)| *pending != slot);
    }

    /// The places of the samples asked for, read from the projectiles in
    /// `game`'s world; none is kept without an unlimited refresh rate.
    pub(crate) fn read_projectile_samples(&mut self, game: &Game) {
        let pending = std::mem::take(&mut self.projectiles.pending);
        if !game.state.unlimited_screen_refresh_rate {
            return;
        }
        for (slot, time) in pending {
            let Some(projectile) = game.world.puls.get(slot).and_then(Option::as_ref) else {
                continue;
            };
            let data = self.projectiles.taken.entry(slot).or_default();
            add_sample(
                data,
                time,
                (
                    (projectile.position_horizontal, projectile.position_vertical),
                    projectile.rotation,
                ),
            );
        }
    }

    /// The clip of the projectile in `slot` at `moment` (between its
    /// samples where `is_interpolated`), with its animated children; its
    /// own drawing is cleared at a frame whose script adds one. `None`
    /// for an empty slot.
    #[expect(
        clippy::float_cmp,
        reason = "The page looks the frame up by its number"
    )]
    pub(crate) fn projectile_clip(
        &self,
        game: &Game,
        slot: usize,
        (part_of, moment, is_interpolated): (&PartOf<'_>, f64, bool),
    ) -> Option<Clip> {
        let projectile = game.world.puls.get(slot)?.as_ref()?;
        let data = self
            .projectiles
            .taken
            .get(&slot)
            .filter(|_| is_interpolated)
            .map_or(&[][..], Vec::as_slice);
        let ((horizontal, vertical), turned) = interpolated(
            data,
            moment,
            (
                (projectile.position_horizontal, projectile.position_vertical),
                &VariableValue::Number(projectile.rotation),
            ),
        );
        let is_hidden = self.projectiles.hidden.get(&slot).copied().unwrap_or(false);
        let is_cleared = ANIMATED_FRAMES
            .iter()
            .any(|(frame, _)| *frame == projectile.current_frame);
        let graphics = if is_cleared {
            None
        } else {
            part_of(PROJECTILE_PART)
                .and_then(|part| part.frame_graphics(projectile.current_frame, 1.0))
        };
        let children = self
            .projectiles
            .animated
            .get(&slot)
            .map(|animated| {
                animated
                    .children
                    .iter()
                    .filter(|child| child.attached)
                    .map(|child| Clip {
                        graphics: part_of(&animated_part(child.kind))
                            .and_then(|part| part.frame_graphics(child.current_frame, 1.0)),
                        ..Clip::default()
                    })
                    .collect()
            })
            .unwrap_or_default();
        let alpha = if is_hidden {
            0.0
        } else {
            1.0
        };
        Some(Clip {
            horizontal,
            vertical,
            rotation: turned.unwrap_or(projectile.rotation),
            scale_x: projectile.scale,
            scale_y: projectile.scale,
            alpha,
            visible: projectile.visible,
            graphics,
            children,
            ..Clip::default()
        })
    }

    /// The base of the projectile in `slot`: two clips of the part
    /// `base`, its first frame screen blended over its second, at the
    /// place its listener gave it; `None` where the clip has none.
    pub(crate) fn projectile_base(&self, slot: usize, part_of: &PartOf<'_>) -> Option<Clip> {
        let (horizontal, vertical) = *self.projectiles.bases.get(&slot)?;
        let (name, first, second) = BASE_PART;
        let part = part_of(name);
        Some(Clip {
            horizontal,
            vertical,
            children: vec![
                Clip {
                    blending: Blending::Screen,
                    graphics: part.and_then(|found| found.frame_graphics(first, 1.0)),
                    ..Clip::default()
                },
                Clip {
                    graphics: part.and_then(|found| found.frame_graphics(second, 1.0)),
                    ..Clip::default()
                },
            ],
            ..Clip::default()
        })
    }

    /// The glow of `slot` takes the place and scales `place` gives
    /// (`rot_glow.runOwnEvents(ENTER_FRAME)`).
    pub(crate) fn place_projectile_glow(&mut self, slot: usize, place: GlowPlace) {
        self.projectiles.glows.insert(slot, place);
    }

    /// The base of `slot` leaves `graphics_3d_front`.
    fn remove_projectile_base(&mut self, slot: usize) {
        if self.projectiles.bases.remove(&slot).is_some() {
            self.front_layer
                .retain(|child| *child != FrontChild::ProjectileBase(slot));
        }
    }

    /// The frame handler of the clip of `slot`, which now shows `frame`:
    /// the scripts `beforeFrameChange` (the base leaves), then the
    /// frame's own (an animated child, or a base where there is none).
    #[expect(
        clippy::float_cmp,
        reason = "The page looks the frame up by its number"
    )]
    pub(crate) fn change_projectile_frame(&mut self, slot: usize, frame: f64) {
        self.remove_projectile_base(slot);
        if frame == BASE_FRAME {
            self.front_layer.push(FrontChild::ProjectileBase(slot));
            self.projectiles
                .fresh
                .push(FrontChild::ProjectileBase(slot));
            self.projectiles.bases.insert(slot, (0.0, 0.0));
        }
        if ANIMATED_FRAMES.iter().any(|(kind, _)| *kind == frame) {
            let part = animated_part(frame);
            let Some(total_frames) = pb2_game::sprite_sheet::part_frames(&part) else {
                return;
            };
            let animated = self.projectiles.animated.entry(slot).or_default();
            animated.named = Some(animated.children.len());
            animated.children.push(AnimatedChild {
                kind: frame,
                float_frame: None,
                current_frame: 1.0,
                total_frames,
                attached: true,
                listening: false,
            });
        }
    }

    /// The projectiles' stage frame listeners, after the game's frame
    /// handler: each glow and base in `graphics_3d_front` takes its
    /// clip's place (a glow its scales too) in `game`'s world; each
    /// attached animated child's listener removes the child the clip
    /// names where the clip left its frame, else moves that child's
    /// `float_frame` on by `gspeed` and shows its whole part plus 1. The
    /// listeners added since the last dispatch run from the next one.
    pub(crate) fn follow_projectile_glows(&mut self, game: &Game) {
        let fresh = std::mem::take(&mut self.projectiles.fresh);
        for child in &self.front_layer {
            let (FrontChild::ProjectileGlow(slot) | FrontChild::ProjectileBase(slot)) = child
            else {
                continue;
            };
            if fresh.contains(child) {
                continue;
            }
            let Some(projectile) = game.world.puls.get(*slot).and_then(Option::as_ref) else {
                continue;
            };
            let place = (projectile.position_horizontal, projectile.position_vertical);
            if *child == FrontChild::ProjectileGlow(*slot) {
                self.projectiles
                    .glows
                    .insert(*slot, (place, (projectile.scale, projectile.scale)));
            } else {
                self.projectiles.bases.insert(*slot, place);
            }
        }
        let gspeed = game.state.gspeed;
        for (slot, animated) in &mut self.projectiles.animated {
            let Some(projectile) = game.world.puls.get(*slot).and_then(Option::as_ref) else {
                continue;
            };
            for at in 0..animated.children.len() {
                let Some(listener) = animated
                    .children
                    .get(at)
                    .filter(|child| child.attached && child.listening)
                else {
                    continue;
                };
                let kind = listener.kind;
                animate_child(animated, kind, projectile.current_frame, gspeed);
            }
        }
        for animated in self.projectiles.animated.values_mut() {
            for child in &mut animated.children {
                child.listening = true;
            }
        }
    }

    /// The glow of the projectile in `slot`, at the place and scale its
    /// listener gave it, shown where the projectile's glow is; `None` for
    /// an empty slot.
    pub(crate) fn projectile_glow(
        &self,
        game: &Game,
        slot: usize,
        part_of: &PartOf<'_>,
    ) -> Option<Clip> {
        let projectile = game.world.puls.get(slot)?.as_ref()?;
        let (name, frame) = GLOW_PART;
        let ((horizontal, vertical), (scale_x, scale_y)) = self
            .projectiles
            .glows
            .get(&slot)
            .copied()
            .unwrap_or(((0.0, 0.0), (1.0, 1.0)));
        Some(Clip {
            horizontal,
            vertical,
            scale_x,
            scale_y,
            visible: projectile.glow_visible,
            blending: Blending::Additive,
            graphics: part_of(name).and_then(|part| part.frame_graphics(frame, 1.0)),
            ..Clip::default()
        })
    }
}

/// The part of the animated child a frame script of `frame` adds.
fn animated_part(frame: f64) -> String {
    format!(
        "{ANIMATED_PART_PREFIX}{}",
        pb2_game::number_text::number_to_string(frame)
    )
}

/// The projectile parts the stage loads: the clips', the glows', the
/// bases' and the animated children's.
pub(crate) fn projectile_parts() -> Vec<String> {
    let mut parts = vec![
        PROJECTILE_PART.to_owned(),
        GLOW_PART.0.to_owned(),
        BASE_PART.0.to_owned(),
    ];
    parts.extend(
        ANIMATED_FRAMES
            .iter()
            .map(|(frame, _)| animated_part(*frame)),
    );
    parts
}

/// One frame listener of an animated child made for frame `kind`, the
/// clip showing `current_frame`: it works on the child the clip names.
#[expect(clippy::float_cmp, reason = "The page compares the frames with `!==`")]
fn animate_child(animated: &mut Animated, kind: f64, current_frame: f64, gspeed: f64) {
    let Some(named) = animated.named else {
        return;
    };
    let Some(child) = animated.children.get_mut(named) else {
        return;
    };
    if current_frame != kind {
        child.attached = false;
        animated.named = None;
        return;
    }
    let speed = ANIMATED_FRAMES
        .iter()
        .find(|(frame, _)| *frame == kind)
        .map_or(1.0, |(_, speed)| *speed);
    let float_frame = (child.float_frame.unwrap_or(0.0) + gspeed * speed) % child.total_frames;
    child.float_frame = Some(float_frame);
    let shown = to_int32(float_frame) + 1.0;
    if shown != child.current_frame {
        child.current_frame = js_max(1.0, js_min(child.total_frames, shown));
    }
}
