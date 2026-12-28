//! Hand-built checks of `replace_with_variables` and `set_hint`: no
//! captured scene sets a level variable, as the trigger actions that do
//! are not translated. Each expected text is the original's
//! `split(key).join(value)` written out, and agrees with
//! `replace_with_variables` run in Node on the same variables.
#![cfg(feature = "physics")]

use pb2_game::contact::State;
use pb2_game::level_variables::{
    LevelVariables, VariableValue, read_variable, replace_with_variables, set_hint, write_variable,
};
use pb2_game::site::Site;

fn variable(name: &str, value: VariableValue) -> (String, VariableValue) {
    (name.to_owned(), value)
}

fn variables<const COUNT: usize>(listed: [(String, VariableValue); COUNT]) -> LevelVariables {
    LevelVariables::loaded(Vec::from(listed))
}

/// With no variables the text is kept.
#[test]
fn no_variables_keep_the_text() {
    assert_eq!(
        replace_with_variables(&LevelVariables::default(), "Try not to kill yourself."),
        "Try not to kill yourself."
    );
}

/// A longer name is replaced before a shorter one it contains, and a
/// number is written as `String(number)` gives it.
#[test]
fn longer_names_go_first() {
    let variables = variables([
        variable("_a", VariableValue::Text("short".to_owned())),
        variable("_ab", VariableValue::Number(1.5)),
    ]);
    assert_eq!(
        replace_with_variables(&variables, "x _ab _a"),
        "x 1.5 short"
    );
}

/// `for in` visits array indices first, ascending: "10" is replaced after
/// "2" though added before it, and "1" (shorter) last of the three.
#[test]
fn array_indices_are_visited_first() {
    let variables = variables([
        variable("10", VariableValue::Text("ten".to_owned())),
        variable("2", VariableValue::Text("two".to_owned())),
        variable("1", VariableValue::Text("one".to_owned())),
    ]);
    assert_eq!(replace_with_variables(&variables, "10 2 1"), "ten two one");
}

/// An empty name splits between every character, twice: a found name is
/// listed twice, as the original returns for
/// `replace_with_variables({"":"-"}, "abc")` run in Node.
#[test]
fn an_empty_name_joins_between_characters_twice() {
    let variables = variables([variable("", VariableValue::Text("-".to_owned()))]);
    assert_eq!(replace_with_variables(&variables, "abc"), "a---b---c");
}

/// `set_hint` writes the replaced text into `current_hint`.
#[test]
fn set_hint_writes_current_hint() {
    let mut state = State {
        level_variables: variables([variable("_n", VariableValue::Number(3.0))]),
        ..State::default()
    };
    set_hint(&mut state, "Wave _n");
    assert_eq!(state.hint.current_hint, "Wave 3");
}

/// `1-undefined`, the NaN V8 computes (tools/oracle/nan-bits.ts).
const COMPUTED_NAN: u64 = 0xFFFE_FFFF_FFF6_FFFF;

/// The NaN V8's runtime writes into a double field.
const CANONICAL_NAN: u64 = 0x7FF8_0000_0000_0000;

fn computed_nan() -> VariableValue {
    VariableValue::Number(f64::from_bits(COMPUTED_NAN))
}

fn bits_of(state: &State, name: &str) -> Option<u64> {
    match read_variable(&state.level_variables, name) {
        Some(VariableValue::Number(number)) => Some(number.to_bits()),
        _ => None,
    }
}

/// A NaN that adds a property, overwrites a field written once or a small
/// integer field reads back canonical; in a text field, an element or a
/// dictionary it keeps its bits (tools/oracle/nan-stores.ts).
#[test]
fn the_runtime_writes_a_canonical_nan_into_a_double_field() {
    let mut state = State::default();
    write_variable(
        &mut state,
        Site::SetNamedVariable,
        "added".to_owned(),
        computed_nan(),
    );
    assert_eq!(bits_of(&state, "added"), Some(CANONICAL_NAN));
    write_variable(
        &mut state,
        Site::AppendVariable3,
        "constant".to_owned(),
        VariableValue::Number(1.5),
    );
    write_variable(
        &mut state,
        Site::AppendVariable3,
        "constant".to_owned(),
        computed_nan(),
    );
    assert_eq!(bits_of(&state, "constant"), Some(CANONICAL_NAN));
    write_variable(
        &mut state,
        Site::MakeArray,
        "small".to_owned(),
        VariableValue::Number(1.0),
    );
    write_variable(
        &mut state,
        Site::MakeArray,
        "small".to_owned(),
        computed_nan(),
    );
    assert_eq!(bits_of(&state, "small"), Some(CANONICAL_NAN));
    write_variable(
        &mut state,
        Site::SetClock,
        "text".to_owned(),
        VariableValue::Text("abc".to_owned()),
    );
    write_variable(
        &mut state,
        Site::SetClock,
        "text".to_owned(),
        computed_nan(),
    );
    assert_eq!(bits_of(&state, "text"), Some(COMPUTED_NAN));
    write_variable(&mut state, Site::SetLength3, "5".to_owned(), computed_nan());
    assert_eq!(bits_of(&state, "5"), Some(COMPUTED_NAN));
}

/// A field written twice keeps a NaN's bits where the site's cache holds
/// the object's map and the name, and where the site is megamorphic; a
/// site that runs for the first time or has another name cached misses.
#[test]
fn a_mutable_double_field_follows_the_store_site_cache() {
    let mut state = State::default();
    write_variable(
        &mut state,
        Site::SetNamedVariable,
        "field".to_owned(),
        VariableValue::Number(1.5),
    );
    write_variable(
        &mut state,
        Site::SetNamedVariable,
        "field".to_owned(),
        VariableValue::Number(2.5),
    );
    write_variable(
        &mut state,
        Site::SetNamedVariable,
        "field".to_owned(),
        computed_nan(),
    );
    assert_eq!(bits_of(&state, "field"), Some(COMPUTED_NAN));
    write_variable(
        &mut state,
        Site::AppendVariable3,
        "field".to_owned(),
        computed_nan(),
    );
    assert_eq!(bits_of(&state, "field"), Some(CANONICAL_NAN));
    write_variable(
        &mut state,
        Site::MakeArray,
        "other".to_owned(),
        VariableValue::Number(1.0),
    );
    write_variable(
        &mut state,
        Site::MakeArray,
        "field".to_owned(),
        computed_nan(),
    );
    assert_eq!(bits_of(&state, "field"), Some(CANONICAL_NAN));
    write_variable(
        &mut state,
        Site::MakeArray,
        "field".to_owned(),
        computed_nan(),
    );
    assert_eq!(bits_of(&state, "field"), Some(COMPUTED_NAN));
}

/// The 20th property a keyed store adds makes the object a dictionary,
/// which keeps a NaN's bits.
#[test]
fn the_twentieth_property_makes_a_dictionary() {
    let mut state = State::default();
    for index in 0..19 {
        write_variable(
            &mut state,
            Site::SetNamedVariable,
            format!("p{index}"),
            VariableValue::Number(0.5),
        );
    }
    assert!(!state.level_variables.is_dictionary);
    write_variable(
        &mut state,
        Site::SetNamedVariable,
        "p19".to_owned(),
        computed_nan(),
    );
    assert!(state.level_variables.is_dictionary);
    assert_eq!(bits_of(&state, "p19"), Some(COMPUTED_NAN));
}

/// A level start empties the variables but keeps the arrays and objects
/// made before it, which a carried value may still hold (case 162).
#[test]
fn emptying_keeps_the_arrays_and_objects() {
    let mut level = variables([variable("v_a", VariableValue::Number(1.0))]);
    let array = level.new_array(vec!["one".to_owned()]);
    let object = level.new_object(pb2_game::level_variables::PlainObject::default());
    let emptied = level.emptied();
    assert!(emptied.properties.is_empty());
    assert_eq!(emptied.map, 0);
    assert_eq!(
        emptied
            .arrays
            .get(array.0)
            .map(|found| found.elements.clone()),
        Some(vec!["one".to_owned()])
    );
    assert!(emptied.objects.get(object.0).is_some());
    let mut emptied = emptied;
    assert_eq!(emptied.new_array(Vec::new()).0, array.0 + 1);
}

/// `value==9` as the shot compares a gun's projectile frame: a text, an
/// array and a number equal 9 by their number, `undefined` and a plain
/// object never; `value===19` takes only the number.
#[test]
fn a_variable_equals_a_number_loosely_by_its_number() {
    let mut level = LevelVariables::default();
    let array = level.new_array(vec!["9".to_owned()]);
    let pair = level.new_array(vec!["9".to_owned(), "1".to_owned()]);
    let arrays = &level.arrays;
    let nine = 9.0;
    assert!(VariableValue::Number(nine).loosely_equals_number(nine, arrays));
    assert!(VariableValue::Text(" 9 ".to_owned()).loosely_equals_number(nine, arrays));
    assert!(VariableValue::Text("0x9".to_owned()).loosely_equals_number(nine, arrays));
    assert!(VariableValue::Array(array).loosely_equals_number(nine, arrays));
    assert!(!VariableValue::Array(pair).loosely_equals_number(nine, arrays));
    assert!(!VariableValue::Text("9abc".to_owned()).loosely_equals_number(nine, arrays));
    assert!(!VariableValue::Undefined.loosely_equals_number(nine, arrays));
    assert!(VariableValue::Text(String::new()).loosely_equals_number(0.0, arrays));
    assert!(!VariableValue::Undefined.loosely_equals_number(f64::NAN, arrays));
    let sticky = 19.0;
    assert!(VariableValue::Number(sticky).strictly_equals_number(sticky));
    assert!(!VariableValue::Text("19".to_owned()).strictly_equals_number(sticky));
    assert!(!VariableValue::Undefined.strictly_equals_number(sticky));
}

/// A name `Object.prototype` has reads its value: a method, whose text is
/// what `Function.prototype.toString` gives (the game's own `toString` its
/// source), and the prototype for `__proto__`, whose text is
/// `[object Object]`; their numbers are NaN.
#[test]
fn inherited_names_read_the_prototypes_values() {
    use pb2_game::level_variables::Inherited;
    let variables = LevelVariables::default();
    let value_of = read_variable(&variables, "valueOf");
    assert_eq!(
        value_of,
        Some(VariableValue::Inherited(Inherited::Method("valueOf")))
    );
    let arrays = &variables.arrays;
    assert_eq!(
        value_of
            .as_ref()
            .map(|value| value.to_text(arrays))
            .as_deref(),
        Some("function valueOf() { [native code] }")
    );
    let constructor = read_variable(&variables, "constructor").map(|value| value.to_text(arrays));
    assert_eq!(
        constructor.as_deref(),
        Some("function Object() { [native code] }")
    );
    let prototype = read_variable(&variables, "__proto__");
    assert_eq!(
        prototype,
        Some(VariableValue::Inherited(Inherited::Prototype))
    );
    assert_eq!(
        prototype
            .as_ref()
            .map(|value| value.to_text(arrays))
            .as_deref(),
        Some("[object Object]")
    );
    let replaced = read_variable(&variables, "toString").map(|value| value.to_text(arrays));
    assert!(replaced.is_some_and(|text| text.starts_with("function()\n{\n")));
    assert!(
        value_of
            .map(|value| value.to_number(arrays))
            .is_some_and(f64::is_nan)
    );
}

/// An array stored into `__proto__` becomes the prototype: its elements
/// and `length` are read through it, `for in` visits its indices after
/// the own names, `__proto__` reads it back, and storing
/// `Object.prototype` there again ends it.
#[test]
fn an_array_prototype_gives_its_elements() {
    use pb2_game::level_variables::Inherited;
    let mut state = State::default();
    let id = state
        .level_variables
        .new_array(vec!["x".to_owned(), "y".to_owned()]);
    write_variable(
        &mut state,
        Site::MakeArray,
        "__proto__".to_owned(),
        VariableValue::Array(id),
    );
    let variables = &state.level_variables;
    assert!(variables.properties.is_empty());
    assert_eq!(
        read_variable(variables, "1"),
        Some(VariableValue::Text("y".to_owned()))
    );
    assert_eq!(
        read_variable(variables, "length"),
        Some(VariableValue::Number(2.0))
    );
    assert_eq!(
        read_variable(variables, "__proto__"),
        Some(VariableValue::Array(id))
    );
    assert_eq!(read_variable(variables, "push"), None);
    assert_eq!(replace_with_variables(variables, "0-1"), "x-y");
    write_variable(
        &mut state,
        Site::MakeArray,
        "__proto__".to_owned(),
        VariableValue::Inherited(Inherited::Prototype),
    );
    assert_eq!(
        read_variable(&state.level_variables, "1"),
        Some(VariableValue::Undefined)
    );
}

/// A method's `length` is the number of parameters it declares.
#[test]
#[expect(clippy::float_cmp, reason = "Small integers, compared exactly")]
fn methods_have_their_lengths() {
    use pb2_game::level_variables::method_length;
    assert_eq!(method_length("__defineSetter__"), 2.0);
    assert_eq!(method_length("constructor"), 1.0);
    assert_eq!(method_length("toString"), 0.0);
}

/// The voice literal's entries.
fn voice_entries() -> Vec<(String, VariableValue)> {
    vec![
        variable("pitch", VariableValue::Number(1.0)),
        variable("volume", VariableValue::Number(1.0)),
        variable("voice", VariableValue::Text("English".to_owned())),
        variable("rate", VariableValue::Number(1.0)),
    ]
}

/// `object.volume=value` at `site`, then the bits of `object.volume`.
fn store_volume(
    caches: &mut pb2_game::level_variables::StoreCaches,
    object: &mut pb2_game::level_variables::PlainObject,
    site: Site,
    value: f64,
) -> Option<u64> {
    pb2_game::level_variables::store_object_property(
        caches,
        object,
        (site, "volume".to_owned()),
        VariableValue::Number(value),
    );
    match object.get("volume", &LevelVariables::default()) {
        Some(VariableValue::Number(found)) => Some(found.to_bits()),
        _ => None,
    }
}

/// The objects of one literal share its maps and fields, as the pinned V8
/// keeps them (tools/oracle/literal-maps.ts): after a site stored a double
/// into one twice, a NaN it stores into an object made after keeps its
/// bits; into one made before, left on the deprecated map, its first store
/// gives the canonical NaN and its second keeps them; a fresh object's
/// first store and a site's first store give the canonical NaN.
#[test]
fn objects_of_one_literal_share_their_maps() {
    use pb2_game::level_variables::{PlainObject, StoreCaches};
    const CANONICAL: u64 = 0x7FF8_0000_0000_0000;
    let computed = f64::from_bits(0xFFFE_FFFF_FFF6_FFFF);
    let (site, other) = (Site::SetVoiceVolume, Site::SetVoicePitch);
    let mut caches = StoreCaches::default();
    let mut first = PlainObject::literal(&mut caches, voice_entries());
    store_volume(&mut caches, &mut first, site, 0.5);
    let mut second = PlainObject::literal(&mut caches, voice_entries());
    assert_eq!(second.map, first.map);
    assert_eq!(
        store_volume(&mut caches, &mut second, site, computed),
        Some(computed.to_bits())
    );
    let mut caches = StoreCaches::default();
    let mut first = PlainObject::literal(&mut caches, voice_entries());
    let mut second = PlainObject::literal(&mut caches, voice_entries());
    store_volume(&mut caches, &mut first, site, 0.5);
    store_volume(&mut caches, &mut first, site, 0.25);
    assert_eq!(
        store_volume(&mut caches, &mut second, site, computed),
        Some(CANONICAL)
    );
    assert_eq!(
        store_volume(&mut caches, &mut second, site, computed),
        Some(computed.to_bits())
    );
    let mut caches = StoreCaches::default();
    let mut fresh = PlainObject::literal(&mut caches, voice_entries());
    assert_eq!(
        store_volume(&mut caches, &mut fresh, site, computed),
        Some(CANONICAL)
    );
    let mut caches = StoreCaches::default();
    let mut first = PlainObject::literal(&mut caches, voice_entries());
    store_volume(&mut caches, &mut first, other, 0.5);
    assert_eq!(
        store_volume(&mut caches, &mut first, site, computed),
        Some(CANONICAL)
    );
}
