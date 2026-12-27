//! `array[key]=value` on an array of numbers for any number key: elements,
//! holes and the properties of keys that are no index.

use pb2_game::number_array::{ArrayKey, NumberArray};

#[test]
fn a_number_names_an_index_or_a_property() {
    assert_eq!(ArrayKey::of(0.0), ArrayKey::Index(0));
    assert_eq!(ArrayKey::of(-0.0), ArrayKey::Index(0));
    assert_eq!(
        ArrayKey::of(4_294_967_294.0),
        ArrayKey::Index(4_294_967_294)
    );
    for (key, text) in [
        (f64::NAN, "NaN"),
        (-1.0, "-1"),
        (1.5, "1.5"),
        (f64::INFINITY, "Infinity"),
        (4_294_967_295.0, "4294967295"),
        (1e21, "1e+21"),
    ] {
        assert_eq!(ArrayKey::of(key), ArrayKey::Property(text.to_owned()));
    }
}

#[test]
fn an_index_past_the_end_leaves_holes_that_a_later_store_fills() {
    let mut array = NumberArray::from(vec![1.0]);
    array.store(4.0, 5.0);
    assert_eq!(array.len(), 5);
    assert_eq!(array.holes(), vec![1, 2, 3]);
    assert_eq!(array.element(4), Some(5.0));
    assert_eq!(array.element(2), None);
    array.store(1.0, 2.0);
    array.store(3.0, 4.0);
    assert_eq!(array.holes(), vec![2]);
    array.store(2.0, 3.0);
    assert!(array.holes().is_empty());
    assert_eq!(array.as_slice(), &[1.0, 2.0, 3.0, 4.0, 5.0]);
    array.push(6.0);
    assert_eq!(array.element(5), Some(6.0));
}

#[test]
fn a_key_that_is_no_index_sets_a_property_in_the_order_added() {
    let mut array = NumberArray::from(vec![1.0]);
    array.store(f64::NAN, 2.0);
    array.store(-3.0, 4.0);
    array.store(f64::NAN, 5.0);
    assert_eq!(array.len(), 1);
    assert_eq!(
        array.properties(),
        &[("NaN".to_owned(), 5.0), ("-3".to_owned(), 4.0)]
    );
}

#[test]
fn emptying_keeps_the_properties() {
    let mut array = NumberArray::from(vec![1.0]);
    array.store(f64::NAN, 2.0);
    array.store(9.0, 3.0);
    array.clear();
    assert!(array.is_empty());
    assert_eq!(array.properties(), &[("NaN".to_owned(), 2.0)]);
}
