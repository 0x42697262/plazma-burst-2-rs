//! The blocks of `LoadMap` that bind the attachments to their doors,
//! show the water clips and add the texture clips over doors, boxes and
//! the map's edges.
#![expect(
    clippy::float_cmp,
    reason = "The original compares the attachment kinds as written"
)]
use crate::atom::{World, slot};
use crate::contact::State;
use crate::map_load::LoadError;
use crate::map_load::events::MapEvent;
use crate::map_load::info::MapColors;
use crate::map_load::level::{AttachmentChild, ClipRef, Level, TextureClip, WaterClipLook};
use crate::map_load::prologue::check_deadline;
use crate::map_load::stop_address;
use crate::map_load::uid::decode_uid;
use crate::projectile::put;
use crate::region::UseTarget;
use crate::script_text::{starts_with_unit, utf16_length};
use crate::site::Site;
use alloc::vec::Vec;

/// `type` of a water attachment and of a pusher attachment.
const KINDS: (f64, f64) = (5.0, 3.0);

/// `type` of a background attachment, whose sprite is added to the
/// screen.
const BACKGROUND_KIND: f64 = 1.0;

/// The divisor of a size in a clip's scale.
const SCALE_DIVISOR: f64 = 100.0;

/// The frames of a water clip: acid, water, recolored.
const WATER_FRAMES: (f64, f64, f64) = (1.0, 2.0, 3.0);

/// The length of a color text, `#` and six digits.
const COLOR_LENGTH: usize = 7;

/// How far each water is widened after it is shown: its left edge moves
/// left, its width and height grow.
const WATER_GROWTH: (f64, f64, f64) = (10.0, 20.0, 10.0);

/// The size of the textures around the map's edges, and twice it.
const EDGE: (f64, f64) = (1000.0, 2000.0);

/// Each attachment's parent becomes the door its uid names, and its
/// child's offset from the door is kept: a water's by its index, a
/// pusher's edges, any other clip's position. A background's sprite is
/// added to the screen.
///
/// # Errors
/// [`LoadError::Thrown`] where the deadline passed or the door does not
/// exist (the original reads its position); as [`decode_uid`].
pub(crate) fn bind_attachments(
    state: &State,
    world: &World,
    level: &mut Level,
    (deadline, date_now): (f64, &mut dyn FnMut() -> f64),
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    let mut index = 0;
    while index < level.attachments.len() {
        check_deadline(state, deadline, date_now, events)?;
        let attachment = level
            .attachments
            .get(index)
            .ok_or(LoadError::Thrown(Site::BindAttachments1))?;
        let target = decode_uid(level, &attachment.parent, Site::BindAttachments1)?;
        let door = match target {
            UseTarget::Index(number) => slot(number).filter(|at| *at < level.doors.len()),
            UseTarget::Name(_) => None,
        };
        let parent = door.map_or(ClipRef::Undefined, ClipRef::Door);
        let kind = attachment.kind;
        let child = attachment.child.clone();
        let id = attachment.id;
        let resolved = &mut level
            .attachments
            .get_mut(index)
            .ok_or(LoadError::Thrown(Site::BindAttachments1))?
            .resolved;
        resolved.parent = Some(parent);
        let (water_kind, pusher_kind) = KINDS;
        let line = match kind {
            value if value == water_kind => Site::BindAttachments2,
            value if value == pusher_kind => Site::BindAttachments3,
            _ => Site::BindAttachments4,
        };
        let door_at = door.ok_or(LoadError::Thrown(line))?;
        let moved = state.doors.get(door_at).ok_or(LoadError::Thrown(line))?;
        let (door_horizontal, door_vertical) = (moved.position_horizontal, moved.position_vertical);
        let read = |list: &Vec<f64>, at: Option<f64>| {
            at.and_then(slot)
                .and_then(|position| list.get(position))
                .copied()
                .unwrap_or(crate::script_value::UNDEFINED_NUMBER)
        };
        if kind == water_kind {
            resolved.dx = Some(read(&world.water.wax, id) - door_horizontal);
            resolved.dy = Some(read(&world.water.way, id) - door_vertical);
        } else if kind == pusher_kind {
            let pusher = match child {
                AttachmentChild::Pusher(number) => Some(number),
                AttachmentChild::Clip(_) => None,
            };
            let pushers = &world.pushers;
            resolved.dx = Some(read(&pushers.pushx, pusher) - door_horizontal);
            resolved.dy = Some(read(&pushers.pushy, pusher) - door_vertical);
            resolved.width_offset = Some(read(&pushers.pushw, pusher) - door_horizontal);
            resolved.height_offset = Some(read(&pushers.pushh, pusher) - door_vertical);
        } else {
            let (horizontal, vertical) = child_position(state, world, level, &child)?;
            let resolved = &mut level
                .attachments
                .get_mut(index)
                .ok_or(LoadError::Thrown(Site::BindAttachments4))?
                .resolved;
            resolved.dx = Some(horizontal - door_horizontal);
            resolved.dy = Some(vertical - door_vertical);
        }
        if kind == BACKGROUND_KIND {
            events.push(MapEvent::AttachmentSpriteAdded(index));
        }
        index += 1;
    }
    Ok(())
}

/// The position of an attachment's child clip; a pusher index or a
/// value with no position throws, as reading `x` of it does.
fn child_position(
    state: &State,
    world: &World,
    level: &Level,
    child: &AttachmentChild,
) -> Result<(f64, f64), LoadError> {
    let missing = LoadError::Thrown(Site::BindAttachments4);
    let AttachmentChild::Clip(clip) = child else {
        return Ok((f64::NAN, f64::NAN));
    };
    match *clip {
        ClipRef::Door(at) => state
            .doors
            .get(at)
            .map(|door| (door.position_horizontal, door.position_vertical))
            .ok_or(missing),
        ClipRef::BackgroundSprite(_) => Ok((0.0, 0.0)),
        ClipRef::Region(at) => world
            .regions
            .get(at)
            .map(|region| (region.position_horizontal, region.position_vertical))
            .ok_or(missing),
        ClipRef::Switch(at) => level
            .regions
            .get(at)
            .and_then(|record| record.switch.as_ref())
            .map(|switch| (switch.position_horizontal, switch.position_vertical))
            .ok_or(missing),
        ClipRef::WaterClip(at) => Ok(level.water_clips.get(at).map_or((0.0, 0.0), |clip| {
            (clip.position_horizontal, clip.position_vertical)
        })),
        ClipRef::Decor(at) => level
            .decors
            .get(at)
            .map(|decor| (decor.position_horizontal, decor.position_vertical))
            .ok_or(missing),
        ClipRef::Character(at) => world
            .mens
            .get(at)
            .map(|player| (player.position_horizontal, player.position_vertical))
            .ok_or(missing),
        ClipRef::Barrel(at) => world
            .barrels
            .get(at)
            .map(|barrel| (barrel.position_horizontal, barrel.position_vertical))
            .ok_or(missing),
        ClipRef::Vehicle(at) => world
            .vehicles
            .get(at)
            .map(|vehicle| (vehicle.position_horizontal, vehicle.position_vertical))
            .ok_or(missing),
        ClipRef::Gun(at) => world
            .guns
            .get(at)
            .map(|gun| (gun.position_horizontal, gun.position_vertical))
            .ok_or(missing),
        ClipRef::FormerGun => state
            .former_gun
            .as_deref()
            .map(|gun| (gun.position_horizontal, gun.position_vertical))
            .ok_or(missing),
        ClipRef::UnlistedGun => Err(LoadError::Unrepresentable(Site::BindAttachments4)),
        ClipRef::Flare(at) => world
            .flares
            .flare
            .get(at)
            .map(|flare| (flare.position_horizontal, flare.position_vertical))
            .ok_or(missing),
        ClipRef::Undefined | ClipRef::Null => Err(missing),
    }
}

/// Each water with friction shows its clip at its place and size, in
/// the acid or water frame, recolored by the map's color text; then
/// every water is widened by [`WATER_GROWTH`].
///
/// # Errors
/// [`LoadError::Thrown`] where the deadline passed or a shown water has
/// no clip; [`LoadError::Unrepresentable`] where a water index is not
/// an index.
pub(crate) fn show_water(
    state: &State,
    world: &mut World,
    level: &mut Level,
    colors: &MapColors,
    (deadline, date_now): (f64, &mut dyn FnMut() -> f64),
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    let mut index = 0.0;
    while index < state.watertotal {
        check_deadline(state, deadline, date_now, events)?;
        let at = slot(index).ok_or(LoadError::Unrepresentable(Site::ShowWater1))?;
        let water = &mut world.water;
        let has_friction = water
            .wa_friction
            .get(at)
            .is_some_and(|value| value.is_truthy());
        if has_friction {
            if at >= level.water_clips.len() {
                return Err(LoadError::Thrown(Site::ShowWater2));
            }
            let read = |list: &Vec<f64>| {
                list.get(at)
                    .copied()
                    .unwrap_or(crate::script_value::UNDEFINED_NUMBER)
            };
            let (acid, plain, recolored) = WATER_FRAMES;
            let is_acid = read(&water.wadamage) > 0.0;
            let color = if is_acid {
                &colors.acid
            } else {
                &colors.water
            };
            let frame = if is_acid {
                acid
            } else {
                plain
            };
            let place = (read(&water.wax), read(&water.way));
            let mut look = WaterClipLook {
                scale_x: read(&water.waw) / SCALE_DIVISOR,
                scale_y: read(&water.wah) / SCALE_DIVISOR,
                frame,
                color: None,
            };
            if !color.is_empty() {
                look.frame = recolored;
                if utf16_length(color) == COLOR_LENGTH && starts_with_unit(color, '#') {
                    look.color = Some(color.clone());
                }
            }
            events.push(MapEvent::WaterShown(index));
            let clip = level
                .water_clips
                .get_mut(at)
                .ok_or(LoadError::Unrepresentable(Site::ShowWater2))?;
            clip.position_horizontal = place.0;
            clip.position_vertical = place.1;
            clip.look = Some(look);
        }
        let (left, width, height) = WATER_GROWTH;
        let water = &mut world.water;
        grow(&mut water.wax, at, -left)?;
        grow(&mut water.waw, at, width)?;
        grow(&mut water.wah, at, height)?;
        index += 1.0;
    }
    Ok(())
}

/// `list[at] += amount`; a missing element is `undefined`, which the sum
/// makes NaN.
fn grow(list: &mut Vec<f64>, at: usize, amount: f64) -> Result<(), LoadError> {
    let value = list
        .get(at)
        .copied()
        .unwrap_or(crate::script_value::UNDEFINED_NUMBER)
        + amount;
    put(list, at, f64::NAN, value).ok_or(LoadError::Unrepresentable(Site::Grow))
}

/// Without an open top, textures cover the map's top, bottom (always)
/// and sides; one covers each visible door and is linked to it, and one
/// each box. Each clip is a [`MapEvent::TextureMade`]; the global `temp`
/// that holds it is a screen object. The display list keeps them:
/// [`Level::front_textures`], [`Level::surf_lnk`] and
/// [`Level::box_textures`].
///
/// # Errors
/// [`LoadError::Thrown`] where the deadline passed or a door does not
/// exist; [`LoadError::Unrepresentable`] where an index is not one.
pub(crate) fn add_textures(
    state: &mut State,
    level: &mut Level,
    (deadline, date_now): (f64, &mut dyn FnMut() -> f64),
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    stop_address::set(&mut level.stop_address, 9.0);
    stop_address::note("L-map 9");
    let (edge, twice) = EDGE;
    let (left, right, top, bottom) = (state.g_minx, state.g_maxx, state.g_miny, state.g_maxy);
    let texture = |horizontal: f64, scale_x: f64, scale_y: f64, vertical: f64| TextureClip {
        position_horizontal: horizontal,
        position_vertical: vertical,
        scale_x,
        scale_y,
    };
    level.front_textures = Vec::new();
    level.box_textures = Vec::new();
    if !state.open_top {
        let clip = texture(
            left,
            (right - left) / SCALE_DIVISOR,
            edge / SCALE_DIVISOR,
            top - edge,
        );
        level.front_textures.push(clip.clone());
        events.push(MapEvent::TextureMade(clip));
    }
    let clip = texture(
        left - edge,
        (right - left + twice) / SCALE_DIVISOR,
        edge / SCALE_DIVISOR,
        bottom,
    );
    level.front_textures.push(clip.clone());
    events.push(MapEvent::TextureMade(clip));
    if !state.open_top {
        let side_scale = (twice + bottom - top) / SCALE_DIVISOR;
        let clip = texture(left - edge, edge / SCALE_DIVISOR, side_scale, top - edge);
        level.front_textures.push(clip.clone());
        events.push(MapEvent::TextureMade(clip));
        let clip = texture(right, edge / SCALE_DIVISOR, side_scale, top - edge);
        level.front_textures.push(clip.clone());
        events.push(MapEvent::TextureMade(clip));
    }
    let mut index = 0.0;
    while index < state.doorstotal {
        let at = slot(index).ok_or(LoadError::Unrepresentable(Site::AddTextures1))?;
        let door = level
            .doors
            .get(at)
            .ok_or(LoadError::Thrown(Site::AddTextures1))?;
        if door.vis {
            check_deadline(state, deadline, date_now, events)?;
            let moved = state
                .doors
                .get(at)
                .ok_or(LoadError::Thrown(Site::AddTextures2))?;
            let clip = texture(
                moved.position_horizontal,
                door.scale_x,
                door.scale_y,
                moved.position_vertical,
            );
            events.push(MapEvent::TextureMade(clip.clone()));
            link_surface(state, level, clip, index)?;
        }
        index += 1.0;
    }
    let mut index = 0.0;
    while index < state.boxestotal {
        check_deadline(state, deadline, date_now, events)?;
        let spatial = &state.spatial;
        let read = |list: &Vec<f64>| {
            slot(index)
                .and_then(|at| list.get(at))
                .copied()
                .unwrap_or(crate::script_value::UNDEFINED_NUMBER)
        };
        let clip = texture(
            read(&spatial.boxx),
            read(&spatial.boxw) / SCALE_DIVISOR,
            read(&spatial.boxh) / SCALE_DIVISOR,
            read(&spatial.boxy),
        );
        level.box_textures.push(clip.clone());
        events.push(MapEvent::TextureMade(clip));
        index += 1.0;
    }
    Ok(())
}

/// `link_surface(clip, door)`: the clip and its door are appended to
/// `surf_lnk` and `surf_lnk_to` at `i7`.
fn link_surface(
    state: &mut State,
    level: &mut Level,
    clip: TextureClip,
    door: f64,
) -> Result<(), LoadError> {
    let count = u32::try_from(level.surf_lnk.len())
        .map_err(|_| LoadError::Unrepresentable(Site::LinkSurface))?;
    state.i7 = f64::from(count);
    level.surf_lnk.push(clip);
    state.surf_lnk_to.push(door);
    Ok(())
}
