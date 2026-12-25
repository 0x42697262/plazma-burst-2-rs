//! The XML reader's element objects key the tag name by the build's own
//! identifier ([`pb2_game::map_xml::TAG_KEY`]): an attribute of that name
//! replaces the tag name, and one named `tag_key` is an attribute like any
//! other.
use pb2_game::map_xml::{TAG_KEY, XmlValue, read_xml};

/// The keys and texts of the one element of `text`.
fn pairs(text: &str) -> Result<Vec<(String, Option<String>)>, String> {
    let elements = read_xml(text).map_err(|error| format!("{error:?}"))?;
    let element = elements.first().ok_or("no element")?;
    let pairs = element.attributes().map_err(|error| format!("{error:?}"))?;
    Ok(pairs
        .into_iter()
        .map(|(key, value)| {
            let text = match value {
                XmlValue::Text(text) => Some(text.clone()),
                XmlValue::NameMethod | XmlValue::AttributesMethod => None,
            };
            (key.to_owned(), text)
        })
        .collect())
}

#[test]
fn the_tag_name_is_keyed_by_the_builds_identifier() -> Result<(), String> {
    let found = pairs(r#"<r><box x="1"/></r>"#)?;
    assert_eq!(
        found,
        [
            (String::from(TAG_KEY), Some(String::from("box"))),
            (String::from("name"), None),
            (String::from("attributes"), None),
            (String::from("x"), Some(String::from("1"))),
        ]
    );
    Ok(())
}

#[test]
fn an_attribute_named_like_the_key_replaces_the_tag_name() -> Result<(), String> {
    let found = pairs(&format!(r#"<r><box {TAG_KEY}="door"/></r>"#))?;
    assert_eq!(found.len(), 3);
    assert_eq!(
        found.first(),
        Some(&(String::from(TAG_KEY), Some(String::from("door"))))
    );
    let elements = read_xml(&format!(r#"<r><box {TAG_KEY}="door"/></r>"#))
        .map_err(|error| format!("{error:?}"))?;
    let element = elements.first().ok_or("no element")?;
    assert_eq!(element.name(), Ok("box"));
    Ok(())
}

#[test]
fn an_attribute_named_tag_key_is_one_more_attribute() -> Result<(), String> {
    let found = pairs(r#"<r><box tag_key="door"/></r>"#)?;
    assert_eq!(found.len(), 4);
    assert_eq!(
        found.first(),
        Some(&(String::from(TAG_KEY), Some(String::from("box"))))
    );
    assert_eq!(
        found.last(),
        Some(&(String::from("tag_key"), Some(String::from("door"))))
    );
    Ok(())
}
