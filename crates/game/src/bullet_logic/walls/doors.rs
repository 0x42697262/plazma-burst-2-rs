//! The doors' half of a projectile's wall crossing (frame2.js:29232–29356):
//! like the boxes, but the side loop runs on the global `i3`, the
//! projectile remembers a door as `lastinbox` `-1-i2`, and a door with an
//! `onshot` trigger that the local player's projectile (or any projectile
//! in single player) hits runs it.
use crate::atom::{World, slot};
use crate::bullet_logic::pass::Pass;
use crate::bullet_logic::walls::{
    BOTTOM_SIDE, CROSSING_TOLERANCE, INSIDE, LEFT_SIDE, NO_SIDE, RIGHT_SIDE, SIDE_COUNT, TOP_SIDE,
    cross_edge, faces_speed, is_nearer, is_within_step, step,
};
use crate::contact::{Event, Events, State, js_max, js_min};
use crate::map_load::level::Level;
use crate::projectile::{projectile, projectile_mut};
use crate::region::UseTarget;
use crate::script_value::ScriptValue;
use crate::trigger::events::TriggerEvent;

/// `onshot` of a door without a trigger.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:29307–29307
const NO_TRIGGER: f64 = -1.0;

/// `-1-i2`: the `lastinbox` value of door `i2`, which no box index takes.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:29233–29353
const FIRST_DOOR_MARK: f64 = -1.0;

/// Door `index`'s left, top, width and height; `None` where the original
/// throws on a missing door.
fn rectangle(state: &State, index: f64) -> Option<(f64, f64, f64, f64)> {
    let door = state.doors.get(slot(index)?)?;
    Some((
        door.position_horizontal,
        door.position_vertical,
        door.width,
        door.height,
    ))
}

/// Each door, other than the one the projectile last hit, whose
/// rectangle overlaps the step's bounds: each side facing the speed that
/// the step crosses becomes the hit if it is the nearest; with no hit
/// yet, a step starting inside the door hits it there.
///
/// A door with an `onshot` trigger runs it with the trigger runner
/// [`crate::trigger::exec_trigger`] (29312); `None` where that stops.
///
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:29232–29356
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub(crate) fn cross_doors(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
    pass: &mut Pass,
) -> Option<()> {
    let mut door_index = 0.0;
    while door_index < state.doorstotal {
        let door_mark = FIRST_DOOR_MARK - door_index;
        if projectile(world, pass.index)?.lastinbox != door_mark {
            let (start_horizontal, start_vertical, end_horizontal, end_vertical) =
                step(world, pass.index)?;
            let (left, top, width, height) = rectangle(state, door_index)?;
            if js_max(start_horizontal, end_horizontal) >= left {
                if js_min(start_horizontal, end_horizontal) <= left + width {
                    if js_max(start_vertical, end_vertical) >= top {
                        if js_min(start_vertical, end_vertical) <= top + height {
                            cross_door_sides(state, world, level, events, clock, pass, door_index)?;
                        }
                    }
                }
            }
            if pass.side == NO_SIDE {
                let bullet = projectile(world, pass.index)?;
                let start_horizontal = bullet.flight.lx;
                let start_vertical = bullet.flight.ly;
                let (left, top, width, height) = rectangle(state, door_index)?;
                if start_horizontal.to_number() >= left {
                    if start_horizontal.to_number() <= left + width {
                        if start_vertical.to_number() >= top {
                            if start_vertical.to_number() <= top + height {
                                pass.rx = start_horizontal;
                                pass.ry = start_vertical;
                                pass.side = INSIDE;
                                projectile_mut(world, pass.index)?.lastinbox = door_mark;
                            }
                        }
                    }
                }
            }
        }
        door_index += 1.0;
    }
    Some(())
}

/// The sides of door `door_index` facing the speed, the global `i3` from
/// 0 to 3: each sets the edge `x3, y3` to `x4, y4`, and a crossing within
/// the step and the door becomes the hit when it is the nearest; the
/// door's `onshot` trigger then runs.
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
fn cross_door_sides(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
    pass: &mut Pass,
    door_index: f64,
) -> Option<()> {
    state.i3 = 0.0;
    while state.i3 < SIDE_COUNT {
        if faces_speed(world, pass.index, state.i3)? {
            let (left, top, width, height) = rectangle(state, door_index)?;
            if state.i3 == TOP_SIDE {
                state.vehicle_kinds.x3 = left;
                state.vehicle_kinds.y3 = top;
                state.x4 = left + width;
                state.y4 = top;
            } else if state.i3 == RIGHT_SIDE {
                state.vehicle_kinds.x3 = left + width;
                state.vehicle_kinds.y3 = top;
                state.x4 = left + width;
                state.y4 = top + height;
            } else if state.i3 == LEFT_SIDE {
                state.vehicle_kinds.x3 = left;
                state.vehicle_kinds.y3 = top;
                state.x4 = left;
                state.y4 = top + height;
            } else if state.i3 == BOTTOM_SIDE {
                state.vehicle_kinds.x3 = left;
                state.vehicle_kinds.y3 = top + height;
                state.x4 = left + width;
                state.y4 = top + height;
            }
            let (crossing_horizontal, crossing_vertical) = cross_edge(state);
            if is_within_step(state) {
                if left - CROSSING_TOLERANCE <= crossing_horizontal {
                    if left + CROSSING_TOLERANCE + width >= crossing_horizontal {
                        if top - CROSSING_TOLERANCE <= crossing_vertical {
                            if top + CROSSING_TOLERANCE + height >= crossing_vertical {
                                if pass.side != INSIDE {
                                    if is_nearer(state, world, pass)? {
                                        hit_door(
                                            state, world, level, events, clock, pass, door_index,
                                        )?;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        state.i3 += 1.0;
    }
    Some(())
}

/// The crossing becomes the hit, remembering the door; a door with an
/// `onshot` trigger hit by the local player's projectile, or by any in
/// single player, runs it; when it ran, the local player's projectile in
/// a match sends `RELIABLE_EXEC_TRIGGER` with the trigger and its power
/// times 100 (29313–29327), [`TriggerEvent::SendDoorTrigger`].
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
fn hit_door(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
    pass: &mut Pass,
    door_index: f64,
) -> Option<()> {
    pass.rx = ScriptValue::Number(state.retux);
    pass.ry = ScriptValue::Number(state.retuy);
    pass.side = state.i3;
    projectile_mut(world, pass.index)?.lastinbox = FIRST_DOOR_MARK - door_index;
    if level.doors.get(slot(door_index)?)?.onshot != NO_TRIGGER {
        if projectile(world, pass.index)?.master == state.mp_myid || !state.mp_mode {
            state.trigger_player_initiator = state.mp_myid;
            state.trigger_projectile_power = projectile(world, pass.index)?.power;
            let onshot = level.doors.get(slot(door_index)?)?.onshot;
            let ran = crate::trigger::exec_trigger(
                &mut crate::trigger::Game {
                    state,
                    world,
                    level,
                    events,
                    clock: crate::trigger::Clock(clock),
                },
                &UseTarget::Index(onshot),
            )?;
            if ran {
                if projectile(world, pass.index)?.master == state.mp_myid {
                    if state.mp_mode {
                        let power = projectile(world, pass.index)?.power * 100.0;
                        events.push(Event::Trigger(TriggerEvent::SendDoorTrigger(onshot, power)));
                    }
                }
            }
        }
    }
    Some(())
}
