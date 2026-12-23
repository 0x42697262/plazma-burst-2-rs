//! The barrels of the whole frame: each barrel's numbers, the atoms and
//! constraints its break makes (frame2.js:17580–17635), and its part
//! clips, the halves `b1` and `b2` and the debris `g0` to `g9`, whose
//! position, turn, opacity and visibility the break and the barrel loop
//! (frame2.js:41150–41188) write. A clip's `visible` is an accessor over
//! `_visible` (game/scripts/flash.js:622–625); the sampler records both.

use crate::whole_frame::objects::{dump_elements, load_elements};
use crate::whole_frame::values::{ReplayResult, Slot, flag, hex, number, object};
use pb2_game::atom::{Barrel, BarrelClip, World};
use serde_json::{Map, Value, json};

/// The modeled properties of a barrel, by recorded name.
fn barrel_slot<'target>(barrel: &'target mut Barrel, key: &str) -> Option<Slot<'target>> {
    let [left2, right2, cross3, cross4, mid1, mid2] = &mut barrel.broken_chains;
    let [g0, g1, g2, g3, g4, g5, g6, g7, g8, g9] = &mut barrel.debris_atoms;
    Some(match key {
        "visible" | "_visible" => Slot::Flag(&mut barrel.visible),
        "master" => Slot::Number(&mut barrel.master),
        "rotation" => Slot::Number(&mut barrel.rotation),
        "ch_cross2" => Slot::Number(&mut barrel.ch_cross2),
        "b_left_top" => Slot::Number(&mut barrel.b_left_top),
        "b_left_bottom" => Slot::Number(&mut barrel.b_left_bottom),
        "b_right_bottom" => Slot::Number(&mut barrel.b_right_bottom),
        "b_right_top" => Slot::Number(&mut barrel.b_right_top),
        "b_left1" => Slot::Number(&mut barrel.b_left1),
        "b_right1" => Slot::Number(&mut barrel.b_right1),
        "b_left2" => Slot::Number(&mut barrel.b_left2),
        "b_right2" => Slot::Number(&mut barrel.b_right2),
        "ch_left" => Slot::Number(&mut barrel.ch_left),
        "ch_right" => Slot::Number(&mut barrel.ch_right),
        "ch_cross1" => Slot::Number(&mut barrel.ch_cross1),
        "ch_left2" => Slot::Number(left2),
        "ch_right2" => Slot::Number(right2),
        "ch_cross3" => Slot::Number(cross3),
        "ch_cross4" => Slot::Number(cross4),
        "ch_mid1" => Slot::Number(mid1),
        "ch_mid2" => Slot::Number(mid2),
        "b_g0" => Slot::MaybeNumber(g0),
        "b_g1" => Slot::MaybeNumber(g1),
        "b_g2" => Slot::MaybeNumber(g2),
        "b_g3" => Slot::MaybeNumber(g3),
        "b_g4" => Slot::MaybeNumber(g4),
        "b_g5" => Slot::MaybeNumber(g5),
        "b_g6" => Slot::MaybeNumber(g6),
        "b_g7" => Slot::MaybeNumber(g7),
        "b_g8" => Slot::MaybeNumber(g8),
        "b_g9" => Slot::MaybeNumber(g9),
        "dist" => Slot::Number(&mut barrel.dist),
        "hea" => Slot::Number(&mut barrel.hea),
        "mdl" => Slot::Text(&mut barrel.mdl),
        "position_horizontal" => Slot::Number(&mut barrel.position_horizontal),
        "position_vertical" => Slot::Number(&mut barrel.position_vertical),
        _ => return None,
    })
}

/// The part clips of a barrel with their recorded names.
fn parts(barrel: &mut Barrel) -> Vec<(String, &mut BarrelClip)> {
    let mut found = vec![
        ("b1".to_owned(), &mut barrel.b1),
        ("b2".to_owned(), &mut barrel.b2),
    ];
    for (piece, clip) in barrel.debris.iter_mut().enumerate() {
        found.push((format!("g{piece}"), clip));
    }
    found
}

/// A recorded part clip.
pub(crate) fn load_part(clip: &mut BarrelClip, recorded: &Value) -> ReplayResult<()> {
    clip.position_horizontal = number(crate::whole_frame::field(recorded, "position_horizontal")?)?;
    clip.position_vertical = number(crate::whole_frame::field(recorded, "position_vertical")?)?;
    clip.rotation = number(crate::whole_frame::field(recorded, "rotation")?)?;
    clip.alpha = number(crate::whole_frame::field(recorded, "alpha")?)?;
    clip.visible = flag(crate::whole_frame::field(recorded, "visible")?)?;
    Ok(())
}

/// A part clip after the frame over its recorded object.
pub(crate) fn dump_part(clip: &BarrelClip, recorded: &Map<String, Value>) -> Value {
    let mut fields = recorded.clone();
    fields.insert(
        "position_horizontal".to_owned(),
        hex(clip.position_horizontal),
    );
    fields.insert("position_vertical".to_owned(), hex(clip.position_vertical));
    fields.insert("rotation".to_owned(), hex(clip.rotation));
    fields.insert("alpha".to_owned(), hex(clip.alpha));
    for key in ["visible", "_visible"] {
        if fields.contains_key(key) {
            fields.insert(key.to_owned(), json!(clip.visible));
        }
    }
    Value::Object(fields)
}

/// The recorded barrels with their part clips.
pub(crate) fn load_barrels(world: &mut World, value: &Value) -> ReplayResult<()> {
    let mut barrels = load_elements(value, barrel_slot)?;
    let recorded = value.as_array().ok_or("barrels")?;
    for (barrel, recorded) in barrels.iter_mut().zip(recorded) {
        for (name, clip) in parts(barrel) {
            if let Some(part) = recorded.get(&name) {
                load_part(clip, part).map_err(|error| format!("barrel part {name}: {error}"))?;
            }
        }
    }
    world.barrels = barrels;
    Ok(())
}

/// The barrels after the frame, their part clips over the recorded ones.
pub(crate) fn dump_barrels(
    world: &mut World,
    before: &Value,
    after: &Value,
) -> ReplayResult<Value> {
    let mut dumped = dump_elements(&mut world.barrels, before, after, barrel_slot)?;
    let Some(elements) = dumped.as_array_mut() else {
        return Err("barrels".into());
    };
    for (barrel, element) in world.barrels.iter_mut().zip(elements) {
        let Some(fields) = element.as_object_mut() else {
            continue;
        };
        for (name, clip) in parts(barrel) {
            let Some(recorded) = fields.get(&name) else {
                continue;
            };
            let part = dump_part(clip, object(recorded)?);
            fields.insert(name, part);
        }
    }
    Ok(dumped)
}
