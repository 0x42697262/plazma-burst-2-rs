//! Draw the game's state: walls with the panel texture, doors with the
//! slider texture, water, every atom and constraint, guns and the
//! cursor, placed by the `game` clip's position and zoom the camera code
//! writes (`game.x`, `game.y`, `game.scaleX`).
use crate::desktop::game::start::Game;
use crate::desktop::media::Assets;
use num_traits::ToPrimitive;
use pb2_game::atom::World;
use pb2_game::contact::State;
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

/// The `game` clip's transform: world units to stage pixels.
fn camera(state: &State) -> Option<Transform> {
    let scale = state.game_scale.to_f32()?;
    Some(Transform::from_row(
        scale,
        0.0,
        0.0,
        scale,
        state.game_horizontal.to_f32()?,
        state.game_vertical.to_f32()?,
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
fn draw_level(frame: &mut Pixmap, assets: &Assets, state: &State, world: &World) -> Option<()> {
    let transform = camera(state)?;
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
fn draw_bodies(frame: &mut Pixmap, state: &State, world: &World) -> Option<()> {
    let transform = camera(state)?;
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
        let (Some(start), Some(end)) = (point(world, *first), point(world, *second)) else {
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
        let center = atoms
            .ax
            .get(index)
            .zip(atoms.ay.get(index))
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
            gun.rotation.to_f32(),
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

/// An atom's position in `f32`.
fn point(world: &World, atom: f64) -> Option<(f32, f32)> {
    Some((
        pb2_game::atom::element(&world.atoms.ax, atom)?.to_f32()?,
        pb2_game::atom::element(&world.atoms.ay, atom)?.to_f32()?,
    ))
}

/// Draw the cursor at the stage's `mouseX` and `mouseY`.
fn draw_cursor(frame: &mut Pixmap, state: &State) -> Option<()> {
    let horizontal = state.mouse_x.to_f32()?;
    let vertical = state.mouse_y.to_f32()?;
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
    frame.stroke_path(
        &line,
        &color(255, 255, 255, 255),
        &stroke,
        Transform::identity(),
        None,
    );
    Some(())
}

/// Draw the whole frame. A value `tiny-skia` cannot take, such as a NaN
/// zoom, leaves that part out.
pub(crate) fn draw(frame: &mut Pixmap, assets: &Assets, game: &Game) {
    frame.fill(Color::BLACK);
    let _ = draw_level(frame, assets, &game.state, &game.world);
    let _ = draw_bodies(frame, &game.state, &game.world);
    let _ = draw_cursor(frame, &game.state);
}
