//! The decorations' clips as the page assembles and draws them
//! (`AssembleDecorMovieClip`): each a clip of the part `decor copy` at
//! the frame its label names, at its place, turn, scale, opacity and
//! visibility, through the tint case 232 gave it, behind its occlusion
//! test.
//!
//! The loader adds a decoration of depth 0 at the bottom of `game`, one
//! of depth 1 at its top and one of depth 2 at the top of
//! `graphics_3d_front`. The frame logic of some frames adds sprites to the
//! top of `graphics_3d_front` (the rays of `antigravity` and its kin, the
//! glow of the `ray_` frames, drawn additively through
//! `ColorTransform(200/255,100/255,100/255)`), and an `on_move` that
//! places them from the decoration's place, turn and scale when it runs;
//! an animation on the stage's frame listener advances their frames by
//! twice `gspeed` a tick while the decoration is visible and the game
//! runs, and shows the new frame only where the decoration's last
//! occlusion test passed. A frame change removes the sprites and the
//! animation first.
//!
//! The occlusion test (`SpriteSheets.occlusion_test`) gives the clip a
//! radius: the farthest corner of its graphics' bounds from its origin,
//! and of each child's (its custom image bitmap, a 30 by 30 bitmap where
//! no image is set), times its larger scale, doubled where it is turned;
//! the clip draws where its place is within the screen widened by that
//! radius. The result is kept as `last_occlusion_result`, which only a
//! drawing that reaches the clip writes. The page keeps the radius until
//! the clip's frame changes; it is computed again at each drawing here,
//! from the same graphics.
//!
//! # Incomplete
//! The text fields of the text frames, a custom image's bitmap, the frame
//! logic of frame 15 (`ship_noir`: a falkok ship decoration, its
//! explosion sprite, sounds and triggers) and the animation of frame 76
//! (`hakase` turning and hiding), which change the game, the color matrix
//! filter case 408 gives, and the interpolated place of a decoration case
//! 300 puts on a gun are not drawn.
use crate::desktop::game::display::color::ColorTransform;
use crate::desktop::game::display::sheet::Part;
use crate::desktop::game::display::{Blending, Clip, Operation, bounds};
use pb2_game::contact::{Event, Events, State};
use pb2_game::level_variables::VariableValue;
use pb2_game::main_timeline::events::ScreenEvent;
use pb2_game::map_load::decor::{DecorPlacement, DecorRecord, frame_of};
use pb2_game::map_load::events::MapEvent;
use pb2_game::page::Game;
use pb2_game::trigger::events::TriggerEvent;
use std::cell::RefCell;
use std::collections::BTreeMap;

/// The part a decoration clip shows.
pub(crate) const DECOR_PART: &str = "decor copy";

/// The part of the rays, `ag_rays`.
pub(crate) const RAYS_PART: &str = "rays";

/// The part of the second rays, `ag_rays2`.
pub(crate) const RAYS2_PART: &str = "rays2";

/// The part of the glow of the `ray_` frames.
pub(crate) const GLOW_PART: &str = "Symbol 67";

/// The multipliers of the glow's color transform.
const GLOW_TINT: [f64; 3] = [200.0 / 255.0, 100.0 / 255.0, 100.0 / 255.0];

/// The frame from which the rays loop back.
const RAYS_LOOP_END: f64 = 21.0;

/// How far the rays loop back, `21-16`.
const RAYS_LOOP_BACK: f64 = 21.0 - 16.0;

/// How many frames the animation advances per `gspeed`.
const ANIMATION_SPEED: f64 = 2.0;

/// The side of the bitmap a new `Bitmap` holds, `BitmapData(30,30)`.
const DEFAULT_BITMAP_SIDE: f64 = 30.0;

/// Degrees in half a turn.
const HALF_TURN: f64 = 180.0;

/// The depth of a decoration at the bottom of `game`.
const BACK_DEPTH: f64 = 0.0;

/// The depth of a decoration at the top of `game`.
const GAME_DEPTH: f64 = 1.0;

/// What a sprite of the frame logic is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SpriteKind {
    /// `new ag_rays`, of part `rays`.
    Rays,
    /// `new ag_rays2`, of part `rays2`.
    Rays2,
    /// `new MovieClip` of part `Symbol 67`, additive and tinted.
    Glow,
}

impl SpriteKind {
    /// The part the sprite shows.
    pub(crate) const fn part(self) -> &'static str {
        match self {
            Self::Rays => RAYS_PART,
            Self::Rays2 => RAYS2_PART,
            Self::Glow => GLOW_PART,
        }
    }
}

/// The place, turn and scale of the rays relative to the decoration,
/// `mc.rays` and `mc.rays2`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Offset {
    /// `x`.
    pub(crate) horizontal: f64,
    /// `y`.
    pub(crate) vertical: f64,
    /// `rotation`.
    pub(crate) rotation: f64,
    /// `scaleX`.
    pub(crate) scale_x: f64,
    /// `scaleY`.
    pub(crate) scale_y: f64,
}

/// `mc.rays` as the frame logic resets it before each frame.
const RAYS: Offset = Offset {
    horizontal: -0.15,
    vertical: -9.35,
    rotation: 0.0,
    scale_x: 1.0,
    scale_y: 1.0,
};

/// `mc.rays2` as the frame logic resets it before each frame.
const RAYS2: Offset = Offset {
    horizontal: 0.0,
    vertical: -5.55,
    rotation: 0.0,
    scale_x: 1.0,
    scale_y: 1.0,
};

/// One step of a decoration's `on_move`: the sprite it places and how.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Step {
    /// The rays: turned by their own rotation too where `turned`.
    Rays {
        sprite: usize,
        offset: Offset,
        turned: bool,
    },
    /// The second rays.
    Rays2 { sprite: usize, offset: Offset },
    /// The glow, turned by `rotation` more.
    Glow { sprite: usize, rotation: f64 },
}

/// A sprite of the frame logic in `graphics_3d_front`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Sprite {
    /// What it is.
    pub(crate) kind: SpriteKind,
    /// `x`.
    pub(crate) horizontal: f64,
    /// `y`.
    pub(crate) vertical: f64,
    /// `rotation`, which `+` may have made a text.
    pub(crate) rotation: VariableValue,
    /// `scaleX`.
    pub(crate) scale_x: f64,
    /// `scaleY`.
    pub(crate) scale_y: f64,
    /// `currentFrame`.
    pub(crate) current_frame: f64,
    /// The animation's frame counter, `undefined` until it first runs.
    pub(crate) progress: Option<f64>,
}

impl Sprite {
    /// A new sprite at frame 1, at the origin.
    fn new(kind: SpriteKind) -> Self {
        Self {
            kind,
            horizontal: 0.0,
            vertical: 0.0,
            rotation: VariableValue::Number(0.0),
            scale_x: 1.0,
            scale_y: 1.0,
            current_frame: 1.0,
            progress: None,
        }
    }
}

/// What a decoration's frame logic holds.
#[derive(Debug, Clone, Default, PartialEq)]
struct FrameLogic {
    /// `on_move`'s steps, `None` for `null`.
    on_move: Option<Vec<Step>>,
    /// The sprites it added, by id.
    sprites: Vec<usize>,
    /// The animation listens to the stage's frames.
    animated: bool,
}

/// A child of `graphics_3d_front` the decorations add.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FrontChild {
    /// A decoration of depth 2.
    Decor(usize),
    /// A sprite of the frame logic.
    Sprite(usize),
    /// What the loader adds after the decorations: the lens flares, the
    /// shared and attached front backgrounds, the textures around the map.
    LoadEnd,
}

/// The decorations' clips and their sprites, as the page's events make
/// them.
#[derive(Debug, Default)]
pub(crate) struct DecorLook {
    /// The decorations in `game`, bottom first.
    game_layer: Vec<usize>,
    /// The children of `graphics_3d_front` the decorations add, bottom
    /// first.
    front_layer: Vec<FrontChild>,
    /// The level's load is due to end its part of `graphics_3d_front`.
    load_pending: bool,
    /// Each decoration's frame logic.
    logic: BTreeMap<usize, FrameLogic>,
    /// Each sprite, by id; `None` once removed.
    sprites: Vec<Option<Sprite>>,
    /// Each decoration's tint.
    tints: BTreeMap<usize, ColorTransform>,
    /// `last_occlusion_result` of each decoration, true until a drawing
    /// tests it.
    occlusion: RefCell<BTreeMap<usize, bool>>,
}

impl DecorLook {
    /// Follow the events of the page in order.
    pub(crate) fn follow(&mut self, events: &Events) {
        for event in &events.0 {
            match event {
                Event::Screen(ScreenEvent::CreateGameHud) => {
                    *self = Self {
                        load_pending: true,
                        ..Self::default()
                    };
                }
                Event::LoadMap(made) => {
                    for step in made {
                        self.follow_load(step);
                    }
                    if self.load_pending {
                        self.front_layer.push(FrontChild::LoadEnd);
                        self.load_pending = false;
                    }
                }
                Event::Trigger(TriggerEvent::DecorFrame(index, label, placement)) => {
                    if let Some(at) = pb2_game::atom::slot(*index) {
                        self.change_frame(at, frame_of(label), placement);
                    }
                }
                Event::Trigger(TriggerEvent::DecorOnMove(index, placement)) => {
                    if let Some(at) = pb2_game::atom::slot(*index) {
                        self.run_on_move(at, placement);
                    }
                }
                Event::Trigger(TriggerEvent::DecorTint(index, red, green, blue)) => {
                    if let Some(at) = pb2_game::atom::slot(*index) {
                        self.tints
                            .insert(at, ColorTransform::of_numbers([*red, *green, *blue]));
                    }
                }
                _ => {}
            }
        }
    }

    /// Follow one step of the loader.
    fn follow_load(&mut self, step: &MapEvent) {
        match step {
            MapEvent::DecorMade { index, depth } => {
                let Some(at) = pb2_game::atom::slot(*index) else {
                    return;
                };
                let is_back = *depth == BACK_DEPTH;
                let is_game = *depth == GAME_DEPTH;
                if is_back {
                    self.game_layer.insert(0, at);
                } else if is_game {
                    self.game_layer.push(at);
                } else {
                    self.front_layer.push(FrontChild::Decor(at));
                }
                self.logic.insert(at, FrameLogic::default());
            }
            MapEvent::DecorFrame {
                index,
                label,
                placement,
            } => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.change_frame(at, frame_of(label), placement);
                }
            }
            MapEvent::DecorMoved(index, placement) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.run_on_move(at, placement);
                }
            }
            _ => {}
        }
    }

    /// The frame change logic of decoration `at` going to `frame`:
    /// `beforeFrameChange` removes the sprites and the animation, the
    /// frame's logic adds its own, and `afterFrameChange` runs the new
    /// `on_move`.
    fn change_frame(&mut self, at: usize, frame: Option<usize>, placement: &DecorPlacement) {
        let logic = self.logic.entry(at).or_default();
        let removed = std::mem::take(&mut logic.sprites);
        logic.on_move = None;
        logic.animated = false;
        for sprite in removed {
            if let Some(slot) = self.sprites.get_mut(sprite) {
                *slot = None;
            }
            self.front_layer
                .retain(|child| *child != FrontChild::Sprite(sprite));
        }
        let mut steps = Vec::new();
        for (kind, offset, turned, glow_rotation) in frame_sprites(frame) {
            let sprite = self.sprites.len();
            self.sprites.push(Some(Sprite::new(kind)));
            self.front_layer.push(FrontChild::Sprite(sprite));
            steps.push(match kind {
                SpriteKind::Rays => Step::Rays {
                    sprite,
                    offset,
                    turned,
                },
                SpriteKind::Rays2 => Step::Rays2 { sprite, offset },
                SpriteKind::Glow => Step::Glow {
                    sprite,
                    rotation: glow_rotation,
                },
            });
        }
        let logic = self.logic.entry(at).or_default();
        if !steps.is_empty() {
            logic.sprites = steps.iter().map(step_sprite).collect();
            logic.on_move = Some(steps);
            logic.animated = true;
        }
        self.run_on_move(at, placement);
    }

    /// `if(mc.on_move) mc.on_move()` of decoration `at`, reading
    /// `placement`.
    fn run_on_move(&mut self, at: usize, placement: &DecorPlacement) {
        let Some(steps) = self.logic.get(&at).and_then(|logic| logic.on_move.clone()) else {
            return;
        };
        for step in steps {
            let Some(Some(sprite)) = self.sprites.get_mut(step_sprite(&step)) else {
                continue;
            };
            place(sprite, &step, placement);
        }
    }

    /// The decorations' animation, a frame listener of the stage that
    /// runs after the game's frame handler: each visible decoration's
    /// sprites advance by twice `gspeed` while the game runs, the rays
    /// looping from frame 21 back to 16 and the others to their first
    /// frame; a sprite shows its new frame where its decoration's last
    /// occlusion test passed.
    pub(crate) fn animate(&mut self, game: &Game) {
        let state = &game.state;
        for (at, logic) in &self.logic {
            if !logic.animated {
                continue;
            }
            let Some(record) = game.level.decors.get(*at) else {
                continue;
            };
            if !record.visible {
                continue;
            }
            if !state.system_non_stop {
                continue;
            }
            let speed = state.gspeed * ANIMATION_SPEED;
            let is_on_screen = self.last_occlusion_result(*at);
            for id in &logic.sprites {
                let Some(Some(sprite)) = self.sprites.get_mut(*id) else {
                    continue;
                };
                advance(sprite, speed, is_on_screen);
            }
        }
    }

    /// The parts the decorations and their sprites draw.
    pub(crate) fn parts(&self) -> Vec<&'static str> {
        let mut parts = Vec::new();
        if !self.logic.is_empty() {
            parts.push(DECOR_PART);
        }
        for sprite in self.sprites.iter().flatten() {
            let part = sprite.kind.part();
            if !parts.contains(&part) {
                parts.push(part);
            }
        }
        parts
    }

    /// `last_occlusion_result` of decoration `at`.
    fn last_occlusion_result(&self, at: usize) -> bool {
        self.occlusion.borrow().get(&at).copied().unwrap_or(true)
    }

    /// Keep the results of the occlusion tests a drawing reached.
    pub(crate) fn record_occlusion(&self, results: &[(usize, bool)]) {
        let mut kept = self.occlusion.borrow_mut();
        for (at, result) in results {
            kept.insert(*at, *result);
        }
    }

    /// The clips of `game`'s decorations and the children of
    /// `graphics_3d_front` the decorations add, split where the loader's
    /// later children go: those before it and those after.
    pub(crate) fn clips(&self, game: &Game, parts: &DecorParts<'_>) -> DecorClips {
        let state = &game.state;
        let decor_clip = |at: usize| {
            game.level
                .decors
                .get(at)
                .map(|record| decor_clip(at, record, (state, parts.decor), self.tints.get(&at)))
        };
        let game_layer = self
            .game_layer
            .iter()
            .filter_map(|at| decor_clip(*at))
            .collect();
        let mut front = (Vec::new(), Vec::new());
        let mut is_after_load = false;
        for child in &self.front_layer {
            let clip = match child {
                FrontChild::LoadEnd => {
                    is_after_load = true;
                    continue;
                }
                FrontChild::Decor(at) => decor_clip(*at),
                FrontChild::Sprite(id) => self
                    .sprites
                    .get(*id)
                    .and_then(Option::as_ref)
                    .map(|sprite| sprite_clip(sprite, parts)),
            };
            let Some(clip) = clip else {
                continue;
            };
            if is_after_load {
                front.1.push(clip);
            } else {
                front.0.push(clip);
            }
        }
        DecorClips { game_layer, front }
    }
}

/// The clips [`DecorLook::clips`] gives.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DecorClips {
    /// The decorations of `game`, bottom first.
    pub(crate) game_layer: Vec<Clip>,
    /// The children of `graphics_3d_front` the decorations add before the
    /// loader's later children, and after them.
    pub(crate) front: (Vec<Clip>, Vec<Clip>),
}

/// The parts the decorations draw, `None` where one is not loaded.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct DecorParts<'parts> {
    /// `decor copy`.
    pub(crate) decor: Option<&'parts Part>,
    /// `rays`.
    pub(crate) rays: Option<&'parts Part>,
    /// `rays2`.
    pub(crate) rays2: Option<&'parts Part>,
    /// `Symbol 67`.
    pub(crate) glow: Option<&'parts Part>,
}

/// The sprite a step places.
fn step_sprite(step: &Step) -> usize {
    match step {
        Step::Rays { sprite, .. } | Step::Rays2 { sprite, .. } | Step::Glow { sprite, .. } => {
            *sprite
        }
    }
}

/// The sprites the frame logic of `frame` adds, in order: their kind,
/// their offset, whether the rays turn by their own rotation too, and the
/// glow's added turn.
fn frame_sprites(frame: Option<usize>) -> Vec<(SpriteKind, Offset, bool, f64)> {
    let rays = |rotation: f64| Offset { rotation, ..RAYS };
    let side_rays = |rotation: f64, horizontal: f64, vertical: f64| Offset {
        horizontal,
        vertical,
        rotation,
        scale_x: 0.3,
        scale_y: 3.0,
    };
    let glow = |rotation: f64| (SpriteKind::Glow, RAYS, false, rotation);
    match frame {
        Some(5) => vec![(SpriteKind::Rays, rays(0.0), true, 0.0)],
        Some(6) => vec![(SpriteKind::Rays2, RAYS2, false, 0.0)],
        Some(7) => vec![(
            SpriteKind::Rays2,
            Offset {
                rotation: 180.0,
                ..RAYS2
            },
            false,
            0.0,
        )],
        Some(8) => vec![glow(0.0)],
        Some(9) => vec![glow(180.0)],
        Some(10) => vec![glow(90.0)],
        Some(11) => vec![glow(-90.0)],
        Some(17) => vec![(
            SpriteKind::Rays2,
            Offset {
                scale_x: 6.705,
                scale_y: 1.611,
                ..RAYS2
            },
            false,
            0.0,
        )],
        Some(33) => vec![(SpriteKind::Rays, rays(90.0), true, 0.0)],
        Some(34) => vec![(SpriteKind::Rays, rays(-90.0), true, 0.0)],
        Some(71) => [(-112.25, -12.9), (-102.2, 11.05), (-2.7, 13.8)]
            .map(|(horizontal, vertical)| {
                (
                    SpriteKind::Rays,
                    side_rays(-90.0, horizontal, vertical),
                    false,
                    0.0,
                )
            })
            .to_vec(),
        Some(74) => [(112.25, -12.9), (102.2, 11.05), (2.7, 13.8)]
            .map(|(horizontal, vertical)| {
                (
                    SpriteKind::Rays,
                    side_rays(90.0, horizontal, vertical),
                    false,
                    0.0,
                )
            })
            .to_vec(),
        _ => Vec::new(),
    }
}

/// One step of `on_move` on its sprite.
fn place(sprite: &mut Sprite, step: &Step, placement: &DecorPlacement) {
    let rotation = &placement.rotation;
    match *step {
        Step::Rays { offset, turned, .. } => {
            sprite.scale_x = placement.scale_x * offset.scale_x;
            sprite.scale_y = placement.scale_y * offset.scale_y;
            sprite.rotation = rotation.plus_number(offset.rotation, &[]);
            let turn = if turned {
                rotation.plus_number(offset.rotation, &[]).to_number(&[])
            } else {
                rotation.to_number(&[])
            };
            let angle = turn / HALF_TURN * core::f64::consts::PI;
            let (sine, cosine) = angle.sin_cos();
            sprite.horizontal =
                placement.position_horizontal + offset.horizontal * cosine - offset.vertical * sine;
            sprite.vertical =
                placement.position_vertical + offset.horizontal * sine + offset.vertical * cosine;
        }
        Step::Rays2 { offset, .. } => {
            sprite.scale_x = placement.scale_x * offset.scale_x;
            sprite.scale_y = placement.scale_y * offset.scale_y;
            sprite.rotation = rotation.plus_number(offset.rotation, &[]);
            let angle = rotation.plus_number(offset.rotation, &[]).to_number(&[]) / HALF_TURN
                * core::f64::consts::PI;
            let (sine, cosine) = angle.sin_cos();
            sprite.horizontal =
                placement.position_horizontal + offset.horizontal * cosine - offset.vertical * sine;
            sprite.vertical =
                placement.position_vertical - offset.horizontal * sine + offset.vertical * cosine;
        }
        Step::Glow {
            rotation: added, ..
        } => {
            sprite.scale_x = placement.scale_x;
            sprite.scale_y = placement.scale_y;
            sprite.rotation = rotation.plus_number(added, &[]);
            sprite.horizontal = placement.position_horizontal;
            sprite.vertical = placement.position_vertical;
        }
    }
}

/// The frame count of a sprite's part, 30 where the part has none.
fn total_frames(kind: SpriteKind) -> f64 {
    pb2_game::sprite_sheet::part_frames(kind.part()).unwrap_or(DEFAULT_TOTAL_FRAMES)
}

/// `totalFrames` of a new clip.
const DEFAULT_TOTAL_FRAMES: f64 = 30.0;

/// `~~value`, ECMAScript's `ToInt32`: the value truncated and wrapped
/// to 32 bits, 0 where it is not finite.
fn to_int32(value: f64) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    let wrapped = value.trunc().rem_euclid(INT32_RANGE);
    if wrapped >= INT32_RANGE / 2.0 {
        wrapped - INT32_RANGE
    } else {
        wrapped
    }
}

/// The count of 32-bit integers.
const INT32_RANGE: f64 = 4_294_967_296.0;

/// One run of the animation on `sprite`.
#[expect(clippy::float_cmp, reason = "The page compares exactly")]
fn advance(sprite: &mut Sprite, speed: f64, is_on_screen: bool) {
    let total = total_frames(sprite.kind);
    let mut progress = sprite.progress.unwrap_or(0.0) + speed;
    let mut frame = to_int32(progress).min(total);
    match sprite.kind {
        SpriteKind::Rays => {
            while frame >= RAYS_LOOP_END {
                frame -= RAYS_LOOP_BACK;
                progress -= RAYS_LOOP_BACK;
            }
        }
        SpriteKind::Rays2 | SpriteKind::Glow => {
            while progress >= total + 1.0 {
                progress -= total;
                frame = to_int32(progress).min(total);
            }
        }
    }
    sprite.progress = Some(progress);
    if is_on_screen && sprite.current_frame != frame {
        sprite.current_frame = frame.min(total).max(1.0);
    }
}

/// The clip of a sprite: its part's frame, the glow additive and tinted.
fn sprite_clip(sprite: &Sprite, parts: &DecorParts<'_>) -> Clip {
    let part = match sprite.kind {
        SpriteKind::Rays => parts.rays,
        SpriteKind::Rays2 => parts.rays2,
        SpriteKind::Glow => parts.glow,
    };
    let (blending, color_transform) = match sprite.kind {
        SpriteKind::Rays | SpriteKind::Rays2 => (Blending::Normal, None),
        SpriteKind::Glow => (
            Blending::Additive,
            Some(ColorTransform::of_numbers(GLOW_TINT)),
        ),
    };
    Clip {
        horizontal: sprite.horizontal,
        vertical: sprite.vertical,
        rotation: sprite.rotation.to_number(&[]),
        scale_x: sprite.scale_x,
        scale_y: sprite.scale_y,
        blending,
        color_transform,
        graphics: part.and_then(|found| found.frame_graphics(sprite.current_frame, 1.0)),
        ..Clip::default()
    }
}

/// The clip of decoration `at`, from its record: its frame of `part`,
/// its tint, its occlusion test.
fn decor_clip(
    at: usize,
    record: &DecorRecord,
    (state, part): (&State, Option<&Part>),
    tint: Option<&ColorTransform>,
) -> Clip {
    let arrays = &state.level_variables.arrays;
    let frame = frame_of(&record.label).and_then(|frame| u32::try_from(frame).ok());
    let graphics = frame.and_then(|frame| part?.frame_graphics(f64::from(frame), 1.0));
    let is_on_screen = occlusion_test(record, graphics.as_deref().unwrap_or_default(), state);
    Clip {
        horizontal: record.position_horizontal,
        vertical: record.position_vertical,
        rotation: record.rotation.to_number(arrays),
        scale_x: record.scale_x.to_number(arrays),
        scale_y: record.scale_y.to_number(arrays),
        alpha: record.alpha,
        visible: record.visible,
        graphics,
        color_transform: tint.copied(),
        occlusion: Some((at, is_on_screen)),
        ..Clip::default()
    }
}

/// The distance of `(horizontal, vertical)` from the origin.
fn distance(horizontal: f64, vertical: f64) -> f64 {
    (horizontal * horizontal + vertical * vertical).sqrt()
}

/// The farthest corner of `(left, top, right, bottom)` moved by
/// `(horizontal, vertical)` from the origin.
fn corner_radius(
    (left, top, right, bottom): (f64, f64, f64, f64),
    (horizontal, vertical): (f64, f64),
) -> f64 {
    let corners = [
        distance(horizontal + left, vertical + top),
        distance(horizontal + right, vertical + top),
        distance(horizontal + right, vertical + bottom),
        distance(horizontal + left, vertical + bottom),
    ];
    corners.into_iter().fold(f64::NEG_INFINITY, js_max)
}

/// `Math.max(a, b)`: NaN where either is.
fn js_max(first: f64, second: f64) -> f64 {
    if first.is_nan() || second.is_nan() {
        f64::NAN
    } else {
        first.max(second)
    }
}

/// `SpriteSheets.occlusion_test(mc)` of a decoration whose graphics draw
/// `operations`: its custom image bitmap (a 30 by 30 bitmap while no
/// image is set) and its graphics give the radius, times its larger
/// scale, doubled where it is turned; the clip's place within the screen
/// widened by it.
fn occlusion_test(record: &DecorRecord, operations: &[Operation], state: &State) -> bool {
    let arrays = &state.level_variables.arrays;
    let bitmap = (0.0, 0.0, DEFAULT_BITMAP_SIDE, DEFAULT_BITMAP_SIDE);
    let mut radius = js_max(
        0.0,
        corner_radius(bitmap, (record.bitmap_horizontal, record.bitmap_vertical)),
    );
    radius = js_max(radius, corner_radius(bounds(operations), (0.0, 0.0)));
    radius *= js_max(
        record.scale_x.to_number(arrays),
        record.scale_y.to_number(arrays),
    );
    if !record.rotation.strictly_equals_number(0.0) {
        radius *= 2.0;
    }
    let (horizontal, vertical) = (record.position_horizontal, record.position_vertical);
    horizontal > state.screen_min_x - radius
        && horizontal < state.screen_max_x + radius
        && vertical > state.screen_min_y - radius
        && vertical < state.screen_max_y + radius
}

#[cfg(test)]
mod tests;
