//! `create_vehicle`, translated for the hand holders the loader places at
//! box and door corners. The other kinds stop with
//! [`LoadError::Untranslated`].
use crate::atom::{Vehicle, World, slot};
use crate::contact::State;
use crate::map_load::LoadError;
use crate::map_load::events::MapEvent;
use crate::map_load::level::{ClipRef, Level, VehicleRecord};
use crate::projectile::put;
use alloc::string::String;
use alloc::vec::Vec;

/// The kind of a hand holder, `n==6`.
///
/// Original: literal in `$lTHМTM`, game/scripts/frame2.js:15456–15456
pub const HAND_HOLDER: f64 = 6.0;

/// Health of a hand holder.
///
/// Original: literal in `$lTHМTM`, game/scripts/frame2.js:15458–15458
const HAND_HOLDER_HEALTH: f64 = 70.0;

/// First line of each kind's branch that is not translated: kinds 0 to
/// 5, then 7.
///
/// Original: `$lTHМTM`, game/scripts/frame2.js:15183–15498
const UNTRANSLATED_KINDS: [(f64, u32); 7] = [
    (0.0, 15183),
    (1.0, 15223),
    (2.0, 15291),
    (3.0, 15333),
    (4.0, 15379),
    (5.0, 15407),
    (7.0, 15472),
];

/// Make the vehicle `kind` facing `side` at the clip's position, as
/// `vehicles[vehiclestotal]`, and count it. The clip is
/// `vehicles[vehiclestotal]` before it is made.
///
/// # Errors
/// [`LoadError::Untranslated`] for a kind other than a hand holder.
///
/// # Incomplete
/// Only the hand holder, kind 6 (frame2.js:15456–15470), and the code
/// every kind runs (15160–15181, 15500–15577) are translated; the
/// branches of kinds 0 to 5 and 7 (15183–15455, 15472–15498) are not, and
/// stop with [`LoadError::Untranslated`] at their first line.
///
/// Original: `$lTHМTM`, game/scripts/frame2.js:15158–15182
/// Original: `$lTHМTM`, game/scripts/frame2.js:15456–15471
/// Original: `$lTHМTM`, game/scripts/frame2.js:15499–15578
/// Flash: `create_vehicle`, `flash/pb2_re34_fla/MainTimeline.as:15685`
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
pub(crate) fn create_vehicle(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    place: (f64, f64),
    kind: f64,
    side: f64,
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    let index = state.vehiclestotal;
    let at = slot(index).ok_or(LoadError::Unrepresentable(15161))?;
    let mut record = VehicleRecord {
        idd: index,
        frame: 2.0,
        master: -1.0,
        weapons: [-1.0; 3],
        side,
        nickname: String::new(),
        voice_channel_null: true,
        active_flag: true,
        position_horizontal: place.0,
        position_vertical: place.1,
        ..VehicleRecord::default()
    };
    let mut vehicle = Vehicle {
        typ: kind,
        dead: false,
        ecosystem: false,
        io: true,
        hea: f64::NAN,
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
    };
    for (untranslated, line) in UNTRANSLATED_KINDS {
        if kind == untranslated {
            return Err(LoadError::Untranslated(line));
        }
    }
    if kind == HAND_HOLDER {
        vehicle.hea = HAND_HOLDER_HEALTH;
        record.hmax = HAND_HOLDER_HEALTH;
        record.attached = -1.0;
        if !state.hints {
            events.push(MapEvent::VehicleOriginHidden(ClipRef::Vehicle(at)));
        }
        events.push(MapEvent::VehicleGuiHidden(ClipRef::Vehicle(at)));
        record.resttim = 0.0;
    }
    if state.mp_mode {
        events.push(MapEvent::VehicleGuiHidden(ClipRef::Vehicle(at)));
    }
    if kind == HAND_HOLDER {
        record.holders = Some(Vec::new());
    }
    put(&mut world.vehicles, at, Vehicle::default(), vehicle)
        .ok_or(LoadError::Unrepresentable(15161))?;
    put(&mut level.vehicles, at, VehicleRecord::default(), record)
        .ok_or(LoadError::Unrepresentable(15161))?;
    state.vehiclestotal += 1.0;
    Ok(())
}
