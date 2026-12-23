//! The debris of a dead gun box (vehicle kind 3): its count `$Т1cоO1`,
//! its clips `g0`, `g1`, … and their atoms `b_g0`, `b_g1`, … (`"g"+n2`,
//! `"b_g"+n2`, frame2.js:39540–39600), which the box's loop moves, fades
//! and disposes. Recorded like a barrel's debris
//! ([`crate::whole_frame::barrels`]).

use crate::whole_frame::barrels::{dump_part, load_part};
use crate::whole_frame::values::{ReplayResult, hex, is_undefined, number, object};
use pb2_game::atom::{BarrelClip, World};
use serde_json::{Value, json};

/// The count of a box's debris pieces.
const DEBRIS_COUNT: &str = "$Т1cоO1";

/// Load the debris of every recorded vehicle that holds a count.
pub(crate) fn load_box_debris(world: &mut World, recorded: &Value) -> ReplayResult<()> {
    let Some(vehicles) = recorded.as_array() else {
        return Ok(());
    };
    for (vehicle, fields) in world.vehicles.iter_mut().zip(vehicles) {
        vehicle.b_c_undefined = fields.get("b_c").is_some_and(is_undefined);
        let Some(count) = fields.get(DEBRIS_COUNT) else {
            continue;
        };
        vehicle.debris_count = number(count)?;
        let mut piece = 0;
        vehicle.debris.clear();
        vehicle.debris_atoms.clear();
        while let Some(clip) = fields.get(format!("g{piece}")) {
            let mut loaded = BarrelClip::default();
            load_part(&mut loaded, clip)
                .map_err(|error| format!("box debris g{piece}: {error}"))?;
            vehicle.debris.push(loaded);
            let atom = match fields.get(format!("b_g{piece}")) {
                Some(found) if !is_undefined(found) => Some(number(found)?),
                Some(_) | None => None,
            };
            vehicle.debris_atoms.push(atom);
            piece += 1;
        }
    }
    Ok(())
}

/// Write the debris of every vehicle into `dumped` (the vehicles after the
/// frame), where the capture records it, over the recorded clips before
/// the frame or, for a piece the frame made, after it; and `b_c`, which a
/// dead box sets to `undefined` (frame2.js:39540).
pub(crate) fn dump_box_debris(
    world: &World,
    dumped: &mut Value,
    after: &Value,
) -> ReplayResult<()> {
    let Some(vehicles) = dumped.as_array_mut() else {
        return Ok(());
    };
    for (position, (vehicle, fields)) in world.vehicles.iter().zip(vehicles.iter_mut()).enumerate()
    {
        let Some(fields) = fields.as_object_mut() else {
            continue;
        };
        if vehicle.b_c_undefined && fields.contains_key("b_c") {
            fields.insert("b_c".to_owned(), json!(["undefined"]));
        }
        let wanted = after.get(position).and_then(Value::as_object);
        let is_recorded = fields.contains_key(DEBRIS_COUNT)
            || wanted.is_some_and(|found| found.contains_key(DEBRIS_COUNT));
        if !is_recorded {
            continue;
        }
        fields.insert(DEBRIS_COUNT.to_owned(), hex(vehicle.debris_count));
        for (piece, clip) in vehicle.debris.iter().enumerate() {
            let name = format!("g{piece}");
            let recorded = fields
                .get(&name)
                .or_else(|| wanted.and_then(|found| found.get(&name)))
                .cloned();
            if let Some(recorded) = recorded {
                let part = dump_part(clip, object(&recorded)?);
                fields.insert(name, part);
            }
        }
        for (piece, atom) in vehicle.debris_atoms.iter().enumerate() {
            let name = format!("b_g{piece}");
            let is_named =
                fields.contains_key(&name) || wanted.is_some_and(|found| found.contains_key(&name));
            if is_named {
                fields.insert(name, atom.map_or_else(|| json!(["undefined"]), hex));
            }
        }
    }
    Ok(())
}
