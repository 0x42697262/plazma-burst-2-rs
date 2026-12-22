//! The globals of `bullet_logic` the whole frame records as objects: the
//! object `pb2_bullet` (`$TeMpeI`, frame2.js:17956) and the scratch
//! vectors `P`, `A`, `B` and `$АеAОIО` of the class `$AlIНlТ`
//! (frame2.js:18238–18241).

use crate::whole_frame::values::{ReplayResult, hex, number, object};
use pb2_game::bullet_logic::globals::{BulletGlobals, Pb2Bullet, ScratchVector};
use serde_json::{Map, Value};

/// The recorded name of `pb2_bullet.$ОTАpА`, which
/// [`BulletGlobals::hit_fraction`] holds.
const HIT_FRACTION: &str = "$ОTАpА";

/// The property of `pb2_bullet` by recorded name, besides `$ОTАpА`.
fn sweep_slot<'target>(
    sweep: &'target mut Pb2Bullet,
    key: &str,
) -> Option<&'target mut Option<f64>> {
    Some(match key {
        "$e0оpМO" => &mut sweep.start_horizontal,
        "$oОТеcA" => &mut sweep.start_vertical,
        "$TОАМНА" => &mut sweep.step_horizontal,
        "$eHеTМО" => &mut sweep.step_vertical,
        "csolver_maxx" => &mut sweep.right_edge,
        "csolver_minx" => &mut sweep.left_edge,
        "csolver_maxy" => &mut sweep.bottom_edge,
        "csolver_miny" => &mut sweep.top_edge,
        "$оlОooM" => &mut sweep.radius_squared,
        "$cсOоOc" => &mut sweep.atom_start_horizontal,
        "$pАоAеp" => &mut sweep.atom_start_vertical,
        "$МOlОМl" => &mut sweep.atom_step_horizontal,
        "$cсTеАе" => &mut sweep.atom_step_vertical,
        "$pсoOОо" => &mut sweep.relative_horizontal,
        "$ррАpIс" => &mut sweep.relative_vertical,
        "$10cIeO" => &mut sweep.relative_step_horizontal,
        "$loeТTT" => &mut sweep.relative_step_vertical,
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
        "$АеAОIО" => &mut globals.segment_closest,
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
