//! The attachments routine `move_attachments`, which `door_logic` calls
//! for each moving door: everything attached to the door follows it.
//!
//! The routine reads `attachments` as the loader leaves it after
//! resolving it, described by [`ResolvedAttachment`], which
//! [`ResolvedAttachment::from_attachment`] reads from each element of
//! [`Level::attachments`]. The map loader provides, for each element of
//! `attachments` in order:
//! - [`ResolvedAttachment::parent`]: the door index
//!   `decode_uid(parent)` names; the loader throws where it names
//!   no door, at 12972, 12978 or 12985;
//! - [`ResolvedAttachment::kind`]: the property `type` as pushed;
//! - [`ResolvedAttachment::child`]: what `child` is, by the line that
//!   pushed it, with the pusher's `right_offset` and `bottom_offset`
//!   and the water's `id`;
//! - [`ResolvedAttachment::dx`] and [`ResolvedAttachment::dy`]: the
//!   offsets of 12972–12973 (water), 12978–12979 (pusher) or 12985–12986
//!   (any other child), from the parent's `x` and `y` at that time;
//! - the attachment object's own `x`, `y`, `w`, `h`, `tox` and `toy`,
//!   which no script writes: `undefined`.
pub(crate) mod children;

use crate::atom::{World, slot};
use crate::atom_life::{SleepTimer, wake_up_atom};
use crate::barrel::number_at;
use crate::bullet_logic::attachments::children::{follow, move_pusher, move_water};
use crate::contact::{Events, State};
use crate::map_load::level::{Attachment, AttachmentChild, ClipRef, Level};
use crate::physics::math_abs;
use crate::script_value::{ScriptValue, read};

/// Margin around an attached door's path within which it wakes atoms.
const WAKE_MARGIN: f64 = 10.0;

/// `type` of an attached door.
const DOOR_TYPE: f64 = 0.0;

/// `type` of a background sprite, of a clip, and of a region.
const FOLLOWING_TYPES: (f64, f64, f64) = (1.0, 2.0, 4.0);

/// `type` of a pusher.
const PUSHER_TYPE: f64 = 3.0;

/// `type` of a water.
const WATER_TYPE: f64 = 5.0;

/// The object an attachment moves, its `child`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum AttachedChild {
    /// `doors[index]`, pushed with `type` 0; both copies of it,
    /// [`State::doors`] and [`Level::doors`].
    Door(usize),
    /// A background's sprite, pushed with `type` 1; display only.
    BackgroundSprite,
    /// The switch clip `mc` of `regions[index]`, pushed with `type`
    /// 2; [`Level::regions`] keeps its position.
    Switch(usize),
    /// A decoration `decors[index]`, pushed with `type` 2; display
    /// only.
    Decoration(usize),
    /// Pusher `index`, pushed with `type` 3, with `right_offset`
    /// (`pushw[index]` minus the parent's `x`) and `bottom_offset`
    /// (`pushh[index]` minus the parent's `y`), set at 12980–12981.
    Pusher {
        /// The pusher index, `child`.
        index: f64,
        /// `right_offset`.
        right_offset: f64,
        /// `bottom_offset`.
        bottom_offset: f64,
    },
    /// `regions[index]`, pushed with `type` 4: a plain object, without
    /// the clip methods of interpolation.
    Region(usize),
    /// The water clip of water `id`, pushed with `type` 5 and that
    /// `id`; the clip is display only, the water's numbers are
    /// [`crate::integration::Water`].
    Water {
        /// `id`, the water index.
        id: f64,
        /// The clip's index in [`Level::water_clips`].
        clip: usize,
    },
}

/// One element of `attachments` after the loader resolved it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ResolvedAttachment {
    /// `parent`: the index of the door it follows.
    pub(crate) parent: usize,
    /// The property `type`: 0 door, 1 background, 2 clip, 3 pusher,
    /// 4 region, 5 water.
    pub(crate) kind: f64,
    /// `child`.
    pub(crate) child: AttachedChild,
    /// `dx`: the child's horizontal offset from the parent.
    pub(crate) dx: f64,
    /// `dy`: the child's vertical offset from the parent.
    pub(crate) dy: f64,
    /// The attachment's own `x`, which the door branch reads and no
    /// script writes: `undefined`.
    pub(crate) position_horizontal: ScriptValue,
    /// Its own `y`: `undefined`.
    pub(crate) position_vertical: ScriptValue,
    /// Its own `w`: `undefined`.
    pub(crate) width: ScriptValue,
    /// Its own `h`: `undefined`.
    pub(crate) height: ScriptValue,
    /// Its own `tox`: `undefined`.
    pub(crate) tox: ScriptValue,
    /// Its own `toy`: `undefined`.
    pub(crate) toy: ScriptValue,
}

impl ResolvedAttachment {
    /// Element `attachment` of [`Level::attachments`] as the loader left
    /// it once the doors existed. `None` where the loader did not resolve
    /// it (its parent, offsets or a pusher's edges are missing: the load
    /// threw before the level started) or where its child is no object the
    /// loader pushes for its `type`.
    pub(crate) fn from_attachment(attachment: &Attachment) -> Option<Self> {
        let resolved = &attachment.resolved;
        let parent = match resolved.parent? {
            ClipRef::Door(door) => door,
            ClipRef::Undefined
            | ClipRef::Character(_)
            | ClipRef::Switch(_)
            | ClipRef::Barrel(_)
            | ClipRef::BackgroundSprite(_)
            | ClipRef::Region(_)
            | ClipRef::WaterClip(_)
            | ClipRef::Vehicle(_)
            | ClipRef::Gun(_)
            | ClipRef::Decor(_)
            | ClipRef::Flare(_)
            | ClipRef::Null
            | ClipRef::FormerGun
            | ClipRef::UnlistedGun => return None,
        };
        let child = match &attachment.child {
            AttachmentChild::Pusher(index) => AttachedChild::Pusher {
                index: *index,
                right_offset: resolved.width_offset?,
                bottom_offset: resolved.height_offset?,
            },
            AttachmentChild::Clip(clip) => match *clip {
                ClipRef::Door(door) => AttachedChild::Door(door),
                ClipRef::BackgroundSprite(_) => AttachedChild::BackgroundSprite,
                ClipRef::Switch(region) => AttachedChild::Switch(region),
                ClipRef::Decor(decor) => AttachedChild::Decoration(decor),
                ClipRef::Region(region) => AttachedChild::Region(region),
                ClipRef::WaterClip(clip) => AttachedChild::Water {
                    id: attachment.id?,
                    clip,
                },
                ClipRef::Undefined
                | ClipRef::Character(_)
                | ClipRef::Barrel(_)
                | ClipRef::Vehicle(_)
                | ClipRef::Gun(_)
                | ClipRef::Flare(_)
                | ClipRef::Null
                | ClipRef::FormerGun
                | ClipRef::UnlistedGun => return None,
            },
        };
        Some(Self {
            parent,
            kind: attachment.kind,
            child,
            dx: resolved.dx?,
            dy: resolved.dy?,
            position_horizontal: ScriptValue::Undefined,
            position_vertical: ScriptValue::Undefined,
            width: ScriptValue::Undefined,
            height: ScriptValue::Undefined,
            tox: ScriptValue::Undefined,
            toy: ScriptValue::Undefined,
        })
    }
}

/// `move_attachments(i, yy2, time)`: each attachment of door `door`
/// follows it. `door_speed` is the parameter `yy2` (the caller's
/// `yy2`), `time` the frame's time, 0 by default. The loop variable is
/// a `var` of the routine; the global `i2` is the loop variable of the
/// door branch's atom loop. `None` where the original throws (a door,
/// region, pusher, water or atom is missing) or where a child does not
/// match its `type`, which the loader never pushes.
///
/// # Quirk
/// The door branch tests the atoms against the attachment's own `x`,
/// `y`, `w`, `h`, `tox` and `toy` instead of its child's; they are
/// `undefined`, so the tests are false and it wakes no atom, while `i2`
/// still runs to `atotal`.
#[expect(clippy::float_cmp, reason = "Keep the original exact comparisons")]
pub(crate) fn move_attachments(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    door: f64,
    door_speed: f64,
    time: f64,
) -> Option<()> {
    let (background_type, clip_type, region_type) = FOLLOWING_TYPES;
    let mut index = 0;
    while index < level.attachments.len() {
        let attachment = &ResolvedAttachment::from_attachment(level.attachments.get(index)?)?;
        if slot(door).is_some_and(|parent| parent == attachment.parent) {
            if attachment.kind == DOOR_TYPE {
                move_door(state, world, level, attachment, door, door_speed)?;
            } else if attachment.kind == background_type
                || attachment.kind == clip_type
                || attachment.kind == region_type
            {
                let place = parent_position(state, door)?;
                let at = crate::atom::index_value(index)?;
                follow(world, level, events, attachment, at, place, time)?;
            } else if attachment.kind == PUSHER_TYPE {
                move_pusher(state, world, events, attachment, door)?;
            } else if attachment.kind == WATER_TYPE {
                let at = crate::atom::index_value(index)?;
                move_water(state, world, level, events, attachment, at, door)?;
            }
        }
        index += 1;
    }
    Some(())
}

/// The parent door's `x` and `y` from its trace copy.
pub(crate) fn parent_position(state: &State, door: f64) -> Option<(f64, f64)> {
    let parent = state.doors.get(slot(door)?)?;
    Some((parent.position_horizontal, parent.position_vertical))
}

/// An attached door stops its own move and takes the parent's position
/// plus the offset and the parent's speed, in both of its copies; then
/// each sleeping atom is tested against the attachment's own box.
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
fn move_door(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    attachment: &ResolvedAttachment,
    door: f64,
    door_speed: f64,
) -> Option<()> {
    let AttachedChild::Door(child) = attachment.child else {
        return None;
    };
    state.doors.get_mut(child)?.moving = false;
    level.doors.get_mut(child)?.moving = false;
    let (horizontal, _) = parent_position(state, door)?;
    set_door(
        state,
        level,
        child,
        DoorField::Horizontal,
        horizontal + attachment.dx,
    )?;
    let (_, vertical) = parent_position(state, door)?;
    set_door(
        state,
        level,
        child,
        DoorField::Vertical,
        vertical + attachment.dy,
    )?;
    let tox = state.doors.get(slot(door)?)?.tox;
    set_door(state, level, child, DoorField::Tox, tox)?;
    let toy = state.doors.get(slot(door)?)?.toy;
    set_door(state, level, child, DoorField::Toy, toy)?;
    let own_horizontal = attachment.position_horizontal.to_number();
    let own_vertical = attachment.position_vertical.to_number();
    let own_width = attachment.width.to_number();
    let own_height = attachment.height.to_number();
    let own_speed_horizontal = attachment.tox.to_number();
    let own_speed_vertical = attachment.toy.to_number();
    state.i2 = 0.0;
    while state.i2 < state.atotal {
        let atom = state.i2;
        if read(&world.atoms.aio, atom).loosely_equals_boolean(false) {
            let atom_horizontal = number_at(&world.atoms.ax, atom);
            let atom_vertical = number_at(&world.atoms.ay, atom);
            let radius = number_at(&world.atoms.arad, atom);
            if atom_horizontal
                > own_horizontal
                    - math_abs(own_speed_horizontal * door_speed)
                    - radius
                    - WAKE_MARGIN
            {
                if atom_vertical
                    > own_vertical
                        - math_abs(own_speed_vertical * door_speed)
                        - radius
                        - WAKE_MARGIN
                {
                    if atom_horizontal
                        < own_horizontal
                            + own_width
                            + math_abs(own_speed_horizontal * door_speed)
                            + radius
                            + WAKE_MARGIN
                    {
                        if atom_vertical
                            < own_vertical
                                + own_height
                                + math_abs(own_speed_vertical * door_speed)
                                + radius
                                + WAKE_MARGIN
                        {
                            wake_up_atom(world, atom, SleepTimer::Reset)?;
                        }
                    }
                }
            }
        }
        state.i2 += 1.0;
    }
    Some(())
}

/// A number of a door that lives in both of its copies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DoorField {
    /// `x`.
    Horizontal,
    /// `y`.
    Vertical,
    /// `tox`.
    Tox,
    /// `toy`.
    Toy,
}

/// `child[field]=value` for door `child`, written to both of its copies.
fn set_door(
    state: &mut State,
    level: &mut Level,
    child: usize,
    field: DoorField,
    value: f64,
) -> Option<()> {
    let trace = state.doors.get_mut(child)?;
    match field {
        DoorField::Horizontal => trace.position_horizontal = value,
        DoorField::Vertical => trace.position_vertical = value,
        DoorField::Tox => trace.tox = value,
        DoorField::Toy => trace.toy = value,
    }
    let clip = level.doors.get_mut(child)?;
    match field {
        DoorField::Horizontal => clip.position_horizontal = value,
        DoorField::Vertical => clip.position_vertical = value,
        DoorField::Tox => clip.tox = value,
        DoorField::Toy => clip.toy = value,
    }
    Some(())
}
