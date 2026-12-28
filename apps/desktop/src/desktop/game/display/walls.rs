//! The stage's layers `graphics_3d` and `graphics_3d_front` with what the
//! loader adds to them for the walls: each a clip at the `game` clip's
//! position and zoom (the frame handler places the three layers alike).
//!
//! `graphics_3d` holds, in order, the far backgrounds' sprites, the
//! shared background sprite and the attached backgrounds' sprites
//! ([`crate::desktop::game::display::backgrounds`]), the textures
//! `texture_front0` over the visible doors (`surf_lnk`, at their doors'
//! places) and over the boxes, then the box edge sprite, whose bitmap
//! fills are precached ([`crate::desktop::game::display::precache`]).
//! `graphics_3d_front` holds `shadowbmp`, the light map
//! ([`crate::desktop::game::display::lights`]), then the front
//! backgrounds' sprites in the same order, then the textures around the
//! map. A `texture_front0` clip draws
//! a black square of 100 units, scaled to its box.
//!
//! # Incomplete
//! The door clips (hidden), the snow sprite and the lamps' decorations of `graphics_3d`,
//! and the lens flares and front decorations of `graphics_3d_front` are
//! not drawn.
use crate::desktop::game::display::backgrounds::LayerBackgrounds;
use crate::desktop::game::display::{Clip, DrawImage, Operation, RectangleFill};
use pb2_game::map_load::level::TextureClip;
use pb2_game::page::Game;

/// The side of the square a `texture_front0` clip draws.
const TEXTURE_SIDE: f64 = 100.0;

/// The color of a `texture_front0` clip, `#000000`.
const TEXTURE_COLOR: [u8; 4] = [0, 0, 0, 255];

/// A `texture_front0` clip at `texture`'s place and scale.
fn texture_clip(texture: &TextureClip, horizontal: f64, vertical: f64) -> Clip {
    Clip {
        horizontal,
        vertical,
        scale_x: texture.scale_x,
        scale_y: texture.scale_y,
        graphics: Some(vec![Operation::Fill(RectangleFill {
            rectangle: (0.0, 0.0, TEXTURE_SIDE, TEXTURE_SIDE),
            color: TEXTURE_COLOR,
        })]),
        ..Clip::default()
    }
}

/// A layer at the `game` clip's position `camera` and zoom `scale`.
fn layer(camera: (f64, f64), scale: f64, children: Vec<Clip>) -> Clip {
    Clip {
        horizontal: camera.0,
        vertical: camera.1,
        scale_x: scale,
        scale_y: scale,
        children,
        ..Clip::default()
    }
}

/// A layer's background clips in their order.
fn background_children(backgrounds: LayerBackgrounds) -> Vec<Clip> {
    let mut children = backgrounds.far;
    children.push(backgrounds.shared);
    children.extend(backgrounds.attached);
    children
}

/// `graphics_3d` and `graphics_3d_front` of `game` with the `game` clip
/// at `camera`; `edges` is the box edge sprite's precached canvas as the
/// clip draws it, `None` where it draws nothing; `backgrounds` the
/// background clips of each; `light_map` is `shadowbmp`, the first child
/// of `graphics_3d_front`, once it is on screen.
pub(crate) fn layers(
    game: &Game,
    camera: (f64, f64),
    edges: Option<DrawImage>,
    (backgrounds, light_map): ((LayerBackgrounds, LayerBackgrounds), Option<Clip>),
) -> (Clip, Clip) {
    let level = &game.level;
    let state = &game.state;
    let (back_backgrounds, front_backgrounds) = backgrounds;
    let mut back = background_children(back_backgrounds);
    for (index, texture) in level.surf_lnk.iter().enumerate() {
        let door = state
            .surf_lnk_to
            .get(index)
            .and_then(|door| pb2_game::atom::slot(*door))
            .and_then(|door| state.doors.get(door));
        let (horizontal, vertical) = door.map_or(
            (texture.position_horizontal, texture.position_vertical),
            |door| (door.position_horizontal, door.position_vertical),
        );
        back.push(texture_clip(texture, horizontal, vertical));
    }
    for texture in &level.box_textures {
        back.push(texture_clip(
            texture,
            texture.position_horizontal,
            texture.position_vertical,
        ));
    }
    back.push(Clip {
        graphics: edges.map(|image| vec![Operation::Image(image)]),
        ..Clip::default()
    });
    let mut front: Vec<Clip> = light_map.into_iter().collect();
    front.extend(background_children(front_backgrounds));
    front.extend(level.front_textures.iter().map(|texture| {
        texture_clip(
            texture,
            texture.position_horizontal,
            texture.position_vertical,
        )
    }));
    let scale = state.game_scale;
    (layer(camera, scale, back), layer(camera, scale, front))
}
