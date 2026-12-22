//! `create_vehicle`, which makes a vehicle of any kind: the code every
//! kind runs is here, each kind's branch in [`kinds`], and the first
//! pass's `vehicle` element, which makes the clip, in [`element`].
pub mod element;
pub mod kinds;
#[cfg(test)]
mod tests;

use crate::atom::{Vehicle, World, slot};
use crate::contact::State;
use crate::map_load::LoadError;
use crate::map_load::events::MapEvent;
use crate::map_load::level::{ClipRef, CratePiece, Level, VehiclePart, VehicleRecord};
use crate::map_load::vehicle::kinds::{
    Assembly, make_capsule, make_corvette, make_crate, make_drone, make_hand_holder, make_jeep,
    make_rope, make_walker,
};
use crate::projectile::put;
use alloc::string::String;
use alloc::vec::Vec;

/// The kind of a jeep, `n==0`.
///
/// Original: literal in `$lTHМTM`, game/scripts/frame2.js:15183–15183
pub const JEEP: f64 = 0.0;

/// The kind of a walker, `n==1`.
///
/// Original: literal in `$lTHМTM`, game/scripts/frame2.js:15223–15223
pub const WALKER: f64 = 1.0;

/// The kind of a life capsule, `n==2`.
///
/// Original: literal in `$lTHМTM`, game/scripts/frame2.js:15291–15291
pub const CAPSULE: f64 = 2.0;

/// The kind of a crate, `n==3`.
///
/// Original: literal in `$lTHМTM`, game/scripts/frame2.js:15333–15333
pub const CRATE: f64 = 3.0;

/// The kind of a drone, `n==4`.
///
/// Original: literal in `$lTHМTM`, game/scripts/frame2.js:15379–15379
pub const DRONE: f64 = 4.0;

/// The kind of a rope, `n==5`.
///
/// Original: literal in `$lTHМTM`, game/scripts/frame2.js:15407–15407
pub const ROPE: f64 = 5.0;

/// The kind of a hand holder, `n==6`.
///
/// Original: literal in `$lTHМTM`, game/scripts/frame2.js:15456–15456
pub const HAND_HOLDER: f64 = 6.0;

/// The kind of a corvette, `n==7`.
///
/// Original: literal in `$lTHМTM`, game/scripts/frame2.js:15472–15472
pub const CORVETTE: f64 = 7.0;

/// A vehicle clip as `create_vehicle` receives it: the properties its
/// maker set before the call.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VehicleClip {
    /// `x` and `y`.
    pub position: (f64, f64),
    /// `tox` and `toy`, which the first pass sets (frame2.js:11409–11410);
    /// `None` while `undefined`, as on a hand holder.
    pub speed: Option<(f64, f64)>,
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
        crate_pieces: Vec::new(),
        parts: Vec::new(),
    };
    create_vehicle_from_clip(state, world, level, clip, kind, side, events)
}

/// Make the vehicle `kind` facing `side` from `clip`, as
/// `vehicles[vehiclestotal]`, and count it.
///
/// `idd`, `dead`, `master`, the weapons, `side`, `ecosystem`, `io`,
/// `nick`, `voice_channel` and `shown` are set by 15160–15179 for every
/// kind; `gotoAndStop(2)` (15162) runs a crate clip's frame logic, which
/// shows its pieces (game/scripts/spritesheets.js:1894–1900). `hea`,
/// `hmax`, `attached`, `resttim` and the atoms and constraints are
/// `undefined`, here NaN, until a kind's branch sets them; `riders`
/// (`$TIcоAe`) is `undefined` for every kind but the hand holder (15509)
/// and is modeled as empty. A kind that no branch tests, the first
/// pass's -1 for an unknown model, runs only the common code.
///
/// # Errors
/// [`LoadError::Thrown`] where a jeep's clip has no wheel clips;
/// [`LoadError::Unrepresentable`] where a slot, an atom or a constraint
/// cannot be made.
///
/// Original: `$lTHМTM`, game/scripts/frame2.js:15158–15578
/// Flash: `create_vehicle`, `flash/pb2_re34_fla/MainTimeline.as:15685`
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
    let at = slot(index).ok_or(LoadError::Unrepresentable(15161))?;
    let mut record = VehicleRecord {
        frame: 2.0,
        weapons: [-1.0; 3],
        nickname: String::new(),
        voice_channel_null: true,
        holder_methods: false,
        tox: clip.speed.map(|(tox, _)| tox),
        toy: clip.speed.map(|(_, toy)| toy),
        crate_pieces: clip.crate_pieces,
        parts: clip.parts,
    };
    for piece in &mut record.crate_pieces {
        piece.visible = true;
    }
    let mut vehicle = new_vehicle(index, kind, side, clip.position);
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
        .ok_or(LoadError::Unrepresentable(15161))?;
    put(&mut level.vehicles, at, VehicleRecord::default(), record)
        .ok_or(LoadError::Unrepresentable(15161))?;
    state.vehiclestotal += 1.0;
    Ok(())
}

/// The vehicle as 15160–15179 leave it: the properties every kind sets,
/// `x` and `y` from its maker, and NaN for every property still
/// `undefined`.
fn new_vehicle(index: f64, kind: f64, side: f64, place: (f64, f64)) -> Vehicle {
    Vehicle {
        idd: index,
        typ: kind,
        dead: false,
        master: -1.0,
        side,
        ecosystem: false,
        io: true,
        shown: true,
        position_horizontal: place.0,
        position_vertical: place.1,
        hea: f64::NAN,
        hmax: f64::NAN,
        attached: f64::NAN,
        resttim: f64::NAN,
        lastgun: f64::NAN,
        riders: Vec::new(),
        b_c: f64::NAN,
        b_c1: f64::NAN,
        b_c2: f64::NAN,
        b_c3: f64::NAN,
        b_w1: f64::NAN,
        b_w2: f64::NAN,
        b_w1b: f64::NAN,
        b_w2b: f64::NAN,
        b_p1: f64::NAN,
        b_p2: f64::NAN,
        b_p3: f64::NAN,
        b_lt: f64::NAN,
        b_rt: f64::NAN,
        b_lb: f64::NAN,
        b_rb: f64::NAN,
        b_lt2: f64::NAN,
        b_rt2: f64::NAN,
        b_lb2: f64::NAN,
        b_rb2: f64::NAN,
        b_c0: f64::NAN,
        b_c4: f64::NAN,
        b_c5: f64::NAN,
        b_c6: f64::NAN,
        b_c7: f64::NAN,
        b_c8: f64::NAN,
        b_c9: f64::NAN,
        ch_cross: f64::NAN,
        ch_cross2: f64::NAN,
        ch_leg1upper: f64::NAN,
        ch_leg1lower: f64::NAN,
        ch_leg2upper: f64::NAN,
        ch_leg2lower: f64::NAN,
        ch_t0: f64::NAN,
        ch_t1: f64::NAN,
        ch_t2: f64::NAN,
        ch_t3: f64::NAN,
        ch_t4: f64::NAN,
        ch_t5: f64::NAN,
        ch_t6: f64::NAN,
        ch_t7: f64::NAN,
        move_state: f64::NAN,
        move_height: f64::NAN,
        jump_state: f64::NAN,
        jump_state2: f64::NAN,
        corpse_h: f64::NAN,
        deadtim: f64::NAN,
        grabtim: f64::NAN,
    }
}
