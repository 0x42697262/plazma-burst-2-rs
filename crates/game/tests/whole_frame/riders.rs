//! The players hanging on a ledge vehicle, `$TIcоAe` (frame2.js:15509,
//! 15533, 15547): a list of the character objects themselves, which the
//! sampler records as copies of `mens` entries. [`load_riders`] reads each
//! entry's `idd` as its slot; [`apply_riders`] writes each rider as the
//! character it is after the frame.

use crate::whole_frame::values::{ReplayResult, number};
use pb2_game::atom::World;
use serde_json::Value;

/// The riders' property on a vehicle.
const RIDERS: &str = "$TIcоAe";

/// The character's own index, by which a rider names its slot.
const IDD: &str = "idd";

/// Load every recorded vehicle's riders by their `idd`.
pub(crate) fn load_riders(world: &mut World, recorded: &Value) -> ReplayResult<()> {
    let Some(vehicles) = recorded.as_array() else {
        return Ok(());
    };
    for (vehicle, fields) in world.vehicles.iter_mut().zip(vehicles) {
        let Some(entries) = fields.get(RIDERS).and_then(Value::as_array) else {
            continue;
        };
        vehicle.riders = entries
            .iter()
            .map(|entry| {
                let index = number(entry.get(IDD).ok_or("a rider without idd")?)?;
                pb2_game::atom::slot(index).ok_or_else(|| "a rider's idd is not a slot".into())
            })
            .collect::<ReplayResult<_>>()?;
    }
    Ok(())
}

/// Write each vehicle's riders of `actual` as the characters of `actual`
/// they are, where the capture records the list.
pub(crate) fn apply_riders(world: &World, actual: &mut Value) {
    let characters = actual.get("mens").and_then(Value::as_array).cloned();
    let Some(characters) = characters else {
        return;
    };
    let Some(vehicles) = actual.get_mut("vehicles").and_then(Value::as_array_mut) else {
        return;
    };
    for (vehicle, fields) in world.vehicles.iter().zip(vehicles.iter_mut()) {
        let Some(fields) = fields.as_object_mut() else {
            continue;
        };
        if !fields.contains_key(RIDERS) {
            continue;
        }
        let riders = vehicle
            .riders
            .iter()
            .map(|slot| characters.get(*slot).cloned().unwrap_or(Value::Null))
            .collect();
        fields.insert(RIDERS.to_owned(), Value::Array(riders));
    }
}
