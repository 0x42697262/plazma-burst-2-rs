//! Actions that make sprites by name (`trigger_sprites`), pick the one
//! the drawing actions draw into (`overlay_sprite_made`), draw lines,
//! fills and circles between regions, and place, turn, scale and fade a
//! sprite. What a sprite draws is display
//! ([`TriggerEvent::SpriteDrawn`]); a sprite's place, turn, scale and
//! opacity are kept ([`crate::map_load::level::TriggerSprite`]).
use crate::contact::Event;
use crate::level_variables::replace_with_variables;
use crate::site::Site;
use crate::trigger::characters::region;
use crate::trigger::events::{LayerProperty, SpriteDrawing, SpriteLayer, TriggerEvent};
use crate::trigger::sprite_lookup::{
    HAS_OWN_PROPERTY, SpriteLookup, Stored, own_sprite, owns, resolve, store_new_sprite,
};
use crate::trigger::target::TargetValue;
use crate::trigger::variables::variable_of;
use crate::trigger::{Game, Stop};
use alloc::string::String;
use pb2_js_number::js_floor;

/// The color `TextField.AsHexColor` falls back to.
const FALLBACK_COLOR: &str = "#000000";

/// The highest floored B that adds a sprite to `graphics_3d`.
const WORLD_LAYER_MOST: f64 = 1.0;

/// The floored B that adds a sprite to `game`.
const GAME_LAYER: f64 = 2.0;

/// The display properties the sprite cases write, by their names.
const HORIZONTAL_NAME: &str = crate::level_variables::HORIZONTAL_NAME;

/// See [`HORIZONTAL_NAME`].
const VERTICAL_NAME: &str = "y";

/// See [`HORIZONTAL_NAME`].
const ROTATION_NAME: &str = "rotation";

/// See [`HORIZONTAL_NAME`].
const SCALE_HORIZONTAL_NAME: &str = "scaleX";

/// See [`HORIZONTAL_NAME`].
const SCALE_VERTICAL_NAME: &str = "scaleY";

/// See [`HORIZONTAL_NAME`].
const OPACITY_NAME: &str = "alpha";

/// Case 433 gives the opacity in percent.
const PERCENT: f64 = 100.0;

/// The runner's targets A and B as it read them before the `switch`.
type Targets = (TargetValue, TargetValue);

/// `replace_with_variables(A)`: the key of a sprite. A method stops at
/// `line`.
fn key_of(game: &Game, value: &TargetValue, line: Site) -> Result<String, Stop> {
    let text = value.to_text().ok_or(Stop::Untranslated(line))?;
    Ok(replace_with_variables(&game.state.level_variables, &text))
}

/// `trigger_sprites[replace_with_variables(A)].graphics`, which must be a
/// sprite's: any other value has no `graphics` (`null` for a layer), and
/// calling its method throws at `line`.
fn existing_sprite(game: &mut Game, value: &TargetValue, line: Site) -> Result<usize, Stop> {
    let key = key_of(game, value, line)?;
    match resolve(game, &key)? {
        SpriteLookup::Sprite(sprite) => Ok(sprite),
        SpriteLookup::Inert
        | SpriteLookup::Label
        | SpriteLookup::Missing
        | SpriteLookup::Layer(_)
        | SpriteLookup::ObjectPrototype => Err(Stop::Thrown(line)),
    }
}

/// `overlay_sprite_made.graphics`: `undefined` throws at `line`.
fn overlay(game: &Game, line: Site) -> Result<usize, Stop> {
    game.level.overlay_sprite_made.ok_or(Stop::Thrown(line))
}

/// `TextField.AsHexColor(v)`: `v` where it is a six-digit hex color
/// (`#rrggbb`), else black. `v` that is no text has no `startsWith` and
/// throws at `line`.
fn as_hex_color(value: &TargetValue, line: Site) -> Result<String, Stop> {
    let TargetValue::Text(text) = value else {
        return Err(Stop::Thrown(line));
    };
    if crate::trigger::character_looks::is_six_digit_hex_code(text) {
        return Ok(text.clone());
    }
    Ok(String::from(FALLBACK_COLOR))
}

/// `regions[v].x` and `regions[v].y`; a region that does not exist
/// throws at `line`.
fn region_corner(game: &Game, value: &TargetValue, line: Site) -> Result<(f64, f64), Stop> {
    let found = region(game, value, line)?;
    Ok((found.position_horizontal, found.position_vertical))
}

/// The drawing call `drawing` on sprite `sprite`.
fn draw(game: &mut Game, sprite: usize, drawing: SpriteDrawing) {
    game.events
        .push(Event::Trigger(TriggerEvent::SpriteDrawn(sprite, drawing)));
}

/// Case 382: a line from the corner of region A to that of region B into
/// `overlay_sprite_made`.
pub(crate) fn draw_line(game: &mut Game, targets: &Targets) -> Result<(), Stop> {
    let (first, second) = targets;
    let sprite = overlay(game, Site::DrawLine1)?;
    let (horizontal, vertical) = region_corner(game, first, Site::DrawLine1)?;
    draw(game, sprite, SpriteDrawing::MoveTo(horizontal, vertical));
    let sprite = overlay(game, Site::DrawLine2)?;
    let (horizontal, vertical) = region_corner(game, second, Site::DrawLine2)?;
    draw(game, sprite, SpriteDrawing::LineTo(horizontal, vertical));
    Ok(())
}

/// Case 383: where `trigger_sprites` does not own A, a new sprite is
/// stored under `replace_with_variables(A)` and what that key then reads
/// is added to the layer `Math.floor(B)` names: 1 or less the world, 2 the
/// game, else the front ([`store_new_sprite`]).
///
/// The key `__proto__` makes the new sprite the object's prototype (its
/// setter), whose own properties and class members every later lookup of
/// a name the object does not own then reads, and which `__proto__`
/// reads back to add it to its layer. A sprite the object owns under
/// `hasOwnProperty` is no function: the test throws.
///
/// # Quirk
/// The test reads A as it is and the key has the variables written in.
/// `case_383_checks_the_raw_key_before_replacing_variables` pins both
/// reads: a repeated variable replaces the sprite but a literal does not.
pub(crate) fn make_sprite(game: &mut Game, targets: &Targets) -> Result<(), Stop> {
    let (first, second) = targets;
    let tested = first
        .to_text()
        .ok_or(Stop::Untranslated(Site::MakeSprite))?;
    if own_sprite(game.level, HAS_OWN_PROPERTY).is_some() {
        return Err(Stop::Thrown(Site::MakeSprite));
    }
    if owns(game.level, &tested) {
        return Ok(());
    }
    let key = key_of(game, first, Site::MakeSprite)?;
    let stored = store_new_sprite(game, &key)?;
    let layer = sprite_layer(js_floor(second.to_number()));
    match stored {
        Stored::Sprite(sprite) => add_child(game, sprite, layer),
        Stored::Missing => {}
        Stored::Label => return Err(Stop::Thrown(Site::AddChildType)),
    }
    Ok(())
}

/// `layer.addChild(sprite)`: a sprite already there stays; one in
/// another layer leaves it first.
fn add_child(game: &mut Game, sprite: usize, layer: SpriteLayer) {
    let Some(found) = game.level.sprites.get_mut(sprite) else {
        return;
    };
    let parent = found.parent;
    if parent == Some(layer) {
        return;
    }
    found.parent = Some(layer);
    if let Some(old) = parent {
        game.events
            .push(Event::Trigger(TriggerEvent::SpriteDetached(sprite, old)));
    }
    game.events
        .push(Event::Trigger(TriggerEvent::SpriteAdded(sprite, layer)));
}

/// The layer of a floored B: 1 or less the world, 2 the game, anything
/// else (NaN included) the front.
fn sprite_layer(number: f64) -> SpriteLayer {
    if number <= WORLD_LAYER_MOST {
        return SpriteLayer::World;
    }
    if number == GAME_LAYER {
        return SpriteLayer::Game;
    }
    SpriteLayer::Front
}

/// Case 384: `overlay_sprite_made` becomes
/// `trigger_sprites[replace_with_variables(A)]`: a sprite, or `None` for
/// `undefined` or any other value, into which no drawing case can draw. A
/// getter that throws throws here.
pub(crate) fn pick_sprite(game: &mut Game, targets: &Targets) -> Result<(), Stop> {
    let key = key_of(game, &targets.0, Site::PickSprite)?;
    game.level.overlay_sprite_made = match resolve(game, &key)? {
        SpriteLookup::Sprite(sprite) => Some(sprite),
        SpriteLookup::Inert
        | SpriteLookup::Label
        | SpriteLookup::Missing
        | SpriteLookup::Layer(_)
        | SpriteLookup::ObjectPrototype => None,
    };
    Ok(())
}

/// Case 385: sprite A begins a fill of color B (`AsHexColor`).
pub(crate) fn begin_fill(game: &mut Game, targets: &Targets) -> Result<(), Stop> {
    let (first, second) = targets;
    let sprite = existing_sprite(game, first, Site::BeginFill)?;
    let color = as_hex_color(second, Site::BeginFill)?;
    draw(game, sprite, SpriteDrawing::BeginFill(color));
    Ok(())
}

/// Which call without arguments cases 386 and 388 make on sprite A.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SpriteCall {
    /// Case 386, `endFill()`.
    EndFill,
    /// Case 388, `clear()`.
    Clear,
}

/// Cases 386 and 388: sprite A ends its fill, or clears what it drew.
pub(crate) fn call_sprite(
    game: &mut Game,
    targets: &Targets,
    call: SpriteCall,
) -> Result<(), Stop> {
    let line = match call {
        SpriteCall::EndFill => Site::CallSprite1,
        SpriteCall::Clear => Site::CallSprite2,
    };
    let sprite = existing_sprite(game, &targets.0, line)?;
    let drawing = match call {
        SpriteCall::EndFill => SpriteDrawing::EndFill,
        SpriteCall::Clear => SpriteDrawing::Clear,
    };
    draw(game, sprite, drawing);
    Ok(())
}

/// Case 387: a circle at the corner of region A, of radius `Number(B)`
/// (the runner's `parseFloat`), into `overlay_sprite_made`.
pub(crate) fn draw_circle(game: &mut Game, targets: &Targets) -> Result<(), Stop> {
    let (first, second) = targets;
    let sprite = overlay(game, Site::DrawCircle)?;
    let (horizontal, vertical) = region_corner(game, first, Site::DrawCircle)?;
    let radius = second.parse_float();
    draw(
        game,
        sprite,
        SpriteDrawing::DrawCircle(horizontal, vertical, radius),
    );
    Ok(())
}

/// Case 418: a rectangle into `overlay_sprite_made` from the corner of
/// region `Math.floor(A)` as wide and high as the distances to the
/// corner of region `Math.floor(B)` (`Math.abs`).
pub(crate) fn draw_rectangle(game: &mut Game, targets: &Targets) -> Result<(), Stop> {
    let (first, second) = targets;
    let sprite = overlay(game, Site::DrawRectangle)?;
    let from = TargetValue::Number(js_floor(first.to_number()));
    let to = TargetValue::Number(js_floor(second.to_number()));
    let (horizontal, vertical) = region_corner(game, &from, Site::DrawRectangle)?;
    let (far_horizontal, far_vertical) = region_corner(game, &to, Site::DrawRectangle)?;
    let width = (horizontal - far_horizontal).abs();
    let height = (vertical - far_vertical).abs();
    draw(
        game,
        sprite,
        SpriteDrawing::DrawRect(horizontal, vertical, width, height),
    );
    Ok(())
}

/// Case 389: `overlay_sprite_made` draws its lines `Number(A)` wide
/// (`parseFloat`) in color B (`AsHexColor`).
pub(crate) fn set_stroke(game: &mut Game, targets: &Targets) -> Result<(), Stop> {
    let (first, second) = targets;
    let sprite = overlay(game, Site::SetStroke)?;
    let width = first.parse_float();
    let color = as_hex_color(second, Site::SetStroke)?;
    draw(game, sprite, SpriteDrawing::StrokeStyle(width, color));
    Ok(())
}

/// Where the pen of cases 390 and 391 goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pen {
    /// Case 390, `moveTo`.
    Move,
    /// Case 391, `lineTo`.
    Line,
}

/// Cases 390 and 391: sprite A moves its pen to (390), or draws a line
/// to (391), the corner of region B.
pub(crate) fn draw_to_region(game: &mut Game, targets: &Targets, pen: Pen) -> Result<(), Stop> {
    let line = match pen {
        Pen::Move => Site::DrawToRegion1,
        Pen::Line => Site::DrawToRegion2,
    };
    let (first, second) = targets;
    let sprite = existing_sprite(game, first, line)?;
    let (horizontal, vertical) = region_corner(game, second, line)?;
    let drawing = match pen {
        Pen::Move => SpriteDrawing::MoveTo(horizontal, vertical),
        Pen::Line => SpriteDrawing::LineTo(horizontal, vertical),
    };
    draw(game, sprite, drawing);
    Ok(())
}

/// Case 443: `overlay_sprite_made.graphics` has no method of the name the
/// case calls, so the call throws after its arguments: `Number` of
/// variable A and the color from variable B's `substr(1)`, which throws
/// first where B holds no text.
pub(crate) fn call_missing_style(game: &mut Game, targets: &Targets) -> Result<(), Stop> {
    let (first, second) = targets;
    overlay(game, Site::CallMissingStyle)?;
    variable_of(game, first, Site::CallMissingStyle)?;
    variable_of(game, second, Site::CallMissingStyle)?;
    Err(Stop::Thrown(Site::CallMissingStyle))
}

/// Which property of sprite A cases 413 to 415, 419 and 433 set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SpriteProperty {
    /// Case 413, `x`.
    Horizontal,
    /// Case 414, `y`.
    Vertical,
    /// Case 415, `rotation`.
    Rotation,
    /// Case 419, `scaleX` and `scaleY`.
    Scale,
    /// Case 433, `alpha`, from percent.
    Opacity,
}

/// Cases 413 to 415, 419 and 433: a property of sprite A takes `Number`
/// (the runner's `parseFloat`) of variable B, the opacity divided by 100.
/// The sprite is read first (twice for 419, whose `scaleY` is written
/// first), then the variable; [`write_property`] writes it.
pub(crate) fn set_sprite_property(
    game: &mut Game,
    targets: &Targets,
    property: SpriteProperty,
) -> Result<(), Stop> {
    let line = match property {
        SpriteProperty::Horizontal => Site::SetSpriteProperty1,
        SpriteProperty::Vertical => Site::SetSpriteProperty2,
        SpriteProperty::Rotation => Site::SetSpriteProperty3,
        SpriteProperty::Scale => Site::SetSpriteProperty4,
        SpriteProperty::Opacity => Site::SetSpriteProperty5,
    };
    let (first, second) = targets;
    let key = key_of(game, first, line)?;
    let found = resolve(game, &key)?;
    let written = (found, line);
    match property {
        SpriteProperty::Horizontal => {
            let number = number_of(game, second, line)?;
            write_property(game, written, LayerProperty::Horizontal, number)
        }
        SpriteProperty::Vertical => {
            let number = number_of(game, second, line)?;
            write_property(game, written, LayerProperty::Vertical, number)
        }
        SpriteProperty::Rotation => {
            let number = number_of(game, second, line)?;
            write_property(game, written, LayerProperty::Rotation, number)
        }
        SpriteProperty::Scale => {
            let again = resolve(game, &key)?;
            let number = number_of(game, second, line)?;
            write_property(game, (again, line), LayerProperty::ScaleVertical, number)?;
            write_property(game, written, LayerProperty::ScaleHorizontal, number)
        }
        SpriteProperty::Opacity => {
            let number = number_of(game, second, line)? / PERCENT;
            write_property(game, written, LayerProperty::Opacity, number)
        }
    }
}

/// `Number(level_variables[B])`, as the runner's `parseFloat` gives it.
fn number_of(game: &Game, value: &TargetValue, line: Site) -> Result<f64, Stop> {
    Ok(variable_of(game, value, line)?.parse_float(&game.state.level_variables.arrays))
}

/// `target[property]=number`, where `target` is what A read: a sprite
/// keeps it; a value without effect ([`SpriteLookup::Inert`], a label)
/// drops it; `undefined` and `null` throw at `line`; a layer takes it
/// for display ([`TriggerEvent::LayerChanged`]), and the `game` clip
/// keeps it ([`crate::contact::State::game_clip_look`] and its place and
/// scale, which the camera and the anti-tamper read).
///
/// `Object.prototype` (`__proto__` before case 383 made a prototype
/// sprite) takes it as an enumerable property, which every object of the
/// page that lacks it then reads and every `for in` lists
/// ([`crate::level_variables::LevelVariables::object_prototype`]).
fn write_property(
    game: &mut Game,
    (target, line): (SpriteLookup, Site),
    property: LayerProperty,
    number: f64,
) -> Result<(), Stop> {
    match target {
        SpriteLookup::Sprite(found) => {
            let sprite = game
                .level
                .sprites
                .get_mut(found)
                .ok_or(Stop::Thrown(line))?;
            match property {
                LayerProperty::Horizontal => sprite.position_horizontal = number,
                LayerProperty::Vertical => sprite.position_vertical = number,
                LayerProperty::Rotation => sprite.rotation = number,
                LayerProperty::ScaleHorizontal => sprite.scale_x = number,
                LayerProperty::ScaleVertical => sprite.scale_y = number,
                LayerProperty::Opacity => sprite.alpha = number,
            }
            Ok(())
        }
        SpriteLookup::Inert | SpriteLookup::Label => Ok(()),
        SpriteLookup::Missing => Err(Stop::Thrown(line)),
        SpriteLookup::ObjectPrototype => {
            let name = match property {
                LayerProperty::Horizontal => HORIZONTAL_NAME,
                LayerProperty::Vertical => VERTICAL_NAME,
                LayerProperty::Rotation => ROTATION_NAME,
                LayerProperty::ScaleHorizontal => SCALE_HORIZONTAL_NAME,
                LayerProperty::ScaleVertical => SCALE_VERTICAL_NAME,
                LayerProperty::Opacity => OPACITY_NAME,
            };
            crate::level_variables::store_object_prototype(
                &mut game.state.level_variables,
                name,
                crate::level_variables::VariableValue::Number(number),
            );
            Ok(())
        }
        SpriteLookup::Layer(layer) => {
            if layer == SpriteLayer::Game {
                let state = &mut *game.state;
                match property {
                    LayerProperty::Horizontal => state.game_horizontal = number,
                    LayerProperty::Vertical => state.game_vertical = number,
                    LayerProperty::ScaleHorizontal => state.game_clip_scale.0 = number,
                    LayerProperty::ScaleVertical => state.game_clip_scale.1 = number,
                    LayerProperty::Rotation => state.game_clip_look.rotation = number,
                    LayerProperty::Opacity => state.game_clip_look.alpha = number,
                }
            }
            game.events.push(Event::Trigger(TriggerEvent::LayerChanged(
                layer, property, number,
            )));
            Ok(())
        }
    }
}
