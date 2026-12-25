//! The globals of `bullet_logic` the whole frame records as objects: the
//! object `pb2_bullet` and the scratch vectors `P`, `A`, `B` and
//! `segment_closest` of the class `Point`.

use crate::whole_frame::values::{ReplayResult, hex, number, object};
use pb2_game::bullet_logic::globals::{BulletGlobals, Pb2Bullet, ScratchVector};
use serde_json::{Map, Value};

/// The recorded name of `pb2_bullet.hit_fraction`, which
/// [`BulletGlobals::hit_fraction`] holds.
const HIT_FRACTION: &str = "@hit_fraction";

/// The property of `pb2_bullet` by recorded name, besides
/// `hit_fraction`.
fn sweep_slot<'target>(
    sweep: &'target mut Pb2Bullet,
    key: &str,
) -> Option<&'target mut Option<f64>> {
    Some(match key {
        "@start_horizontal" => &mut sweep.start_horizontal,
        "@start_vertical" => &mut sweep.start_vertical,
        "@step_horizontal" => &mut sweep.step_horizontal,
        "@step_vertical" => &mut sweep.step_vertical,
        "csolver_maxx" => &mut sweep.right_edge,
        "csolver_minx" => &mut sweep.left_edge,
        "csolver_maxy" => &mut sweep.bottom_edge,
        "csolver_miny" => &mut sweep.top_edge,
        "@radius_squared" => &mut sweep.radius_squared,
        "@atom_start_horizontal" => &mut sweep.atom_start_horizontal,
        "@atom_start_vertical" => &mut sweep.atom_start_vertical,
        "@atom_step_horizontal" => &mut sweep.atom_step_horizontal,
        "@atom_step_vertical" => &mut sweep.atom_step_vertical,
        "@relative_horizontal" => &mut sweep.relative_horizontal,
        "@relative_vertical" => &mut sweep.relative_vertical,
        "@relative_step_horizontal" => &mut sweep.relative_step_horizontal,
        "@relative_step_vertical" => &mut sweep.relative_step_vertical,
        _ => return None,
    })
}

/// Load the recorded `pb2_bullet`.
pub(crate) fn load_pb2_bullet(globals: &mut BulletGlobals, value: &Value) -> ReplayResult<()> {
    for (key, recorded) in object(value)? {
        if key == HIT_FRACTION {
            globals.hit_fraction = number(recorded)?;
        } else if let Some(slot) = sweep_slot(&mut globals.pb2_bullet, key) {
            *slot = Some(number(recorded)?);
        }
    }
    Ok(())
}

/// `pb2_bullet` after the frame: its recorded properties with the modeled
/// ones read back, and a property the frame first wrote added.
pub(crate) fn dump_pb2_bullet(
    globals: &mut BulletGlobals,
    before: &Value,
    after: &Value,
) -> ReplayResult<Value> {
    let mut fields = object(before)?.clone();
    fields.insert(HIT_FRACTION.to_owned(), hex(globals.hit_fraction));
    let keys: Vec<String> = fields
        .keys()
        .chain(after.as_object().into_iter().flat_map(Map::keys))
        .cloned()
        .collect();
    for key in keys {
        if let Some(Some(found)) = sweep_slot(&mut globals.pb2_bullet, &key).map(|slot| *slot) {
            fields.insert(key, hex(found));
        }
    }
    Ok(Value::Object(fields))
}

/// The scratch vector a recorded name holds.
pub(crate) fn vector_slot<'target>(
    globals: &'target mut BulletGlobals,
    key: &str,
) -> Option<&'target mut ScratchVector> {
    Some(match key {
        "P" => &mut globals.segment_point,
        "A" => &mut globals.segment_start,
        "B" => &mut globals.segment_end,
        "@segment_closest" => &mut globals.segment_closest,
        _ => return None,
    })
}

/// Load a recorded scratch vector.
pub(crate) fn load_vector(vector: &mut ScratchVector, value: &Value) -> ReplayResult<()> {
    let fields = object(value)?;
    vector.position_horizontal = number(fields.get("position_horizontal").ok_or("vector x")?)?;
    vector.position_vertical = number(fields.get("position_vertical").ok_or("vector y")?)?;
    Ok(())
}

/// A scratch vector after the frame, over its recorded object.
pub(crate) fn dump_vector(vector: ScratchVector, before: &Value) -> ReplayResult<Value> {
    let mut fields = object(before)?.clone();
    fields.insert(
        "position_horizontal".to_owned(),
        hex(vector.position_horizontal),
    );
    fields.insert(
        "position_vertical".to_owned(),
        hex(vector.position_vertical),
    );
    Ok(Value::Object(fields))
}
