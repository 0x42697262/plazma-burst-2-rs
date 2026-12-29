//! The color filters triggers put on clips: a `ColorMatrixFilter` made
//! into the implicit global `color_filter` (never declared), then given
//! to a clip as its only filter, which only the display reads.
use crate::level_variables::VariableValue;
use crate::site::Site;
use crate::trigger::events::TriggerEvent;
use crate::trigger::target::TargetValue;
use crate::trigger::{Game, Stop};
use alloc::vec::Vec;

/// A `ColorMatrixFilter` a trigger made.
#[derive(Debug, Clone, PartialEq)]
pub struct ColorFilter {
    /// `matrix`.
    pub matrix: FilterMatrix,
}

/// What a filter's `matrix` holds.
#[derive(Debug, Clone, PartialEq)]
pub enum FilterMatrix {
    /// An array of numbers: the constructor's identity
    /// ([`IDENTITY_MATRIX`]).
    Numbers(Vec<f64>),
    /// The value the constructor was given as it is: a level variable
    /// that is a non-empty text, a number other than 0 and NaN, or an
    /// array, which the filter shares.
    Value(VariableValue),
}

/// The matrix a `ColorMatrixFilter` takes where it is given none, or a
/// value that is false.
pub const IDENTITY_MATRIX: [f64; 20] = [
    1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    0.0,
];

/// Whether a level variable's value is true for `||`: not `undefined`,
/// 0, NaN or the empty text; an array, a plain object and a value of
/// `Object.prototype` always are.
fn is_truthy(value: &VariableValue) -> bool {
    match value {
        VariableValue::Undefined => false,
        VariableValue::Number(number) => *number != 0.0 && !number.is_nan(),
        VariableValue::Text(text) => !text.is_empty(),
        VariableValue::Array(_) | VariableValue::Object(_) | VariableValue::Inherited(_) => true,
    }
}

/// `new ColorMatrixFilter(m)`: `this.isColorMatrixFilter=true` (after
/// `FilterBase`'s `false`), then `this.matrix=m||[the identity]`.
fn color_matrix_filter(value: VariableValue) -> ColorFilter {
    let matrix = if is_truthy(&value) {
        FilterMatrix::Value(value)
    } else {
        FilterMatrix::Numbers(Vec::from(IDENTITY_MATRIX))
    };
    ColorFilter { matrix }
}

/// Case 403: `color_filter` becomes a `ColorMatrixFilter` of the level
/// variable B names, and gun `Math.floor(A)`'s clip takes it as its only
/// filter, `filters=new Array(color_filter)`, which only the display reads
/// ([`TriggerEvent::GunColorFilter`]): a matrix that is no array makes the
/// display throw at its `join` whenever the clip is drawn (a page error,
/// not the game loop's). A and B are the values the runner read before the
/// `switch`. A gun that does not exist throws at its `filters`, after the
/// filter was made; the plain object a thrown grenade leaves takes the
/// property as a new one, which nothing reads.
pub(crate) fn set_gun_filter(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let value = crate::trigger::variables::variable_of(game, second, Site::SetGunFilter1)?;
    game.state.color_filter = Some(color_matrix_filter(value));
    let index = pb2_js_number::js_floor(first.to_number());
    crate::atom::slot(index)
        .and_then(|at| game.world.guns.get(at))
        .ok_or(Stop::Thrown(Site::SetGunFilter2))?;
    game.events.push(crate::contact::Event::Trigger(
        TriggerEvent::GunColorFilter(index),
    ));
    Ok(())
}

/// Case 408: case 403 for decoration `Math.floor(A)`
/// ([`TriggerEvent::DecorColorFilter`]); a decoration that does not exist
/// throws at its `filters`, after the filter was made.
pub(crate) fn set_decor_filter(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let value = crate::trigger::variables::variable_of(game, second, Site::SetDecorFilter1)?;
    game.state.color_filter = Some(color_matrix_filter(value));
    let index = pb2_js_number::js_floor(first.to_number());
    crate::atom::slot(index)
        .and_then(|at| game.level.decors.get(at))
        .ok_or(Stop::Thrown(Site::SetDecorFilter2))?;
    let filter = game
        .state
        .color_filter
        .clone()
        .ok_or(Stop::Thrown(Site::SetDecorFilter2))?;
    game.events.push(crate::contact::Event::Trigger(
        TriggerEvent::DecorColorFilter(index, filter),
    ));
    Ok(())
}
