//! A projectile's place the server gave it, `server_position`: `null`
//! where the projectile is made, the pair `[x, y]` the relayed removal of
//! another client's projectile sets; the next pass of the projectiles
//! moves it there and hides it.

use crate::whole_frame::values::{ReplayResult, hex, number};
use pb2_game::atom::Projectile;
use serde_json::Value;

/// The property on a projectile.
const SERVER_POSITION: &str = "@server_position";

/// Load the server place of every recorded projectile that records it.
pub(crate) fn load_server_positions(
    puls: &mut [Option<Projectile>],
    recorded: &Value,
) -> ReplayResult<()> {
    let Some(slots) = recorded.as_array() else {
        return Ok(());
    };
    for (bullet, slot) in puls.iter_mut().zip(slots) {
        let (Some(bullet), Some(place)) = (bullet, slot.get(SERVER_POSITION)) else {
            continue;
        };
        bullet.server_position = match place {
            Value::Null => None,
            Value::Array(pair) => match pair.as_slice() {
                [horizontal, vertical] => Some((number(horizontal)?, number(vertical)?)),
                _ => return Err(format!("a server position of {} values", pair.len()).into()),
            },
            _ => return Err(format!("a server position {place}").into()),
        };
    }
    Ok(())
}

/// Write the server place of every projectile into `dumped` (the
/// projectiles after the frame), where the sample records it.
pub(crate) fn dump_server_positions(puls: &[Option<Projectile>], dumped: &mut Value) {
    let Some(slots) = dumped.as_array_mut() else {
        return;
    };
    for (bullet, slot) in puls.iter().zip(slots.iter_mut()) {
        let (Some(bullet), Some(fields)) = (bullet, slot.as_object_mut()) else {
            continue;
        };
        if !fields.contains_key(SERVER_POSITION) {
            continue;
        }
        let place = bullet
            .server_position
            .map_or(Value::Null, |(horizontal, vertical)| {
                Value::Array(vec![hex(horizontal), hex(vertical)])
            });
        fields.insert(SERVER_POSITION.to_owned(), place);
    }
}
