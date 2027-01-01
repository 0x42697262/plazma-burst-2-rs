//! The stage's layers `graphics_3d` and `graphics_3d_front` with what the
//! loader adds to them for the walls and snow: each a clip at the `game`
//! clip's position and zoom (the frame handler places the three layers
//! alike).
//!
//! `graphics_3d` holds, in order, any falling snow flakes behind the
//! characters (each added at index 0, so in reverse order), the far
//! backgrounds' sprites, the shared background sprite and the attached
//! backgrounds' sprites ([`crate::desktop::game::display::backgrounds`]),
//! the textures `texture_front0` over the visible doors (`surf_lnk`, at
//! their doors' places) and over the boxes, the box edge sprite whose
//! bitmap fills are precached ([`crate::desktop::game::display::precache`]),
//! and the box-top snow drift sprites. Door clips themselves are always
//! hidden (`visible = false`), and pushers have no display clip.
//! `graphics_3d_front` holds `shadowbmp`, the light map
//! ([`crate::desktop::game::display::lights`]), the shown water clips,
//! the far front backgrounds' sprites, the decorations of depth 2 and
//! the sprites their frame logic added while the level loaded
//! ([`crate::desktop::game::display::decors`]), the shared and attached
//! front backgrounds' sprites, the textures around the map, any falling
//! snow flakes in front of the characters, then the runtime sprites,
//! flares, projectiles and effects added since. The `game` layer between
//! them holds the decorations, switches, barrels, vehicles, characters,
//! guns, effects and projectiles in the order the page added them. A
//! `texture_front0` clip draws a black square of 100 units, scaled to
//! its box.
use crate::desktop::game::display::backgrounds::LayerBackgrounds;
use crate::desktop::game::display::decors::DecorClips;
use crate::desktop::game::display::sheet::Part;
use crate::desktop::game::display::{Clip, DrawImage, Operation, RectangleFill};
use pb2_game::flakes::Flake;
use pb2_game::map_load::level::TextureClip;
use pb2_game::page::Game;

/// The side of the square a `texture_front0` clip draws.
const TEXTURE_SIDE: f64 = 100.0;

/// The color of a `texture_front0` clip, `#000000`.
const TEXTURE_COLOR: [u8; 4] = [0, 0, 0, 255];

/// Sprite sheet part name of a falling snow flake.
pub(crate) const FLAKE_PART: &str = "flake";

/// The color of a box-top snow drift, `#FEFEFF`.
pub(crate) const SNOW_COLOR: [u8; 3] = [0xFE, 0xFE, 0xFF];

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

/// The layers drawn at the `game` clip's place.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Layers {
    /// `graphics_3d`.
    pub(crate) back: Clip,
    /// `game`.
    pub(crate) game: Clip,
    /// `graphics_3d_front`.
    pub(crate) front: Clip,
}

/// Build a falling snow `flake` clip with its `origin` child.
fn flake_clip(flake: &Flake, graphics: Option<Vec<Operation>>) -> Clip {
    let origin = Clip {
        horizontal: flake.origin_horizontal,
        vertical: flake.origin_vertical,
        rotation: flake.origin_rotation,
        graphics,
        ..Clip::default()
    };
    Clip {
        horizontal: flake.position_horizontal,
        vertical: flake.position_vertical,
        rotation: flake.rotation,
        scale_x: flake.scale_x,
        scale_y: flake.scale_y,
        alpha: flake.alpha,
        visible: flake.visible,
        children: vec![origin],
        ..Clip::default()
    }
}

/// Build the snow-drift container clip (`snow_front`) at the top of
/// `graphics_3d` from precached drift canvases.
fn snow_drifts_clip(drifts: &[DrawImage]) -> Clip {
    let children = drifts
        .iter()
        .map(|image| Clip {
            graphics: Some(vec![Operation::Image(*image)]),
            ..Clip::default()
        })
        .collect();
    Clip {
        children,
        ..Clip::default()
    }
}

/// `graphics_3d`, `game` and `graphics_3d_front` of `game` with the
/// `game` clip at `camera`; `edges` is the box edge sprite's precached
/// canvas as the clip draws it, `None` where it draws nothing;
/// `backgrounds` the background clips of each; `light_map` is
/// `shadowbmp`, the first child of `graphics_3d_front`, once it is on
/// screen; `decors` the decorations' clips; `snow` the precached drift
/// sprites and flake sprite part.
pub(crate) fn layers(
    game: &Game,
    (camera, moment): ((f64, f64), f64),
    (edges, decors, surface_links): (
        Option<DrawImage>,
        DecorClips,
        &crate::desktop::game::display::decors::water::SurfaceLinkSamples,
    ),
    (backgrounds, light_map): ((LayerBackgrounds, LayerBackgrounds), Option<Clip>),
    (snow_drifts, flake_part): (&[DrawImage], Option<&Part>),
) -> Layers {
    let level = &game.level;
    let state = &game.state;
    let is_interpolated = state.unlimited_screen_refresh_rate && state.system_non_stop;
    let flake_graphics = flake_part.and_then(|part| part.frame_graphics(1.0, 1.0));
    let (back_backgrounds, front_backgrounds) = backgrounds;
    let mut back: Vec<Clip> = state
        .flakes
        .flakes
        .iter()
        .rev()
        .filter(|flake| !flake.front)
        .map(|flake| flake_clip(flake, flake_graphics.clone()))
        .collect();
    back.extend(background_children(back_backgrounds));
    for (index, texture) in level.surf_lnk.iter().enumerate() {
        let door = state
            .surf_lnk_to
            .get(index)
            .and_then(|door| pb2_game::atom::slot(*door))
            .and_then(|door| state.doors.get(door))
            .map(|door| (door.position_horizontal, door.position_vertical));
        let (horizontal, vertical) =
            surface_links.door_position(index, texture, door, (moment, is_interpolated));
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
    if !snow_drifts.is_empty() {
        back.push(snow_drifts_clip(snow_drifts));
    }
    let (front_loaded, front_added) = decors.front;
    let mut front: Vec<Clip> = light_map.into_iter().collect();
    front.extend(decors.waters);
    front.extend(front_backgrounds.far);
    front.extend(front_loaded);
    front.push(front_backgrounds.shared);
    front.extend(front_backgrounds.attached);
    front.extend(level.front_textures.iter().map(|texture| {
        texture_clip(
            texture,
            texture.position_horizontal,
            texture.position_vertical,
        )
    }));
    front.extend(
        state
            .flakes
            .flakes
            .iter()
            .filter(|flake| flake.front)
            .map(|flake| flake_clip(flake, flake_graphics.clone())),
    );
    front.extend(front_added);
    let scale = state.game_scale;
    Layers {
        back: layer(camera, scale, back),
        game: layer(camera, scale, decors.game_layer),
        front: layer(camera, scale, front),
    }
}
