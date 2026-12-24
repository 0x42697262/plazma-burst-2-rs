//! `door_logic` (frame2.js:28196–28272): the moving doors. A door within
//! one step of its target stops there with its stop sound, and a region
//! of use rule 5 that matches its rectangle runs its trigger; a door
//! farther away steps toward it at `maxspeed` and wakes the sleeping atoms
//! near its path. Then its attachments follow it. The globals `xx2` and
//! `yy2` keep the last door's distance and speed, `i2` the last loop.
//!
//! A door is one object of the original: its trace numbers live in
//! [`crate::spatial::Door`] (`State::doors`) and its clip's properties in
//! [`crate::map_load::level::DoorClip`] (`Level::doors`). This reads the
//! target, speed and flags from the clip and writes position, speed and
//! `moving` to both.
use crate::atom::{World, slot};
use crate::atom_life::{SleepTimer, wake_up_atom};
use crate::contact::{Event, Events, State};
use crate::map_load::level::Level;
use crate::physics::{dist2_d, math_abs};
use crate::script_value::read;

/// A door stops when its target is no farther than its speed plus this.
///
/// Original: literal in `$O11cоc`, game/scripts/frame2.js:28211–28211
const STOP_MARGIN: f64 = 1.0;

/// Use rule of a region that runs its trigger when a door stops on it.
///
/// Original: literal in `$O11cоc`, game/scripts/frame2.js:28230–28230
const DOOR_STOP_RULE: f64 = 5.0;

/// Margin around a moving door's path within which it wakes atoms.
///
/// Original: literal in `$O11cоc`, game/scripts/frame2.js:28255–28258
const WAKE_MARGIN: f64 = 10.0;

/// The door's position, size and speed from its trace copy.
fn door(state: &State, index: usize) -> Option<&crate::spatial::Door> {
    state.doors.get(index)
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

/// `doors[i][field]=value`, written to both copies of the door.
fn write(state: &mut State, level: &mut Level, at: usize, field: DoorField, value: f64) {
    if let Some(trace) = state.doors.get_mut(at) {
        match field {
            DoorField::Horizontal => trace.position_horizontal = value,
            DoorField::Vertical => trace.position_vertical = value,
            DoorField::Tox => trace.tox = value,
            DoorField::Toy => trace.toy = value,
        }
    }
    if let Some(clip) = level.doors.get_mut(at) {
        match field {
            DoorField::Horizontal => clip.position_horizontal = value,
            DoorField::Vertical => clip.position_vertical = value,
            DoorField::Tox => clip.tox = value,
            DoorField::Toy => clip.toy = value,
        }
    }
}

/// Move each moving door toward its target. `time` is the frame's
/// `Date.now()` the attachments' interpolation samples take. `None` where
/// the original throws (a door, region or atom is missing) or reaches code
/// not translated, such as an action the trigger runner
/// [`crate::trigger::exec_trigger`] (called at 28238 for a region of use
/// rule 5 under a stopped door) does not translate.
///
/// Original: `$O11cоc`, game/scripts/frame2.js:28196–28272
/// Flash: `DoorLogic`
///
/// # Incomplete
/// Not translated, so this returns `None` where the original runs it:
/// - the resolution of the attachments after loading (12957–12991),
///   which gives the attachment routine
///   ([`crate::bullet_logic::attachments::move_attachments`], called at
///   28269) its parents and offsets: when the level has attachments this
///   returns `None` before the call; with none the routine runs over an
///   empty list.
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
pub fn door_logic(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
    time: f64,
) -> Option<()> {
    let mut index = 0.0;
    while index < state.doorstotal {
        let at = slot(index)?;
        if door(state, at)?.moving {
            let clip = level.doors.get(at)?.clone();
            let current = door(state, at)?.clone();
            state.xx2 = dist2_d(
                clip.tarx,
                clip.tary,
                current.position_horizontal,
                current.position_vertical,
            );
            state.yy2 = clip.maxspeed;
            if state.xx2 <= state.yy2 + STOP_MARGIN {
                if clip.playsounds {
                    if clip.vis {
                        crate::positioned_sound::place_sound(
                            state,
                            events,
                            current.position_horizontal + current.width / 2.0,
                            current.position_vertical + current.height / 2.0,
                            crate::positioned_sound::Listing::Listed,
                        )?;
                        events.push(Event::DoorStopSound(
                            index,
                            current.position_horizontal + current.width / 2.0,
                            current.position_vertical + current.height / 2.0,
                        ));
                    }
                }
                state.doors.get_mut(at)?.moving = false;
                level.doors.get_mut(at)?.moving = false;
                write(state, level, at, DoorField::Tox, 0.0);
                write(state, level, at, DoorField::Toy, 0.0);
                write(state, level, at, DoorField::Horizontal, clip.tarx);
                write(state, level, at, DoorField::Vertical, clip.tary);
                state.i2 = 0.0;
                while state.i2 < state.regionstotal {
                    let region = world.regions.get(slot(state.i2)?)?;
                    let stopped = door(state, at)?;
                    if region.use_on == DOOR_STOP_RULE {
                        if stopped.position_horizontal == region.position_horizontal {
                            if stopped.position_vertical == region.position_vertical {
                                if stopped.width == region.width {
                                    if stopped.height == region.height {
                                        if region.use_target.is_not_strictly_minus_one() {
                                            let target = region.use_target.clone();
                                            crate::trigger::exec_trigger(
                                                &mut crate::trigger::Game {
                                                    state,
                                                    world,
                                                    level,
                                                    events,
                                                    clock: crate::trigger::Clock(clock),
                                                },
                                                &target,
                                            )?;
                                        }
                                    }
                                }
                            }
                        }
                    }
                    state.i2 += 1.0;
                }
            } else {
                let tox = (clip.tarx - door(state, at)?.position_horizontal) / state.xx2;
                write(state, level, at, DoorField::Tox, tox);
                let toy = (clip.tary - door(state, at)?.position_vertical) / state.xx2;
                write(state, level, at, DoorField::Toy, toy);
                let moved = door(state, at)?;
                let horizontal = moved.position_horizontal + moved.tox * state.yy2 * state.gspeed;
                write(state, level, at, DoorField::Horizontal, horizontal);
                let moved = door(state, at)?;
                let vertical = moved.position_vertical + moved.toy * state.yy2 * state.gspeed;
                write(state, level, at, DoorField::Vertical, vertical);
                wake_atoms_near(state, world, at)?;
                let tox = door(state, at)?.tox * level.doors.get(at)?.maxspeed;
                write(state, level, at, DoorField::Tox, tox);
                let toy = door(state, at)?.toy * level.doors.get(at)?.maxspeed;
                write(state, level, at, DoorField::Toy, toy);
            }
            if !level.attachments.is_empty() {
                return None;
            }
            crate::bullet_logic::attachments::move_attachments(
                state,
                world,
                level,
                events,
                &[],
                index,
                state.yy2,
                time,
            )?;
        }
        index += 1.0;
    }
    Some(())
}

/// Wake each sleeping atom within the door's rectangle grown by its step,
/// the atom's radius and 10; the loop variable is the global `i2`,
/// frame2.js:28253–28263.
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
fn wake_atoms_near(state: &mut State, world: &mut World, at: usize) -> Option<()> {
    state.i2 = 0.0;
    while state.i2 < state.atotal {
        let atom = state.i2;
        if read(&world.atoms.aio, atom).loosely_equals_boolean(false) {
            let moving = door(state, at)?;
            let step = state.yy2;
            let horizontal = number_at(&world.atoms.ax, atom);
            let vertical = number_at(&world.atoms.ay, atom);
            let radius = number_at(&world.atoms.arad, atom);
            if horizontal
                > moving.position_horizontal - math_abs(moving.tox * step) - radius - WAKE_MARGIN
            {
                if vertical
                    > moving.position_vertical - math_abs(moving.toy * step) - radius - WAKE_MARGIN
                {
                    if horizontal
                        < moving.position_horizontal
                            + moving.width
                            + math_abs(moving.tox * step)
                            + radius
                            + WAKE_MARGIN
                    {
                        if vertical
                            < moving.position_vertical
                                + moving.height
                                + math_abs(moving.toy * step)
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

/// `list[key]` as a number: NaN where the original reads `undefined`.
fn number_at(list: &[f64], key: f64) -> f64 {
    slot(key)
        .and_then(|index| list.get(index).copied())
        .unwrap_or(crate::script_value::UNDEFINED_NUMBER)
}
