//! The step of a living character and its contacts (frame2.js:36015–36298),
//! the first block inside `if(mc.hea>0)` of `PlayerLogic`: the move by its
//! speed, gravity, the network check, and, on foot and stable, `Collision`
//! with the world boxes near it, the doors, the barrels and the vehicles,
//! then the loss of stability when a contact pinned it.
//!
//! The original writes the globals `cx`, `xx`, `cy`, `yy`, `xx2`, `yy2`,
//! `ok3`, `x4` and `y4` before each call and passes them as `Collision`'s
//! arguments; [`call_collision`] reads them back from [`State`] into a
//! [`Contact`], whose writes stay local as the arguments' do.
use crate::atom::{World, element, index_value, slot};
use crate::bone::verift_mp;
use crate::contact::{Contact, Events, Player, State, Subject, collision, js_min};
use crate::physics::math_abs;
use crate::player_logic::Center;
use crate::script_value::ScriptValue;

/// Checkpoint number `verift_mp` receives after the step.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36026–36033
const CHECKPOINT_STEP: f64 = -2.0;

/// Height above the character's feet at which its grid cell is looked up.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36060–36060
const CELL_LOOKUP_HEIGHT: f64 = 40.0;

/// Height of a character of scale 1, added below a box's bottom.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36065–36065
const CHARACTER_HEIGHT: f64 = 82.0;

/// Stability a pinned character is held at or below.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36099–36099
/// and 36294
const PINNED_STABILITY: f64 = -0.1;

/// Crouch below which a contact from above makes the character crouch
/// fully instead of losing stability.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36093–36093
const CROUCH_LIMIT: f64 = 0.8;

/// Half the width of an intact barrel.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36125–36126
const BARREL_HALF_WIDTH: f64 = 7.0;

/// Half the height of an intact barrel.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36127–36128
const BARREL_HALF_HEIGHT: f64 = 15.0;

/// Width passed for a barrel, intact or broken.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36130 and 36142
const BARREL_WIDTH: f64 = 20.0;

/// Height passed for an intact barrel.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36131–36131
const BARREL_HEIGHT: f64 = 30.0;

/// Height passed for a broken barrel.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36143–36143
const BROKEN_BARREL_HEIGHT: f64 = 20.0;

/// Half the side of a half of a broken barrel.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36149–36164
const BROKEN_BARREL_HALF_SIDE: f64 = 10.0;

/// Speed above which a half of a broken barrel is a contact.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36147 and 36159
const BROKEN_BARREL_MOVING: f64 = 3.0;

/// `typ` of a vehicle the characters never touch.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36178–36178
const ROPE: f64 = 2.0;

/// `typ` of a vehicle touched at `b_c` while it is not dead.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36178 and 36206
const SINGLE_ATOM_VEHICLE: f64 = 3.0;

/// `typ` values of the vehicles touched at `b_c` and `b_c1`.
///
/// Original: literals in `$0Мpеol`, game/scripts/frame2.js:36182–36182
const TWO_ATOM_VEHICLES: [f64; 2] = [4.0, 7.0];

/// `typ` of the vehicle touched at its wheels and `b_c`, `b_c2`, `b_c3`.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36224–36224
const WHEELED_VEHICLE: f64 = 0.0;

/// `typ` of the vehicle touched at its wheels and `b_p1` to `b_p3`.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36256–36256
const LEGGED_VEHICLE: f64 = 1.0;

/// Divisor of an atom's speed added to its box: the vehicles of kinds 0,
/// 3, 4 and 7 add it whole (frame2.js:36193–36196), which dividing by 1
/// leaves exact; kind 1 adds half (36277–36280).
const WHOLE_SPEED: f64 = 1.0;

/// As [`WHOLE_SPEED`], for kind 1.
const HALF_SPEED: f64 = 2.0;

fn character<'world>(state: &State, world: &'world World) -> Option<&'world Player> {
    world.mens.get(state.mc.character()?)
}

fn character_mut<'world>(state: &State, world: &'world mut World) -> Option<&'world mut Player> {
    world.mens.get_mut(state.mc.character()?)
}

/// Step `mc` by its speed, add gravity, and resolve its contacts while it
/// is on foot and stable. `clock` is `getTimer()`, passed to
/// `Collision`'s `hurt`. `None` where the original throws.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:36015–36298
#[expect(clippy::float_cmp, reason = "Keep the original exact comparison")]
pub fn update_motion(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
    center: &mut Center,
) -> Option<()> {
    let speed = state.thispulspeed;
    let gravity = state.gravity;
    let mover = character_mut(state, world)?;
    mover.position_horizontal += mover.tox * speed;
    mover.position_vertical += mover.toy * speed;
    mover.toy += gravity * speed;
    mover.stand = false;
    state.hup = false;
    if state.mp_mode {
        let mover = character(state, world)?.clone();
        for atom in [
            mover.b_body,
            mover.b_toe,
            mover.b_leg1,
            mover.b_leg2,
            mover.b_arm1,
            mover.b_arm2,
            mover.b_head_start,
            mover.b_head_end,
        ] {
            verift_mp(world, atom, CHECKPOINT_STEP)?;
        }
    }
    let mover = character(state, world)?;
    if mover.incar == -1.0 {
        if mover.stability < 0.0 {
        } else {
            collide(state, world, events, clock, center)?;
        }
    }
    Some(())
}

/// `Collision(mc,mc.idd,cx,xx,cy,yy,xx2,yy2,ok3,x4,y4)`, as every call of
/// this block writes it.
///
/// Original: calls in `$0Мpеol`, game/scripts/frame2.js:36071, 36087,
/// 36136, 36155, 36167, 36204, 36222, 36254 and 36286
fn call_collision(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
    center: &mut Center,
) -> Option<()> {
    let index = state.mc.character()?;
    let mut contact = Contact {
        player_index: world.mens.get(index)?.idd,
        left: center.horizontal.to_number(),
        right: state.xx,
        top: center.vertical.to_number(),
        bottom: state.yy,
        width: state.xx2,
        height: state.yy2,
        resolve_contact: state.ok3,
        surface_horizontal: state.x4,
        surface_vertical: state.y4,
    };
    collision(state, world, index, &mut contact, events, clock)
}

/// A contact pinned the character: it was pushed back from the right
/// (`retux` and `rx`) or from below (`retuy` and `ry`).
///
/// Original: condition in `$0Мpеol`, game/scripts/frame2.js:36091 and 36292
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
fn is_pinned(state: &State) -> bool {
    (state.retux == 1.0 && state.rx == 1.0) || (state.retuy == 1.0 && state.ry == 1.0)
}

/// The contacts of a character on foot and stable.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:36049–36296
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
fn collide(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
    center: &mut Center,
) -> Option<()> {
    state.x4 = 0.0;
    state.y4 = 0.0;
    state.retux = 0.0;
    state.retuy = 0.0;
    state.rx = 0.0;
    state.ry = 0.0;
    state.ok3 = true;
    collide_with_boxes(state, world, events, clock, center)?;
    state.ok2 = false;
    collide_with_doors(state, world, events, clock, center)?;
    settle(state, world)?;
    collide_with_barrels(state, world, events, clock, center)?;
    collide_with_vehicles(state, world, events, clock, center)?;
    if state.ok2 {
        if is_pinned(state) {
            let mover = character_mut(state, world)?;
            mover.stability = js_min(PINNED_STABILITY, mover.stability);
        }
    }
    Some(())
}

/// `for(i2 of get_near_box_bsp_at(mc.x,mc.y-40))`, which throws on an
/// `undefined` cell (a NaN row).
///
/// Original: loop in `$0Мpеol`, game/scripts/frame2.js:36060–36060
const CELL_LOOP_LINE: u32 = 36060;

/// The box list of the grid cell at a point; `Err` with the line where
/// the original throws: a NaN column in `get_near_box_bsp_at`, a NaN row
/// at the `for…of`.
fn near_boxes(state: &State, horizontal: f64, vertical: f64) -> Result<&[usize], u32> {
    let (mut column, mut row) = (horizontal, vertical);
    state
        .spatial
        .cell_boxes(&mut column, &mut row, CELL_LOOP_LINE)
}

/// `for(i2 of get_near_box_bsp_at(mc.x,mc.y-40))`: each box of the cell
/// 40 units above the character's feet, with the global `i2` holding it.
/// The cell is chosen once, before the first contact moves the
/// character.
///
/// Original: loop in `$0Мpеol`, game/scripts/frame2.js:36060–36072
fn collide_with_boxes(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
    center: &mut Center,
) -> Option<()> {
    let mover = character(state, world)?;
    let horizontal = mover.position_horizontal;
    let vertical = mover.position_vertical - CELL_LOOKUP_HEIGHT;
    let count = match near_boxes(state, horizontal, vertical) {
        Ok(cell) => cell.len(),
        Err(line) => return crate::thrown::throw(state, crate::thrown::FRAME_SCRIPT, line),
    };
    for position in 0..count {
        let wall = *near_boxes(state, horizontal, vertical)
            .ok()?
            .get(position)?;
        state.i2 = index_value(wall)?;
        let mover = character(state, world)?;
        let spatial = &state.spatial;
        let left = element(&spatial.boxx, state.i2)?;
        let top = element(&spatial.boxy, state.i2)?;
        let width = element(&spatial.boxw, state.i2)?;
        let height = element(&spatial.boxh, state.i2)?;
        center.horizontal = ScriptValue::Number(left - state.player_width * mover.scale);
        state.xx = left + width + state.player_width * mover.scale;
        center.vertical = ScriptValue::Number(top + mover.sit * state.sitmax * mover.scale);
        state.yy = top + height + CHARACTER_HEIGHT * mover.scale;
        state.xx2 = width;
        state.yy2 = height;
        call_collision(state, world, events, clock, center)?;
    }
    Some(())
}

/// Each door, moving the character with its speed.
///
/// Original: loop in `$0Мpеol`, game/scripts/frame2.js:36074–36088
fn collide_with_doors(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
    center: &mut Center,
) -> Option<()> {
    state.i2 = 0.0;
    while state.i2 < state.doorstotal {
        let door = state.doors.get(slot(state.i2)?)?.clone();
        let mover = character(state, world)?;
        state.x4 = door.tox;
        state.y4 = door.toy;
        center.horizontal =
            ScriptValue::Number(door.position_horizontal - state.player_width * mover.scale);
        state.xx = door.position_horizontal + door.width + state.player_width * mover.scale;
        center.vertical =
            ScriptValue::Number(door.position_vertical + mover.sit * state.sitmax * mover.scale);
        state.yy = door.position_vertical + door.height + CHARACTER_HEIGHT * mover.scale;
        state.xx2 = door.width;
        state.yy2 = door.height;
        call_collision(state, world, events, clock, center)?;
        state.i2 += 1.0;
    }
    Some(())
}

/// A character pinned from below while crouching less than 0.8 crouches
/// fully; pinned otherwise, it loses its stability; its pressure falls.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:36090–36105
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
fn settle(state: &State, world: &mut World) -> Option<()> {
    let is_pinned = is_pinned(state);
    let is_pinned_below = state.retuy == 1.0 && state.ry == 1.0;
    let mover = character_mut(state, world)?;
    if is_pinned {
        if is_pinned_below && mover.sit < CROUCH_LIMIT {
            mover.sit = 1.0;
        } else {
            mover.stability = js_min(PINNED_STABILITY, mover.stability);
        }
    }
    if mover.pressure > 0.0 {
        mover.pressure -= 1.0;
    }
    Some(())
}

/// The mean of two atoms' values, `(list[first]+list[second])/2`.
#[expect(
    clippy::manual_midpoint,
    reason = "The original adds and halves; midpoint rounds differently"
)]
fn mean(list: &[f64], first: f64, second: f64) -> Option<f64> {
    Some((element(list, first)? + element(list, second)?) / 2.0)
}

/// Each barrel, held in the global `mc2`: an intact one as a box moving
/// with its atoms, a broken one as its two halves while they move.
///
/// Original: loop in `$0Мpеol`, game/scripts/frame2.js:36112–36170
fn collide_with_barrels(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
    center: &mut Center,
) -> Option<()> {
    state.i2 = 0.0;
    while state.i2 < state.barrelstotal {
        let barrel_slot = slot(state.i2)?;
        state.mc2 = Some(Subject::Barrel(barrel_slot));
        if world.barrels.get(barrel_slot)?.hea > 0.0 {
            collide_with_intact_barrel(state, world, events, clock, barrel_slot, center)?;
        } else {
            collide_with_broken_barrel(state, world, events, clock, barrel_slot, center)?;
        }
        state.i2 += 1.0;
    }
    Some(())
}

/// An intact barrel `mc2`: a box around its position, widened by half
/// its speed, which moves the character with it.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:36117–36137
fn collide_with_intact_barrel(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
    barrel_slot: usize,
    center: &mut Center,
) -> Option<()> {
    let barrel = world.barrels.get(barrel_slot)?.clone();
    let atoms = &world.atoms;
    state.x4 = mean(&atoms.atox, barrel.b_left_top, barrel.b_right_bottom)?;
    state.y4 = mean(&atoms.atoy, barrel.b_left_top, barrel.b_right_bottom)?;
    let mover = character(state, world)?;
    center.horizontal = ScriptValue::Number(
        barrel.position_horizontal
            - BARREL_HALF_WIDTH
            - state.player_width * mover.scale
            - math_abs(state.x4) / 2.0,
    );
    state.xx = barrel.position_horizontal
        + BARREL_HALF_WIDTH
        + state.player_width * mover.scale
        + math_abs(state.x4) / 2.0;
    center.vertical = ScriptValue::Number(
        barrel.position_vertical - BARREL_HALF_HEIGHT + mover.sit * state.sitmax * mover.scale
            - math_abs(state.y4) / 2.0,
    );
    state.yy = barrel.position_vertical
        + BARREL_HALF_HEIGHT
        + CHARACTER_HEIGHT * mover.scale
        + math_abs(state.y4) / 2.0;
    state.xx2 = BARREL_WIDTH;
    state.yy2 = BARREL_HEIGHT;
    state.ok3 = true;
    call_collision(state, world, events, clock, center)
}

/// A broken barrel `mc2`: each half that moves faster than 3 is a box
/// around the mean of its two atoms that does not push the character
/// out (`ok3` false).
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:36139–36169
///
/// # Quirk
/// The upper half's box subtracts half the vertical speed from its bottom
/// (frame2.js:36152) where the lower half's adds it (36164). Kept as
/// written.
fn collide_with_broken_barrel(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
    barrel_slot: usize,
    center: &mut Center,
) -> Option<()> {
    state.ok3 = false;
    state.xx2 = BARREL_WIDTH;
    state.yy2 = BROKEN_BARREL_HEIGHT;
    let barrel = world.barrels.get(barrel_slot)?.clone();
    let atoms = &world.atoms;
    state.x4 = mean(&atoms.atox, barrel.b_left_top, barrel.b_right1)?;
    state.y4 = mean(&atoms.atoy, barrel.b_left_top, barrel.b_right1)?;
    if state.x4.abs() + state.y4.abs() > BROKEN_BARREL_MOVING {
        let atoms = &world.atoms;
        let middle_horizontal = mean(&atoms.ax, barrel.b_left_top, barrel.b_right1)?;
        let middle_vertical = mean(&atoms.ay, barrel.b_left_top, barrel.b_right1)?;
        let mover = character(state, world)?;
        center.horizontal = ScriptValue::Number(
            middle_horizontal - BROKEN_BARREL_HALF_SIDE - math_abs(state.x4) / 2.0,
        );
        state.xx = middle_horizontal + BROKEN_BARREL_HALF_SIDE + math_abs(state.x4) / 2.0;
        center.vertical = ScriptValue::Number(
            middle_vertical - BROKEN_BARREL_HALF_SIDE + mover.sit * state.sitmax * mover.scale
                - math_abs(state.y4) / 2.0,
        );
        state.yy = middle_vertical + BROKEN_BARREL_HALF_SIDE + CHARACTER_HEIGHT * mover.scale
            - math_abs(state.y4) / 2.0;
        call_collision(state, world, events, clock, center)?;
    }
    let atoms = &world.atoms;
    state.x4 = mean(&atoms.atox, barrel.b_left_bottom, barrel.b_right2)?;
    state.y4 = mean(&atoms.atoy, barrel.b_left_bottom, barrel.b_right2)?;
    if state.x4.abs() + state.y4.abs() > BROKEN_BARREL_MOVING {
        let atoms = &world.atoms;
        let middle_horizontal = mean(&atoms.ax, barrel.b_left_bottom, barrel.b_right2)?;
        let middle_vertical = mean(&atoms.ay, barrel.b_left_bottom, barrel.b_right2)?;
        let mover = character(state, world)?;
        center.horizontal = ScriptValue::Number(
            middle_horizontal - BROKEN_BARREL_HALF_SIDE - math_abs(state.x4) / 2.0,
        );
        state.xx = middle_horizontal + BROKEN_BARREL_HALF_SIDE + math_abs(state.x4) / 2.0;
        center.vertical = ScriptValue::Number(
            middle_vertical - BROKEN_BARREL_HALF_SIDE + mover.sit * state.sitmax * mover.scale
                - math_abs(state.y4) / 2.0,
        );
        state.yy = middle_vertical
            + BROKEN_BARREL_HALF_SIDE
            + CHARACTER_HEIGHT * mover.scale
            + math_abs(state.y4) / 2.0;
        call_collision(state, world, events, clock, center)?;
    }
    Some(())
}

/// Each vehicle in use that is no rope and, for kind 3, not dead, with
/// the global `i3` as the loop variable: its atoms are boxes moving with
/// them, each in the global `i2`, counted by the global `i4`.
///
/// Original: loop in `$0Мpеol`, game/scripts/frame2.js:36175–36288
fn collide_with_vehicles(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
    center: &mut Center,
) -> Option<()> {
    state.i3 = 0.0;
    while state.i3 < state.vehiclestotal {
        let vehicle = world.vehicles.get(slot(state.i3)?)?.clone();
        if vehicle.io {
            let kind = vehicle.typ;
            let is_touched = (kind != SINGLE_ATOM_VEHICLE
                || (kind == SINGLE_ATOM_VEHICLE && !vehicle.dead))
                && kind != ROPE;
            if is_touched {
                state.ok3 = true;
                if TWO_ATOM_VEHICLES.contains(&kind) {
                    let atoms = [(0.0, vehicle.b_c), (1.0, vehicle.b_c1)];
                    collide_with_vehicle_atoms(
                        state,
                        world,
                        events,
                        clock,
                        &atoms,
                        WHOLE_SPEED,
                        center,
                    )?;
                }
                if kind == SINGLE_ATOM_VEHICLE {
                    state.i2 = vehicle.b_c?;
                    collide_with_vehicle_atom(state, world, events, clock, WHOLE_SPEED, center)?;
                }
                if kind == WHEELED_VEHICLE {
                    let atoms = [
                        (0.0, vehicle.b_w1),
                        (1.0, vehicle.b_w2),
                        (2.0, vehicle.b_c),
                        (3.0, vehicle.b_c2),
                        (4.0, vehicle.b_c3),
                        (5.0, vehicle.b_w1b),
                        (6.0, vehicle.b_w2b),
                    ];
                    collide_with_vehicle_atoms(
                        state,
                        world,
                        events,
                        clock,
                        &atoms,
                        WHOLE_SPEED,
                        center,
                    )?;
                }
                if kind == LEGGED_VEHICLE {
                    let atoms = [
                        (0.0, vehicle.b_w1),
                        (1.0, vehicle.b_w2),
                        (2.0, vehicle.b_p1),
                        (3.0, vehicle.b_p2),
                        (4.0, vehicle.b_p3),
                        (5.0, vehicle.b_w1b),
                        (6.0, vehicle.b_w2b),
                    ];
                    collide_with_vehicle_atoms(
                        state, world, events, clock, &atoms, HALF_SPEED, center,
                    )?;
                }
            }
        }
        state.i3 += 1.0;
    }
    Some(())
}

/// `for(i4=0;i4<atoms.length;i4++)` with one `if(i4==n)i2=atom` per
/// entry, then the contact with atom `i2`.
///
/// Original: loops in `$0Мpеol`, game/scripts/frame2.js:36183–36205,
/// 36225–36255 and 36257–36287
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
fn collide_with_vehicle_atoms(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
    atoms: &[(f64, Option<f64>)],
    speed_divisor: f64,
    center: &mut Center,
) -> Option<()> {
    let count = index_value(atoms.len())?;
    state.i4 = 0.0;
    while state.i4 < count {
        for (number, atom) in atoms {
            if state.i4 == *number {
                state.i2 = (*atom)?;
            }
        }
        collide_with_vehicle_atom(state, world, events, clock, speed_divisor, center)?;
        state.i4 += 1.0;
    }
    Some(())
}

/// Vehicle atom `i2`: a box of its radius around it, widened by its speed
/// divided by `speed_divisor`, which moves the character with it.
///
/// Original: blocks in `$0Мpеol`, game/scripts/frame2.js:36190–36204,
/// 36210–36222, 36242–36254 and 36274–36286
fn collide_with_vehicle_atom(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
    speed_divisor: f64,
    center: &mut Center,
) -> Option<()> {
    let atom = state.i2;
    let atoms = &world.atoms;
    state.x4 = element(&atoms.atox, atom)?;
    state.y4 = element(&atoms.atoy, atom)?;
    let horizontal = element(&atoms.ax, atom)?;
    let vertical = element(&atoms.ay, atom)?;
    let radius = element(&atoms.arad, atom)?;
    let mover = character(state, world)?;
    center.horizontal = ScriptValue::Number(
        horizontal - radius - state.player_width * mover.scale - math_abs(state.x4) / speed_divisor,
    );
    state.xx =
        horizontal + radius + state.player_width * mover.scale + math_abs(state.x4) / speed_divisor;
    center.vertical = ScriptValue::Number(
        vertical - radius + mover.sit * state.sitmax * mover.scale
            - math_abs(state.y4) / speed_divisor,
    );
    state.yy =
        vertical + radius + CHARACTER_HEIGHT * mover.scale + math_abs(state.y4) / speed_divisor;
    state.xx2 = radius * 2.0;
    state.yy2 = radius * 2.0;
    call_collision(state, world, events, clock, center)
}
