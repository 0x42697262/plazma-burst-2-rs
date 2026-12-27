//! `create_vehicle`, which makes a vehicle of any kind: the code every
//! kind runs is here, each kind's branch in [`kinds`], and the first
//! pass's `vehicle` element, which makes the clip, in [`element`].
pub mod element;
pub mod kinds;
#[cfg(test)]
mod tests;

use crate::atom::{BarrelClip, Vehicle, World, slot};
use crate::contact::State;
use crate::map_load::LoadError;
use crate::map_load::events::MapEvent;
use crate::map_load::level::{ClipRef, CratePiece, Level, VehiclePart, VehicleRecord};
use crate::map_load::vehicle::kinds::{
    Assembly, make_capsule, make_corvette, make_crate, make_drone, make_hand_holder, make_jeep,
    make_rope, make_walker,
};
use crate::projectile::put;
use crate::site::Site;
use alloc::string::String;
use alloc::vec::Vec;

/// The kind of a jeep, `n==0`.
pub const JEEP: f64 = 0.0;

/// The kind of a walker, `n==1`.
pub const WALKER: f64 = 1.0;

/// The kind of a life capsule, `n==2`.
pub const CAPSULE: f64 = 2.0;

/// The kind of a crate, `n==3`.
pub const CRATE: f64 = 3.0;

/// The kind of a drone, `n==4`.
pub const DRONE: f64 = 4.0;

/// The kind of a rope, `n==5`.
pub const ROPE: f64 = 5.0;

/// The kind of a hand holder, `n==6`.
pub const HAND_HOLDER: f64 = 6.0;

/// The kind of a corvette, `n==7`.
pub const CORVETTE: f64 = 7.0;

/// A vehicle clip as `create_vehicle` receives it: the properties its
/// maker set before the call.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VehicleClip {
    /// `x` and `y`.
    pub position: (f64, f64),
    /// `tox` and `toy`, which the first pass sets; `None` while
    /// `undefined`, as on a hand holder.
    pub speed: Option<(f64, f64)>,
    /// `debris_count`, which a crate clip's assembly sets to its number
    /// of pieces; NaN while `undefined`, as on every other clip.
    pub debris_count: f64,
    /// The pieces of a crate clip's assembly; empty for other clips.
    pub crate_pieces: Vec<CratePiece>,
    /// The named part clips of its assembly, in `addChild` order.
    pub parts: Vec<VehiclePart>,
}

/// `create_vehicle(mc, kind, side)` for a clip at `place` whose `tox` and
/// `toy` are `undefined`: the hand holders the loader places at box and
/// door corners.
///
/// # Errors
/// As [`create_vehicle_from_clip`].
pub(crate) fn create_vehicle(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    place: (f64, f64),
    kind: f64,
    side: f64,
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    let clip = VehicleClip {
        position: place,
        speed: None,
        debris_count: f64::NAN,
        crate_pieces: Vec::new(),
        parts: Vec::new(),
    };
    create_vehicle_from_clip(state, world, level, clip, kind, side, events)
}

/// Make the vehicle `kind` facing `side` from `clip`, as
/// `vehicles[vehiclestotal]`, and count it.
///
/// [`new_vehicle`] lists what 15160–15179 set for every kind;
/// `gotoAndStop(2)` runs a crate clip's frame logic, which shows its
/// pieces. `nick` and `voice_channel` are in the [`VehicleRecord`]. A
/// kind that no branch tests, the first pass's -1 for an unknown model,
/// runs only the common code.
///
/// # Errors
/// [`LoadError::Thrown`] where a jeep's clip has no wheel clips;
/// [`LoadError::Unrepresentable`] where a slot, an atom or a constraint
/// cannot be made.
pub(crate) fn create_vehicle_from_clip(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    clip: VehicleClip,
    kind: f64,
    side: f64,
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    let index = state.vehiclestotal;
    let at = slot(index).ok_or(LoadError::Unrepresentable(Site::HandHolder))?;
    let mut record = VehicleRecord {
        nickname: String::new(),
        chat_name: None,
        destroyed_trigger: None,
        voice_channel_null: true,
        holder_methods: false,
        tox: clip.speed.map(|(tox, _)| tox),
        toy: clip.speed.map(|(_, toy)| toy),
        crate_piece_frames: clip.crate_pieces.iter().map(|piece| piece.frame).collect(),
        parts: clip.parts,
    };
    let mut vehicle = new_vehicle(index, kind, side, clip.position);
    vehicle.debris_count = clip.debris_count;
    vehicle.debris = clip
        .crate_pieces
        .iter()
        .map(|piece| BarrelClip {
            position_horizontal: piece.position_horizontal,
            position_vertical: piece.position_vertical,
            rotation: piece.rotation,
            alpha: NEW_CLIP_ALPHA,
            visible: piece.visible,
        })
        .collect();
    for piece in &mut vehicle.debris {
        piece.visible = true;
    }
    let owner = state.owner_base_vehicles + index;
    let mut assembly = Assembly {
        state: &mut *state,
        world: &mut *world,
        vehicle: &mut vehicle,
        record: &mut record,
        clip: ClipRef::Vehicle(at),
        owner,
        events: &mut *events,
    };
    if kind == JEEP {
        make_jeep(&mut assembly)?;
    } else if kind == WALKER {
        make_walker(&mut assembly)?;
    } else if kind == CAPSULE {
        make_capsule(&mut assembly)?;
    } else if kind == CRATE {
        make_crate(&mut assembly)?;
    } else if kind == DRONE {
        make_drone(&mut assembly)?;
    } else if kind == ROPE {
        make_rope(&mut assembly)?;
    } else if kind == HAND_HOLDER {
        make_hand_holder(&mut assembly);
    } else if kind == CORVETTE {
        make_corvette(&mut assembly)?;
    }
    if assembly.state.mp_mode {
        assembly
            .events
            .push(MapEvent::VehicleGuiHidden(ClipRef::Vehicle(at)));
    }
    if kind == HAND_HOLDER {
        vehicle.riders = Vec::new();
        record.holder_methods = true;
    }
    put(&mut world.vehicles, at, Vehicle::default(), vehicle)
        .ok_or(LoadError::Unrepresentable(Site::HandHolder))?;
    put(&mut level.vehicles, at, VehicleRecord::default(), record)
        .ok_or(LoadError::Unrepresentable(Site::HandHolder))?;
    state.vehiclestotal += 1.0;
    Ok(())
}

/// The opacity of a clip its maker has not changed, `this.alpha=1` in
/// the clip's constructor: `create_vehicle` never sets the vehicle's
/// `alpha`, nor the assembly its crate pieces'.
const NEW_CLIP_ALPHA: f64 = 1.0;

/// `-1`, no gun, in `wep0`, `wep1` and `wep2`.
const NO_GUN: f64 = -1.0;

/// `-1`, no driver, in `master`.
const NO_MASTER: f64 = -1.0;

/// The frame `gotoAndStop(2)` shows before a kind's branch runs.
const FIRST_FRAME: f64 = 2.0;

/// The vehicle as 15160–15179 leave it, before a kind's branch.
///
/// Set there: `idd`, `current_frame` 2 (`gotoAndStop(2)`, 15162), `typ`,
/// `dead` false, `master` -1, `wep0`, `wep1` and `wep2` -1, `side`,
/// `ecosystem` false, `io` true and `shown` true. `x` and `y` are the
/// clip's, set by its maker (for the first pass), and `alpha` is the new
/// clip's 1.
///
/// `undefined` until a kind's branch sets it, modeled as main's tick
/// code reads it: NaN for the numbers `hea`, `hmax`, `attached`,
/// `resttim`, `lastgun` (set only by `put_in_car`, 14758), `ch_cross`,
/// `ch_cross2`, `ch_legs`, `ch_t`, the walker's state, `grabtim` and
/// `grab_position` (set by the rope's tick); `None` for every atom id
/// (`b_c` to `b_p3`, `corners`, `corners2` and `rope_atoms`). `riders`
/// is `undefined` for every kind but the hand holder and is modeled as
/// empty. `debris_count`, `debris` and `debris_atoms` are the clip's
/// (see [`create_vehicle_from_clip`]); no debris atom exists before a
/// box breaks, so `debris_atoms` is empty. The clip and its parts
/// `carbody` and `cap_t` are new clips, at rotation 0.
fn new_vehicle(index: f64, kind: f64, side: f64, place: (f64, f64)) -> Vehicle {
    Vehicle {
        idd: index,
        current_frame: FIRST_FRAME,
        typ: kind,
        dead: false,
        master: NO_MASTER,
        wep0: NO_GUN,
        wep1: NO_GUN,
        wep2: NO_GUN,
        side,
        ecosystem: false,
        io: true,
        shown: true,
        position_horizontal: place.0,
        position_vertical: place.1,
        alpha: NEW_CLIP_ALPHA,
        hea: f64::NAN,
        hmax: f64::NAN,
        attached: f64::NAN,
        resttim: f64::NAN,
        lastgun: f64::NAN,
        riders: Vec::new(),
        b_c: None,
        b_c1: None,
        b_c2: None,
        b_c3: None,
        b_w1: None,
        b_w2: None,
        b_w1b: None,
        b_w2b: None,
        b_p1: None,
        b_p2: None,
        b_p3: None,
        corners: [None; 4],
        corners2: [None; 4],
        rope_atoms: [None; 7],
        ch_cross: f64::NAN,
        ch_cross2: f64::NAN,
        ch_legs: [f64::NAN; 4],
        ch_t: [f64::NAN; 8],
        move_state: f64::NAN,
        move_height: f64::NAN,
        jump_state: f64::NAN,
        jump_state2: f64::NAN,
        corpse_h: f64::NAN,
        deadtim: f64::NAN,
        grabtim: f64::NAN,
        grab_position: f64::NAN,
        debris_count: f64::NAN,
        debris: Vec::new(),
        debris_atoms: Vec::new(),
        rotation: 0.0,
        carbody_rotation: 0.0,
        cap_t_rotation: 0.0,
    }
}
