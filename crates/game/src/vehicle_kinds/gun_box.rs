//! The gun box, vehicle kind 3 (frame2.js:39499–39722): a crate that
//! grabs up to three loose guns while its grab time lasts and carries
//! them, and breaks into debris that lets them go when its health runs
//! out.
use crate::atom::{World, slot};
use crate::atom_life::dispose_atom;
use crate::contact::{Event, Events, State};
use crate::frame::FrameLocals;
use crate::physics::math_abs;
use crate::projectile::{PointShape, create_point};
use crate::script_value::{ScriptValue, read};
use crate::vehicle_kinds::{
    VehicleSound, gun, gun_mut, hold_gun_subject, number, number_mut, set_atom_state,
    set_sleep_time, snap_bone, vehicle, vehicle_mut,
};
use pb2_js_number::{js_atan2, js_sin};

/// Frame of a broken box's clip.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:39511–39511
const BROKEN_FRAME: f64 = 2.0;

/// Frame of a whole box's clip.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:39675–39675
const WHOLE_FRAME: f64 = 1.0;

/// Range of a debris atom's speed around 0, its radius and its material.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:39517–39519
const DEBRIS_POINT: (f64, f64, f64) = (20.0, 0.0, 9.0);

/// Least speed of a released gun's atoms and the range a draw adds.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:39556–39559
const RELEASE_SPEED: (f64, f64) = (-3.0, 6.0);

/// Reach of a box for loose guns to each side, above and below.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:39611–39611
const GRAB_REACH: f64 = 100.0;

/// Turn of the box clip at heading 0, in degrees, and degrees per half
/// turn.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:39682–39682
const BOX_TURN: (f64, f64) = (180.0, 180.0);

/// Turn of a debris clip per unit of its atom's speed, the speed below
/// which it settles, how fast it settles, and its fade per tick.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:39695–39718
const DEBRIS_TURN: (f64, f64, f64, f64) = (4.0, 1.0, 10.0, 0.01);

/// One of the box's three guns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GunSlot {
    /// `wep0`.
    First,
    /// `wep1`.
    Second,
    /// `wep2`.
    Third,
}

const SLOTS: [GunSlot; 3] = [GunSlot::First, GunSlot::Second, GunSlot::Third];

fn held(world: &World, index: f64, gun_slot: GunSlot) -> Option<f64> {
    let found = vehicle(world, index)?;
    Some(match gun_slot {
        GunSlot::First => found.wep0,
        GunSlot::Second => found.wep1,
        GunSlot::Third => found.wep2,
    })
}

fn set_held(world: &mut World, index: f64, gun_slot: GunSlot, gun_index: f64) -> Option<()> {
    let found = vehicle_mut(world, index)?;
    match gun_slot {
        GunSlot::First => found.wep0 = gun_index,
        GunSlot::Second => found.wep1 = gun_index,
        GunSlot::Third => found.wep2 = gun_index,
    }
    Some(())
}

/// The corner atom `b_lt`, `b_rt`, `b_lb` or `b_rb` (0 to 3); `None`
/// where it holds `undefined`, which only a broken box, past these
/// reads, does.
#[expect(
    clippy::option_option,
    reason = "The outer `None` is a missing object, the inner the original's `undefined`"
)]
fn corner(world: &World, index: f64, number: usize) -> Option<Option<f64>> {
    vehicle(world, index)?.corners.get(number).copied()
}

/// A box's tick: it breaks or grabs and carries its guns; a whole box
/// takes its middle atom's position and its heading, a broken one moves
/// its debris.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:39499–39722
pub fn update_gun_box(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    locals: &mut FrameLocals,
    index: f64,
) -> Option<()> {
    if vehicle(world, index)?.hea <= 0.0 {
        if !vehicle(world, index)?.dead {
            break_open(state, world, events, locals, index)?;
        }
    } else {
        grab_guns(state, world, locals, index)?;
    }
    place(state, world, events, index)
}

/// The box breaks: its sound and broken clip, a debris atom thrown by two
/// draws from each debris clip, its own atoms disposed and forgotten, and
/// its guns let go by four draws each. The global `n2` and the frame's
/// local `i2` are the loop variables.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:39506–39596
#[expect(
    clippy::float_cmp,
    reason = "The original compares the guns loosely, both numbers"
)]
fn break_open(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    locals: &mut FrameLocals,
    index: f64,
) -> Option<()> {
    let found = vehicle_mut(world, index)?;
    found.dead = true;
    crate::positioned_sound::place_sound(
        state,
        events,
        found.position_horizontal,
        found.position_vertical,
        crate::positioned_sound::Listing::Listed,
    )?;
    events.push(Event::PlayVehicleSound(
        VehicleSound::BoxDie,
        found.position_horizontal,
        found.position_vertical,
    ));
    events.push(Event::VehicleRotation(index, 0.0));
    found.current_frame = BROKEN_FRAME;
    events.push(Event::VehicleFrame(index, BROKEN_FRAME));
    show_debris(world, index)?;
    let (speed_range, radius, material) = DEBRIS_POINT;
    let owner = state.owner_base_vehicles + index;
    state.n2 = 0.0;
    while state.n2 < vehicle(world, index)?.debris_count {
        let piece = crate::atom::slot(state.n2)?;
        let found = vehicle(world, index)?;
        let clip = found.debris.get(piece)?;
        let horizontal = found.position_horizontal + clip.position_horizontal;
        let vertical = found.position_vertical + clip.position_vertical;
        let speed_horizontal = (state.random()? - 0.5) * speed_range;
        let speed_vertical = (state.random()? - 0.5) * speed_range;
        let shape = PointShape {
            speed_horizontal,
            speed_vertical,
            radius,
            round: false,
            material,
            owner,
        };
        let atom = create_point(state, world, horizontal, vertical, shape)?;
        let atoms = &mut vehicle_mut(world, index)?.debris_atoms;
        if atoms.len() <= piece {
            atoms.resize(piece.checked_add(1)?, None);
        }
        *atoms.get_mut(piece)? = Some(atom);
        state.n2 += 1.0;
    }
    let body = vehicle(world, index)?.b_c;
    dispose_atom(state, world, body)?;
    for number_of_corner in 0..4 {
        let atom = corner(world, index, number_of_corner)?;
        dispose_atom(state, world, atom)?;
    }
    vehicle_mut(world, index)?.b_c = None;
    for number_of_corner in 0..4 {
        *vehicle_mut(world, index)?
            .corners
            .get_mut(number_of_corner)? = None;
    }
    for gun_slot in SLOTS {
        let gun_index = held(world, index, gun_slot)?;
        if gun_index != -1.0 {
            locals.second_loop_index = Some(gun_index);
            release(state, world, gun_index)?;
        }
    }
    Some(())
}

/// The broken frame's logic, which `gotoAndStop(2)` runs before it
/// returns (game/scripts/flash.js:993–1017, spritesheets.js:420–421):
/// its drawing is cleared and each debris clip `"g"+i` below `$Т1cоO1`
/// shows; a missing clip throws.
///
/// Original: frame 2 of the box's frame logic, game/scripts/spritesheets.js:1894–1900
fn show_debris(world: &mut World, index: f64) -> Option<()> {
    let found = vehicle_mut(world, index)?;
    let mut piece = 0.0;
    while piece < found.debris_count {
        found.debris.get_mut(slot(piece)?)?.visible = true;
        piece += 1.0;
    }
    Some(())
}

/// A gun of the broken box is free again, awake and shown, its atoms
/// thrown by four draws.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:39548–39561
fn release(state: &mut State, world: &mut World, gun_index: f64) -> Option<()> {
    let freed = gun_mut(world, gun_index)?;
    freed.picken_by = -1.0;
    freed.forcars = false;
    let (grip, muzzle) = (freed.b_p1, freed.b_p2);
    set_atom_state(world, grip, ScriptValue::Boolean(true))?;
    set_sleep_time(world, grip, ScriptValue::Number(0.0))?;
    set_atom_state(world, muzzle, ScriptValue::Boolean(true))?;
    set_sleep_time(world, muzzle, ScriptValue::Number(0.0))?;
    let (least, range) = RELEASE_SPEED;
    *number_mut(&mut world.atoms.atox, grip)? = least + state.random()? * range;
    *number_mut(&mut world.atoms.atoy, grip)? = least + state.random()? * range;
    *number_mut(&mut world.atoms.atox, muzzle)? = least + state.random()? * range;
    *number_mut(&mut world.atoms.atoy, muzzle)? = least + state.random()? * range;
    gun_mut(world, gun_index)?.clip.alpha = 1.0;
    Some(())
}

/// While its grab time lasts, the box takes the first loose gun near it
/// into its first empty slot, hidden; then each gun it holds lies
/// between its top left and bottom right corners. `mc2` is each gun.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:39601–39672
#[expect(
    clippy::float_cmp,
    reason = "The original compares the guns loosely, both numbers"
)]
fn grab_guns(
    state: &mut State,
    world: &mut World,
    locals: &mut FrameLocals,
    index: f64,
) -> Option<()> {
    if vehicle(world, index)?.grabtim > 0.0 {
        vehicle_mut(world, index)?.grabtim -= 1.0;
        if held(world, index, GunSlot::First)? == -1.0 {
            grab_gun(state, world, locals, index, GunSlot::First)?;
        } else if held(world, index, GunSlot::Second)? == -1.0 {
            grab_gun(state, world, locals, index, GunSlot::Second)?;
        } else if held(world, index, GunSlot::Third)? == -1.0 {
            grab_gun(state, world, locals, index, GunSlot::Third)?;
        }
    }
    for gun_slot in SLOTS {
        let gun_index = held(world, index, gun_slot)?;
        if gun_index != -1.0 {
            hold_gun_subject(state, gun_index)?;
            let carried = gun(world, gun_index)?;
            let (grip, muzzle) = (carried.b_p1, carried.b_p2);
            let left_top = corner(world, index, 0)?;
            snap_bone(state, world, grip, left_top)?;
            let right_bottom = corner(world, index, 3)?;
            snap_bone(state, world, muzzle, right_bottom)?;
        }
    }
    Some(())
}

/// The first loose gun, not for vehicles, within 100 units goes into the
/// slot, hidden and marked for vehicles. The loop variable is the
/// frame's local `i2`.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:39607–39619
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original loose comparisons of numbers and nested tests"
)]
fn grab_gun(
    state: &State,
    world: &mut World,
    locals: &mut FrameLocals,
    index: f64,
    gun_slot: GunSlot,
) -> Option<()> {
    let mut gun_index = 0.0;
    locals.second_loop_index = Some(gun_index);
    while gun_index < state.gunstotal && held(world, index, gun_slot)? == -1.0 {
        let found = gun(world, gun_index)?;
        if found.io {
            if !found.forcars {
                if found.picken_by == -1.0 {
                    let near = vehicle(world, index)?;
                    let is_in_reach = found.position_horizontal
                        > near.position_horizontal - GRAB_REACH
                        && found.position_horizontal < near.position_horizontal + GRAB_REACH
                        && found.position_vertical > near.position_vertical - GRAB_REACH
                        && found.position_vertical < near.position_vertical + GRAB_REACH;
                    if is_in_reach {
                        let taken = gun_mut(world, gun_index)?;
                        taken.picken_by = index;
                        taken.forcars = true;
                        taken.clip.alpha = 0.0;
                        set_held(world, index, gun_slot, gun_index)?;
                    }
                }
            }
        }
        gun_index += 1.0;
        locals.second_loop_index = Some(gun_index);
    }
    Some(())
}

/// A whole box takes its middle atom's position and turns with its
/// bottom edge; a broken one moves each shown debris clip with its atom,
/// turning it with its speed and settling it when slow, and fades out the
/// pieces at rest, disposing their atoms. `xx2` is the heading; the
/// global `n2` the loop variable.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:39675–39721
fn place(state: &mut State, world: &mut World, events: &mut Events, index: f64) -> Option<()> {
    if vehicle(world, index)?.current_frame == WHOLE_FRAME {
        let body = vehicle(world, index)?.b_c;
        let horizontal = number(&world.atoms.ax, body)?;
        let vertical = number(&world.atoms.ay, body)?;
        let found = vehicle_mut(world, index)?;
        found.position_horizontal = horizontal;
        found.position_vertical = vertical;
        let (left_bottom, right_bottom) = (corner(world, index, 2)?, corner(world, index, 3)?);
        let atoms = &world.atoms;
        state.xx2 = js_atan2(
            number(&atoms.ax, left_bottom)? - number(&atoms.ax, right_bottom)?,
            number(&atoms.ay, left_bottom)? - number(&atoms.ay, right_bottom)?,
        );
        let (at_zero, half_turn) = BOX_TURN;
        events.push(Event::VehicleRotation(
            index,
            at_zero - state.xx2 / core::f64::consts::PI * half_turn,
        ));
    } else {
        state.n2 = 0.0;
        while state.n2 < vehicle(world, index)?.debris_count {
            move_debris(state, world, index)?;
            state.n2 += 1.0;
        }
    }
    Some(())
}

/// Debris piece `n2` of a broken box.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:39687–39720
#[expect(clippy::collapsible_else_if, reason = "Keep the original branches")]
fn move_debris(state: &mut State, world: &mut World, index: f64) -> Option<()> {
    let piece = crate::atom::slot(state.n2)?;
    let found = vehicle(world, index)?;
    if !found.debris.get(piece)?.visible {
        return Some(());
    }
    let atom = (*found.debris_atoms.get(piece)?)?;
    let horizontal = number(&world.atoms.ax, atom)? - found.position_horizontal;
    let vertical = number(&world.atoms.ay, atom)? - found.position_vertical;
    let (per_speed, slow, settle, fade) = DEBRIS_TURN;
    let gspeed = state.gspeed;
    let speed_horizontal = number(&world.atoms.atox, atom)?;
    let speed_vertical = number(&world.atoms.atoy, atom)?;
    let is_asleep = read(&world.atoms.aio, atom).loosely_equals_boolean(false);
    let clip = vehicle_mut(world, index)?.debris.get_mut(piece)?;
    clip.position_horizontal = horizontal;
    clip.position_vertical = vertical;
    clip.rotation += speed_horizontal * per_speed * gspeed;
    if math_abs(speed_horizontal + speed_vertical) < slow {
        clip.rotation -=
            js_sin(clip.rotation / 180.0 * core::f64::consts::PI * 2.0) * settle * gspeed;
    }
    if is_asleep {
        if clip.alpha > 0.0 {
            clip.alpha -= fade * gspeed;
        } else {
            clip.visible = false;
            dispose_atom(state, world, atom)?;
            *vehicle_mut(world, index)?.debris_atoms.get_mut(piece)? = None;
        }
    } else {
        if clip.alpha < 1.0 {
            clip.alpha += fade * gspeed;
        }
    }
    Some(())
}
