//! The first pass's `vehicle` element: the clip its model names, the
//! clip's assembly where it draws random numbers, `create_vehicle`, and
//! the health factors.
use crate::atom::{World, slot};
use crate::contact::State;
use crate::map_load::LoadError;
use crate::map_load::attributes::Attributes;
use crate::map_load::events::MapEvent;
use crate::map_load::first_pass::push_synonym;
use crate::map_load::level::{ClipRef, CratePiece, Level, VehiclePart};
use crate::map_load::vehicle::{
    CAPSULE, CORVETTE, CRATE, DRONE, HAND_HOLDER, JEEP, ROPE, VehicleClip, WALKER,
    create_vehicle_from_clip,
};
use alloc::vec::Vec;
use pb2_js_number::to_int32;

/// The line of `no_mouse` (`$сOoНН`), which throws on `mc` still
/// `undefined`.
///
/// Original: block in `$сOoНН`, game/scripts/frame2.js:3787–3787
const NO_MOUSE_LINE: u32 = 3787;

/// The kind of a model no test matches, `var n=-1`.
///
/// Original: literal in `$ееААT`, game/scripts/frame2.js:11359–11359
const NO_KIND: f64 = -1.0;

/// Pieces of a crate clip, `$Т1cоO1`.
///
/// Original: literal in `AssembleVehicleMovieClip`, game/scripts/spritesheets.js:1886–1886
const CRATE_PIECES: u32 = 10;

/// Position of the jeep clip's wheel `w1`, set by its assembly.
///
/// Original: block in `AssembleVehicleMovieClip`, game/scripts/spritesheets.js:1939–1940
const WHEEL_W1: (f64, f64) = (-51.1, 45.35);

/// Position of the jeep clip's wheel `w2` (`$рАеIo0`).
///
/// Original: block in `AssembleVehicleMovieClip`, game/scripts/spritesheets.js:1942–1943
const WHEEL_W2: (f64, f64) = (90.1, 45.35);

/// The rope clip's named links `ch0` to `ch8`.
///
/// Original: literal in `AssembleVehicleMovieClip`, game/scripts/spritesheets.js:1981–1983
const ROPE_LINKS: [&str; 9] = [
    "ch0", "ch1", "ch2", "ch3", "ch4", "ch5", "ch6", "ch7", "ch8",
];

/// What a vehicle clip's assembly made: a crate's pieces and the named
/// part clips.
#[derive(Debug, Default)]
struct ClipParts {
    /// `$Т1cоO1`: a crate's number of pieces; NaN, `undefined`, on the
    /// other clips.
    debris_count: f64,
    /// `g0` to `g9` of a crate.
    pieces: Vec<CratePiece>,
    /// The named part clips in `addChild` order.
    parts: Vec<VehiclePart>,
}

/// The models the element tests, in the original's order, with the
/// kind each makes.
///
/// Original: `$ееААT`, game/scripts/frame2.js:11361–11404
const MODELS: [(&str, f64); 8] = [
    ("veh_jeep", JEEP),
    ("veh_walker", WALKER),
    ("veh_capsule", CAPSULE),
    ("veh_crate", CRATE),
    ("veh_drone", DRONE),
    ("veh_rope", ROPE),
    ("veh_hh", HAND_HOLDER),
    ("veh_corvette", CORVETTE),
];

/// A vehicle element: each model test that matches makes its clip as
/// `mc`, then `no_mouse(mc)` (display only), its position and speed,
/// `idd`, its name, `create_vehicle`, and its health scaled by `hpp`
/// percent, by a quarter outside the arcade mode, and by another quarter
/// for a corvette with reduced health in single player.
///
/// A hand holder model also runs `origin.visible=false` without hints
/// (11396–11397): `origin` is no clip there but the page's
/// `window.origin` text, and the assignment to a property of a string
/// is dropped in the script's sloppy mode, so it does nothing; a dead
/// candidate.
///
/// # Errors
/// [`LoadError::Thrown`] where no model matches and `mc` is still
/// `undefined` or `null`; [`LoadError::Untranslated`] where no model
/// matches and `mc` is an earlier clip; [`LoadError::Unrepresentable`]
/// where a slot, an atom or a constraint cannot be made.
///
/// # Incomplete
/// A model that no test matches keeps the previous `mc`, a door, switch,
/// barrel or vehicle clip, which then becomes `vehicles[vehiclestotal]`
/// too (11405–11432): one object in two arrays, which the per-kind
/// vectors of [`World`] and [`Level`] cannot hold. That case stops with
/// [`LoadError::Untranslated`] at 11405.
///
/// Original: `$ееААT`, game/scripts/frame2.js:11357–11433
pub(crate) fn add_vehicle(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    attributes: &Attributes,
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    let mut kind = NO_KIND;
    let mut made: Option<(usize, ClipParts)> = None;
    let model = attributes.get("model");
    for (name, model_kind) in MODELS {
        if model.is(name) {
            let assembled = assemble_clip(state, model_kind)?;
            let at = slot(state.vehiclestotal).ok_or(LoadError::Unrepresentable(11405))?;
            state.mc = ClipRef::Vehicle(at);
            if !assembled.pieces.is_empty() {
                events.push(MapEvent::CratePiecesPlaced {
                    vehicle: ClipRef::Vehicle(at),
                    pieces: assembled.pieces.clone(),
                });
            }
            events.push(MapEvent::ClipMade(ClipRef::Vehicle(at)));
            made = Some((at, assembled));
            kind = model_kind;
            if model_kind == HAND_HOLDER && !state.hints {
                assign_to_window_origin();
            }
        }
    }
    let Some((at, assembled)) = made else {
        return match state.mc {
            ClipRef::Undefined | ClipRef::Null => Err(LoadError::Thrown(NO_MOUSE_LINE)),
            ClipRef::Character(_)
            | ClipRef::Door(_)
            | ClipRef::Switch(_)
            | ClipRef::Barrel(_)
            | ClipRef::BackgroundSprite(_)
            | ClipRef::Region(_)
            | ClipRef::WaterClip(_)
            | ClipRef::Vehicle(_)
            | ClipRef::Gun(_)
            | ClipRef::FormerGun
            | ClipRef::UnlistedGun
            | ClipRef::Decor(_)
            | ClipRef::Flare(_) => Err(LoadError::Untranslated(11405)),
        };
    };
    let clip = VehicleClip {
        position: (attributes.float("x"), attributes.float("y")),
        speed: Some((attributes.float("tox"), attributes.float("toy"))),
        debris_count: assembled.debris_count,
        crate_pieces: assembled.pieces,
        parts: assembled.parts,
    };
    push_synonym(level, &attributes.get("uid"), state.vehiclestotal)?;
    let side = attributes.float("side");
    create_vehicle_from_clip(state, world, level, clip, kind, side, events)?;
    let hpp = attributes.float("hpp");
    let vehicle = world
        .vehicles
        .get_mut(at)
        .ok_or(LoadError::Unrepresentable(11416))?;
    vehicle.hea *= hpp / 100.0;
    vehicle.hmax *= hpp / 100.0;
    if !state.arcade_game_mode {
        vehicle.hea *= 0.25;
        vehicle.hmax *= 0.25;
    }
    if !state.force_custom_map && !state.mp_mode && state.low_hps && kind == CORVETTE {
        vehicle.hea *= 0.25;
        vehicle.hmax *= 0.25;
    }
    Ok(())
}

/// `origin.visible=false` on the page's `window.origin` text: dropped
/// in sloppy mode, so it does nothing (frame2.js:11396–11397).
const fn assign_to_window_origin() {}

/// What a vehicle clip's assembly makes (game/scripts/flash.js:212–216,
/// game/scripts/spritesheets.js:1859–2025): after the label `gui`, each
/// model's named part clips at their parents' origin, the jeep's wheels
/// at their places; a crate draws random numbers for its pieces. The
/// frame logic, sprites and the hand holder's animated marker are
/// display only.
///
/// # Errors
/// [`LoadError::Unrepresentable`] when the random draws run out.
fn assemble_clip(state: &mut State, kind: f64) -> Result<ClipParts, LoadError> {
    let names: &[&'static str] = match kind {
        DRONE | CORVETTE => &["carbody"],
        CAPSULE => &["cap_b", "cap_t", "cap_l", "cap_r"],
        WALKER => &["leg2", "leg2b", "carbody", "leg1", "leg1b"],
        JEEP => &["carbody", "w1", "w2"],
        ROPE => &ROPE_LINKS,
        HAND_HOLDER => &["origin"],
        _ => &[],
    };
    let mut parts: Vec<VehiclePart> = names
        .iter()
        .map(|name| VehiclePart {
            name,
            position_horizontal: 0.0,
            position_vertical: 0.0,
        })
        .collect();
    for part in &mut parts {
        let place = match part.name {
            "w1" => Some(WHEEL_W1),
            "w2" => Some(WHEEL_W2),
            _ => None,
        };
        if let Some((horizontal, vertical)) = place {
            part.position_horizontal = horizontal;
            part.position_vertical = vertical;
        }
    }
    let mut debris_count = f64::NAN;
    let mut pieces = Vec::new();
    if kind == CRATE {
        debris_count = f64::from(CRATE_PIECES);
        pieces = assemble_crate(state)?;
    }
    Ok(ClipParts {
        debris_count,
        pieces,
        parts,
    })
}

/// A crate clip's ten pieces, each placed, turned and set to a frame by
/// four random draws in this order; the crate's frame logic, installed
/// after them, runs for frame 1 at once and hides them.
///
/// # Errors
/// [`LoadError::Unrepresentable`] when the random draws run out.
///
/// Original: block in `AssembleVehicleMovieClip`, game/scripts/spritesheets.js:1884–1916
fn assemble_crate(state: &mut State) -> Result<Vec<CratePiece>, LoadError> {
    let mut pieces = Vec::new();
    for _ in 0..CRATE_PIECES {
        let horizontal_draw = state.random().ok_or(LoadError::Unrepresentable(1907))?;
        let position_horizontal = (horizontal_draw - 0.5) * 240.0 / 4.0;
        let vertical_draw = state.random().ok_or(LoadError::Unrepresentable(1908))?;
        let position_vertical = (vertical_draw - 0.5) * 240.0 / 4.0;
        let rotation_draw = state.random().ok_or(LoadError::Unrepresentable(1910))?;
        let rotation = f64::from(to_int32(rotation_draw * 4.0)) * 90.0;
        let frame_draw = state.random().ok_or(LoadError::Unrepresentable(1912))?;
        let frame = 1.0 + f64::from(to_int32(frame_draw * 3.0));
        pieces.push(CratePiece {
            position_horizontal,
            position_vertical,
            rotation,
            frame,
            visible: true,
        });
    }
    for piece in &mut pieces {
        piece.visible = false;
    }
    Ok(pieces)
}
