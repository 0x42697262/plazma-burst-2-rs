//! The logic of the vehicle kinds 0 to 5 and 7 in the vehicle loop of the
//! game loop: the car (kind 0), the walker (kind 1), the capsule (kind 2),
//! the gun box (kind 3), the drone and the corvette (kinds 4 and 7) and
//! the rope (kind 5). Each runs once per tick for a vehicle in use near
//! the view, from [`crate::vehicle`]; the ledge (kind 6) lives there. The
//! clips each kind places are events; the atoms, constraints, guns and
//! drivers it moves are state.
//!
//! Getting in and out of a vehicle (`put_in_car`, `putout_car`) is in
//! [`seat`], the explosion of a destroyed vehicle in [`blast`].
use crate::atom::{ElementKey, Vehicle, World, element, slot};
use crate::bone::turn_bone3;
use crate::contact::{Events, Player, State, Subject};
use crate::frame::FrameLocals;
use crate::integration::Gun;
use crate::script_value::{ScriptValue, write};
use pb2_js_number::{js_cos, js_sin};

pub mod blast;
pub mod capsule;
pub mod car;
pub mod drone;
pub mod gun_box;
pub mod rope;
pub mod seat;
pub mod walker;
pub mod walker_stride;

/// Power passed to every `turn_bone3` of the kinds; `turn_bone3` does not
/// read it.
const BONE_POWER: f64 = 1.0;

/// Owner of the vehicle's explosion, `-1`: no player.
pub(crate) const NO_OWNER: f64 = -1.0;

/// The vehicle kinds' globals the rest of the game does not use.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VehicleKinds {
    /// `x3`: the walker's stride, horizontal.
    pub x3: f64,
    /// `y3`: the walker's stride, vertical.
    pub y3: f64,
}

/// A sound of [`crate::contact::Event::PlayVehicleSound`], by its class.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VehicleSound {
    /// `steel_hard`: a car is destroyed.
    SteelHard,
    /// `walker_die`.
    WalkerDie,
    /// `walker_phase1`: a walker's first step.
    WalkerPhase1,
    /// `walker_phase2`: a walker's second step.
    WalkerPhase2,
    /// `box_die`.
    BoxDie,
    /// `drone_die`.
    DroneDie,
    /// `corvett_die`.
    CorvettDie,
    /// `explode1`.
    Explode1,
    /// `explode2`.
    Explode2,
    /// `explode_underwater`.
    ExplodeUnderwater,
}

impl VehicleSound {
    /// The library's id of the sound.
    #[must_use]
    pub const fn library_name(self) -> &'static str {
        match self {
            Self::SteelHard => "steel_hard",
            Self::WalkerDie => "walker_die",
            Self::WalkerPhase1 => "walker_phase1",
            Self::WalkerPhase2 => "walker_phase2",
            Self::BoxDie => "box_die",
            Self::DroneDie => "drone_die",
            Self::CorvettDie => "corvett_die",
            Self::Explode1 => "explode1",
            Self::Explode2 => "explode2",
            Self::ExplodeUnderwater => "explode_underwater",
        }
    }
}

/// A text color of [`crate::contact::Event::VehicleNameColor`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameColor {
    /// `color_player`: the local player drives.
    Player,
    /// `color_friendly`: a teammate drives.
    Friendly,
    /// `color_enemy`: an enemy drives.
    Enemy,
    /// `no_driver`: nobody drives.
    Empty,
}

/// `getTimer()`, which the explosion of a destroyed vehicle and its
/// callees read where the original reads it.
pub type Clock<'call> = dyn Fn() -> f64 + 'call;

/// Where a vehicle's gun points from its anchor atom: along the driver's
/// aim or against the vehicle's own heading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Aim {
    /// `ax[anchor]+Math.sin(angle)*len2`.
    Along,
    /// `ax[anchor]-Math.sin(angle)*len2`.
    Against,
}

/// The box around a vehicle in which it takes a gun for vehicles: the
/// reach to each side, above and below.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct GunReach {
    pub(crate) side: f64,
    pub(crate) above: f64,
    pub(crate) below: f64,
}

pub(crate) fn vehicle(world: &World, index: f64) -> Option<&Vehicle> {
    world.vehicles.get(slot(index)?)
}

pub(crate) fn vehicle_mut(world: &mut World, index: f64) -> Option<&mut Vehicle> {
    world.vehicles.get_mut(slot(index)?)
}

pub(crate) fn character(world: &World, index: f64) -> Option<&Player> {
    world.mens.get(slot(index)?)
}

pub(crate) fn character_mut(world: &mut World, index: f64) -> Option<&mut Player> {
    world.mens.get_mut(slot(index)?)
}

pub(crate) fn gun(world: &World, index: f64) -> Option<&Gun> {
    world.guns.get(slot(index)?)
}

pub(crate) fn gun_mut(world: &mut World, index: f64) -> Option<&mut Gun> {
    world.guns.get_mut(slot(index)?)
}

/// An atom array's element; `None` where the atom names no element.
pub(crate) fn number(list: &[f64], atom: impl ElementKey) -> Option<f64> {
    element(list, atom)
}

pub(crate) fn number_mut(list: &mut [f64], atom: impl ElementKey) -> Option<&mut f64> {
    list.get_mut(slot(atom)?)
}

/// `acollided[atom]`: `None` for `undefined`.
pub(crate) fn collided(world: &World, atom: impl ElementKey) -> Option<f64> {
    world.atoms.acollided.get(slot(atom)?).copied().flatten()
}

/// `acollided[atom]>0`.
pub(crate) fn has_collided(world: &World, atom: impl ElementKey) -> bool {
    collided(world, atom).is_some_and(|flag| flag > 0.0)
}

/// `acollided[atom]` as a condition.
pub(crate) fn is_collided(world: &World, atom: impl ElementKey) -> bool {
    collided(world, atom).is_some_and(|flag| flag != 0.0 && !flag.is_nan())
}

/// `aio[atom]=value`.
pub(crate) fn set_atom_state(
    world: &mut World,
    atom: impl ElementKey,
    value: ScriptValue,
) -> Option<()> {
    write(&mut world.atoms.aio, atom, value)
}

/// `atim[atom]=value`.
pub(crate) fn set_sleep_time(
    world: &mut World,
    atom: impl ElementKey,
    value: ScriptValue,
) -> Option<()> {
    *world.atoms.atim.get_mut(slot(atom)?)? = value;
    Some(())
}

/// Position and speed of an atom: `ax`, `ay`, `atox`, `atoy`.
pub(crate) fn atom_motion(world: &World, atom: impl ElementKey) -> Option<(f64, f64, f64, f64)> {
    Some((
        number(&world.atoms.ax, atom)?,
        number(&world.atoms.ay, atom)?,
        number(&world.atoms.atox, atom)?,
        number(&world.atoms.atoy, atom)?,
    ))
}

/// `turn_bone3(bone, ax[anchor], ay[anchor], atox[anchor], atoy[anchor], 1)`.
pub(crate) fn snap_bone(
    state: &State,
    world: &mut World,
    bone: impl ElementKey,
    anchor: impl ElementKey,
) -> Option<()> {
    let (horizontal, vertical, speed_horizontal, speed_vertical) = atom_motion(world, anchor)?;
    turn_bone3(
        state,
        world,
        bone,
        (horizontal, vertical),
        (speed_horizontal, speed_vertical),
        BONE_POWER,
    )
}

/// The gun's grip on the anchor atom, then its muzzle `len2` away along
/// `angle`, both with the anchor's speed.
pub(crate) fn hold_gun(
    state: &State,
    world: &mut World,
    gun_index: f64,
    anchor: impl ElementKey,
    angle: f64,
    aim: Aim,
) -> Option<()> {
    let grip = gun(world, gun_index)?.b_p1;
    snap_bone(state, world, grip, anchor)?;
    let held = gun(world, gun_index)?;
    let (muzzle, length) = (held.b_p2, held.len2);
    let (horizontal, vertical, speed_horizontal, speed_vertical) = atom_motion(world, anchor)?;
    let target = match aim {
        Aim::Along => (
            horizontal + js_sin(angle) * length,
            vertical + js_cos(angle) * length,
        ),
        Aim::Against => (
            horizontal - js_sin(angle) * length,
            vertical - js_cos(angle) * length,
        ),
    };
    turn_bone3(
        state,
        world,
        muzzle,
        target,
        (speed_horizontal, speed_vertical),
        BONE_POWER,
    )
}

/// A vehicle without a gun takes each free gun for vehicles in reach; the
/// loop variable is the frame's local `i2`.
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original loose comparisons of numbers and nested tests"
)]
pub(crate) fn take_vehicle_guns(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    locals: &mut FrameLocals,
    index: f64,
    reach: GunReach,
) -> Option<()> {
    let mut gun_index = 0.0;
    locals.second_loop_index = Some(gun_index);
    while gun_index < state.gunstotal {
        let found = gun(world, gun_index)?;
        if found.io {
            if found.forcars {
                if found.picken_by == -1.0 {
                    let near = vehicle(world, index)?;
                    let is_in_reach = found.position_horizontal
                        > near.position_horizontal - reach.side
                        && found.position_horizontal < near.position_horizontal + reach.side
                        && found.position_vertical > near.position_vertical - reach.above
                        && found.position_vertical < near.position_vertical + reach.below;
                    if is_in_reach {
                        gun_mut(world, gun_index)?.picken_by = index;
                        let taker = vehicle_mut(world, index)?;
                        taker.wep0 = gun_index;
                        let master = taker.master;
                        crate::weapon::changed_gun(state, world, events, master)?;
                    }
                }
            }
        }
        gun_index += 1.0;
        locals.second_loop_index = Some(gun_index);
    }
    Some(())
}

/// `mc2=guns[gun]`.
pub(crate) fn hold_gun_subject(state: &mut State, gun_index: f64) -> Option<()> {
    state.mc2 = Some(Subject::Gun(slot(gun_index)?));
    Some(())
}

/// `mc2=mens[driver]`.
pub(crate) fn hold_driver_subject(state: &mut State, driver: f64) -> Option<()> {
    state.mc2 = Some(Subject::Character(slot(driver)?));
    Some(())
}
