//! Actions that change how a decoration looks: its text and text color,
//! its tint, scale and opacity, and its place, on a region or on a gun.
//! Each reads the decoration into a `let` of the case, `$Т0TpA`, which
//! shadows the global `mcc` and leaves it alone; a decoration that does
//! not exist throws where its first property is written.
use crate::contact::Event;
use crate::level_variables::{VariableValue, read_variable, replace_with_variables};
use crate::map_load::decor::{DecorRecord, decoded_text, frame_of, move_decor};
use crate::script_text::utf16_length;
use crate::trigger::events::TriggerEvent;
use crate::trigger::target::{Side, TargetValue, parse_integer, read};
use crate::trigger::{Action, Game, Stop};
use alloc::string::String;

/// The length of a color text `#rrggbb` that case 232 reads.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:3226–3226
const COLOR_LENGTH: usize = 7;

/// The masks and shifts of a color's red, green and blue bytes.
///
/// Original: literals in `$pАTIТ`, game/scripts/actions.js:3229–3231
const CHANNELS: [(i32, u32); 3] = [(0x00FF_0000, 16), (0x0000_FF00, 8), (0x0000_00FF, 0)];

/// A channel's byte over this is its multiplier; case 232 doubles it, so
/// a byte of half of it leaves the channel as it is.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:3233–3233
const CHANNEL_FULL: f64 = 255.0;

/// How much case 232 brightens: the multiplier is the byte over
/// [`CHANNEL_FULL`] times this, and the text's color byte the byte times
/// this.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:3233–3256
const BRIGHTEN: f64 = 2.0;

/// The prefix of a text color, `$TlAp`.
///
/// Original: `$TlAp`, game/scripts/actions.js:3256–3256
const COLOR_PREFIX: &str = "#";

/// `$НpНoс(v)`: `Math.floor(v)`, the number a decoration's index is read
/// as by cases 298, 299 and 345.
fn floored(value: &TargetValue) -> f64 {
    pb2_js_number::js_floor(value.to_number())
}

/// `decors[index]`, the decoration a case writes; it throws at `line`
/// where there is none.
fn decor_mut<'world>(
    game: &'world mut Game,
    index: f64,
    line: u32,
) -> Result<&'world mut DecorRecord, Stop> {
    crate::atom::slot(index)
        .and_then(|at| game.level.decors.get_mut(at))
        .ok_or(Stop::Thrown(line))
}

/// `if(mc.on_move) mc.on_move()`: the decoration's frame logic follows
/// its place, scale and turn ([`move_decor`]), and its sprites follow it
/// ([`TriggerEvent::DecorOnMove`]).
fn run_on_move(game: &mut Game, index: f64, line: u32) -> Result<(), Stop> {
    let record = decor_mut(game, index, line)?;
    if record.on_move {
        let frame = frame_of(&record.label);
        move_decor(record, frame);
        game.events
            .push(Event::Trigger(TriggerEvent::DecorOnMove(index)));
    }
    Ok(())
}

/// `level_variables[name]`; a name inherited from `Object.prototype`
/// stops at `line`.
fn variable(game: &Game, name: &TargetValue, line: u32) -> Result<VariableValue, Stop> {
    let key = name.to_text().ok_or(Stop::Untranslated(line))?;
    read_variable(&game.state.level_variables, &key).ok_or(Stop::Untranslated(line))
}

/// Case 231: decoration A shows text B with the level's variables
/// written in and its entities turned back, `$оeoce`. A is converted and
/// not written back; a decoration with no text field throws.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:3213–3219
pub(crate) fn set_text(game: &mut Game, action: Action) -> Result<(), Stop> {
    let index = read(game.level, action, Side::First, 3215)?
        .parse_integer()
        .to_number();
    let second = read(game.level, action, Side::Second, 3217)?;
    let has_field = decor_mut(game, index, 3217)?.has_text_field;
    if !has_field {
        return Err(Stop::Thrown(3217));
    }
    let raw = second.to_text().ok_or(Stop::Untranslated(3217))?;
    let replaced = replace_with_variables(&game.state.level_variables, &raw);
    let text = decoded_text(&replaced);
    decor_mut(game, index, 3217)?.text = Some(text);
    Ok(())
}

/// `$eеоA1(n)`: the channel as two lowercase hexadecimal digits, between
/// 0 and 255.
///
/// Original: `$eеоA1`, game/scripts/actions.js:3247–3254
fn hex_byte(value: f64) -> String {
    let clamped = crate::contact::js_min(CHANNEL_FULL, crate::contact::js_max(0.0, value));
    let digits = alloc::format!("{:x}", pb2_js_number::to_int32(clamped));
    if utf16_length(&digits) < 2 {
        let mut padded = String::from("0");
        padded.push_str(&digits);
        return padded;
    }
    digits
}

/// Case 232: decoration A and its children are tinted with color B, a
/// text `#rrggbb`: each channel multiplied by twice its byte over 255; a
/// text field takes the color of the doubled bytes. Any other B does
/// nothing; `undefined` throws when its length is read. `$OcНAM`,
/// `$HОТOo`, `r`, `g` and `b` are `var` locals of the runner. The tint,
/// `transform.colorTransform` and `_use_color_transform` of the clip and
/// of each child, is display: [`TriggerEvent::DecorTint`].
///
/// Original: `$pАTIТ`, game/scripts/actions.js:3221–3260
pub(crate) fn set_color(game: &mut Game, action: Action) -> Result<(), Stop> {
    let index = read(game.level, action, Side::First, 3223)?
        .parse_integer()
        .to_number();
    let color = read(game.level, action, Side::Second, 3225)?;
    let text = match &color {
        TargetValue::Text(text) => text.clone(),
        TargetValue::Number(_) => return Ok(()),
        TargetValue::Undefined => return Err(Stop::Thrown(3226)),
        TargetValue::Method => return Err(Stop::Untranslated(3226)),
    };
    if utf16_length(&text) == COLOR_LENGTH {
        let digits = crate::script_text::after_first_unit(&text);
        let parsed = crate::script_text::parse_int_hexadecimal(&digits);
        let value = if parsed.is_nan() {
            0.0
        } else {
            parsed
        };
        let bits = pb2_js_number::to_int32(value);
        let [red, green, blue] = CHANNELS.map(|(mask, shift)| (bits & mask) >> shift);
        let multipliers = [red, green, blue].map(|byte| f64::from(byte) / CHANNEL_FULL * BRIGHTEN);
        decor_mut(game, index, 3235)?;
        game.events.push(Event::Trigger(TriggerEvent::DecorTint(
            index,
            multipliers[0],
            multipliers[1],
            multipliers[2],
        )));
        let record = decor_mut(game, index, 3245)?;
        if record.has_text_field {
            let mut shown = String::from(COLOR_PREFIX);
            for byte in [red, green, blue] {
                shown.push_str(&hex_byte(f64::from(byte) * BRIGHTEN));
            }
            record.text_color = shown;
        }
    }
    Ok(())
}

/// `mc.scaleX=mc.scaleY=value` of decoration `index`, then its
/// `on_move`.
fn scale(game: &mut Game, index: f64, value: VariableValue, line: u32) -> Result<(), Stop> {
    let record = decor_mut(game, index, line)?;
    record.scale_y = value.clone();
    record.scale_x = value;
    run_on_move(game, index, line + 2)
}

/// `mc.scaleX=width`, then its `on_move` (case 267, actions.js:3545–3548).
pub(crate) fn stretch(game: &mut Game, index: f64, width: f64) -> Result<(), Stop> {
    decor_mut(game, index, 3545)?.scale_x = VariableValue::Number(width);
    run_on_move(game, index, 3547)
}

/// `mc.scaleY=height`, then its `on_move` (case 268, actions.js:3555–3558).
pub(crate) fn heighten(game: &mut Game, index: f64, height: f64) -> Result<(), Stop> {
    decor_mut(game, index, 3555)?.scale_y = VariableValue::Number(height);
    run_on_move(game, index, 3557)
}

/// Case 233: decoration A is scaled by `parseFloat(B)` both ways. A is
/// converted and not written back.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:3262–3271
pub(crate) fn set_scale(game: &mut Game, action: Action) -> Result<(), Stop> {
    let index = read(game.level, action, Side::First, 3264)?
        .parse_integer()
        .to_number();
    let value = read(game.level, action, Side::Second, 3266)?.parse_float();
    decor_mut(game, index, 3266)?;
    scale(game, index, VariableValue::Number(value), 3266)
}

/// Case 234: decoration A is scaled both ways by variable B as it is:
/// `undefined`, a text or an array stays what it is, as the clip's
/// `scaleX` and `scaleY` are data properties (game/scripts/flash.js:687–688)
/// that only the display and case 300 read. A is converted and not
/// written back.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:3273–3282
pub(crate) fn set_scale_from_variable(game: &mut Game, action: Action) -> Result<(), Stop> {
    let index = read(game.level, action, Side::First, 3275)?
        .parse_integer()
        .to_number();
    let name = read(game.level, action, Side::Second, 3277)?;
    let value = variable(game, &name, 3277)?;
    decor_mut(game, index, 3277)?;
    scale(game, index, value, 3277)
}

/// Case 252: decoration A turns to the value of variable B as it is (a
/// text, an array or `undefined` too, which only the display reads), then
/// its `on_move` runs. A is converted and not written back.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:3389–3398
pub(crate) fn set_turn_from_variable(game: &mut Game, action: Action) -> Result<(), Stop> {
    let index = read(game.level, action, Side::First, 3391)?
        .parse_integer()
        .to_number();
    let name = read(game.level, action, Side::Second, 3393)?;
    let value = variable(game, &name, 3393)?;
    decor_mut(game, index, 3393)?.rotation = value;
    run_on_move(game, index, 3395)
}

/// Case 253: decoration A turns to `parseFloat(B)` degrees, then its
/// `on_move` runs. Neither target is written back; a decoration that does
/// not exist throws at the turn.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:3399–3408
pub(crate) fn set_turn(game: &mut Game, action: Action) -> Result<(), Stop> {
    let index = read(game.level, action, Side::First, 3401)?
        .parse_integer()
        .to_number();
    let turn = read(game.level, action, Side::Second, 3403)?.parse_float();
    decor_mut(game, index, 3403)?.rotation = VariableValue::Number(turn);
    run_on_move(game, index, 3405)
}

/// `mc.alpha=value; mc.visible=mc.alpha<=0?false:true`, then its
/// `on_move`.
fn fade(game: &mut Game, index: f64, value: f64, line: u32) -> Result<(), Stop> {
    let record = decor_mut(game, index, line)?;
    record.alpha = value;
    let is_hidden = record.alpha <= 0.0;
    record.visible = !is_hidden;
    run_on_move(game, index, line + 2)
}

/// Case 298: decoration `Math.floor(A)` takes opacity `parseFloat(B)`
/// (the runner's `Number`) and is hidden at none. A and B are the values
/// the runner read before the `switch`.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:3880–3896
pub(crate) fn set_opacity(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let index = floored(first);
    decor_mut(game, index, 3889)?;
    fade(game, index, second.parse_float(), 3889)
}

/// Case 299: as case 298, with the opacity `parseFloat` of variable B.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:3897–3914
pub(crate) fn set_opacity_from_variable(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let index = floored(first);
    let value = variable(game, second, 3906)?.parse_float(&game.state.level_variables.arrays);
    decor_mut(game, index, 3906)?;
    fade(game, index, value, 3906)
}

/// Case 300: decoration A takes gun B's place and turn, and turns its
/// scales to the gun's sides; the frame loop interpolates it with the
/// atoms: it joins the set [`crate::contact::State::interpolated_decors`]
/// unless it is in it (frame2.js:38274 and 41266–41270). B is converted
/// and written back. A gun that `place_from_atoms` has not placed since
/// it was made has no `$оАH1e` (frame2.js:9074): the decoration's
/// rotation becomes `undefined`. `Math.abs` reads the decoration's
/// scales as numbers, so a text or `undefined` case 234 put there
/// becomes a number.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:3915–3943
pub(crate) fn follow_gun(game: &mut Game, action: Action) -> Result<(), Stop> {
    let index = read(game.level, action, Side::First, 3917)?
        .parse_integer()
        .to_number();
    let second = parse_integer(game.level, action, Side::Second, 3918)?;
    let gun = second
        .slot()
        .and_then(|at| game.world.guns.get(at))
        .ok_or(Stop::Thrown(3924))?;
    let place = (
        gun.clip.atom_horizontal,
        gun.clip.atom_vertical,
        gun.clip
            .atom_rotation
            .map_or(VariableValue::Undefined, VariableValue::Number),
    );
    let arrays = &game.state.level_variables.arrays;
    let sides = (
        gun.clip.scale_x.to_number(arrays),
        gun.clip.scale_y.to_number(arrays),
    );
    let record = crate::atom::slot(index)
        .and_then(|at| game.level.decors.get_mut(at))
        .ok_or(Stop::Thrown(3924))?;
    record.position_horizontal = place.0;
    record.position_vertical = place.1;
    record.rotation = place.2;
    let arrays = &game.state.level_variables.arrays;
    let own = (
        record.scale_x.to_number(arrays),
        record.scale_y.to_number(arrays),
    );
    let scale_x = side_of(sides.0, own.0);
    record.scale_x = VariableValue::Number(scale_x);
    let scale_y = side_of(sides.1, own.1);
    record.scale_y = VariableValue::Number(scale_y);
    run_on_move(game, index, 3938)?;
    let is_listed = game
        .state
        .interpolated_decors
        .iter()
        .any(|listed| listed.to_bits() == index.to_bits());
    if !is_listed {
        game.state.interpolated_decors.push(index);
    }
    Ok(())
}

/// `gun.scaleX>0 ? Math.abs(scale) : -Math.abs(scale)` (actions.js:3928–3936).
fn side_of(gun_scale: f64, scale: f64) -> f64 {
    if gun_scale > 0.0 {
        scale.abs()
    } else {
        -scale.abs()
    }
}

/// Case 345: decoration `Math.floor(A)` goes to the corner of region
/// `Math.floor(B)`. A and B are the values the runner read before the
/// `switch`.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:4342–4345
pub(crate) fn move_to_region(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let index = floored(first);
    let region = crate::atom::slot(floored(second))
        .and_then(|at| game.world.regions.get(at))
        .ok_or(Stop::Thrown(4343))?;
    let corner = (region.position_horizontal, region.position_vertical);
    decor_mut(game, index, 4343)?.position_horizontal = corner.0;
    decor_mut(game, index, 4344)?.position_vertical = corner.1;
    Ok(())
}

/// The length of a color text `#` and six hexadecimal digits, the only
/// one case 193 reads.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:2931–2931
const SKY_COLOR_LENGTH: usize = 7;

/// The channel masks and shifts of a color number, red, green and blue.
///
/// Original: literals in `$pАTIТ`, game/scripts/actions.js:2934–2936
const SKY_CHANNELS: [(i32, i32); 3] = [(0x00FF_0000, 16), (0x0000_FF00, 8), (0x0000_00FF, 0)];

/// A channel's largest value and the multiplier it gives at it.
///
/// Original: literals in `$pАTIТ`, game/scripts/actions.js:2938–2938
const SKY_CHANNEL_SCALE: (f64, f64) = (255.0, 2.0);

/// Case 193: target A, a color text of seven code units (`#` and six
/// hexadecimal digits), tints the sky: each channel `c` multiplies by
/// `c/255*2`. The digits are read by `$eАеА0`'s `parseInt(…,16)`, NaN
/// giving 0. Another length does nothing, a number's is `undefined`;
/// `undefined` throws at its length. The runner's `var` locals `$OcНAM`,
/// `$HОТOo`, `r`, `g` and `b` hold the steps.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2929–2940
pub(crate) fn set_sky_color(game: &mut Game, action: Action) -> Result<(), Stop> {
    let color = read(game.level, action, Side::First, 2930)?;
    let text = match color {
        TargetValue::Text(text) => text,
        TargetValue::Number(_) => return Ok(()),
        TargetValue::Undefined => return Err(Stop::Thrown(2931)),
        TargetValue::Method => return Err(Stop::Untranslated(2931)),
    };
    if utf16_length(&text) != SKY_COLOR_LENGTH {
        return Ok(());
    }
    let digits =
        crate::script_text::parse_int_hexadecimal(&crate::script_text::after_first_unit(&text));
    let number = if digits.is_nan() {
        0.0
    } else {
        digits
    };
    let whole = pb2_js_number::to_int32(number);
    let [red, green, blue] = SKY_CHANNELS.map(|(mask, shift)| {
        let channel = f64::from((whole & mask) >> shift);
        channel / SKY_CHANNEL_SCALE.0 * SKY_CHANNEL_SCALE.1
    });
    game.events
        .push(Event::Trigger(TriggerEvent::SkyColor(red, green, blue)));
    Ok(())
}

/// Which scale of a decoration cases 466 and 467 set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DecorScale {
    /// Case 466: `scaleX`.
    Across,
    /// Case 467: `scaleY`.
    Down,
}

/// Cases 466 and 467: the global `mcc` (`$Т0TpA`, not a `let` here)
/// takes decoration `Math.floor(A)`, whose `scaleX` (466) or `scaleY`
/// (467) becomes `Number` (the runner's `parseFloat`) of variable B, then
/// its `on_move` runs. A decoration that does not exist leaves `mcc`
/// `undefined` and throws at the write. A and B are the values the runner
/// read before the `switch`.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:5188–5203
pub(crate) fn set_scale_axis_by_variable(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
    axis: DecorScale,
) -> Result<(), Stop> {
    let (first, second) = targets;
    let start = match axis {
        DecorScale::Across => 5189,
        DecorScale::Down => 5197,
    };
    let index = floored(first);
    let at = crate::atom::slot(index).filter(|at| game.level.decors.get(*at).is_some());
    game.state.mcc = at.map(crate::contact::Subject::Decor);
    let arrays = &game.state.level_variables.arrays;
    let value = variable(game, second, start + 1)?.parse_float(arrays);
    let record = decor_mut(game, index, start + 1)?;
    match axis {
        DecorScale::Across => record.scale_x = VariableValue::Number(value),
        DecorScale::Down => record.scale_y = VariableValue::Number(value),
    }
    run_on_move(game, index, start + 2)
}

/// The labels of case 343's `switch`: the view's middle, top left, top
/// right, bottom right and bottom left.
///
/// Original: case labels in `$pАTIТ`, game/scripts/actions.js:4315–4331
const VIEW_PLACES: [f64; 5] = [0.0, 1.0, 2.0, 3.0, 4.0];

/// Case 343: decoration `Math.floor(A)` goes to a place on the view by
/// `Math.floor(B)` ([`VIEW_PLACES`]: its middle, top left, top right,
/// bottom right or bottom left; any other value, the `default`, nowhere).
/// The view's size in world units is `screenX/game_scale` by
/// `screenY/game_scale`, the runner's `var` locals `$AОp1М` and `$00оТе`,
/// and `$р0ОIl` holds the index. A and B are the values the runner read
/// before the `switch`; a decoration that does not exist throws where its
/// `x` is written. The `on_move` does not run.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:4302–4338
#[expect(clippy::float_cmp, reason = "The switch compares strictly")]
pub(crate) fn move_to_view_place(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let width = game.state.screen_x / game.state.game_scale;
    let height = game.state.screen_y / game.state.game_scale;
    let index = floored(first);
    let chosen = floored(second);
    let (game_x, game_y) = (game.state.game_horizontal, game.state.game_vertical);
    let places = [
        (-(game_x - width / 2.0), -(game_y - height / 2.0), 4316),
        (-game_x, -game_y, 4320),
        (-(game_x - width), -game_y, 4324),
        (-(game_x - width), -(game_y - height), 4328),
        (-game_x, -(game_y - height), 4332),
    ];
    let place = VIEW_PLACES
        .iter()
        .zip(places)
        .find(|(label, _)| **label == chosen)
        .map(|(_, place)| place);
    if let Some((horizontal, vertical, line)) = place {
        decor_mut(game, index, line)?.position_horizontal = horizontal;
        decor_mut(game, index, line + 1)?.position_vertical = vertical;
    }
    Ok(())
}

/// Case 344: variable A takes decoration `Math.floor(B)`'s `rotation` as
/// it is (a number, or whatever a trigger copied into it). A and B are
/// the values the runner read before the `switch`; a decoration that does
/// not exist throws.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:4339–4341
pub(crate) fn read_rotation(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let index = floored(second);
    let rotation = decor_mut(game, index, 4340)?.rotation.clone();
    let name = crate::trigger::variables::name_of(first, 4340)?;
    crate::level_variables::write_variable(game.state, 4340, name, rotation);
    Ok(())
}

/// Case 379: the children of flare `Math.floor(A)` (`flare`, `$Alcсe`)
/// are tinted by B with the level's variables written in, where the flare
/// exists and B has seven code units: `$eАеА0(B.substr(1),16)`, floored,
/// gives each channel `c` the multiplier `c/255*2`, as case 193 tints the
/// sky. The runner's `var` locals `$HОТOo`, `r`, `g` and `b` hold the
/// steps; display only.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:4583–4598
pub(crate) fn set_flare_color(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let index = floored(first);
    let raw = second.to_text().ok_or(Stop::Untranslated(4585))?;
    let text = replace_with_variables(&game.state.level_variables, &raw);
    let exists =
        crate::atom::slot(index).is_some_and(|at| game.world.flares.flare.get(at).is_some());
    if !exists {
        return Ok(());
    }
    if utf16_length(&text) != SKY_COLOR_LENGTH {
        return Ok(());
    }
    let digits =
        crate::script_text::parse_int_hexadecimal(&crate::script_text::after_first_unit(&text));
    let number = if digits.is_nan() {
        0.0
    } else {
        digits
    };
    let whole = pb2_js_number::to_int32(pb2_js_number::js_floor(number));
    let [red, green, blue] = SKY_CHANNELS.map(|(mask, shift)| {
        let channel = f64::from((whole & mask) >> shift);
        channel / SKY_CHANNEL_SCALE.0 * SKY_CHANNEL_SCALE.1
    });
    game.events.push(Event::Trigger(TriggerEvent::FlareColor(
        index, red, green, blue,
    )));
    Ok(())
}

/// Case 192: the sky shows frame `$eАеА0(A)` (`sky.gotoAndStop`, a number
/// clamped to the sky's frames, game/scripts/flash.js:1011); A is
/// converted and not written back. A value that is no number, `undefined`
/// or a method, leaves the frame NaN.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2926–2928
pub(crate) fn set_sky_frame(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = read(game.level, action, Side::First, 2927)?.parse_integer();
    game.level.sky_frame = crate::map_load::info::sky_frame(first.to_number());
    Ok(())
}
