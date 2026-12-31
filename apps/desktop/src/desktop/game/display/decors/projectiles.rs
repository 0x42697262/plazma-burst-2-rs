//! The projectiles' clips (`puls`, `new lazer`): each is added at the top
//! or the bottom of `game` or `graphics_3d_front` as the page asks
//! ([`Event::AddProjectileClip`]) and leaves it when the projectile goes;
//! its assembly (`AssembleProjectileMovieClip`) first adds a glow
//! (`rot_glow`, part `rot glow`, additive) at the top of
//! `graphics_3d_front`, which follows the clip's place and scale and
//! leaves with it. The clip shows frame `currentFrame` of the part
//! `lazer copy` (the projectile's kind) at its place between its
//! interpolation samples, turned and scaled as the projectile holds it,
//! transparent from a shot until its first step shows it.
//!
//! No screenshot shows a projectile in flight yet: the screenshot tests
//! play no input, so no gun fires in them.
//!
//! # Incomplete
//! The kinds whose frame has a script (frames 8, 11, 14, 17, 21, 25, 43,
//! 45 and 54) are drawn as their part's frame: their animated child
//! (`projectile <frame>`) and the base of frame 21 are not drawn. The
//! glow takes the clip's place at the drawing, not at the last stage
//! frame's listener.
//!
//! [`Event::AddProjectileClip`]: pb2_game::contact::Event::AddProjectileClip
use crate::desktop::game::display::decors::effects::PartOf;
use crate::desktop::game::display::decors::{
    DecorLook, FrontChild, GameChild, InterpolationSample, add_sample, interpolated,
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

/// What the page's events set of the projectiles' clips.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct ProjectileLooks {
    /// The clips made transparent until their first step, by slot.
    hidden: BTreeMap<usize, bool>,
    /// The interpolation samples taken, by slot, the newest first.
    taken: BTreeMap<usize, Vec<InterpolationSample>>,
    /// The samples asked for whose places are still to be read.
    pending: Vec<(usize, f64)>,
}

impl DecorLook {
    /// `puls[i]=layer.addChildAt(new lazer, place)`: the glow at the top
    /// of `graphics_3d_front`, then the clip of `slot` in its layer.
    pub(crate) fn add_projectile(&mut self, slot: usize, (layer, place): (ClipLayer, ChildPlace)) {
        self.remove_projectile(slot);
        self.front_layer.push(FrontChild::ProjectileGlow(slot));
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
    /// samples where `is_interpolated`); `None` for an empty slot.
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
            graphics: part_of(PROJECTILE_PART)
                .and_then(|part| part.frame_graphics(projectile.current_frame, 1.0)),
            ..Clip::default()
        })
    }

    /// The glow of the projectile in `slot`, at its clip's place and
    /// scale; `None` for an empty slot.
    pub(crate) fn projectile_glow(game: &Game, slot: usize, part_of: &PartOf<'_>) -> Option<Clip> {
        let projectile = game.world.puls.get(slot)?.as_ref()?;
        let (name, frame) = GLOW_PART;
        Some(Clip {
            horizontal: projectile.position_horizontal,
            vertical: projectile.position_vertical,
            scale_x: projectile.scale,
            scale_y: projectile.scale,
            blending: Blending::Additive,
            graphics: part_of(name).and_then(|part| part.frame_graphics(frame, 1.0)),
            ..Clip::default()
        })
    }
}

/// The projectile parts the stage loads.
pub(crate) const PROJECTILE_PARTS: [&str; 2] = [PROJECTILE_PART, GLOW_PART.0];
