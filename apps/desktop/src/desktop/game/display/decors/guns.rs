//! The guns' clips (`guns[i]`, `new <class>` added at the top of `game`
//! as the level or a trigger makes it, `game.removeChild` as it is
//! destroyed): each shows the frame `currentFrame` of its class's sprite
//! sheet part (`AssembleGunMovieClip`, the part `symbol_frames` names) at
//! the place, turn, scale, opacity and visibility the page left on it;
//! a held gun's place and turn are those `place_from_atoms` gives it at
//! the drawing's moment, which the page's render writes before the
//! drawing.
//!
//! A gun whose class adds them (`onmade`) has two children after its
//! drawing: the status lamp `riflestatus` at its place, showing the frame
//! the gun loop leaves it at (which goes to a frame only where it is not
//! shown already) and hidden by its class's frame script, and the laser
//! `ray`, which the gun loop shows at 43 units, scaled to the traced
//! length and turned to the holder's aim, or hides.
use crate::desktop::game::display::Clip;
use crate::desktop::game::display::decors::effects::PartOf;
use pb2_game::page::Game;

/// What the page's events set of a gun's `riflestatus` and `ray`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct GunChildren {
    /// The lamp's `currentFrame`, `None` until the events set one (the
    /// class's first frame).
    status_frame: Option<f64>,
    /// The lamp's `visible`.
    status_visible: bool,
    /// The ray's `x`, `scaleX` and `rotation`, `None` before the gun loop
    /// shows it (its place and turn from the class).
    ray: Option<(f64, f64, f64)>,
    /// The ray's `visible`.
    ray_visible: bool,
}

impl Default for GunChildren {
    fn default() -> Self {
        Self {
            status_frame: None,
            status_visible: true,
            ray: None,
            ray_visible: true,
        }
    }
}

impl GunChildren {
    /// Sends the lamp to `frame` where it does not already show it. Its
    /// `gotoAndStop` keeps the frame within the part's, which the drawing
    /// does: a frame past the part's last is asked again by the page (the
    /// lamp shows another) and kept here, which shows the same.
    pub(crate) fn set_status_frame(&mut self, frame: f64) {
        let differs = self.status_frame != Some(frame);
        if differs {
            self.status_frame = Some(frame);
        }
    }

    /// The lamp's `visible`.
    pub(crate) fn set_status_visible(&mut self, visible: bool) {
        self.status_visible = visible;
    }

    /// The gun loop shows the ray at `place` with `scale` and `turn`.
    pub(crate) fn show_ray(&mut self, (place, scale, turn): (f64, f64, f64)) {
        self.ray = Some((place, scale, turn));
        self.ray_visible = true;
    }

    /// The gun loop hides the ray.
    pub(crate) fn hide_ray(&mut self) {
        self.ray_visible = false;
    }
}

/// The first part of `names` the sheets hold
/// (`recognized_parts[a]||recognized_parts[b]`).
fn first_part<'parts>(
    part_of: &PartOf<'parts>,
    names: &[&str],
) -> Option<&'parts crate::desktop::game::display::sheet::Part> {
    names.iter().find_map(|name| part_of(name))
}

/// The clip of gun `at`, with the parts `part_of` gives and its
/// children as `children` left them; `None` for a gun the level does not
/// hold.
pub(crate) fn gun_clip(
    game: &Game,
    at: usize,
    part_of: &PartOf<'_>,
    children: Option<&GunChildren>,
) -> Option<Clip> {
    let gun = game.world.guns.get(at)?;
    let record = game.level.guns.get(at)?;
    let kept = children.cloned().unwrap_or_default();
    let mut added = Vec::new();
    if gun.clip.has_rifle_status {
        let frame = kept
            .status_frame
            .or(record.rifle_status_frame)
            .unwrap_or(FIRST_FRAME);
        let total = record
            .rifle_status_parts
            .iter()
            .find_map(|name| pb2_game::sprite_sheet::part_frames(name))
            .unwrap_or(FIRST_FRAME);
        let shown = crate::desktop::game::display::decors::js_max(
            FIRST_FRAME,
            crate::desktop::game::display::decors::js_min(total, frame),
        );
        added.push(Clip {
            horizontal: record.rifle_status_horizontal,
            vertical: record.rifle_status_vertical,
            visible: kept.status_visible,
            graphics: first_part(part_of, record.rifle_status_parts)
                .and_then(|part| part.frame_graphics(shown, 1.0)),
            ..Clip::default()
        });
    }
    if gun.clip.has_ray {
        let (horizontal, scale_x, rotation) = kept.ray.unwrap_or((record.ray_horizontal, 1.0, 0.0));
        added.push(Clip {
            horizontal,
            vertical: record.ray_vertical,
            scale_x,
            rotation,
            visible: kept.ray_visible,
            graphics: first_part(part_of, record.ray_parts)
                .and_then(|part| part.frame_graphics(FIRST_FRAME, 1.0)),
            ..Clip::default()
        });
    }
    let arrays = &game.state.level_variables.arrays;
    let graphics = pb2_game::sprite_sheet::resource_part(record.class)
        .and_then(|name| part_of(name)?.frame_graphics(gun.current_frame, 1.0));
    Some(Clip {
        horizontal: gun.position_horizontal,
        vertical: gun.position_vertical,
        rotation: gun.rotation.0.to_number(arrays),
        scale_x: gun.clip.scale_x.to_number(arrays),
        scale_y: gun.clip.scale_y.to_number(arrays),
        alpha: gun.clip.alpha,
        visible: gun.clip.visible,
        graphics,
        children: added,
        ..Clip::default()
    })
}

/// A new clip's first frame.
const FIRST_FRAME: f64 = 1.0;
