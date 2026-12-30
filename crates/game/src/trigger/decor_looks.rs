//! Actions that change how a decoration looks: its text and text color,
//! its tint, scale and opacity, and its place, on a region or on a gun.
//! Each reads the decoration into a `let` of the case, `mcc`, which
//! shadows the global `mcc` and leaves it alone; a decoration that does
//! not exist throws where its first property is written.
use crate::contact::Event;
use crate::level_variables::{VariableValue, read_variable, replace_with_variables};
use crate::map_load::decor::{DecorRecord, decoded_text, frame_of, move_decor};
use crate::script_text::utf16_length;
use crate::site::Site;
use crate::trigger::events::TriggerEvent;
use crate::trigger::target::{Side, TargetValue, parse_integer, read};
use crate::trigger::{Action, Game, Stop};
use alloc::string::String;

/// The length of a color text `#rrggbb` that case 232 reads.
const COLOR_LENGTH: usize = 7;

/// The masks and shifts of a color's red, green and blue bytes.
const CHANNELS: [(i32, u32); 3] = [(0x00FF_0000, 16), (0x0000_FF00, 8), (0x0000_00FF, 0)];

/// A channel's byte over this is its multiplier; case 232 doubles it, so
/// a byte of half of it leaves the channel as it is.
const CHANNEL_FULL: f64 = 255.0;

/// How much case 232 brightens: the multiplier is the byte over
/// [`CHANNEL_FULL`] times this, and the text's color byte the byte times
/// this.
const BRIGHTEN: f64 = 2.0;

/// The prefix of a text color, `color_prefix`.
const COLOR_PREFIX: &str = "#";

/// `to_int(v)`: `Math.floor(v)`, the number a decoration's index is read
/// as by cases 298, 299 and 345.
fn floored(value: &TargetValue) -> f64 {
    pb2_js_number::js_floor(value.to_number())
}

/// `decors[index]`, the decoration a case writes; it throws at `line`
/// where there is none.
fn decor_mut<'world>(
    game: &'world mut Game,
    index: f64,
    line: Site,
) -> Result<&'world mut DecorRecord, Stop> {
    crate::atom::slot(index)
        .and_then(|at| game.level.decors.get_mut(at))
        .ok_or(Stop::Thrown(line))
}

/// `if(mc.on_move) mc.on_move()`: the decoration's frame logic follows
/// its place, scale and turn ([`move_decor`]), and its sprites follow it
/// ([`TriggerEvent::DecorOnMove`]).
fn run_on_move(game: &mut Game, index: f64, line: Site) -> Result<(), Stop> {
    let record = decor_mut(game, index, line)?;
    if record.on_move {
        let frame = frame_of(&record.label);
        move_decor(record, frame);
        let placement = crate::atom::slot(index)
            .and_then(|at| game.level.decors.get(at))
            .map(|moved| {
                crate::map_load::decor::DecorPlacement::of(
                    moved,
                    &game.state.level_variables.arrays,
                )
            })
            .ok_or(Stop::Thrown(line))?;
        game.events
            .push(Event::Trigger(TriggerEvent::DecorOnMove(index, placement)));
    }
    Ok(())
}

/// `level_variables[name]` ([`read_variable`]); a lookup through a
/// prototype that is not modeled stops at `line`.
fn variable(game: &Game, name: &TargetValue, line: Site) -> Result<VariableValue, Stop> {
    let key = name.to_text().ok_or(Stop::Untranslated(line))?;
    read_variable(&game.state.level_variables, &key).ok_or(Stop::Untranslated(line))
}

/// Case 231: decoration A shows text B with the level's variables
/// written in and its entities turned back, `unescape`. A is converted
/// and not written back; a decoration with no text field throws.
pub(crate) fn set_text(game: &mut Game, action: Action) -> Result<(), Stop> {
    let index = read(game.level, action, Side::First, Site::SetText1)?
        .parse_integer()
        .to_number();
    let second = read(game.level, action, Side::Second, Site::SetText2)?;
    let has_field = decor_mut(game, index, Site::SetText2)?.has_text_field;
    if !has_field {
        return Err(Stop::Thrown(Site::SetText2));
    }
    let raw = second.to_text().ok_or(Stop::Untranslated(Site::SetText2))?;
    let replaced = replace_with_variables(&game.state.level_variables, &raw);
    let text = decoded_text(&replaced);
    crate::map_load::decor::set_field_text(decor_mut(game, index, Site::SetText2)?, Some(text));
    Ok(())
}

/// `hex_byte(n)`: the channel as two lowercase hexadecimal digits,
/// between 0 and 255.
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
/// nothing; `undefined` throws when its length is read. `color_text`,
/// `color_number`, `r`, `g` and `b` are `var` locals of the runner. The
/// tint, `transform.colorTransform` and `_use_color_transform` of the
/// clip and of each child, is display: [`TriggerEvent::DecorTint`].
pub(crate) fn set_color(game: &mut Game, action: Action) -> Result<(), Stop> {
    let index = read(game.level, action, Side::First, Site::SetColor1)?
        .parse_integer()
        .to_number();
    let color = read(game.level, action, Side::Second, Site::SetColor2)?;
    let text = match &color {
        TargetValue::Text(text) => text.clone(),
        TargetValue::Number(_) => return Ok(()),
        TargetValue::Undefined => return Err(Stop::Thrown(Site::SetColor3)),
        TargetValue::Method => return Err(Stop::Untranslated(Site::SetColor3)),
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
        decor_mut(game, index, Site::SetColor4)?;
        game.events.push(Event::Trigger(TriggerEvent::DecorTint(
            index,
            multipliers[0],
            multipliers[1],
            multipliers[2],
        )));
        let record = decor_mut(game, index, Site::SetColor5)?;
        if record.has_text_field {
            let mut shown = String::from(COLOR_PREFIX);
            for byte in [red, green, blue] {
                shown.push_str(&hex_byte(f64::from(byte) * BRIGHTEN));
            }
            crate::map_load::decor::set_field_color(record, shown);
        }
    }
    Ok(())
}

/// `mc.scaleX=mc.scaleY=value` of decoration `index`, then its
/// `on_move`, at the places `sites` gives.
fn scale(
    game: &mut Game,
    index: f64,
    value: VariableValue,
    sites: (Site, Site),
) -> Result<(), Stop> {
    let record = decor_mut(game, index, sites.0)?;
    record.scale_y = value.clone();
    record.scale_x = value;
    run_on_move(game, index, sites.1)
}

/// `mc.scaleX=width`, then its `on_move` (case 267).
pub(crate) fn stretch(game: &mut Game, index: f64, width: f64) -> Result<(), Stop> {
    decor_mut(game, index, Site::SetDecorWidth2)?.scale_x = VariableValue::Number(width);
    run_on_move(game, index, Site::Stretch)
}

/// `mc.scaleY=height`, then its `on_move` (case 268).
pub(crate) fn heighten(game: &mut Game, index: f64, height: f64) -> Result<(), Stop> {
    decor_mut(game, index, Site::SetDecorHeight2)?.scale_y = VariableValue::Number(height);
    run_on_move(game, index, Site::Heighten)
}

/// Case 233: decoration A is scaled by `parseFloat(B)` both ways. A is
/// converted and not written back.
pub(crate) fn set_scale(game: &mut Game, action: Action) -> Result<(), Stop> {
    let index = read(game.level, action, Side::First, Site::SetScale4)?
        .parse_integer()
        .to_number();
    let value = read(game.level, action, Side::Second, Site::SetScale5)?.parse_float();
    decor_mut(game, index, Site::SetScale5)?;
    scale(
        game,
        index,
        VariableValue::Number(value),
        (Site::SetScale5, Site::SetScale6),
    )
}

/// Case 234: decoration A is scaled both ways by variable B as it is:
/// `undefined`, a text or an array stays what it is, as the clip's `scaleX`
/// and `scaleY` are data properties that only the display and case 300 read.
/// A is converted and not written back.
pub(crate) fn set_scale_from_variable(game: &mut Game, action: Action) -> Result<(), Stop> {
    let index = read(game.level, action, Side::First, Site::SetScaleFromVariable4)?
        .parse_integer()
        .to_number();
    let name = read(
        game.level,
        action,
        Side::Second,
        Site::SetScaleFromVariable5,
    )?;
    let value = variable(game, &name, Site::SetScaleFromVariable5)?;
    decor_mut(game, index, Site::SetScaleFromVariable5)?;
    scale(
        game,
        index,
        value,
        (Site::SetScaleFromVariable5, Site::SetScaleFromVariable6),
    )
}

/// Case 252: decoration A turns to the value of variable B as it is (a
/// text, an array or `undefined` too, which only the display reads), then
/// its `on_move` runs. A is converted and not written back.
pub(crate) fn set_turn_from_variable(game: &mut Game, action: Action) -> Result<(), Stop> {
    let index = read(game.level, action, Side::First, Site::SetTurnFromVariable1)?
        .parse_integer()
        .to_number();
    let name = read(game.level, action, Side::Second, Site::SetTurnFromVariable2)?;
    let value = variable(game, &name, Site::SetTurnFromVariable2)?;
    decor_mut(game, index, Site::SetTurnFromVariable2)?.rotation = value;
    run_on_move(game, index, Site::SetTurnFromVariable3)
}

/// Case 253: decoration A turns to `parseFloat(B)` degrees, then its
/// `on_move` runs. Neither target is written back; a decoration that does
/// not exist throws at the turn.
pub(crate) fn set_turn(game: &mut Game, action: Action) -> Result<(), Stop> {
    let index = read(game.level, action, Side::First, Site::SetTurn1)?
        .parse_integer()
        .to_number();
    let turn = read(game.level, action, Side::Second, Site::SetTurn2)?.parse_float();
    decor_mut(game, index, Site::SetTurn2)?.rotation = VariableValue::Number(turn);
    run_on_move(game, index, Site::SetTurn3)
}

/// `mc.alpha=value; mc.visible=mc.alpha<=0?false:true`, then its
/// `on_move`.
fn fade(game: &mut Game, index: f64, value: f64, sites: (Site, Site)) -> Result<(), Stop> {
    let record = decor_mut(game, index, sites.0)?;
    record.alpha = value;
    let is_hidden = record.alpha <= 0.0;
    record.visible = !is_hidden;
    run_on_move(game, index, sites.1)
}

/// Case 298: decoration `Math.floor(A)` takes opacity `parseFloat(B)`
/// (the runner's `Number`) and is hidden at none. A and B are the values
/// the runner read before the `switch`.
pub(crate) fn set_opacity(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let index = floored(first);
    decor_mut(game, index, Site::SetOpacity1)?;
    fade(
        game,
        index,
        second.parse_float(),
        (Site::SetOpacity1, Site::SetOpacity2),
    )
}

/// Case 299: as case 298, with the opacity `parseFloat` of variable B.
pub(crate) fn set_opacity_from_variable(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let index = floored(first);
    let value = variable(game, second, Site::SetOpacityFromVariable1)?
        .parse_float(&game.state.level_variables.arrays);
    decor_mut(game, index, Site::SetOpacityFromVariable1)?;
    fade(
        game,
        index,
        value,
        (Site::SetOpacityFromVariable1, Site::SetOpacityFromVariable2),
    )
}

/// Case 300: decoration A takes gun B's place and turn, and turns its
/// scales to the gun's sides; the frame loop interpolates it with the
/// atoms: it joins the set [`crate::contact::State::interpolated_decors`]
/// unless it is in it. B is converted and written back. A gun that
/// `place_from_atoms` has not placed since it was made has no
/// `atom_rotation`: the decoration's rotation becomes `undefined`.
/// `Math.abs` reads the decoration's scales as numbers, so a text or
/// `undefined` case 234 put there becomes a number.
pub(crate) fn follow_gun(game: &mut Game, action: Action) -> Result<(), Stop> {
    let index = read(game.level, action, Side::First, Site::FollowGun1)?
        .parse_integer()
        .to_number();
    let second = parse_integer(game.level, action, Side::Second, Site::FollowGun2)?;
    let gun = second
        .slot()
        .and_then(|at| game.world.guns.get(at))
        .ok_or(Stop::Thrown(Site::FollowGun3))?;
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
        .ok_or(Stop::Thrown(Site::FollowGun3))?;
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
    run_on_move(game, index, Site::FollowGun4)?;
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

/// `gun.scaleX>0 ? Math.abs(scale) : -Math.abs(scale)`.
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
pub(crate) fn move_to_region(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let index = floored(first);
    let region = crate::atom::slot(floored(second))
        .and_then(|at| game.world.regions.get(at))
        .ok_or(Stop::Thrown(Site::MoveToRegion1))?;
    let corner = (region.position_horizontal, region.position_vertical);
    decor_mut(game, index, Site::MoveToRegion1)?.position_horizontal = corner.0;
    decor_mut(game, index, Site::MoveToRegion2)?.position_vertical = corner.1;
    Ok(())
}

/// The length of a color text `#` and six hexadecimal digits, the only
/// one case 193 reads.
const SKY_COLOR_LENGTH: usize = 7;

/// The channel masks and shifts of a color number, red, green and blue.
const SKY_CHANNELS: [(i32, i32); 3] = [(0x00FF_0000, 16), (0x0000_FF00, 8), (0x0000_00FF, 0)];

/// A channel's largest value and the multiplier it gives at it.
const SKY_CHANNEL_SCALE: (f64, f64) = (255.0, 2.0);

/// Case 193: target A, a color text of seven code units (`#` and six
/// hexadecimal digits), tints the sky: each channel `c` multiplies by
/// `c/255*2`. The digits are read by `parse_integer`'s `parseInt(…,16)`,
/// NaN giving 0. Another length does nothing, a number's is `undefined`;
/// `undefined` throws at its length. The runner's `var` locals
/// `color_text`, `color_number`, `r`, `g` and `b` hold the steps.
pub(crate) fn set_sky_color(game: &mut Game, action: Action) -> Result<(), Stop> {
    let color = read(game.level, action, Side::First, Site::SetSkyColor1)?;
    let text = match color {
        TargetValue::Text(text) => text,
        TargetValue::Number(_) => return Ok(()),
        TargetValue::Undefined => return Err(Stop::Thrown(Site::SetSkyColor2)),
        TargetValue::Method => return Err(Stop::Untranslated(Site::SetSkyColor2)),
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

/// Cases 466 and 467: the global `mcc` (not a `let` here) takes
/// decoration `Math.floor(A)`, whose `scaleX` (466) or `scaleY` (467)
/// becomes `Number` (the runner's `parseFloat`) of variable B, then its
/// `on_move` runs. A decoration that does not exist leaves `mcc`
/// `undefined` and throws at the write. A and B are the values the runner
/// read before the `switch`.
pub(crate) fn set_scale_axis_by_variable(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
    axis: DecorScale,
) -> Result<(), Stop> {
    let (first, second) = targets;
    let (read_line, move_line) = match axis {
        DecorScale::Across => (Site::SetScaleAxisByVariable1, Site::SetScaleAxisByVariable2),
        DecorScale::Down => (Site::SetScaleAxisByVariable3, Site::SetScaleAxisByVariable4),
    };
    let index = floored(first);
    let at = crate::atom::slot(index).filter(|at| game.level.decors.get(*at).is_some());
    game.state.mcc = at.map(crate::contact::Subject::Decor);
    let arrays = &game.state.level_variables.arrays;
    let value = variable(game, second, read_line)?.parse_float(arrays);
    let record = decor_mut(game, index, read_line)?;
    match axis {
        DecorScale::Across => record.scale_x = VariableValue::Number(value),
        DecorScale::Down => record.scale_y = VariableValue::Number(value),
    }
    run_on_move(game, index, move_line)
}

/// Case 462: the global `mcc` takes decoration `Math.floor(A)`, which
/// takes the place `x`, `y` and turn `rotation` of barrel `Math.floor(B)`
/// (the runner's `target_b` becomes that number), then its `on_move`
/// runs. A barrel that does not exist throws where its `x` is read, a
/// decoration that does not exist at the write; `mcc` is set before.
pub(crate) fn move_to_barrel(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let index = floored(first);
    let at = crate::atom::slot(index).filter(|at| game.level.decors.get(*at).is_some());
    game.state.mcc = at.map(crate::contact::Subject::Decor);
    let barrel_index = floored(second);
    let barrel = |game: &Game, line: Site| {
        crate::atom::slot(barrel_index)
            .and_then(|found| game.world.barrels.get(found))
            .map(|found| {
                (
                    found.position_horizontal,
                    found.position_vertical,
                    found.rotation,
                )
            })
            .ok_or(Stop::Thrown(line))
    };
    let (horizontal, _, _) = barrel(game, Site::MoveToBarrel1)?;
    decor_mut(game, index, Site::MoveToBarrel1)?.position_horizontal = horizontal;
    let (_, vertical, _) = barrel(game, Site::MoveToBarrel2)?;
    decor_mut(game, index, Site::MoveToBarrel2)?.position_vertical = vertical;
    let (_, _, rotation) = barrel(game, Site::MoveToBarrel3)?;
    decor_mut(game, index, Site::MoveToBarrel3)?.rotation = VariableValue::Number(rotation);
    run_on_move(game, index, Site::MoveToBarrel4)
}

/// Case 257: decoration `parse_integer(A)`, the case's `let` local,
/// turns to variable B, read as radians: `value/Math.PI*180` degrees;
/// then its `on_move` runs. A is converted and not written back; a
/// decoration that does not exist throws at the write.
pub(crate) fn turn_by_variable(game: &mut Game, action: Action) -> Result<(), Stop> {
    let index = read(game.level, action, Side::First, Site::TurnByVariable1)?
        .parse_integer()
        .to_number();
    let value =
        crate::trigger::variables::variable_at(game, action, Side::Second, Site::TurnByVariable2)?;
    let degrees =
        value.to_number(&game.state.level_variables.arrays) / core::f64::consts::PI * HALF_TURN;
    decor_mut(game, index, Site::TurnByVariable2)?.rotation = VariableValue::Number(degrees);
    run_on_move(game, index, Site::TurnByVariable3)
}

/// Case 258: decoration `parse_integer(A)` turns to `parseFloat(B)`
/// radians, as case 257 does; neither target is written back.
pub(crate) fn turn_by_radians(game: &mut Game, action: Action) -> Result<(), Stop> {
    let index = read(game.level, action, Side::First, Site::TurnByRadians1)?
        .parse_integer()
        .to_number();
    let radians = read(game.level, action, Side::Second, Site::TurnByRadians2)?.parse_float();
    let degrees = radians / core::f64::consts::PI * HALF_TURN;
    decor_mut(game, index, Site::TurnByRadians2)?.rotation = VariableValue::Number(degrees);
    run_on_move(game, index, Site::TurnByRadians3)
}

/// Degrees in half a turn.
const HALF_TURN: f64 = 180.0;

/// The labels of case 343's `switch`: the view's middle, top left, top
/// right, bottom right and bottom left.
const VIEW_PLACES: [f64; 5] = [0.0, 1.0, 2.0, 3.0, 4.0];

/// Case 343: decoration `Math.floor(A)` goes to a place on the view by
/// `Math.floor(B)` ([`VIEW_PLACES`]: its middle, top left, top right,
/// bottom right or bottom left; any other value, the `default`, nowhere).
/// The view's size in world units is `screenX/game_scale` by
/// `screenY/game_scale`, the runner's `var` locals `view_width` and
/// `view_height`, and `decor_index` holds the index. A and B are the
/// values the runner read before the `switch`; a decoration that does not
/// exist throws where its `x` is written. The `on_move` does not run.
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
        (
            -(game_x - width / 2.0),
            -(game_y - height / 2.0),
            (Site::MoveToViewPlace1, Site::MoveToViewPlace2),
        ),
        (
            -game_x,
            -game_y,
            (Site::MoveToViewPlace3, Site::MoveToViewPlace4),
        ),
        (
            -(game_x - width),
            -game_y,
            (Site::MoveToViewPlace5, Site::MoveToViewPlace6),
        ),
        (
            -(game_x - width),
            -(game_y - height),
            (Site::MoveToViewPlace7, Site::MoveToViewPlace8),
        ),
        (
            -game_x,
            -(game_y - height),
            (Site::MoveToViewPlace9, Site::MoveToViewPlace10),
        ),
    ];
    let place = VIEW_PLACES
        .iter()
        .zip(places)
        .find(|(label, _)| **label == chosen)
        .map(|(_, place)| place);
    if let Some((horizontal, vertical, (first_line, second_line))) = place {
        decor_mut(game, index, first_line)?.position_horizontal = horizontal;
        decor_mut(game, index, second_line)?.position_vertical = vertical;
    }
    Ok(())
}

/// Case 344: variable A takes decoration `Math.floor(B)`'s `rotation` as
/// it is (a number, or whatever a trigger copied into it). A and B are
/// the values the runner read before the `switch`; a decoration that does
/// not exist throws.
pub(crate) fn read_rotation(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let index = floored(second);
    let rotation = decor_mut(game, index, Site::ReadRotation)?.rotation.clone();
    let name = crate::trigger::variables::name_of(first, Site::ReadRotation)?;
    crate::level_variables::write_variable(game.state, Site::ReadRotation, name, rotation);
    Ok(())
}

/// Case 379: the children of flare `Math.floor(A)` (`flare`, `flare`) are
/// tinted by B with the level's variables written in, where the flare
/// exists and B has seven code units: `parse_integer(B.substr(1),16)`,
/// floored, gives each channel `c` the multiplier `c/255*2`, as case 193
/// tints the sky. The runner's `var` locals `color_number`, `r`, `g` and
/// `b` hold the steps; display only.
pub(crate) fn set_flare_color(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let index = floored(first);
    let raw = second
        .to_text()
        .ok_or(Stop::Untranslated(Site::SetFlareColor))?;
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

/// Case 192: the sky shows frame `parse_integer(A)` (`sky.gotoAndStop`, a
/// number clamped to the sky's frames); A is converted and not written
/// back. A value that is no number, `undefined` or a method, leaves the
/// frame NaN.
pub(crate) fn set_sky_frame(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = read(game.level, action, Side::First, Site::SetSkyFrame)?.parse_integer();
    game.level.sky_frame = crate::map_load::info::sky_frame(first.to_number());
    Ok(())
}

/// The blend modes case 478 accepts.
const BLEND_MODES: [&str; 14] = [
    "normal",
    "layer",
    "multiply",
    "screen",
    "lighten",
    "darken",
    "difference",
    "add",
    "subtract",
    "invert",
    "alpha",
    "erase",
    "overlay",
    "hardlight",
];

/// The chat line case 478 says for a blend mode it does not accept.
const INVALID_BLEND_MODE: &str =
    "Invalid blend mode for Decoration, try valid strings mentioned in the level editor manual.";

/// The color of that line.
const INVALID_BLEND_COLOR: &str = "#FF0000";

/// Case 478: the global `mcc` becomes decoration `Math.floor(A)`, and its
/// `blendMode` B with the level's variables written in, where it is one
/// of the [`BLEND_MODES`]; any other says [`INVALID_BLEND_MODE`] in the
/// chat. A decoration that does not exist throws at the write.
pub(crate) fn set_blend_mode(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let index = floored(first);
    let at = crate::atom::slot(index).filter(|at| game.level.decors.get(*at).is_some());
    game.state.mcc = at.map(crate::contact::Subject::Decor);
    let text = second
        .to_text()
        .ok_or(Stop::Untranslated(Site::SetBlendMode1))?;
    let blend_mode = replace_with_variables(&game.state.level_variables, &text);
    if BLEND_MODES.contains(&blend_mode.as_str()) {
        decor_mut(game, index, Site::SetBlendMode1)?.blend_mode = Some(blend_mode);
    } else {
        crate::trigger::dialog_say(
            game.state,
            game.events,
            INVALID_BLEND_MODE,
            String::from(INVALID_BLEND_COLOR),
        )
        .ok_or(Stop::Thrown(Site::SetBlendMode2))?;
    }
    Ok(())
}
