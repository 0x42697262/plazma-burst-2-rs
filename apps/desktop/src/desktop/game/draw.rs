//! Draw the game's state: walls with the panel texture, doors with the
//! slider texture, water, every atom and constraint, guns and the
//! cursor, placed by the `game` clip's position and zoom the camera code
//! writes (`game.x`, `game.y`, `game.scaleX`), on the stage where the
//! page's layout puts it in the window ([`View`]).
//!
//! The page draws at a moment it chooses ([`pb2_game::page::main_loop::render`]):
//! with an unlimited refresh rate, the atoms and the `game` clip are drawn
//! at their positions interpolated to that moment, as the page's
//! characters, guns and interpolated clips are.
use crate::desktop::media::Assets;
use num_traits::ToPrimitive;
use pb2_game::atom::World;
use pb2_game::contact::State;
use pb2_game::page::Game;
use tiny_skia::{
    Color, FilterQuality, Paint, PathBuilder, Pattern, Pixmap, Rect, SpreadMode, Stroke, Transform,
};

/// Length of a gun's stroke, in world units.
const GUN_LENGTH: f32 = 24.0;
/// Size of the cursor's cross, in stage pixels.
const CURSOR_SIZE: f32 = 6.0;
/// Degrees in half a turn.
const HALF_TURN: f32 = 180.0;
/// Width of the strokes, in stage pixels.
const LINE_WIDTH: f32 = 1.5;

/// Where and when the frame is drawn.
#[derive(Debug, Clone, Copy)]
pub(crate) struct View {
    /// Stage units to the frame's pixels.
    pub(crate) stage: Transform,
    /// The moment drawn.
    pub(crate) time: f64,
    /// The `game` clip's position at that moment.
    pub(crate) camera: (f64, f64),
    /// The stage's mouse position.
    pub(crate) cursor: (f64, f64),
    /// The sky clip's color transform and visibility.
    pub(crate) sky: crate::desktop::game::display::sky::SkyLook,
}

/// The `game` clip's transform: world units to the frame's pixels.
fn camera(state: &State, view: &View) -> Option<Transform> {
    let scale = state.game_scale.to_f32()?;
    Some(view.stage.pre_concat(Transform::from_row(
        scale,
        0.0,
        0.0,
        scale,
        view.camera.0.to_f32()?,
        view.camera.1.to_f32()?,
    )))
}

/// Largest step of the interpolation past the last sample.
const MAX_MORPH: f64 = 2.0;

/// Atom `index`'s position drawn at `time`: between its last two samples
/// while the refresh rate is unlimited (the last one while the game is
/// paused), else its position; as the page's interpolation reads it,
/// without its write.
fn atom_at(state: &State, world: &World, index: usize, time: f64) -> Option<(f64, f64)> {
    let current = (*world.atoms.ax.get(index)?, *world.atoms.ay.get(index)?);
    if !state.unlimited_screen_refresh_rate {
        return Some(current);
    }
    let samples = world
        .atom_interpolation_samples
        .get(index)
        .and_then(Option::as_ref)
        .filter(|samples| samples.len() >= 2);
    let Some(samples) = samples else {
        return Some(current);
    };
    let last = samples.first()?;
    let previous = samples.get(1)?;
    let last_time = if state.system_non_stop {
        last.time
    } else {
        time
    };
    let mut morph = (time - last_time) / (last_time - previous.time);
    if morph > MAX_MORPH {
        morph = MAX_MORPH;
    }
    let morph_inv = 1.0 - morph;
    Some((
        last.position_horizontal * morph + previous.position_horizontal * morph_inv,
        last.position_vertical * morph + previous.position_vertical * morph_inv,
    ))
}

fn color(red: u8, green: u8, blue: u8, alpha: u8) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color_rgba8(red, green, blue, alpha);
    paint.anti_alias = true;
    paint
}

fn rectangle(left: f64, top: f64, width: f64, height: f64) -> Option<Rect> {
    Rect::from_xywh(
        left.to_f32()?,
        top.to_f32()?,
        width.to_f32()?,
        height.to_f32()?,
    )
}

fn textured(texture: &Pixmap, transform: Transform) -> Paint<'_> {
    let mut shader = Pattern::new(
        texture.as_ref(),
        SpreadMode::Repeat,
        FilterQuality::Nearest,
        1.0,
        Transform::identity(),
    );
    shader.transform(transform);
    Paint {
        shader,
        ..Paint::default()
    }
}

/// Owner kinds of an atom, by the owner index ranges of the original.
fn atom_paint(state: &State, owner: f64) -> Paint<'static> {
    let is_in = |base: f64| owner >= base && owner < base + state.owner_range;
    if is_in(state.owner_base_players) {
        return color(255, 214, 150, 255);
    }
    if is_in(state.owner_base_barrels) {
        return color(230, 80, 60, 255);
    }
    if is_in(state.owner_base_vehicles) {
        return color(120, 200, 255, 255);
    }
    if is_in(state.owner_base_guns) {
        return color(200, 200, 200, 255);
    }
    color(255, 255, 0, 255)
}

/// Draw the walls, doors and water.
fn draw_level(frame: &mut Pixmap, assets: &Assets, game: &Game, view: &View) -> Option<()> {
    let (state, world) = (&game.state, &game.world);
    let transform = camera(state, view)?;
    let walls = textured(&assets.panel, transform);
    let boxes = &state.spatial;
    for (index, left) in boxes.boxx.iter().enumerate() {
        let top = boxes.boxy.get(index)?;
        let width = boxes.boxw.get(index)?;
        let height = boxes.boxh.get(index)?;
        if let Some(area) = rectangle(*left, *top, *width, *height) {
            frame.fill_rect(area, &walls, transform, None);
        }
    }
    let doors = textured(&assets.slider, transform);
    for door in &state.doors {
        if let Some(area) = rectangle(
            door.position_horizontal,
            door.position_vertical,
            door.width,
            door.height,
        ) {
            frame.fill_rect(area, &doors, transform, None);
        }
    }
    let water = color(40, 110, 220, 110);
    let shapes = &world.water;
    for (index, left) in shapes.wax.iter().enumerate() {
        let top = shapes.way.get(index)?;
        let width = shapes.waw.get(index)?;
        let height = shapes.wah.get(index)?;
        if let Some(area) = rectangle(*left, *top, *width, *height) {
            frame.fill_rect(area, &water, transform, None);
        }
    }
    Some(())
}

/// Draw each live constraint as a line and each live atom as a circle,
/// colored by its owner, then each gun in use along its rotation.
fn draw_bodies(frame: &mut Pixmap, game: &Game, view: &View) -> Option<()> {
    let (state, world) = (&game.state, &game.world);
    let transform = camera(state, view)?;
    let stroke = Stroke {
        width: LINE_WIDTH / state.game_scale.to_f32()?,
        ..Stroke::default()
    };
    let atoms = &world.atoms;
    let chains = &world.chains;
    for (index, live) in chains.chio.iter().enumerate() {
        if !live.is_truthy() {
            continue;
        }
        let (Some(first), Some(second)) = (chains.ch_p.get(index), chains.ch_c.get(index)) else {
            continue;
        };
        let (Some(start), Some(end)) = (
            point(state, world, *first, view.time),
            point(state, world, *second, view.time),
        ) else {
            continue;
        };
        let owner = pb2_game::atom::element(&atoms.aof, *first).unwrap_or_default();
        let mut path = PathBuilder::new();
        path.move_to(start.0, start.1);
        path.line_to(end.0, end.1);
        if let Some(line) = path.finish() {
            frame.stroke_path(&line, &atom_paint(state, owner), &stroke, transform, None);
        }
    }
    for (index, owner) in atoms.aof.iter().enumerate() {
        let disposed = atoms
            .aio
            .get(index)
            .is_none_or(|alive| alive.strictly_equals_number(-1.0));
        let radius = atoms.arad.get(index).and_then(ToPrimitive::to_f32);
        let center = atom_at(state, world, index, view.time)
            .and_then(|(horizontal, vertical)| Some((horizontal.to_f32()?, vertical.to_f32()?)));
        let (false, Some(radius), Some(center)) = (disposed, radius, center) else {
            continue;
        };
        if let Some(circle) = PathBuilder::from_circle(center.0, center.1, radius.max(1.0)) {
            frame.stroke_path(
                &circle,
                &atom_paint(state, *owner),
                &stroke,
                transform,
                None,
            );
        }
    }
    let gun_paint = color(180, 255, 180, 255);
    for gun in world.guns.iter().filter(|gun| gun.io && gun.clip.visible) {
        let (Some(horizontal), Some(vertical), Some(rotation)) = (
            gun.position_horizontal.to_f32(),
            gun.position_vertical.to_f32(),
            gun.rotation
                .to_number(&state.level_variables.arrays)
                .to_f32(),
        ) else {
            continue;
        };
        let angle = rotation * core::f32::consts::PI / HALF_TURN;
        let mut path = PathBuilder::new();
        path.move_to(horizontal, vertical);
        path.line_to(
            horizontal + angle.cos() * GUN_LENGTH,
            vertical + angle.sin() * GUN_LENGTH,
        );
        if let Some(line) = path.finish() {
            frame.stroke_path(&line, &gun_paint, &stroke, transform, None);
        }
    }
    Some(())
}

/// An atom's position drawn at `time`, in `f32`.
fn point(state: &State, world: &World, atom: f64, time: f64) -> Option<(f32, f32)> {
    let (horizontal, vertical) = atom_at(state, world, pb2_game::atom::slot(atom)?, time)?;
    Some((horizontal.to_f32()?, vertical.to_f32()?))
}

/// Draw the cursor at the stage's `mouseX` and `mouseY`.
fn draw_cursor(frame: &mut Pixmap, view: &View) -> Option<()> {
    let horizontal = view.cursor.0.to_f32()?;
    let vertical = view.cursor.1.to_f32()?;
    let mut path = PathBuilder::new();
    path.move_to(horizontal - CURSOR_SIZE, vertical);
    path.line_to(horizontal + CURSOR_SIZE, vertical);
    path.move_to(horizontal, vertical - CURSOR_SIZE);
    path.line_to(horizontal, vertical + CURSOR_SIZE);
    let line = path.finish()?;
    let stroke = Stroke {
        width: LINE_WIDTH,
        ..Stroke::default()
    };
    frame.stroke_path(&line, &color(255, 255, 255, 255), &stroke, view.stage, None);
    Some(())
}

/// Draw the whole frame. A value `tiny-skia` cannot take, such as a NaN
/// zoom, leaves that part out.
pub(crate) fn draw(frame: &mut Pixmap, assets: &mut Assets, game: &Game, view: &View) {
    frame.fill(Color::BLACK);
    assets
        .stage
        .draw(frame, view.stage, (game.level.sky_frame, &view.sky));
    let _ = draw_level(frame, assets, game, view);
    let _ = draw_bodies(frame, game, view);
    let _ = draw_cursor(frame, view);
}
