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
    /// `$Т1cоO1`, which a crate clip's assembly sets to its number of
    /// pieces (game/scripts/spritesheets.js:1886); NaN while `undefined`,
    /// as on every other clip.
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
/// `gotoAndStop(2)` (15162) runs a crate clip's frame logic, which shows
/// its pieces (game/scripts/spritesheets.js:1894–1900). `nick` and
/// `voice_channel` are in the [`VehicleRecord`]. A kind that no branch
/// tests, the first pass's -1 for an unknown model, runs only the common
/// code.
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
        nickname: String::new(),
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
        .ok_or(LoadError::Unrepresentable(15161))?;
    put(&mut level.vehicles, at, VehicleRecord::default(), record)
        .ok_or(LoadError::Unrepresentable(15161))?;
    state.vehiclestotal += 1.0;
    Ok(())
}

/// The opacity of a clip its maker has not changed, `this.alpha=1` in
/// the clip's constructor: `create_vehicle` never sets the vehicle's
/// `alpha`, nor the assembly its crate pieces'.
///
/// Original: `MovieClip`, game/scripts/flash.js:695–695
const NEW_CLIP_ALPHA: f64 = 1.0;

/// `-1`, no gun, in `wep0`, `wep1` and `wep2`.
///
/// Original: literal in `$lTHМTM`, game/scripts/frame2.js:15167–15169
const NO_GUN: f64 = -1.0;

/// `-1`, no driver, in `master`.
///
/// Original: literal in `$lTHМTM`, game/scripts/frame2.js:15166–15166
const NO_MASTER: f64 = -1.0;

/// The frame `gotoAndStop(2)` shows before a kind's branch runs.
///
/// Original: literal in `$lTHМTM`, game/scripts/frame2.js:15162–15162
const FIRST_FRAME: f64 = 2.0;

/// The vehicle as 15160–15179 leave it, before a kind's branch.
///
/// Set there: `idd` (`$MeсНе`, 15160), `current_frame` 2
/// (`gotoAndStop(2)`, 15162), `typ` (`$eрlсe`, 15164), `dead`
/// (`$оeoТе`) false (15165), `master` -1 (15166), `wep0`, `wep1` and
/// `wep2` -1 (15167–15169), `side` (15171), `ecosystem` false (15173),
/// `io` true (15174) and `shown` (`$peрНo`) true (15179). `x` and `y`
/// are the clip's, set by its maker (frame2.js:11407–11408 for the first
/// pass), and `alpha` is the new clip's 1 (game/scripts/flash.js:695).
///
/// `undefined` until a kind's branch sets it, modeled as main's tick
/// code reads it: NaN for the numbers `hea`, `hmax`, `attached`,
/// `resttim`, `lastgun` (set only by `put_in_car`, 14758), the atoms,
/// `ch_cross`, `ch_cross2`, `ch_legs`, `corners2`, `ch_t`,
/// `rope_atoms`, the walker's state, `grabtim` and `grab_position`
/// (`$ОI0eOО`, set by the rope's tick, 39959); `None` for each of
/// `corners`. `b_c` is NaN for `undefined`, so `b_c_undefined`, which
/// only a dead box sets (39540), is false. `riders` (`$TIcоAe`) is
/// `undefined` for every kind but the hand holder (15509) and is
/// modeled as empty. `debris_count`, `debris` and `debris_atoms` are the
/// clip's (see [`create_vehicle_from_clip`]); no debris atom exists
/// before a box breaks, so `debris_atoms` is empty.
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
        b_c: f64::NAN,
        b_c_undefined: false,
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
        corners: [None; 4],
        corners2: [f64::NAN; 4],
        rope_atoms: [f64::NAN; 7],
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
    }
}
