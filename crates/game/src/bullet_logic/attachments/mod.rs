//! The attachments routine `$оМoОНI` (frame2.js:28307–28385), which
//! `door_logic` calls for each moving door (28269): everything attached
//! to the door follows it.
//!
//! The routine reads `attachments` as the loader leaves it after
//! resolving it (12957–12991), described by [`ResolvedAttachment`]. The
//! map loader must provide, for each element of `attachments` in order:
//! - [`ResolvedAttachment::parent`]: the door index
//!   `decode_uid(parent)` names (12967); the loader throws where it
//!   names no door, at 12972, 12978 or 12985;
//! - [`ResolvedAttachment::kind`]: the property `type` as pushed;
//! - [`ResolvedAttachment::child`]: what `child` is, by the line that
//!   pushed it (10874, 11091, 11100, 11178, 11255, 11259, 11835), with
//!   the pusher's `$АрAеoН` and `$Ap0АА` (12980–12981) and the water's
//!   `id` (11102);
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
use crate::map_load::level::Level;
use crate::physics::math_abs;
use crate::script_value::{ScriptValue, read};

/// Margin around an attached door's path within which it wakes atoms.
///
/// Original: literal in `$оМoОНI`, game/scripts/frame2.js:28323–28326
const WAKE_MARGIN: f64 = 10.0;

/// `type` of an attached door.
///
/// Original: literal in `$оМoОНI`, game/scripts/frame2.js:28313–28313
const DOOR_TYPE: f64 = 0.0;

/// `type` of a background sprite, of a clip, and of a region.
///
/// Original: literals in `$оМoОНI`, game/scripts/frame2.js:28334–28334
const FOLLOWING_TYPES: (f64, f64, f64) = (1.0, 2.0, 4.0);

/// `type` of a pusher.
///
/// Original: literal in `$оМoОНI`, game/scripts/frame2.js:28360–28360
const PUSHER_TYPE: f64 = 3.0;

/// `type` of a water.
///
/// Original: literal in `$оМoОНI`, game/scripts/frame2.js:28375–28375
const WATER_TYPE: f64 = 5.0;

/// The object an attachment moves, its `child`.
#[derive(Debug, Clone, Copy, PartialEq)]
#[expect(
    dead_code,
    reason = "The map loader does not resolve attachments yet (frame2.js:12957–12991)"
)]
pub(crate) enum AttachedChild {
    /// `doors[index]`, pushed with `type` 0 (frame2.js:11178); both
    /// copies of it, [`State::doors`] and [`Level::doors`].
    Door(usize),
    /// A background's sprite, pushed with `type` 1 (10874); display only.
    BackgroundSprite,
    /// The switch clip `mc` of `regions[index]`, pushed with `type` 2
    /// (11259); [`Level::regions`] keeps its position.
    Switch(usize),
    /// A decoration `decors[index]`, pushed with `type` 2 (11835);
    /// display only.
    Decoration(usize),
    /// Pusher `index`, pushed with `type` 3 (11091), with
    /// `$АрAеoН` (`pushw[index]` minus the parent's `x`) and `$Ap0АА`
    /// (`pushh[index]` minus the parent's `y`), set at 12980–12981.
    Pusher {
        /// The pusher index, `child`.
        index: f64,
        /// `$АрAеoН`.
        right_offset: f64,
        /// `$Ap0АА`.
        bottom_offset: f64,
    },
    /// `regions[index]`, pushed with `type` 4 (11255): a plain object,
    /// without the clip methods of interpolation.
    Region(usize),
    /// The water clip of water `id`, pushed with `type` 5 and that `id`
    /// (11100–11105); the clip is display only, the water's numbers are
    /// [`crate::integration::Water`].
    Water(f64),
}

/// One element of `attachments` after the loader resolved it
/// (frame2.js:12957–12991).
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
    /// The attachment's own `x`, which the door branch reads (28323) and
    /// no script writes: `undefined`.
    pub(crate) position_horizontal: ScriptValue,
    /// Its own `y` (28324): `undefined`.
    pub(crate) position_vertical: ScriptValue,
    /// Its own `w` (28325): `undefined`.
    pub(crate) width: ScriptValue,
    /// Its own `h` (28326): `undefined`.
    pub(crate) height: ScriptValue,
    /// Its own `tox` (28323): `undefined`.
    pub(crate) tox: ScriptValue,
    /// Its own `toy` (28324): `undefined`.
    pub(crate) toy: ScriptValue,
}

/// `$оМoОНI(i, yy2, time)`: each attachment of door `door` follows it.
/// `door_speed` is the parameter `$MрIеО` (the caller's `yy2`), `time`
/// the frame's time, 0 by default. The loop variable is a `var` of the
/// routine; the global `i2` is the loop variable of the door branch's
/// atom loop. `None` where the original throws (a door, region,
/// pusher, water or atom is missing) or where a child does not match
/// its `type`, which the loader never pushes.
///
/// Original: `$оМoОНI`, game/scripts/frame2.js:28307–28385
///
/// # Quirk
/// The door branch tests the atoms against the attachment's own `x`,
/// `y`, `w`, `h`, `tox` and `toy` instead of its child's; they are
/// `undefined`, so the tests are false and it wakes no atom, while `i2`
/// still runs to `atotal`.
#[expect(
    clippy::float_cmp,
    clippy::too_many_arguments,
    reason = "Keep the original exact comparisons and parameters"
)]
pub(crate) fn move_attachments(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    attachments: &[ResolvedAttachment],
    door: f64,
    door_speed: f64,
    time: f64,
) -> Option<()> {
    let (background_type, clip_type, region_type) = FOLLOWING_TYPES;
    let mut index = 0;
    while index < attachments.len() {
        let attachment = attachments.get(index)?;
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
                move_water(state, world, events, attachment, at, door)?;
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
/// each sleeping atom is tested against the attachment's own box
/// (frame2.js:28315–28331).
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
