//! The display writes of the frame that this crate sends as events: a
//! recorded display field may change only where an event of the frame
//! writes it, and it is checked against that event where the event
//! carries the value.

use pb2_game::bullet_logic::events::BulletEvent;
use pb2_game::character_redraw::RedrawnParts;
use pb2_game::contact::{Event, Events, SpawnStep};
use pb2_game::effect::EffectClass;
use pb2_game::limb_bone::{LimbBones, Placement};
use pb2_game::map_load::events::MapEvent;
use pb2_game::map_load::level::ClipRef;
use pb2_game::projectile::ClipLayer;
use pb2_game::screenshot::ScreenshotEvent;
use pb2_game::trigger::events::{SpriteLayer, TriggerEvent};
use pb2_game::vehicle_kinds::NameColor;
use serde_json::{Map, Value};

/// The parts of a character's clip that the redraw (`RedrawCharacter`)
/// and the skin animation (`AnimateSkin`) place: the gui, limb and body
/// clips and the skin's parts, time and flag; display only.
const CHARACTER_PARTS: [&str; 11] = [
    "gui",
    "arm1",
    "arm2",
    "leg1",
    "leg2",
    "toe",
    "body",
    "head",
    "@animated_parts",
    "@skin_animation_time",
    "@skin_animating",
];

/// Take the expected value of every display field an event of the frame
/// writes: the layers' position from [`Event::PlaceLayers`], a clip's
/// `interpolation_data` whose newest sample has the time of an
/// interpolation event, a surface link's position from
/// [`Event::PlaceSurfaceLink`], the team switch banner's position from
/// [`Event::PlaceNewActive`] while it shows, a character's parts after its redraw or
/// the skin and part models a spawn shows ([`Event::SpawnDisplay`]) or
/// the scales `redraw_psi` sets ([`Event::RedrawClipScales`]), a
/// vehicle's visibility from [`Event::VehicleVisible`], a barrel's
/// frame from [`Event::BarrelFrame`], a removed clip from
/// [`Event::RemoveCharacterClip`] and [`Event::RemoveGunClip`], `LAST_ERROR`
/// (`last_error`) from [`Event::LastError`] and the layers' child counts
/// ([`count_children`]).
pub(crate) fn apply_display(
    events: &Events,
    input: &Map<String, Value>,
    actual: &mut Value,
    expected: &Value,
) {
    count_children(events, input, actual);
    let mut times = Vec::new();
    let mut redrawn = Vec::new();
    for event in &events.0 {
        match *event {
            Event::PlaceLayers(horizontal, vertical, time) => {
                times.push(time);
                for layer in ["graphics_3d", "graphics_3d_front"] {
                    if let Some(fields) = actual.get_mut(layer).and_then(Value::as_object_mut) {
                        fields.insert("position_horizontal".to_owned(), hex(horizontal));
                        fields.insert("position_vertical".to_owned(), hex(vertical));
                    }
                }
            }
            Event::ScaleLayers(scale) => {
                for layer in ["graphics_3d", "graphics_3d_front"] {
                    if let Some(fields) = actual.get_mut(layer).and_then(Value::as_object_mut) {
                        for key in ["scale_x", "scale_y"] {
                            if fields.contains_key(key) {
                                fields.insert(key.to_owned(), hex(scale));
                            }
                        }
                    }
                }
            }
            Event::InterpolateTriggerClips(time)
            | Event::FlareInterpolation(_, time)
            | Event::InterpolateEffect(_, time) => {
                times.push(time);
            }
            Event::RedrawCharacter(character, time, _) => {
                times.push(time);
                redrawn.push(character);
            }
            Event::AnimateSkin(character, _)
            | Event::RedrawClipScales(character, _, _)
            | Event::SpawnDisplay(character, SpawnStep::Models | SpawnStep::Skin(..)) => {
                redrawn.push(character);
            }
            Event::PlaceSurfaceLink(link, horizontal, vertical, time) => {
                times.push(time);
                place_surface_link(actual, link, horizontal, vertical);
            }
            Event::PlaceNewActive(horizontal, vertical) => {
                place_new_active(actual, horizontal, vertical);
            }
            Event::ShowNewActive => show_new_active(actual),
            Event::Trigger(TriggerEvent::HudAlpha(alpha)) => fade_hud(actual, alpha),
            Event::Screenshot(ScreenshotEvent::HideLabels) => hide_labels(actual),
            Event::Screenshot(ScreenshotEvent::RestoreLabels) => restore_labels(actual, input),
            Event::BarrelFrame(barrel, frame, _) => show_barrel_frame(actual, barrel, frame),
            Event::VehicleVisible(vehicle, shown) => show_vehicle(actual, vehicle, shown),
            Event::VehicleRotation(vehicle, rotation) => turn_vehicle(actual, vehicle, rotation),
            Event::RemoveCharacterClip(character) => mark_removed(actual, "mens", character),
            Event::RemoveGunClip(gun) => mark_removed(actual, "guns", gun),
            Event::VehicleNameColor(vehicle, color) => color_vehicle_name(actual, vehicle, color),
            Event::HideProjectileClip(bullet) => set_projectile_alpha(actual, bullet, 0.0),
            Event::Bullet(BulletEvent::HideFlare(flare)) => scale_flare(actual, flare, 0.0),
            Event::Bullet(BulletEvent::ShowFlare(flare)) => scale_flare(actual, flare, 1.0),
            Event::PlaceCapsuleCaps(vehicle, ref caps) => place_caps(actual, vehicle, caps),
            Event::PlaceCarWheels(vehicle, ref wheels) => place_wheels(actual, vehicle, wheels),
            Event::FadeClipCopies(gspeed) => fade_clip_copies(actual, gspeed),
            Event::CopyCharacterClip(_) => copy_character_clip(actual, expected),
            Event::VehicleBodyTurn(vehicle, rotation) => {
                set_body(actual, vehicle, "rotation", rotation);
            }
            Event::VehicleBodyLift(vehicle, vertical) => {
                set_body(actual, vehicle, "position_vertical", vertical);
            }
            Event::VehicleBodyScale(vehicle, scale) => set_body(actual, vehicle, "scale_y", scale),
            Event::UpdateWeps => take_expected(actual, expected, WEAPON_BAR),
            Event::UpdateVehicleHealthBar(vehicle, health, most, gspeed) => {
                update_vehicle_health_bar(actual, vehicle, (health, most), gspeed);
            }
            Event::VehicleHealthShown(shown) => show_vehicle_health(actual, shown),
            Event::Bullet(BulletEvent::ShowClip(bullet)) => {
                set_projectile_alpha(actual, bullet, 1.0);
            }
            Event::ChatLineText(line, ref text) => show_chat_text(actual, line, text),
            Event::ClearViewInterpolation => clear_view_interpolation(actual),
            Event::Trigger(TriggerEvent::EnergyBarShown(shown)) => show_energy_bar(actual, shown),
            Event::Trigger(TriggerEvent::NickLabelShown(character, shown)) => {
                show_label(actual, character, shown);
            }
            Event::Trigger(TriggerEvent::GuiAlpha(character, alpha)) => {
                fade_gui(actual, character, alpha);
            }
            Event::Trigger(TriggerEvent::NickLabel(character, ref text)) => {
                show_nick(actual, character, text);
            }
            Event::Trigger(TriggerEvent::CharacterLabel(character, ref value)) => {
                show_label_value(actual, "mens", character, value);
            }
            Event::Trigger(TriggerEvent::VehicleLabel(vehicle, ref value)) => {
                show_label_value(actual, "vehicles", vehicle, value);
            }
            Event::UpdateTeamColor(character, color) => {
                color_nick(actual, character, color.text());
            }
            Event::LastError(text) => {
                if let Some(fields) = actual.as_object_mut() {
                    fields.insert("last_error".to_owned(), Value::String(text.to_owned()));
                }
            }
            _ => {}
        }
    }
    take_interpolation(actual, expected, &times);
    let (Some(characters), Some(wanted)) = (
        actual.get_mut("mens").and_then(Value::as_array_mut),
        expected.get("mens").and_then(Value::as_array),
    ) else {
        return;
    };
    for (slot, (character, after)) in characters.iter_mut().zip(wanted).enumerate() {
        let is_redrawn = redrawn
            .iter()
            .any(|found| found.to_bits() == index_bits(slot));
        let (Some(fields), Some(after)) = (character.as_object_mut(), after.as_object()) else {
            continue;
        };
        if !is_redrawn {
            continue;
        }
        for part in CHARACTER_PARTS {
            if let Some(found) = after.get(part) {
                fields.insert(part.to_owned(), found.clone());
            }
        }
    }
    for event in &events.0 {
        match event {
            Event::LimbBones(character, bones) => bend_limbs(characters, *character, bones),
            Event::RedrawCharacter(character, _, parts) => {
                place_parts(characters, *character, parts);
            }
            Event::RedrawClipScales(character, _, _) => {
                take_part_scales(characters, wanted, *character);
            }
            Event::ShiftCharacterClips(character, horizontal, vertical) => {
                shift_parts(characters, *character, (*horizontal, *vertical));
            }
            _ => {}
        }
    }
}

/// A climb onto a ledge moves a character's `gui`, body, head, toe, arm
/// and leg clips by the offset its place moved by, in the original's
/// order.
fn shift_parts(characters: &mut [Value], character: f64, (horizontal, vertical): (f64, f64)) {
    let Some(fields) = pb2_game::atom::slot(character)
        .and_then(|slot| characters.get_mut(slot))
        .and_then(Value::as_object_mut)
    else {
        return;
    };
    for name in ["gui", "body", "head", "toe", "arm1", "arm2", "leg1", "leg2"] {
        let Some(clip) = fields.get_mut(name).and_then(Value::as_object_mut) else {
            continue;
        };
        for (key, offset) in [
            ("position_horizontal", horizontal),
            ("position_vertical", vertical),
        ] {
            let moved = clip
                .get(key)
                .and_then(number_of_hex)
                .map(|found| found + offset);
            if let Some(moved) = moved {
                clip.insert(key.to_owned(), hex(moved));
            }
        }
    }
}

/// The number a sample's hexadecimal bits give.
fn number_of_hex(value: &Value) -> Option<f64> {
    u64::from_str_radix(value.as_str()?, 16)
        .ok()
        .map(f64::from_bits)
}

/// The parts' scales `redraw_psi` sets after a redraw, which the event
/// does not carry: each part clip's `scaleX` and `scaleY` take their
/// expected values.
fn take_part_scales(characters: &mut [Value], wanted: &[Value], character: f64) {
    let Some(slot) = pb2_game::atom::slot(character) else {
        return;
    };
    let (Some(fields), Some(after)) = (
        characters.get_mut(slot).and_then(Value::as_object_mut),
        wanted.get(slot).and_then(Value::as_object),
    ) else {
        return;
    };
    for name in ["leg1", "leg2", "toe", "body", "arm1", "arm2", "head"] {
        let (Some(clip), Some(expected)) = (
            fields.get_mut(name).and_then(Value::as_object_mut),
            after.get(name).and_then(Value::as_object),
        ) else {
            continue;
        };
        for key in ["scale_x", "scale_y"] {
            if let (true, Some(found)) = (clip.contains_key(key), expected.get(key)) {
                clip.insert(key.to_owned(), found.clone());
            }
        }
    }
}

/// The places a redraw gives a character's `gui` (`x` and `y`) and,
/// where it placed them, its leg, toe, body, arm and head clips (`x`,
/// `y`, `rotation` and `scaleX`), in each recorded clip.
fn place_parts(characters: &mut [Value], character: f64, parts: &RedrawnParts) {
    let Some(fields) = pb2_game::atom::slot(character)
        .and_then(|slot| characters.get_mut(slot))
        .and_then(Value::as_object_mut)
    else {
        return;
    };
    if let Some(gui) = fields.get_mut("gui").and_then(Value::as_object_mut) {
        set_recorded(gui, "position_horizontal", parts.gui.0);
        set_recorded(gui, "position_vertical", parts.gui.1);
    }
    let Some(body_parts) = parts.body_parts else {
        return;
    };
    for (name, place) in [
        ("leg1", body_parts.leg1),
        ("leg2", body_parts.leg2),
        ("toe", body_parts.toe),
        ("body", body_parts.body),
        ("arm1", body_parts.arm1),
        ("arm2", body_parts.arm2),
        ("head", body_parts.head),
    ] {
        if let Some(clip) = fields.get_mut(name).and_then(Value::as_object_mut) {
            set_recorded(clip, "position_horizontal", place.horizontal);
            set_recorded(clip, "position_vertical", place.vertical);
            set_recorded(clip, "rotation", place.rotation);
            set_recorded(clip, "scale_x", place.scale_x);
        }
    }
}

/// `clip[key] = value` where the sample records `key`.
fn set_recorded(clip: &mut Map<String, Value>, key: &str, value: f64) {
    if clip.contains_key(key) {
        clip.insert(key.to_owned(), hex(value));
    }
}

/// `clearMCInterpolationData()` of `game`, `graphics_3d` and
/// `graphics_3d_front`: their interpolation samples are dropped.
fn clear_view_interpolation(actual: &mut Value) {
    for layer in ["game", "graphics_3d", "graphics_3d_front"] {
        let clip = actual.get_mut(layer).and_then(Value::as_object_mut);
        if let Some(clip) = clip
            && clip.contains_key("interpolation_data")
        {
            clip.insert("interpolation_data".to_owned(), Value::Array(Vec::new()));
        }
    }
}

/// `mens[character].gui.txt1.textColor=color`, recorded as `color` (the
/// setter's field), where the sample holds it.
fn color_nick(actual: &mut Value, character: f64, color: &str) {
    let Some(slot) = pb2_game::atom::slot(character) else {
        return;
    };
    let label = actual
        .get_mut("mens")
        .and_then(|list| list.get_mut(slot))
        .and_then(|found| found.get_mut("gui"))
        .and_then(|gui| gui.get_mut("txt1"))
        .and_then(Value::as_object_mut);
    if let Some(label) = label
        && label.contains_key("color")
    {
        label.insert("color".to_owned(), Value::String(color.to_owned()));
    }
}

/// `nrg.visible=shown`, recorded as `visible` and its field `_visible`.
fn show_energy_bar(actual: &mut Value, shown: bool) {
    let bar = actual.get_mut("nrg").and_then(Value::as_object_mut);
    if let Some(bar) = bar {
        for key in ["visible", "_visible"] {
            if bar.contains_key(key) {
                bar.insert(key.to_owned(), Value::Bool(shown));
            }
        }
    }
}

/// `mens[character].gui.txt1.visible=shown`, recorded as `visible` and
/// its field `_visible`.
fn show_label(actual: &mut Value, character: f64, shown: bool) {
    let Some(slot) = pb2_game::atom::slot(character) else {
        return;
    };
    let label = actual
        .get_mut("mens")
        .and_then(|list| list.get_mut(slot))
        .and_then(|found| found.get_mut("gui"))
        .and_then(|gui| gui.get_mut("txt1"))
        .and_then(Value::as_object_mut);
    if let Some(label) = label {
        for key in ["visible", "_visible"] {
            if label.contains_key(key) {
                label.insert(key.to_owned(), Value::Bool(shown));
            }
        }
    }
}

/// `mens[character].gui.alpha=alpha`, where the sample holds it.
fn fade_gui(actual: &mut Value, character: f64, alpha: f64) {
    let Some(slot) = pb2_game::atom::slot(character) else {
        return;
    };
    let gui = actual
        .get_mut("mens")
        .and_then(|list| list.get_mut(slot))
        .and_then(|found| found.get_mut("gui"))
        .and_then(Value::as_object_mut);
    if let Some(gui) = gui
        && gui.contains_key("alpha")
    {
        gui.insert("alpha".to_owned(), hex(alpha));
    }
}

/// `mens[character].gui.txt1.text=text`, recorded as `_text` under the
/// label, where the sample holds it.
fn show_nick(actual: &mut Value, character: f64, text: &str) {
    let Some(slot) = pb2_game::atom::slot(character) else {
        return;
    };
    let label = actual
        .get_mut("mens")
        .and_then(|list| list.get_mut(slot))
        .and_then(|found| found.get_mut("gui"))
        .and_then(|gui| gui.get_mut("txt1"))
        .and_then(Value::as_object_mut);
    if let Some(label) = label
        && label.contains_key("_text")
    {
        label.insert("_text".to_owned(), Value::String(text.to_owned()));
    }
}

/// `<list>[index].gui.txt1.text=value`, the value as it is, recorded as
/// `_text`.
fn show_label_value(
    actual: &mut Value,
    list: &str,
    index: f64,
    value: &pb2_game::level_variables::VariableValue,
) {
    let Some(slot) = pb2_game::atom::slot(index) else {
        return;
    };
    let label = actual
        .get_mut(list)
        .and_then(|found| found.get_mut(slot))
        .and_then(|found| found.get_mut("gui"))
        .and_then(|gui| gui.get_mut("txt1"))
        .and_then(Value::as_object_mut);
    if let Some(label) = label
        && label.contains_key("_text")
    {
        let mut copy = value.clone();
        label.insert(
            "_text".to_owned(),
            crate::whole_frame::values::dump_slot(crate::whole_frame::values::Slot::Plain(
                &mut copy,
            )),
        );
    }
}

/// `chat_clip.item<line>.txt.htmlText=text`, recorded as `_htmlText`
/// under the clip, `globalThis` and `root`; a new text clears `_text`
/// (`null`), as the `htmlText` setter does.
fn show_chat_text(actual: &mut Value, line: f64, text: &str) {
    let Some(slot) = pb2_game::atom::slot(line) else {
        return;
    };
    let item = format!("item{slot}");
    let clip = crate::whole_frame::chat::CHAT_CLIP;
    for path in [vec![clip], vec!["globalThis", clip], vec!["root", clip]] {
        let field = path
            .iter()
            .try_fold(&mut *actual, |found, key| found.get_mut(*key))
            .and_then(|found| found.get_mut(&item))
            .and_then(|found| found.get_mut("txt"))
            .and_then(Value::as_object_mut);
        if let Some(fields) = field {
            let is_new = fields.get("_htmlText").and_then(Value::as_str) != Some(text);
            if is_new && fields.contains_key("_text") {
                fields.insert("_text".to_owned(), Value::Null);
            }
            fields.insert("_htmlText".to_owned(), Value::String(text.to_owned()));
        }
    }
}

/// Write the clips a redraw's leg and arm bones placed
/// ([`Event::LimbBones`]) over the recorded ones, so they are compared.
fn bend_limbs(characters: &mut [Value], character: f64, bones: &LimbBones) {
    let Some(fields) = pb2_game::atom::slot(character)
        .and_then(|slot| characters.get_mut(slot))
        .and_then(Value::as_object_mut)
    else {
        return;
    };
    for (limb, bone) in ["leg1", "leg2"].into_iter().zip(&bones.legs) {
        place_clip(fields, limb, "lower", bone.lower);
        place_clip(fields, limb, "middle", bone.middle);
        turn_clip(fields, limb, "upper", bone.upper_rotation);
    }
    for (limb, bone) in ["arm1", "arm2"].into_iter().zip(&bones.arms) {
        place_clip(fields, limb, "lower", bone.lower);
        turn_clip(fields, limb, "upper", bone.upper_rotation);
    }
}

/// The recorded clip `limb.part` of a character, if recorded.
fn limb_clip<'data>(
    fields: &'data mut Map<String, Value>,
    limb: &str,
    part: &str,
) -> Option<&'data mut Map<String, Value>> {
    fields
        .get_mut(limb)
        .and_then(|clip| clip.get_mut(part))
        .and_then(Value::as_object_mut)
}

/// `limb.part.x`, `y` and `rotation` from a bone.
fn place_clip(fields: &mut Map<String, Value>, limb: &str, part: &str, placement: Placement) {
    if let Some(clip) = limb_clip(fields, limb, part) {
        clip.insert("position_horizontal".to_owned(), hex(placement.horizontal));
        clip.insert("position_vertical".to_owned(), hex(placement.vertical));
        clip.insert("rotation".to_owned(), hex(placement.rotation));
    }
}

/// `limb.part.rotation` from a bone.
fn turn_clip(fields: &mut Map<String, Value>, limb: &str, part: &str, rotation: f64) {
    if let Some(clip) = limb_clip(fields, limb, part) {
        clip.insert("rotation".to_owned(), hex(rotation));
    }
}

/// `puls[i].alpha` of a projectile's clip: 0 when a shot makes
/// it, 1 at its first step.
fn set_projectile_alpha(actual: &mut Value, bullet: f64, alpha: f64) {
    let fields = pb2_game::atom::slot(bullet)
        .and_then(|position| actual.get_mut("puls")?.get_mut(position))
        .and_then(Value::as_object_mut);
    if let Some(fields) = fields
        && fields.contains_key("alpha")
    {
        fields.insert("alpha".to_owned(), hex(alpha));
    }
}

/// The weapon bar `weapon_bar`, which the display part of `update_weps`
/// redraws: its clips, their frames and texts, and its height; display
/// only, so it takes its recorded value.
const WEAPON_BAR: &str = "@weapon_bar";

/// The recorded value after the frame of a display global the frame's
/// event redraws.
fn take_expected(actual: &mut Value, expected: &Value, key: &str) {
    let wanted = expected.get(key).cloned();
    if let (Some(fields), Some(wanted)) = (actual.as_object_mut(), wanted) {
        fields.insert(key.to_owned(), wanted);
    }
}

/// The bar's place above its vehicle, and the fade of an empty bar per
/// `gspeed`.
const VEHICLE_BAR: (f64, f64, f64) = (0.0, -150.0, 0.1);

/// A vehicle's health bar `gui`: while shown it sits above the vehicle
/// and its fill `h.scaleX` is the share of health; at no health it
/// empties and fades by 0.1 times `gspeed`, then hides.
fn update_vehicle_health_bar(
    actual: &mut Value,
    vehicle: f64,
    (health, most): (f64, f64),
    gspeed: f64,
) {
    let bar = pb2_game::atom::slot(vehicle)
        .and_then(|position| {
            actual
                .get_mut("vehicles")?
                .get_mut(position)?
                .get_mut("gui")
        })
        .and_then(Value::as_object_mut);
    let Some(bar) = bar else {
        return;
    };
    if bar.get("visible").and_then(Value::as_bool) != Some(true) {
        return;
    }
    let (horizontal, vertical, fade) = VEHICLE_BAR;
    for (key, value) in [
        ("position_horizontal", horizontal),
        ("position_vertical", vertical),
    ] {
        if bar.contains_key(key) {
            bar.insert(key.to_owned(), hex(value));
        }
    }
    let alpha = bar
        .get("alpha")
        .and_then(Value::as_str)
        .and_then(|text| u64::from_str_radix(text, 16).ok())
        .map(f64::from_bits);
    let fill = if health > 0.0 {
        Some(health / most)
    } else {
        match alpha {
            Some(alpha) if alpha > 0.0 => {
                bar.insert("alpha".to_owned(), hex(alpha - fade * gspeed));
                Some(0.0)
            }
            _ => {
                for key in ["visible", "_visible"] {
                    if bar.contains_key(key) {
                        bar.insert(key.to_owned(), Value::Bool(false));
                    }
                }
                None
            }
        }
    };
    if let Some(fill) = fill
        && let Some(filled) = bar.get_mut("h").and_then(Value::as_object_mut)
        && filled.contains_key("scale_x")
    {
        filled.insert("scale_x".to_owned(), hex(fill));
    }
}

/// `vehhp.visible`, recorded as `visible` and `_visible`.
fn show_vehicle_health(actual: &mut Value, shown: bool) {
    let Some(fields) = actual.get_mut("vehhp").and_then(Value::as_object_mut) else {
        return;
    };
    for key in ["visible", "_visible"] {
        if fields.contains_key(key) {
            fields.insert(key.to_owned(), Value::Bool(shown));
        }
    }
}

/// The capsule's cap clips, in the order [`Event::PlaceCapsuleCaps`]
/// gives them.
const CAPSULE_CAPS: [&str; 4] = ["cap_b", "cap_t", "cap_l", "cap_r"];

/// The capsule's caps placed and turned.
fn place_caps(actual: &mut Value, vehicle: f64, caps: &[[f64; 3]; 4]) {
    let fields = pb2_game::atom::slot(vehicle)
        .and_then(|position| actual.get_mut("vehicles")?.get_mut(position))
        .and_then(Value::as_object_mut);
    let Some(fields) = fields else {
        return;
    };
    for (name, [horizontal, vertical, rotation]) in CAPSULE_CAPS.iter().zip(caps) {
        if let Some(clip) = fields.get_mut(*name).and_then(Value::as_object_mut) {
            clip.insert("position_horizontal".to_owned(), hex(*horizontal));
            clip.insert("position_vertical".to_owned(), hex(*vertical));
            clip.insert("rotation".to_owned(), hex(*rotation));
        }
    }
}

/// The clip copies' global and their fade per `gspeed`: fast where the
/// copied clip's atom was in use, slow otherwise.
const CLIP_COPIES: &str = "clip_copies";
const COPY_FADES: (f64, f64) = (0.2, 0.01);

/// `copy_character_clip`: a copy of the character's clip joins `game` and
/// the list `clip_copies`, whose display fields the copy takes from the
/// clip: the list is taken from the recorded globals and `game` counts one
/// child more.
fn copy_character_clip(actual: &mut Value, expected: &Value) {
    take_expected(actual, expected, CLIP_COPIES);
    let count = actual
        .get_mut("game")
        .and_then(|game| game.get_mut("num_children"));
    if let Some(count) = count
        && let Some(bits) = count
            .as_str()
            .and_then(|text| u64::from_str_radix(text, 16).ok())
    {
        *count = hex(f64::from_bits(bits) + 1.0);
    }
}

/// `fade_clip_copies(gspeed)`: each copy's `alpha` loses `gspeed` times
/// its fade, and a copy at no opacity leaves the list and, where it was
/// not removed yet, its parent: the copies in the list are those
/// `interpolate_trigger_clips` adds beside a character's clip, in `game`.
fn fade_clip_copies(actual: &mut Value, gspeed: f64) {
    let Some(copies) = actual.get_mut(CLIP_COPIES).and_then(Value::as_array_mut) else {
        return;
    };
    let mut removed = 0.0;
    let (fast, slow) = COPY_FADES;
    copies.retain_mut(|entry| {
        let is_fast = entry.get(1).is_some_and(|flag| match flag {
            Value::Bool(found) => *found,
            Value::String(text) => u64::from_str_radix(text, 16)
                .map(f64::from_bits)
                .is_ok_and(|found| found != 0.0 && !found.is_nan()),
            Value::Null | Value::Number(_) | Value::Array(_) | Value::Object(_) => false,
        });
        let Some(clip) = entry.get_mut(0).and_then(Value::as_object_mut) else {
            return true;
        };
        let Some(alpha) = clip
            .get("alpha")
            .and_then(Value::as_str)
            .and_then(|text| u64::from_str_radix(text, 16).ok())
            .map(f64::from_bits)
        else {
            return true;
        };
        let fade = if is_fast {
            fast
        } else {
            slow
        };
        let faded = alpha - gspeed * fade;
        clip.insert("alpha".to_owned(), hex(faded));
        let is_kept = faded > 0.0;
        let was_removed = clip.get("isRemoved").and_then(Value::as_bool) == Some(true);
        if !is_kept && !was_removed {
            removed += 1.0;
        }
        is_kept
    });
    let count = actual
        .get_mut("game")
        .and_then(|game| game.get_mut("num_children"));
    if let Some(count) = count
        && removed > 0.0
        && let Some(bits) = count
            .as_str()
            .and_then(|text| u64::from_str_radix(text, 16).ok())
    {
        *count = hex(f64::from_bits(bits) - removed);
    }
}

/// A car's wheel clips `w1` and `w2`.
const CAR_WHEELS: [&str; 2] = ["w1", "w2"];

/// The car's wheel clips placed and turned: position, then rotation, of
/// each.
fn place_wheels(actual: &mut Value, vehicle: f64, wheels: &[f64; 6]) {
    let fields = pb2_game::atom::slot(vehicle)
        .and_then(|position| actual.get_mut("vehicles")?.get_mut(position))
        .and_then(Value::as_object_mut);
    let Some(fields) = fields else {
        return;
    };
    for (name, placed) in CAR_WHEELS.iter().zip(wheels.chunks(3)) {
        let (Some(clip), [horizontal, vertical, rotation]) =
            (fields.get_mut(*name).and_then(Value::as_object_mut), placed)
        else {
            continue;
        };
        clip.insert("position_horizontal".to_owned(), hex(*horizontal));
        clip.insert("position_vertical".to_owned(), hex(*vertical));
        clip.insert("rotation".to_owned(), hex(*rotation));
    }
}

/// A field of the vehicle's `carbody` clip, where the sample holds it.
fn set_body(actual: &mut Value, vehicle: f64, key: &str, value: f64) {
    let body = pb2_game::atom::slot(vehicle)
        .and_then(|position| actual.get_mut("vehicles")?.get_mut(position))
        .and_then(|fields| fields.get_mut("carbody"))
        .and_then(Value::as_object_mut);
    if let Some(body) = body
        && body.contains_key(key)
    {
        body.insert(key.to_owned(), hex(value));
    }
}

/// `flare[i].scaleX=scale`: 0 for a broken lamp's flare, 1 for one a
/// trigger switched on.
fn scale_flare(actual: &mut Value, flare: f64, scale: f64) {
    let fields = pb2_game::atom::slot(flare)
        .and_then(|position| actual.get_mut("flare")?.get_mut(position))
        .and_then(Value::as_object_mut);
    if let Some(fields) = fields
        && fields.contains_key("scale_x")
    {
        fields.insert("scale_x".to_owned(), hex(scale));
    }
}

/// `vehicles[i].rotation`.
fn turn_vehicle(actual: &mut Value, vehicle: f64, rotation: f64) {
    let fields = pb2_game::atom::slot(vehicle)
        .and_then(|position| actual.get_mut("vehicles")?.get_mut(position))
        .and_then(Value::as_object_mut);
    if let Some(fields) = fields
        && fields.contains_key("rotation")
    {
        fields.insert("rotation".to_owned(), hex(rotation));
    }
}

/// `vehicles[i].gui.txt1.textColor=color` (when a character gets in
/// when it gets out), which the original keeps as the field's `color`:
/// the colors `color_player`, `color_friendly`, `color_enemy` and
/// `no_driver`.
fn color_vehicle_name(actual: &mut Value, vehicle: f64, color: NameColor) {
    let text = match color {
        NameColor::Player => "#AAFFAA",
        NameColor::Friendly => "#FFFF22",
        NameColor::Enemy => "#FF8888",
        NameColor::Empty => "#FFFFFF",
    };
    let Some(position) = pb2_game::atom::slot(vehicle) else {
        return;
    };
    for path in [
        vec!["vehicles"],
        vec!["globalThis", "vehicles"],
        vec!["root", "vehicles"],
    ] {
        let fields = path
            .iter()
            .try_fold(&mut *actual, |found, key| found.get_mut(*key))
            .and_then(|found| found.get_mut(position))
            .and_then(|found| found.get_mut("gui"))
            .and_then(|found| found.get_mut("txt1"))
            .and_then(Value::as_object_mut);
        if let Some(fields) = fields
            && fields.contains_key("color")
        {
            fields.insert("color".to_owned(), Value::String(text.to_owned()));
        }
    }
}

/// `game.removeChild(mc)` of a removed corpse or a destroyed gun: the clip
/// is marked removed and its children go with it, in the list and in its
/// copies under `globalThis` and `root`.
fn mark_removed(actual: &mut Value, list: &str, index: f64) {
    let Some(position) = pb2_game::atom::slot(index) else {
        return;
    };
    for path in [vec![list], vec!["globalThis", list], vec!["root", list]] {
        let fields = path
            .iter()
            .try_fold(&mut *actual, |found, key| found.get_mut(*key))
            .and_then(|found| found.get_mut(position))
            .and_then(Value::as_object_mut);
        let Some(fields) = fields else {
            continue;
        };
        if fields.contains_key("isRemoved") {
            fields.insert("isRemoved".to_owned(), Value::Bool(true));
        }
        if fields.contains_key("num_children") {
            fields.insert("num_children".to_owned(), hex(0.0));
        }
    }
}

/// `vehicles[i].visible=shown`, the field the sampler records as
/// `visible` and `_visible`.
fn show_vehicle(actual: &mut Value, vehicle: f64, shown: bool) {
    let fields = pb2_game::atom::slot(vehicle)
        .and_then(|position| actual.get_mut("vehicles")?.get_mut(position))
        .and_then(Value::as_object_mut);
    let Some(fields) = fields else {
        return;
    };
    for key in ["visible", "_visible"] {
        if fields.contains_key(key) {
            fields.insert(key.to_owned(), Value::Bool(shown));
        }
    }
}

/// `barrels[i].gotoAndPlay(frame)` or `gotoAndStop(frame)`: the clip's
/// `currentFrame` becomes the frame within 1 and `totalFrames`.
fn show_barrel_frame(actual: &mut Value, barrel: f64, frame: f64) {
    let Some(position) = pb2_game::atom::slot(barrel) else {
        return;
    };
    for sharing in sharing_barrels(actual, position) {
        show_barrel_slot_frame(actual, sharing, frame);
    }
}

/// The elements of `barrels` that hold the object element `position`
/// holds (`barrel_objects`, each element's first holder), the element
/// alone where the sample records no identity.
fn sharing_barrels(actual: &Value, position: usize) -> Vec<usize> {
    let Some(firsts) = actual.get("barrel_objects").and_then(Value::as_array) else {
        return vec![position];
    };
    let Some(first) = firsts.get(position).filter(|found| !found.is_null()) else {
        return vec![position];
    };
    firsts
        .iter()
        .enumerate()
        .filter(|(_, found)| *found == first)
        .map(|(sharing, _)| sharing)
        .collect()
}

/// [`show_barrel_frame`] on one element.
fn show_barrel_slot_frame(actual: &mut Value, position: usize, frame: f64) {
    let fields = actual
        .get_mut("barrels")
        .and_then(|barrels| barrels.get_mut(position))
        .and_then(Value::as_object_mut);
    let Some(fields) = fields else {
        return;
    };
    let total = fields
        .get("total_frames")
        .and_then(Value::as_str)
        .and_then(|text| u64::from_str_radix(text, 16).ok())
        .map(f64::from_bits);
    let Some(total) = total else {
        return;
    };
    let shown = frame.min(total).max(1.0);
    fields.insert("current_frame".to_owned(), hex(shown));
}

/// `surf_lnk[i].x` and `.y` at its door's position.
fn place_surface_link(actual: &mut Value, link: f64, horizontal: f64, vertical: f64) {
    let fields = pb2_game::atom::slot(link)
        .and_then(|position| actual.get_mut("surf_lnk")?.get_mut(position))
        .and_then(Value::as_object_mut);
    let Some(fields) = fields else {
        return;
    };
    fields.insert("position_horizontal".to_owned(), hex(horizontal));
    fields.insert("position_vertical".to_owned(), hex(vertical));
}

/// The bits of an index as a number.
fn index_bits(slot: usize) -> u64 {
    u32::try_from(slot).map_or(u64::MAX, |found| f64::from(found).to_bits())
}

fn hex(value: f64) -> Value {
    Value::String(format!("{:016x}", value.to_bits()))
}

/// Every `interpolation_data` that differs and whose newest sample has
/// the time of one of `times` takes its expected value.
fn take_interpolation(actual: &mut Value, expected: &Value, times: &[f64]) {
    match (actual, expected) {
        (Value::Object(produced), Value::Object(wanted)) => {
            for (key, wanted) in wanted {
                let Some(produced) = produced.get_mut(key) else {
                    continue;
                };
                if key == "interpolation_data" && produced != wanted {
                    let newest = wanted
                        .get(0)
                        .and_then(|sample| sample.get("t"))
                        .and_then(Value::as_str);
                    let is_written = times
                        .iter()
                        .any(|time| newest == Some(format!("{:016x}", time.to_bits()).as_str()));
                    if is_written {
                        *produced = wanted.clone();
                    }
                    continue;
                }
                take_interpolation(produced, wanted, times);
            }
        }
        (Value::Array(produced), Value::Array(wanted)) => {
            for (produced, wanted) in produced.iter_mut().zip(wanted) {
                take_interpolation(produced, wanted, times);
            }
        }
        _ => {}
    }
}

/// The display layers that hold the clips of the frame's effects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Layer {
    /// `game`.
    Game,
    /// `graphics_3d_front`.
    Front,
    /// `graphics_3d`.
    World,
}

impl Layer {
    /// The recorded name of the layer.
    fn name(self) -> &'static str {
        match self {
            Self::Game => "game",
            Self::Front => "graphics_3d_front",
            Self::World => "graphics_3d",
        }
    }
}

/// Effect kinds whose clip `effect` adds to `game`: blood 0, bubble 2,
/// splash 3, blood sprite 10 and the spawn text 20; every other kind goes
/// to `graphics_3d_front`.
const GAME_EFFECT_KINDS: [f64; 5] = [0.0, 2.0, 3.0, 10.0, 20.0];

/// The layer of an effect clip by its class.
fn class_layer(class: EffectClass) -> Layer {
    match class {
        EffectClass::Blood
        | EffectClass::Bubble
        | EffectClass::Splash
        | EffectClass::BloodSprite
        | EffectClass::SpawnText => Layer::Game,
        EffectClass::Spark
        | EffectClass::FireExplosion
        | EffectClass::Rail
        | EffectClass::RailTarget
        | EffectClass::FireSpark
        | EffectClass::Metal
        | EffectClass::BfgExplosion
        | EffectClass::Cinetic
        | EffectClass::Teleport
        | EffectClass::UnderwaterExplosion
        | EffectClass::PlasmaExplosion
        | EffectClass::Rail2
        | EffectClass::PlasmaBarExplosion
        | EffectClass::AltBlood
        | EffectClass::Rail3
        | EffectClass::Rail4
        | EffectClass::Rail5
        | EffectClass::Rail6 => Layer::Front,
    }
}

/// The layer of an effect clip by the bits of its kind.
fn kind_layer(bits: u64) -> Layer {
    let is_game = GAME_EFFECT_KINDS
        .iter()
        .any(|found| found.to_bits() == bits);
    if is_game {
        return Layer::Game;
    }
    Layer::Front
}

/// Gun classes whose projectile clip goes to
/// `graphics_3d_front`.
const FRONT_CLIP_CLASSES: [f64; 3] = [0.0, 5.0, 2.0];

/// Projectile frame whose clip goes to `graphics_3d_front`.
const FRONT_CLIP_BULLETS: f64 = 9.0;

/// The layer of each projectile slot's clip recorded before the frame,
/// by the rule of `shoot_bullet`: its gun class `cclass` and its frame.
fn recorded_projectile_layers(input: &Map<String, Value>) -> Vec<Option<Layer>> {
    let Some(slots) = input.get("puls").and_then(Value::as_array) else {
        return Vec::new();
    };
    let read = |slot: &Value, key: &str| {
        slot.get(key)
            .and_then(Value::as_str)
            .and_then(|text| u64::from_str_radix(text, 16).ok())
            .map(f64::from_bits)
    };
    slots
        .iter()
        .map(|slot| {
            if !slot.is_object() {
                return None;
            }
            let class = read(slot, "cclass")?;
            let frame = read(slot, "current_frame")?;
            let is_front = FRONT_CLIP_CLASSES.contains(&class) || frame == FRONT_CLIP_BULLETS;
            if is_front {
                return Some(Layer::Front);
            }
            Some(Layer::Game)
        })
        .collect()
}

/// The layer of each effect slot recorded before the frame.
fn recorded_effect_layers(input: &Map<String, Value>) -> Vec<Option<Layer>> {
    let Some(slots) = input.get("ef").and_then(Value::as_array) else {
        return Vec::new();
    };
    slots
        .iter()
        .map(|slot| {
            let kind = slot.get("@kind").and_then(Value::as_str)?;
            let bits = u64::from_str_radix(kind, 16).ok()?;
            Some(kind_layer(bits))
        })
        .collect()
}

/// `numChildren` of `game`, `graphics_3d_front` and `graphics_3d` after the
/// sprites case 383 adds ([`TriggerEvent::SpriteAdded`], less those it moves
/// from another layer, [`TriggerEvent::SpriteDetached`]) and the clips the frame's
/// events add and remove: [`Event::EffectPlaced`] adds its clip to the layer
/// of its class, [`Event::RemoveEffect`] removes the clip of its slot from
/// that clip's layer. [`Event::AddProjectileClip`] adds the `lazer` clip to
/// its layer and, as the clip library assembles it, its glow `rot_glow` to
/// `graphics_3d_front`; [`Event::RemoveProjectileClip`] removes both, the glow
/// through the clip's `onRemove`.
fn count_children(events: &Events, input: &Map<String, Value>, actual: &mut Value) {
    let mut slots = recorded_effect_layers(input);
    let mut projectiles = recorded_projectile_layers(input);
    let mut changes = [0_i32; 3];
    let mut change = |layer: Layer, step: i32| {
        let position = match layer {
            Layer::Game => 0,
            Layer::Front => 1,
            Layer::World => 2,
        };
        if let Some(count) = changes.get_mut(position) {
            *count += step;
        }
    };
    for event in &events.0 {
        match event {
            Event::EffectPlaced(index, class) => {
                let layer = class_layer(*class);
                change(layer, 1);
                if let Some(position) = pb2_game::atom::slot(*index) {
                    if slots.len() <= position {
                        slots.resize(position + 1, None);
                    }
                    if let Some(found) = slots.get_mut(position) {
                        *found = Some(layer);
                    }
                }
            }
            Event::AddProjectileClip(index, layer, _) => {
                let layer = match layer {
                    ClipLayer::Game => Layer::Game,
                    ClipLayer::Front => Layer::Front,
                };
                change(layer, 1);
                change(Layer::Front, 1);
                if let Some(position) = pb2_game::atom::slot(*index) {
                    if projectiles.len() <= position {
                        projectiles.resize(position + 1, None);
                    }
                    if let Some(found) = projectiles.get_mut(position) {
                        *found = Some(layer);
                    }
                }
            }
            Event::RemoveProjectileClip(index) => {
                let removed = pb2_game::atom::slot(*index)
                    .and_then(|position| projectiles.get_mut(position))
                    .and_then(Option::take);
                if let Some(layer) = removed {
                    change(layer, -1);
                    change(Layer::Front, -1);
                }
            }
            Event::RemoveEffect(index) => {
                let removed = pb2_game::atom::slot(*index)
                    .and_then(|position| slots.get_mut(position))
                    .and_then(Option::take);
                if let Some(layer) = removed {
                    change(layer, -1);
                }
            }
            Event::Trigger(TriggerEvent::NewCharacterClip) => change(Layer::Game, 1),
            Event::Trigger(TriggerEvent::SpriteAdded(_, layer)) => {
                let added = match layer {
                    SpriteLayer::World => Layer::World,
                    SpriteLayer::Game => Layer::Game,
                    SpriteLayer::Front => Layer::Front,
                };
                change(added, 1);
            }
            Event::Trigger(TriggerEvent::SpriteDetached(_, layer)) => {
                let left = match layer {
                    SpriteLayer::World => Layer::World,
                    SpriteLayer::Game => Layer::Game,
                    SpriteLayer::Front => Layer::Front,
                };
                change(left, -1);
            }
            Event::LoadMap(made) => {
                for event in made {
                    match event {
                        MapEvent::ClipMade(
                            ClipRef::Gun(_) | ClipRef::UnlistedGun | ClipRef::Barrel(_),
                        ) => {
                            change(Layer::Game, 1);
                        }
                        MapEvent::Simulation(Event::RemoveGunClip(_)) => change(Layer::Game, -1),
                        _ => {}
                    }
                }
            }
            Event::RemoveCharacterClip(_) | Event::RemoveGunClip(_) => change(Layer::Game, -1),
            _ => {}
        }
    }
    for (layer, step) in [
        (Layer::Game, changes[0]),
        (Layer::Front, changes[1]),
        (Layer::World, changes[2]),
    ] {
        if step == 0 {
            continue;
        }
        let count = actual
            .get_mut(layer.name())
            .and_then(Value::as_object_mut)
            .and_then(|fields| fields.get_mut("num_children"));
        if let Some(count) = count {
            let before = count
                .as_str()
                .and_then(|text| u64::from_str_radix(text, 16).ok())
                .map(f64::from_bits);
            if let Some(before) = before {
                *count = hex(before + f64::from(step));
            }
        }
    }
}

/// `upload_screenshot` hides the characters' and vehicles' labels
/// (`gui.visible`) and the hand holders (vehicles of kind 6).
fn hide_labels(actual: &mut Value) {
    let hide = |fields: &mut Map<String, Value>| {
        for key in ["visible", "_visible"] {
            if fields.contains_key(key) {
                fields.insert(key.to_owned(), Value::Bool(false));
            }
        }
    };
    for list in ["mens", "vehicles"] {
        let Some(elements) = actual.get_mut(list).and_then(Value::as_array_mut) else {
            continue;
        };
        for element in elements.iter_mut().filter_map(Value::as_object_mut) {
            if let Some(gui) = element.get_mut("gui").and_then(Value::as_object_mut) {
                hide(gui);
            }
            let is_holder = list == "vehicles"
                && element.get("typ").and_then(Value::as_str) == Some(HAND_HOLDER_KIND);
            if is_holder {
                hide(element);
            }
        }
    }
}

/// The kind of a hand holder as the samples record it, 6.
const HAND_HOLDER_KIND: &str = "4018000000000000";

/// `upload_screenshot` puts back what [`hide_labels`] kept: the values
/// before the call.
fn restore_labels(actual: &mut Value, input: &Map<String, Value>) {
    for list in ["mens", "vehicles"] {
        let Some(before) = input.get(list).and_then(Value::as_array) else {
            continue;
        };
        let Some(elements) = actual.get_mut(list).and_then(Value::as_array_mut) else {
            continue;
        };
        for (element, kept) in elements.iter_mut().zip(before) {
            let (Some(fields), Some(kept)) = (element.as_object_mut(), kept.as_object()) else {
                continue;
            };
            for key in ["visible", "_visible"] {
                if let Some(value) = kept.get(key) {
                    fields.insert(key.to_owned(), value.clone());
                }
            }
            let kept_gui = kept.get("gui").and_then(Value::as_object);
            let gui = fields.get_mut("gui").and_then(Value::as_object_mut);
            if let (Some(gui), Some(kept_gui)) = (gui, kept_gui) {
                for key in ["visible", "_visible"] {
                    if let Some(value) = kept_gui.get(key) {
                        gui.insert(key.to_owned(), value.clone());
                    }
                }
            }
        }
    }
}

/// The HUD clips `set_hud_alpha` fades, by the names the samples give.
const HUD_CLIPS: [&str; 8] = [
    "hp_box",
    "vehhp",
    "@weapon_bar",
    "nrg",
    "@sound_button",
    "@quality_button",
    "@music_button",
    "@hud_layer_crosshair",
];

/// `set_hud_alpha(alpha)`: each HUD clip takes the opacity.
fn fade_hud(actual: &mut Value, alpha: f64) {
    for name in HUD_CLIPS {
        if let Some(fields) = actual.get_mut(name).and_then(Value::as_object_mut) {
            fields.insert("alpha".to_owned(), hex(alpha));
        }
    }
}

/// The masks cases 293 gave decorations, after the call: each masked
/// decoration's `mask` is the dumped decoration it names, or `undefined`,
/// in the global lists and their copies on `globalThis` and `root`.
pub(crate) fn apply_decor_masks(events: &Events, actual: &mut Value) {
    let masks: Vec<(usize, Option<usize>)> = events
        .0
        .iter()
        .filter_map(|event| match event {
            Event::Trigger(TriggerEvent::DecorMask(masked, mask)) => Some((*masked, *mask)),
            _ => None,
        })
        .collect();
    if masks.is_empty() {
        return;
    }
    for (masked, _) in &masks {
        for decors in decor_lists(actual) {
            if let Some(fields) = decors.get_mut(*masked).and_then(Value::as_object_mut) {
                fields.insert("mask".to_owned(), serde_json::json!(["undefined"]));
            }
        }
    }
    for (masked, mask) in &masks {
        let Some(mask) = mask else {
            continue;
        };
        for decors in decor_lists(actual) {
            let Some(value) = decors.get(*mask).cloned() else {
                continue;
            };
            if let Some(fields) = decors.get_mut(*masked).and_then(Value::as_object_mut) {
                fields.insert("mask".to_owned(), value);
            }
        }
    }
}

/// The decoration lists of `actual`: `decors` and its copies on
/// `globalThis` and `root`.
fn decor_lists(actual: &mut Value) -> Vec<&mut Vec<Value>> {
    let Some(fields) = actual.as_object_mut() else {
        return Vec::new();
    };
    let mut lists = Vec::new();
    for (key, value) in fields.iter_mut() {
        match key.as_str() {
            "decors" => lists.extend(value.as_array_mut()),
            "globalThis" | "root" => lists.extend(
                value
                    .as_object_mut()
                    .and_then(|holder| holder.get_mut("decors"))
                    .and_then(Value::as_array_mut),
            ),
            _ => {}
        }
    }
    lists
}

/// `new_active.visible=true; new_active.gotoAndPlay(1)`: the banner shows
/// and its animation starts at its first frame, `float_frame` 0, as the
/// sprite sheets' play sets it.
fn show_new_active(actual: &mut Value) {
    let Some(fields) = actual.get_mut("new_active").and_then(Value::as_object_mut) else {
        return;
    };
    for key in ["visible", "_visible"] {
        if fields.contains_key(key) {
            fields.insert(key.to_owned(), Value::Bool(true));
        }
    }
    fields.insert("float_frame".to_owned(), hex(0.0));
}

/// `new_active` takes the stage position the view gives it, where the
/// banner shows.
fn place_new_active(actual: &mut Value, horizontal: f64, vertical: f64) {
    let Some(fields) = actual.get_mut("new_active").and_then(Value::as_object_mut) else {
        return;
    };
    let is_shown = fields
        .get("visible")
        .or_else(|| fields.get("_visible"))
        .and_then(Value::as_bool)
        == Some(true);
    if !is_shown {
        return;
    }
    fields.insert("position_horizontal".to_owned(), hex(horizontal));
    fields.insert("position_vertical".to_owned(), hex(vertical));
}
