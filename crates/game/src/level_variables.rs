//! The level's variables `level_variables`: a plain object the map loader
//! empties and the trigger actions fill. `set_hint` puts a text through
//! `replace_with_variables`, which writes each variable's value in place
//! of its name.
//!
//! # NaN bits
//! A script cannot tell NaNs apart, but the samples read every number's
//! bits, so this module keeps what V8 keeps. V8's runtime writes a NaN
//! that it stores into a field it keeps as a double as the canonical
//! `7ff8000000000000`; its store handlers keep the bits
//! (tools/oracle/nan-stores.ts cites the V8 sources and measures each
//! case). [`write_variable`] follows the object's storage, each
//! property's field ([`Field`]) while the object has fast properties, and
//! what each store site has cached
//! ([`crate::contact::State::variable_store_caches`]).
//!
//! # Not modeled
//! - The transitions an earlier object of the page left: the root map of
//!   `{}` is shared by every empty object literal, so a later level that
//!   adds the same names in the same order, or a game object that added
//!   a name first, finds a transition whose field may already hold any
//!   value, and a store handler may add the property and keep a NaN's
//!   bits (a transitioning store only silences it,
//!   src/ic/accessor-assembler.cc:1956–1962). [`write_variable`] takes
//!   every new property as the first of its map, and every map of a new
//!   level's object but that of `{}` as new to the store sites' caches.
//! - A number V8 holds in a heap number though it is a small integer (a
//!   load from a field kept as a double gives one): [`Representation::of`]
//!   takes every small integer as a small integer.
//! - The first action of the page, which runs before the runner has its
//!   feedback vector: V8's generic store takes it, and a site's first
//!   store there is no miss.
use crate::contact::State;
use crate::number_text::number_to_string;
use crate::script_text::parse_float;
use crate::script_value::string_to_number;
use crate::site::Site;
use alloc::string::String;
use alloc::vec::Vec;

/// A value a trigger action stores in a level variable: `undefined`, a
/// number, a text, an array or a plain object.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum VariableValue {
    /// `undefined`: what a variable that does not exist, or a target that
    /// is a hole, gives; and a property not yet set.
    #[default]
    Undefined,
    /// A number, written as `String(number)` gives it.
    Number(f64),
    /// A text.
    Text(String),
    /// An array, held by reference: every variable holding the same
    /// [`ArrayId`] holds one array, as a copy of a variable (case 125)
    /// copies the reference.
    Array(ArrayId),
    /// A plain object, held by reference as an array is: the voice case
    /// 198 makes, which [`LevelVariables::objects`] holds.
    Object(ObjectId),
    /// What a plain object gives for a name it does not own that
    /// `Object.prototype` has: one of its methods, or the prototype itself
    /// (`level_variables["toString"]`, `level_variables["__proto__"]`).
    Inherited(Inherited),
}

/// A value of `Object.prototype`: a method, by its property name, or the
/// prototype itself. One of each exists for the page, so two equal
/// values are the same object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Inherited {
    /// The method `Object.prototype[name]`, a function.
    Method(&'static str),
    /// `Object.prototype` itself, which `__proto__` gives.
    Prototype,
}

/// The name `Function.prototype.toString` gives a native method that its
/// property name does not: `constructor` is the function `Object`.
///
/// Original: ECMA-262 `Object.prototype.constructor`
const CONSTRUCTOR: (&str, &str) = ("constructor", "Object");

/// What `Function.prototype.toString` writes around a native function's
/// name, in the pinned V8.
///
/// Original: V8 `NativeCodeFunctionSourceString`, src/objects/js-function.cc
const NATIVE_TEXT: (&str, &str) = ("function ", "() { [native code] }");

/// The method the game replaces with a function of its own, whose text is
/// its source.
const REPLACED_METHOD: &str = "toString";

/// The methods of `Object.prototype` whose `length`, the number of
/// parameters they declare, is not 0: `Object` itself, the getter and
/// setter definers and the tests of one value. The others (`toString`,
/// the game's of no parameters, `valueOf`, `toLocaleString`) have 0.
///
/// Original: ECMA-262 `Object` (length 1) and `Object.prototype`, Annex B
const METHOD_LENGTHS: [(&str, f64); 8] = [
    ("constructor", 1.0),
    ("__defineGetter__", 2.0),
    ("__defineSetter__", 2.0),
    ("hasOwnProperty", 1.0),
    ("__lookupGetter__", 1.0),
    ("__lookupSetter__", 1.0),
    ("isPrototypeOf", 1.0),
    ("propertyIsEnumerable", 1.0),
];

/// `method.length` of the method `Object.prototype[name]`.
#[must_use]
pub fn method_length(name: &str) -> f64 {
    METHOD_LENGTHS
        .iter()
        .find(|(method, _)| *method == name)
        .map_or(0.0, |(_, length)| *length)
}

impl Inherited {
    /// What a plain object that does not own `name` reads for it from
    /// `Object.prototype`; `None` for a name the prototype does not have.
    #[must_use]
    pub fn of_name(name: &str) -> Option<Self> {
        if name == PROTOTYPE_NAME {
            return Some(Self::Prototype);
        }
        INHERITED_NAMES
            .iter()
            .find(|inherited| **inherited == name)
            .map(|inherited| Self::Method(inherited))
    }

    /// `String(value)`: a method's source text, which
    /// `Function.prototype.toString` gives (`function valueOf() { [native
    /// code] }`; the game's own `toString` its source), and the
    /// prototype's text, which the game's `toString` gives it as the
    /// original did, `"[object Object]"`.
    ///
    /// # Quirk
    /// The game's `toString` throws instead where its multiplayer flag is
    /// set, as it does for every plain object; the plain objects of
    /// [`VariableValue::Object`] do not model it either.
    #[must_use]
    pub fn to_text(self) -> String {
        match self {
            Self::Prototype => String::from(OBJECT_TEXT),
            Self::Method(name) if name == REPLACED_METHOD => {
                String::from(crate::original_names::REPLACED_TO_STRING_SOURCE)
            }
            Self::Method(name) => {
                let (property, function) = CONSTRUCTOR;
                let shown = if name == property {
                    function
                } else {
                    name
                };
                let (before, after) = NATIVE_TEXT;
                let mut text = String::from(before);
                text.push_str(shown);
                text.push_str(after);
                text
            }
        }
    }
}

/// A plain object of [`LevelVariables::objects`], by its place there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ObjectId(pub usize);

/// A plain object a trigger action made, kept as V8 keeps the variables
/// object: its own properties in the order they were added, each in its
/// field while the object has fast properties.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlainObject {
    /// The own properties, in the order they were added.
    pub properties: Vec<LevelVariable>,
    /// The object keeps its properties in a dictionary.
    pub is_dictionary: bool,
    /// The number of the object's map ([`StoreCaches`]).
    pub map: u64,
    /// The object's prototype: `None` for `Object.prototype`, else the
    /// object a store of `__proto__` gave it.
    pub prototype: Option<VariableValue>,
    /// The object keeps the maps of the object literals of its property
    /// names ([`LiteralShape`]): an object literal made it, and no store
    /// gave it a property or a prototype since.
    pub is_literal_shape: bool,
}

/// The maps every object of the object literals of one list of property
/// names shares: V8 takes a literal's map from the native context's cache
/// and its transitions by name, so the objects of any literal of the same
/// names share their maps, and a field's representation and constness
/// belong to the map: a store into one object generalizes the field of
/// all, and an object made later takes the current map. An object left on
/// a deprecated map moves to the current one in the runtime at its next
/// store, which then writes a NaN canonical, and the store site caches the
/// current map (tools/oracle/literal-maps.ts).
#[derive(Debug, Clone, PartialEq, Eq)]
struct LiteralShape {
    /// The literal's current map.
    map: u64,
    /// Its fields, in the literal's order.
    fields: Vec<Field>,
}

impl PlainObject {
    /// The object an object literal makes of these properties: the
    /// current map and fields of the literals of these names where one
    /// made an object before, else a new map with each property a field of
    /// the representation of its value, written once.
    #[must_use]
    pub fn literal(caches: &mut StoreCaches, entries: Vec<(String, VariableValue)>) -> Self {
        let names: Vec<String> = entries.iter().map(|(name, _)| name.clone()).collect();
        let shape = caches.literals.get(&names).cloned();
        let properties: Vec<LevelVariable> = entries
            .into_iter()
            .enumerate()
            .map(|(index, (name, value))| {
                let field = shape
                    .as_ref()
                    .and_then(|found| found.fields.get(index).copied())
                    .unwrap_or(Field {
                        representation: Representation::of(&value),
                        constness: Constness::Const,
                    });
                LevelVariable {
                    name,
                    value: field.representation.hold(value),
                    field: Some(field),
                }
            })
            .collect();
        let map = if let Some(found) = shape {
            found.map
        } else {
            let map = caches.new_map();
            caches.literals.insert(
                names,
                LiteralShape {
                    map,
                    fields: properties
                        .iter()
                        .filter_map(|property| property.field)
                        .collect(),
                },
            );
            map
        };
        Self {
            properties,
            is_dictionary: false,
            map,
            prototype: None,
            is_literal_shape: true,
        }
    }

    /// `object[name]`: an own property's value, else what its prototype
    /// gives ([`look_up_in_prototype`]); `None` where that is not modeled.
    #[must_use]
    pub fn get(&self, name: &str, heap: &LevelVariables) -> Option<VariableValue> {
        if let Some(found) = self
            .properties
            .iter()
            .find(|property| property.name == name)
        {
            return Some(found.value.clone());
        }
        if name == PROTOTYPE_NAME {
            return Some(prototype_value(self.prototype.as_ref()));
        }
        look_up_in_prototype(self.prototype.as_ref(), name, heap)
    }
}

/// `String(object)` of a plain object, which `Object.prototype.toString`
/// gives.
///
/// Original: ECMA-262 `Object.prototype.toString`
const OBJECT_TEXT: &str = "[object Object]";

/// An array of [`LevelVariables::arrays`], by its place there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArrayId(pub usize);

/// A JavaScript array the trigger actions make: `split` gives texts
/// (case 349), `new Array()` an empty one (354), and `push` adds a text
/// (352); no action puts any other value into one, and none leaves a
/// hole.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ScriptArray {
    /// The elements, from index 0.
    pub elements: Vec<String>,
    /// The properties a store of a name that is no index gave it (the
    /// voice cases 199 to 201 and 244 on an array), in the order they were
    /// added; the samples do not record them.
    pub named: Vec<(String, VariableValue)>,
}

/// The separator `Array.prototype.join` puts between elements when it
/// is given none, which `String(array)` uses.
///
/// Original: ECMA-262 `Array.prototype.join`, step 3
const ELEMENT_SEPARATOR: &str = ",";

/// `String(array)`: `array.join()`, the elements' texts separated by
/// `","`. An [`ArrayId`] the arrays do not hold gives the empty text,
/// which no array of a [`LevelVariables`] can be.
fn array_text(arrays: &[ScriptArray], id: ArrayId) -> String {
    arrays
        .get(id.0)
        .map(|array| array.elements.join(ELEMENT_SEPARATOR))
        .unwrap_or_default()
}

/// The separator `join` takes for `undefined`.
///
/// Original: ECMA-262 `Array.prototype.join`, step 3
const DEFAULT_SEPARATOR: &str = ",";

/// What a plain object that does not own `name` reads for it: a value of
/// `Object.prototype`, or `undefined`.
fn inherited_value(name: &str, heap: &LevelVariables) -> VariableValue {
    if let Some((_, value)) = heap.object_prototype.iter().find(|(key, _)| key == name) {
        return value.clone();
    }
    Inherited::of_name(name).map_or(VariableValue::Undefined, VariableValue::Inherited)
}

/// `Object.prototype[name]=value`, which a trigger's sprite case writes
/// through the key `__proto__` before any prototype sprite: an
/// enumerable property every object of the page then inherits, added last
/// or replaced where it is.
pub fn store_object_prototype(heap: &mut LevelVariables, name: &str, value: VariableValue) {
    match heap
        .object_prototype
        .iter_mut()
        .find(|(key, _)| key == name)
    {
        Some(entry) => entry.1 = value,
        None => heap.object_prototype.push((String::from(name), value)),
    }
}

/// `x`, a name a sprite case can give `Object.prototype`.
pub const HORIZONTAL_NAME: &str = "x";

/// The number a sprite case gave `Object.prototype` under `name`, which
/// an object without that own property reads; `None` where none did.
#[must_use]
pub fn object_prototype_number(heap: &LevelVariables, name: &str) -> Option<f64> {
    heap.object_prototype
        .iter()
        .find_map(|(key, value)| match value {
            VariableValue::Number(number) if key == name => Some(*number),
            _ => None,
        })
}

/// The names of the properties a trigger gave `Object.prototype`, in the
/// order `for in` lists them.
fn object_prototype_keys(heap: &LevelVariables) -> Vec<String> {
    heap.object_prototype
        .iter()
        .map(|(key, _)| key.clone())
        .collect()
}

/// The own `length` of an array.
const LENGTH_NAME: &str = "length";

/// A count as a JavaScript number.
fn count_number(count: usize) -> f64 {
    u32::try_from(count).map_or(f64::MAX, f64::from)
}

/// `object[name]` for a name the object does not own but `__proto__`
/// (whose getter gives the object's own prototype), through its
/// prototype `prototype` (`None` for `Object.prototype`): an array gives
/// its elements, its `length` and the properties a voice case gave it,
/// a plain object its own properties, and both then `Object.prototype`'s
/// values ([`Inherited`]); `Object.prototype` gives its values, and
/// `undefined` for any other name. The arrays and plain objects are those
/// of `heap`. `None` where the lookup reaches what is not modeled: a
/// property of `Array.prototype` or `Function.prototype` (`push`,
/// `call`, …) and a method's own `length` and `name`.
#[must_use]
pub fn look_up_in_prototype(
    prototype: Option<&VariableValue>,
    name: &str,
    heap: &LevelVariables,
) -> Option<VariableValue> {
    match prototype {
        None
        | Some(
            VariableValue::Inherited(Inherited::Prototype)
            | VariableValue::Undefined
            | VariableValue::Number(_)
            | VariableValue::Text(_),
        ) => Some(inherited_value(name, heap)),
        Some(VariableValue::Array(id)) => {
            let array = heap.arrays.get(id.0)?;
            if let Some(index) = array_index(name) {
                let element = usize::try_from(index)
                    .ok()
                    .and_then(|at| array.elements.get(at));
                return Some(element.map_or(VariableValue::Undefined, |text| {
                    VariableValue::Text(text.clone())
                }));
            }
            if name == LENGTH_NAME {
                return Some(VariableValue::Number(count_number(array.elements.len())));
            }
            if let Some((_, value)) = array.named.iter().find(|(named, _)| named == name) {
                return Some(value.clone());
            }
            if crate::trigger::array_keys::is_inherited(name) && !is_inherited_name(name) {
                return None;
            }
            Some(inherited_value(name, heap))
        }
        Some(VariableValue::Object(id)) => heap.objects.get(id.0)?.get(name, heap),
        Some(VariableValue::Inherited(Inherited::Method(_))) => {
            let is_object_member = is_inherited_name(name);
            let is_function_member = FUNCTION_MEMBERS.contains(&name);
            if is_function_member || !is_object_member && name == LENGTH_NAME {
                return None;
            }
            Some(inherited_value(name, heap))
        }
    }
}

/// The own properties of a function and of `Function.prototype` in the
/// pinned browser that `Object.prototype` does not have.
///
/// Original: ECMA-262 `Function.prototype` and function instances, Chrome 156
const FUNCTION_MEMBERS: [&str; 7] = [
    "length",
    "name",
    "arguments",
    "caller",
    "apply",
    "bind",
    "call",
];

/// The properties a plain object inherits from `Object.prototype`: a
/// variable of one of these names that the object does not own reads a
/// function, or the prototype for `__proto__`.
///
/// Original: ECMA-262 `Object.prototype` and Annex B
const INHERITED_NAMES: [&str; 12] = [
    "constructor",
    "__defineGetter__",
    "__defineSetter__",
    "hasOwnProperty",
    "__lookupGetter__",
    "__lookupSetter__",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toString",
    "valueOf",
    "__proto__",
    "toLocaleString",
];

/// Whether a plain object that does not own `name` reads it from
/// `Object.prototype` (a function, or the prototype itself).
#[must_use]
pub fn is_inherited_name(name: &str) -> bool {
    INHERITED_NAMES.contains(&name)
}

/// `__proto__`, whose setter ignores a value that is not an object, so
/// that assigning a number, a text or `undefined` to it changes nothing.
///
/// Original: ECMA-262 Annex B `Object.prototype.__proto__`
const PROTOTYPE_NAME: &str = "__proto__";

/// [`PROTOTYPE_NAME`] for the other plain objects of the trigger actions.
pub(crate) const PROTOTYPE_KEY: &str = PROTOTYPE_NAME;

impl VariableValue {
    /// The value as `join` writes it between parts: `String(value)`, and
    /// `","` for `undefined`.
    fn to_separator(&self, arrays: &[ScriptArray]) -> String {
        match self {
            Self::Undefined => String::from(DEFAULT_SEPARATOR),
            Self::Number(_)
            | Self::Text(_)
            | Self::Array(_)
            | Self::Object(_)
            | Self::Inherited(_) => self.to_text(arrays),
        }
    }

    /// `String(value)`, which `""+value` gives too; an array is
    /// `array.join()`, a plain object `"[object Object]"`.
    #[must_use]
    pub fn to_text(&self, arrays: &[ScriptArray]) -> String {
        match self {
            Self::Undefined => String::from("undefined"),
            Self::Number(found) => number_to_string(*found),
            Self::Text(found) => found.clone(),
            Self::Array(id) => array_text(arrays, *id),
            Self::Object(_) => String::from(OBJECT_TEXT),
            Self::Inherited(inherited) => inherited.to_text(),
        }
    }

    /// `parseFloat(value)`: the value as text, then its leading number.
    #[must_use]
    pub fn parse_float(&self, arrays: &[ScriptArray]) -> f64 {
        match self {
            Self::Undefined => f64::NAN,
            Self::Number(found) => parse_float(&number_to_string(*found)),
            Self::Text(found) => parse_float(found),
            Self::Array(id) => parse_float(&array_text(arrays, *id)),
            Self::Object(_) => parse_float(OBJECT_TEXT),
            Self::Inherited(inherited) => parse_float(&inherited.to_text()),
        }
    }

    /// The number arithmetic reads, `Number(value)`: `undefined` is the
    /// pinned V8's NaN [`crate::script_value::UNDEFINED_NUMBER`], an
    /// array, a plain object or a value of `Object.prototype` the number
    /// of its text (`ToPrimitive` calls its `toString`).
    #[must_use]
    pub fn to_number(&self, arrays: &[ScriptArray]) -> f64 {
        match self {
            Self::Undefined => crate::script_value::UNDEFINED_NUMBER,
            Self::Number(found) => *found,
            Self::Text(found) => string_to_number(found),
            Self::Array(id) => string_to_number(&array_text(arrays, *id)),
            Self::Object(_) => string_to_number(OBJECT_TEXT),
            Self::Inherited(inherited) => string_to_number(&inherited.to_text()),
        }
    }

    /// `value==number`: `undefined` equals no number; a text, an array
    /// or a plain object compares as the number of its text
    /// (`ToPrimitive`, then `ToNumber`), so `"9"` and `[9]` equal 9.
    #[must_use]
    #[expect(clippy::float_cmp, reason = "The original compares exactly")]
    pub fn loosely_equals_number(&self, number: f64, arrays: &[ScriptArray]) -> bool {
        match self {
            Self::Undefined => false,
            Self::Number(_)
            | Self::Text(_)
            | Self::Array(_)
            | Self::Object(_)
            | Self::Inherited(_) => self.to_number(arrays) == number,
        }
    }

    /// `value===number`: only a number equal to `number`.
    #[must_use]
    #[expect(clippy::float_cmp, reason = "The original compares exactly")]
    pub fn strictly_equals_number(&self, number: f64) -> bool {
        match self {
            Self::Number(found) => *found == number,
            Self::Undefined
            | Self::Text(_)
            | Self::Array(_)
            | Self::Object(_)
            | Self::Inherited(_) => false,
        }
    }

    /// `value===other`: the same type and value, a NaN equal to nothing,
    /// an array or a plain object equal to itself only.
    #[must_use]
    #[expect(clippy::float_cmp, reason = "The original compares exactly")]
    pub fn strictly_equals(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Undefined, Self::Undefined) => true,
            (Self::Number(first), Self::Number(second)) => first == second,
            (Self::Text(first), Self::Text(second)) => first == second,
            (Self::Array(first), Self::Array(second)) => first == second,
            (Self::Object(first), Self::Object(second)) => first == second,
            (Self::Inherited(first), Self::Inherited(second)) => first == second,
            (
                Self::Undefined
                | Self::Number(_)
                | Self::Text(_)
                | Self::Array(_)
                | Self::Object(_)
                | Self::Inherited(_),
                Self::Undefined
                | Self::Number(_)
                | Self::Text(_)
                | Self::Array(_)
                | Self::Object(_)
                | Self::Inherited(_),
            ) => false,
        }
    }

    /// `value+number`: a text takes the number's text at its end, an
    /// array or a plain object its text first (`ToPrimitive` gives a
    /// text), `undefined` gives NaN.
    #[must_use]
    pub fn plus_number(&self, number: f64, arrays: &[ScriptArray]) -> Self {
        match self {
            Self::Undefined => Self::Number(crate::script_value::UNDEFINED_NUMBER + number),
            Self::Number(found) => Self::Number(*found + number),
            Self::Text(_) | Self::Array(_) | Self::Object(_) | Self::Inherited(_) => {
                let mut joined = self.to_text(arrays);
                joined.push_str(&number_to_string(number));
                Self::Text(joined)
            }
        }
    }
}

/// `level_variables[name]`: the value of an own property, else what the
/// object's prototype gives: a value of `Object.prototype` for a name it
/// has ([`Inherited`]), or `undefined`. `None` where a store of
/// `__proto__` gave the object a prototype whose lookup is not modeled
/// ([`look_up_in_prototype`]).
#[must_use]
pub fn read_variable(variables: &LevelVariables, name: &str) -> Option<VariableValue> {
    read_variable_in(variables, name, variables)
}

/// [`read_variable`] on an object kept as the variables are (the carried
/// values), whose arrays and plain objects are those of `heap`.
#[must_use]
pub fn read_variable_in(
    variables: &LevelVariables,
    name: &str,
    heap: &LevelVariables,
) -> Option<VariableValue> {
    if let Some(found) = variables
        .properties
        .iter()
        .find(|variable| variable.name == name)
    {
        return Some(found.value.clone());
    }
    if name == PROTOTYPE_NAME {
        return Some(prototype_value(variables.prototype.as_ref()));
    }
    look_up_in_prototype(variables.prototype.as_ref(), name, heap)
}

/// What `object.__proto__` reads, the getter of `Object.prototype` called
/// on the object: its prototype, `Object.prototype` where no store gave it
/// another.
fn prototype_value(prototype: Option<&VariableValue>) -> VariableValue {
    prototype.map_or(VariableValue::Inherited(Inherited::Prototype), Clone::clone)
}

/// The NaN V8's runtime writes into a field it keeps as a double, the
/// factory's `nan_value`.
///
/// Original: V8 `LookupIterator::WriteDataValue`, src/objects/lookup.cc:1198–1203
const CANONICAL_NAN: u64 = 0x7FF8_0000_0000_0000;

/// `level_variables[name]=value` by the keyed store at `site`, the line of
/// the original that stores: an own property keeps its place in the order
/// of properties, a new one comes last; `__proto__` is left alone. A NaN
/// keeps its bits unless V8's runtime stores it into a field it keeps as a
/// double ([`Field::store`]): where the property is new, where the field
/// was written once or must change its representation, or where the site's
/// cache misses ([`StoreCaches::look_up`]). An array index names an
/// element, which V8 keeps as any value, and a dictionary keeps any value
/// too.
pub fn write_variable(state: &mut State, site: Site, name: String, value: VariableValue) {
    store_property(
        &mut state.variable_store_caches,
        &mut state.level_variables,
        (site, name),
        value,
    );
}

/// `object[name]=value` by the keyed store at `site` into a plain object
/// kept as [`LevelVariables`] are, with the store sites' caches `caches`:
/// [`write_variable`] on any such object, such as the carried values of
/// [`crate::contact::State::carried_values`].
pub fn store_property(
    caches: &mut StoreCaches,
    variables: &mut LevelVariables,
    (site, name): (Site, String),
    value: VariableValue,
) {
    store_into(
        caches,
        &mut Properties {
            list: &mut variables.properties,
            is_dictionary: &mut variables.is_dictionary,
            map: &mut variables.map,
            prototype: &mut variables.prototype,
        },
        (site, name),
        value,
    );
}

/// `object[name]=value` (or `object.name=value`) by the store at `site`
/// into a plain object a trigger action made, as [`store_property`]
/// stores into the variables object. An object that keeps its literal's
/// maps ([`LiteralShape`]) takes the current fields first and gives them
/// back after; left on a deprecated map, its store misses the site's cache
/// and the site then caches the current map. A store that adds a property
/// or a prototype gives it maps of its own.
pub fn store_object_property(
    caches: &mut StoreCaches,
    object: &mut PlainObject,
    (site, name): (Site, String),
    value: VariableValue,
) {
    let names: Vec<String> = object
        .properties
        .iter()
        .map(|property| property.name.clone())
        .collect();
    let shape = if object.is_literal_shape {
        caches.literals.get(&names).cloned()
    } else {
        None
    };
    let mut deprecated = None;
    if let Some(found) = &shape {
        if object.map != found.map {
            deprecated = Some((object.map, found.map));
        }
        for (property, field) in object.properties.iter_mut().zip(found.fields.iter()) {
            property.field = Some(*field);
        }
    }
    let count = object.properties.len();
    let prototype = object.prototype.clone();
    store_into(
        caches,
        &mut Properties {
            list: &mut object.properties,
            is_dictionary: &mut object.is_dictionary,
            map: &mut object.map,
            prototype: &mut object.prototype,
        },
        (site, name.clone()),
        value,
    );
    if !object.is_literal_shape {
        return;
    }
    let is_own_shape = object.properties.len() != count || object.prototype != prototype;
    if is_own_shape {
        object.is_literal_shape = false;
        return;
    }
    if let Some((old, current)) = deprecated
        && object.map == old
    {
        caches.follow(site, old, current);
        object.map = current;
    }
    caches.literals.insert(
        names,
        LiteralShape {
            map: object.map,
            fields: object
                .properties
                .iter()
                .filter_map(|property| property.field)
                .collect(),
        },
    );
}

/// The own properties of an object and how V8 keeps them, as a store
/// changes them.
struct Properties<'object> {
    /// The properties, in the order they were added.
    list: &'object mut Vec<LevelVariable>,
    /// The object keeps them in a dictionary.
    is_dictionary: &'object mut bool,
    /// The object's map.
    map: &'object mut u64,
    /// The object's prototype.
    prototype: &'object mut Option<VariableValue>,
}

/// The store of [`store_property`] into any plain object.
fn store_into(
    caches: &mut StoreCaches,
    variables: &mut Properties<'_>,
    (site, name): (Site, String),
    value: VariableValue,
) {
    if name == PROTOTYPE_NAME {
        set_prototype(caches, variables, value);
        return;
    }
    let is_element = array_index(&name).is_some();
    let key = if is_element {
        None
    } else {
        Some(name.clone())
    };
    let is_hit = caches.look_up(site, key, *variables.map);
    let fields = variables
        .list
        .iter()
        .filter(|variable| variable.field.is_some())
        .count();
    if let Some(found) = variables
        .list
        .iter_mut()
        .find(|variable| variable.name == name)
    {
        let Some(field) = found.field.as_mut() else {
            found.value = value;
            return;
        };
        let (held, is_deprecated) = field.store(value, is_hit);
        found.value = held;
        if is_deprecated {
            let deprecated = *variables.map;
            *variables.map = caches.new_map();
            caches.follow(site, deprecated, *variables.map);
        }
        return;
    }
    if is_element {
        variables.list.push(LevelVariable {
            name,
            value,
            field: None,
        });
        return;
    }
    if !*variables.is_dictionary && too_many_fast_properties(fields) {
        *variables.is_dictionary = true;
        *variables.map = caches.new_map();
        for property in variables.list.iter_mut() {
            property.field = None;
        }
    }
    if *variables.is_dictionary {
        variables.list.push(LevelVariable {
            name,
            value,
            field: None,
        });
        return;
    }
    let representation = Representation::of(&value);
    let value = representation.hold(value);
    variables.list.push(LevelVariable {
        name,
        value,
        field: Some(Field {
            representation,
            constness: Constness::Const,
        }),
    });
    *variables.map = caches.new_map();
}

/// `object.__proto__=value`: an array, a plain object or a value of
/// `Object.prototype` becomes the object's prototype, and the object takes
/// a new map; any other value changes nothing (the setter ignores it).
///
/// # Quirk
/// A prototype whose chain holds the object would throw; no value a
/// variable holds can lead back to the variables object, so it never does.
fn set_prototype(caches: &mut StoreCaches, variables: &mut Properties<'_>, value: VariableValue) {
    match value {
        VariableValue::Undefined | VariableValue::Number(_) | VariableValue::Text(_) => {}
        VariableValue::Inherited(Inherited::Prototype) => {
            *variables.prototype = None;
            *variables.map = caches.new_map();
        }
        VariableValue::Array(_)
        | VariableValue::Object(_)
        | VariableValue::Inherited(Inherited::Method(_)) => {
            *variables.prototype = Some(value);
            *variables.map = caches.new_map();
        }
    }
}

/// The most maps a store site's cache holds for one name.
///
/// Original: V8 `kMaxPolymorphicMapCount`, src/ic/ic.h
const MOST_CACHED_MAPS: usize = 4;

/// What one keyed store site of the trigger runner has cached: the name
/// and the maps of the variables object its handlers take, or, once it
/// saw another name or more maps, any (megamorphic: V8's generic store
/// takes a field the object has, src/ic/keyed-store-generic.cc:939–993).
#[derive(Debug, Clone, PartialEq, Eq)]
enum SiteCache {
    /// One name (`None` for an element), up to [`MOST_CACHED_MAPS`] maps.
    Named(Option<String>, Vec<u64>),
    /// Any name and map.
    Megamorphic,
}

/// The caches of the trigger runner's keyed stores into the variables,
/// by line of the original, and the maps the variables object went
/// through. Not an original global: V8 keeps them in the runner's
/// feedback vector for the whole page, so a level start does not empty
/// them. A store whose site's cache does not hold the object's map and
/// the name runs in the runtime (tools/oracle/nan-stores.ts, `sites`:
/// `firstRunOfSite`, `otherName` and `otherMap` give the canonical NaN,
/// `sameNameAndMap` keeps the bits). The samples record no cache, so a
/// replay starts each sample with none.
///
/// Original: V8 `IC::SetCache` and `IC::UpdatePolymorphicIC`, src/ic/ic.cc
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StoreCaches {
    /// The cache of each site that ran.
    sites: alloc::collections::BTreeMap<Site, SiteCache>,
    /// The last map number given; the map of `{}` is 0.
    last_map: u64,
    /// The maps and fields of the object literals' objects, by their list
    /// of property names.
    literals: alloc::collections::BTreeMap<Vec<String>, LiteralShape>,
}

impl StoreCaches {
    /// A map the variables object takes: a property added, a field
    /// moved from small integers to doubles (the old map deprecated,
    /// src/objects/property-details.h:141–155) or the object made a
    /// dictionary.
    fn new_map(&mut self) -> u64 {
        self.last_map = self.last_map.wrapping_add(1);
        self.last_map
    }

    /// The cache of `site` after its store moved the object from map
    /// `deprecated` to map `current` in the runtime (a field from small
    /// integers to doubles): V8 caches the handler for the map the object
    /// has after the store, so the site's next store into the object hits
    /// (tools/oracle/nan-stores.ts, `sites`: `smallIntegerThenDouble`).
    fn follow(&mut self, site: Site, deprecated: u64, current: u64) {
        if let Some(SiteCache::Named(_, maps)) = self.sites.get_mut(&site) {
            for map in maps.iter_mut() {
                if *map == deprecated {
                    *map = current;
                }
            }
            let mut kept: Vec<u64> = Vec::new();
            for map in maps.iter() {
                if !kept.contains(map) {
                    kept.push(*map);
                }
            }
            *maps = kept;
        }
    }

    /// Whether the site's cache takes a store of `key` into an object of
    /// `map` (a handler, or the generic store), and the cache after it: a
    /// site that misses caches the map for the name, or goes megamorphic
    /// for another name or a fifth map.
    fn look_up(&mut self, site: Site, key: Option<String>, map: u64) -> bool {
        let cache = self.sites.get_mut(&site);
        let Some(cache) = cache else {
            self.sites
                .insert(site, SiteCache::Named(key, Vec::from([map])));
            return false;
        };
        let SiteCache::Named(cached, maps) = cache else {
            return true;
        };
        if *cached != key {
            *cache = SiteCache::Megamorphic;
            return false;
        }
        if maps.contains(&map) {
            return true;
        }
        if maps.len() < MOST_CACHED_MAPS {
            maps.push(map);
        } else {
            *cache = SiteCache::Megamorphic;
        }
        false
    }
}

/// The fields `{}` keeps in the object itself; more go to its property
/// array.
///
/// Original: V8 `JSObject::kInitialGlobalObjectUnusedPropertiesCount`, src/objects/js-objects.h:970
const IN_OBJECT_FIELDS: usize = 4;

/// The fields a full property array grows by.
///
/// Original: V8 `JSObject::kFieldsAdded`, src/objects/js-objects.h
const FIELDS_ADDED: usize = 3;

/// The fields a keyed store may keep in the property array before the
/// object becomes a dictionary, `--fast-properties-soft-limit`.
///
/// Original: V8 `v8_flags.fast_properties_soft_limit`, src/objects/map-inl.h:323–324
const FAST_PROPERTIES_SOFT_LIMIT: usize = 12;

/// A keyed store that adds a property to an object with `fields` fields
/// makes it a dictionary: its property array is full and holds more
/// fields than the soft limit (19 fields, tools/oracle/nan-stores.ts
/// `fastAfter`).
///
/// Original: V8 `Map::TooManyFastProperties`, src/objects/map-inl.h:319–328
fn too_many_fast_properties(fields: usize) -> bool {
    let Some(external) = fields.checked_sub(IN_OBJECT_FIELDS) else {
        return false;
    };
    let is_full = external % FIELDS_ADDED == 0;
    let limit = FAST_PROPERTIES_SOFT_LIMIT.max(IN_OBJECT_FIELDS);
    is_full && external > limit
}

/// How V8 keeps a field's values.
///
/// Original: V8 `Representation`, src/objects/property-details.h
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Representation {
    /// Small integers only.
    Smi,
    /// Numbers, in a box of their own: a NaN the runtime writes there is
    /// canonical.
    Double,
    /// Any value that is no small integer.
    HeapObject,
    /// Any value.
    Tagged,
}

/// The largest small integer: V8 with pointer compression keeps 31 bits.
///
/// Original: V8 `Smi::kMaxValue` (31-bit Smis), src/objects/smi.h
const SMI_MAXIMUM: f64 = 1_073_741_823.0;

/// The smallest small integer.
///
/// Original: V8 `Smi::kMinValue` (31-bit Smis), src/objects/smi.h
const SMI_MINIMUM: f64 = -1_073_741_824.0;

impl Representation {
    /// The representation a field takes for its first value: a small
    /// integer is a Smi, any other number a heap number kept as a double,
    /// a text or `undefined` a heap object.
    ///
    /// Original: V8 `Object::OptimalRepresentation`, src/objects/objects-inl.h:678–699
    #[must_use]
    pub fn of(value: &VariableValue) -> Self {
        match value {
            VariableValue::Number(number) if is_small_integer(*number) => Self::Smi,
            VariableValue::Number(_) => Self::Double,
            VariableValue::Undefined
            | VariableValue::Text(_)
            | VariableValue::Array(_)
            | VariableValue::Object(_)
            | VariableValue::Inherited(_) => Self::HeapObject,
        }
    }

    /// The representation after the field takes `value`: the same where
    /// it holds the value (`FitsRepresentation`, a double field holding
    /// any number), else the more general one.
    ///
    /// Original: V8 `Object::FitsRepresentation`, src/objects/objects-inl.h:718–731,
    /// and `Representation::generalize`, src/objects/property-details.h
    fn generalize(self, value: &VariableValue) -> Self {
        let needed = Self::of(value);
        match (self, needed) {
            (Self::Smi, Self::Smi) => Self::Smi,
            (Self::Smi | Self::Double, Self::Double) | (Self::Double, Self::Smi) => Self::Double,
            (Self::HeapObject, Self::HeapObject | Self::Double) => Self::HeapObject,
            (Self::Smi | Self::Double, Self::HeapObject | Self::Tagged)
            | (Self::HeapObject, Self::Smi | Self::Tagged)
            | (Self::Tagged, Self::Smi | Self::Double | Self::HeapObject | Self::Tagged) => {
                Self::Tagged
            }
        }
    }

    /// The value as V8's runtime writes it into a field of this
    /// representation: a NaN in a double field is the canonical one.
    fn hold(self, value: VariableValue) -> VariableValue {
        let is_nan = matches!(value, VariableValue::Number(number) if number.is_nan());
        if self == Self::Double && is_nan {
            return VariableValue::Number(f64::from_bits(CANONICAL_NAN));
        }
        value
    }
}

/// The number is a small integer: whole, not `-0`, within 31 bits.
#[expect(clippy::float_cmp, reason = "V8 compares the value exactly")]
fn is_small_integer(number: f64) -> bool {
    let is_whole = f64::from(pb2_js_number::to_int32(number)) == number;
    let is_negative_zero = number == 0.0 && number.is_sign_negative();
    is_whole && !is_negative_zero && (SMI_MINIMUM..=SMI_MAXIMUM).contains(&number)
}

/// Whether a field was written only by the store that added it.
///
/// Original: V8 `PropertyConstness`, src/objects/property-details.h
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Constness {
    /// Written once: every handler leaves the next store to the runtime
    /// (src/ic/accessor-assembler.cc:1964, 2028, 2037).
    Const,
    /// Written more than once.
    Mutable,
}

/// The field V8 keeps a property of the variables object in while the
/// object has fast properties.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Field {
    /// What the field holds.
    pub representation: Representation,
    /// Whether it was written once.
    pub constness: Constness,
}

impl Field {
    /// The field as a store whose history is unknown leaves it: the
    /// representation of its value, written more than once. The samples
    /// record no field, so the replays load each property so.
    #[must_use]
    pub fn loaded(value: &VariableValue) -> Self {
        Self {
            representation: Representation::of(value),
            constness: Constness::Mutable,
        }
    }

    /// Store `value` into the field: what it holds, and whether the
    /// object takes a new map (small integers become doubles). The store
    /// runs in V8's runtime where the site's cache missed (`is_hit`
    /// false), where the field was written once (every handler leaves a
    /// constant field to the runtime) or where its representation must
    /// change; the runtime writes a NaN into a double field as the
    /// canonical one. Any store leaves the field mutable
    /// (`LookupIterator::CanStayConst`, src/objects/lookup.cc:1043–1071).
    ///
    /// Original: V8 `LookupIterator::PrepareForDataProperty` and
    /// `WriteDataValue`, src/objects/lookup.cc:476–489 and 1182–1207
    fn store(&mut self, value: VariableValue, is_hit: bool) -> (VariableValue, bool) {
        let representation = self.representation.generalize(&value);
        let is_deprecated =
            self.representation == Representation::Smi && representation == Representation::Double;
        let is_runtime =
            !is_hit || self.constness == Constness::Const || representation != self.representation;
        self.representation = representation;
        self.constness = Constness::Mutable;
        if is_runtime {
            return (representation.hold(value), is_deprecated);
        }
        (value, is_deprecated)
    }
}

/// The level's variables `level_variables` and how V8 keeps them: an
/// object made by `{}` at each level start, with fast properties until a
/// keyed store adds its 20th.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LevelVariables {
    /// The own properties, in the order they were added.
    pub properties: Vec<LevelVariable>,
    /// The object keeps its properties in a dictionary, which keeps any
    /// value as it is.
    pub is_dictionary: bool,
    /// The number of the object's map ([`StoreCaches`]); 0, the map of
    /// `{}`, for a new object.
    pub map: u64,
    /// The arrays the variables hold or held, by [`ArrayId`]: an array
    /// stays here for the page, as no variable's array can be told from a
    /// freed one and the carried values (case 162) may hold one past its
    /// level ([`LevelVariables::emptied`]).
    pub arrays: Vec<ScriptArray>,
    /// The plain objects the variables hold or held, by [`ObjectId`], kept
    /// as [`LevelVariables::arrays`] are.
    pub objects: Vec<PlainObject>,
    /// The object's prototype: `None` for `Object.prototype`, else the
    /// object a store of `__proto__` gave it.
    pub prototype: Option<VariableValue>,
    /// The properties the voice cases gave a method of `Object.prototype`
    /// (`level_variables["valueOf"].volume=1`), which every value of that
    /// method then has: the method's name, the property's name and value,
    /// in the order they were added. They stay for the page, as the
    /// methods do.
    pub method_properties: Vec<(&'static str, String, VariableValue)>,
    /// The enumerable properties a trigger's sprite cases gave
    /// `Object.prototype` (through `trigger_sprites.__proto__`), in the
    /// order they were added, which every object of the page inherits
    /// where it does not own the name: a lookup that falls through reads
    /// them and `for in` lists them after the object's own names. They
    /// stay for the page.
    ///
    /// # Incomplete
    /// The reads that fall through to them are modeled where the trigger
    /// runner and the frame read them in `target/custom-trigger106` and
    /// `target/frame-whole-prototype-values` (the level variables, their
    /// `for in` in [`replace_with_variables`], `trigger_sprites`, the health
    /// bar's `x`). A map loaded after they were written (the loader's
    /// attribute holder of an element without the attribute) and the
    /// quick save's `for in` copies were not captured: they read none.
    pub object_prototype: Vec<(String, VariableValue)>,
}

impl LevelVariables {
    /// A new array of `elements`, which no variable holds yet.
    pub fn new_array(&mut self, elements: Vec<String>) -> ArrayId {
        self.arrays.push(ScriptArray {
            elements,
            named: Vec::new(),
        });
        ArrayId(self.arrays.len().saturating_sub(1))
    }

    /// A new plain object, which no variable holds yet.
    pub fn new_object(&mut self, object: PlainObject) -> ObjectId {
        self.objects.push(object);
        ObjectId(self.objects.len().saturating_sub(1))
    }

    /// The new object `{}` a level start makes the variables, with no
    /// property, keeping every array and plain object made before it: a
    /// value the carried values hold (case 162) is still that array or
    /// object at a later level (case 163), and no id names another one.
    #[must_use]
    pub fn emptied(self) -> Self {
        Self {
            arrays: self.arrays,
            objects: self.objects,
            method_properties: self.method_properties,
            object_prototype: self.object_prototype,
            ..Self::default()
        }
    }
}

impl LevelVariables {
    /// The variables as a sample records them: each property's field
    /// [`Field::loaded`], an array index an element, and a dictionary from
    /// the 20th property on (properties are never deleted).
    #[must_use]
    pub fn loaded(properties: Vec<(String, VariableValue)>) -> Self {
        let fields = properties
            .iter()
            .filter(|(name, _)| array_index(name).is_none())
            .count();
        let is_dictionary = fields > MOST_FAST_FIELDS;
        let properties = properties
            .into_iter()
            .map(|(name, value)| {
                let is_field = !is_dictionary && array_index(&name).is_none();
                let field = if is_field {
                    Some(Field::loaded(&value))
                } else {
                    None
                };
                LevelVariable { name, value, field }
            })
            .collect();
        Self {
            properties,
            is_dictionary,
            map: 0,
            arrays: Vec::new(),
            objects: Vec::new(),
            prototype: None,
            method_properties: Vec::new(),
            object_prototype: Vec::new(),
        }
    }
}

/// The most fields the object keeps before a keyed store makes it a
/// dictionary ([`too_many_fast_properties`]).
///
/// Original: V8 `Map::TooManyFastProperties`, src/objects/map-inl.h:319–328
const MOST_FAST_FIELDS: usize = 19;

/// One property of `level_variables`, in the order it was added.
#[derive(Debug, Clone, PartialEq)]
pub struct LevelVariable {
    /// The property name.
    pub name: String,
    /// The property value.
    pub value: VariableValue,
    /// The field V8 keeps it in; `None` for an element (an array index
    /// name) or a property of a dictionary, which keep any value.
    pub field: Option<Field>,
}

/// Largest array index plus one, `2^32-1`: a property name that is the
/// canonical text of a smaller integer is an array index.
///
/// Original: ECMA-262 array index, 2^32 - 1
const ARRAY_INDEX_LIMIT: u64 = 4_294_967_295;

/// The property name is an array index: the canonical text of an integer
/// below `2^32-1`.
fn array_index(name: &str) -> Option<u64> {
    let is_digits = !name.is_empty() && name.bytes().all(|byte| byte.is_ascii_digit());
    let is_canonical = name == "0" || !name.starts_with('0');
    if !is_digits || !is_canonical {
        return None;
    }
    name.parse::<u64>()
        .ok()
        .filter(|index| *index < ARRAY_INDEX_LIMIT)
}

/// The own names of a list of properties in the order `for in` visits
/// them: array indices ascending, then the other names in the order they
/// were added (ECMA-262 `OrdinaryOwnPropertyKeys`).
fn own_order(properties: &[LevelVariable]) -> Vec<String> {
    let mut indexed: Vec<(u64, &LevelVariable)> = properties
        .iter()
        .filter_map(|variable| array_index(&variable.name).map(|index| (index, variable)))
        .collect();
    indexed.sort_by_key(|(index, _)| *index);
    let mut ordered: Vec<String> = indexed
        .into_iter()
        .map(|(_, variable)| variable.name.clone())
        .collect();
    ordered.extend(
        properties
            .iter()
            .filter(|variable| array_index(&variable.name).is_none())
            .map(|variable| variable.name.clone()),
    );
    ordered
}

/// The enumerable names an object of prototype `prototype` inherits, in
/// the order `for in` visits them: an array's indices, then the
/// properties a voice case gave it; a plain object's own names, then
/// those of its prototype. `Object.prototype`, a method and the array's
/// prototype have none.
fn inherited_keys(prototype: Option<&VariableValue>, heap: &LevelVariables) -> Vec<String> {
    match prototype {
        Some(VariableValue::Array(id)) => heap.arrays.get(id.0).map_or_else(Vec::new, |array| {
            let mut keys: Vec<String> = (0..array.elements.len())
                .map(|index| number_to_string(count_number(index)))
                .collect();
            keys.extend(array.named.iter().map(|(name, _)| name.clone()));
            for key in object_prototype_keys(heap) {
                if !keys.contains(&key) {
                    keys.push(key);
                }
            }
            keys
        }),
        Some(VariableValue::Object(id)) => heap.objects.get(id.0).map_or_else(Vec::new, |object| {
            let mut keys = own_order(&object.properties);
            for key in inherited_keys(object.prototype.as_ref(), heap) {
                if !keys.contains(&key) {
                    keys.push(key);
                }
            }
            keys
        }),
        None
        | Some(
            VariableValue::Undefined
            | VariableValue::Number(_)
            | VariableValue::Text(_)
            | VariableValue::Inherited(_),
        ) => object_prototype_keys(heap),
    }
}

/// The variables in the order `for(var key in level_variables)` visits
/// them, each with `level_variables[key]`: the own names ([`own_order`]),
/// then the enumerable names the prototype gives that no own name hides.
fn enumeration_order(variables: &LevelVariables) -> Vec<(String, VariableValue)> {
    let mut keys = own_order(&variables.properties);
    for key in inherited_keys(variables.prototype.as_ref(), variables) {
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    keys.into_iter()
        .map(|key| {
            let value = read_variable(variables, &key).unwrap_or_default();
            (key, value)
        })
        .collect()
}

/// The length of a text in UTF-16 code units, JavaScript's `length`.
fn utf16_length(text: &str) -> usize {
    text.encode_utf16().count()
}

/// `text.split(separator).join(replacement)`.
///
/// # Quirk
/// An empty separator splits between UTF-16 code units; a character
/// outside the Basic Multilingual Plane split into two lone surrogates
/// cannot be held by a Rust [`String`] and becomes U+FFFD each.
fn split_join(text: &str, separator: &str, replacement: &str) -> String {
    if !separator.is_empty() {
        return text.replace(separator, replacement);
    }
    let replacement_units: Vec<u16> = replacement.encode_utf16().collect();
    let mut joined: Vec<u16> = Vec::new();
    for (position, unit) in text.encode_utf16().enumerate() {
        if position > 0 {
            joined.extend_from_slice(&replacement_units);
        }
        joined.push(unit);
    }
    String::from_utf16_lossy(&joined)
}

/// Replace the name of every level variable in `text` with its value, the
/// longer names first. The parameter is always a text here, so the
/// original's `if(typeof str!=="string") str+=""` never applies.
///
/// # Quirk
/// A found name is pushed once before the loop that inserts it before the
/// first shorter name, so every found name is listed twice; the second
/// replacement finds nothing left to replace unless a value holds the
/// name.
#[must_use]
pub fn replace_with_variables(variables: &LevelVariables, text: &str) -> String {
    let mut text = String::from(text);
    let mut found: Vec<(String, VariableValue)> = Vec::new();
    for variable in enumeration_order(variables) {
        if text.contains(variable.0.as_str()) {
            found.push(variable.clone());
            let length = utf16_length(&variable.0);
            let mut is_added = false;
            let mut position = 0;
            while position < found.len() {
                let is_longer = found
                    .get(position)
                    .is_some_and(|listed| length > utf16_length(&listed.0));
                if is_longer {
                    found.insert(position, variable.clone());
                    is_added = true;
                    break;
                }
                position += 1;
            }
            if !is_added {
                found.push(variable);
            }
        }
    }
    for (name, value) in found {
        text = split_join(&text, &name, &value.to_separator(&variables.arrays));
    }
    text
}

/// Show `text` as the next hint: `current_hint` takes it with the level
/// variables written in.
pub fn set_hint(state: &mut State, text: &str) {
    state.hint.current_hint = replace_with_variables(&state.level_variables, text);
}
