//! The first pass's `image` element and a background showing a custom
//! image, checked against values worked out by hand from
//! frame2.js:403–702 and 10781–10987.
use crate::atom::World;
use crate::contact::State;
use crate::map_load::events::MapEvent;
use crate::map_load::first_pass::first_pass;
use crate::map_load::level::Level;
use crate::map_load::{LoadError, LoadInput};
use crate::map_xml::read_xml;
use alloc::string::String;
use alloc::vec::Vec;

/// Run the first pass over the elements of `xml`.
fn run(xml: &str, level: &mut Level, events: &mut Vec<MapEvent>) -> Result<(), LoadError> {
    let wrapped = alloc::format!("<r>{xml}</r>");
    let elements = read_xml(&wrapped).map_err(|_| LoadError::Thrown(0))?;
    let mut state = State::default();
    let mut world = World::default();
    first_pass(
        &mut state,
        &mut world,
        level,
        &LoadInput::default(),
        &elements,
        f64::INFINITY,
        &mut || 0.0,
        events,
    )
}

#[test]
fn image_is_requested_and_kept() -> Result<(), LoadError> {
    let mut level = Level::default();
    let mut events = Vec::new();
    run(
        r#"<image id="17x" width="64" height="32.5"/>"#,
        &mut level,
        &mut events,
    )?;
    assert_eq!(level.custom_images, [17.0]);
    assert_eq!(level.custom_image_sizes, [(64.0, 32.0)]);
    assert_eq!(level.custom_images_requested.to_bits(), 1.0_f64.to_bits());
    assert_eq!(
        events,
        [MapEvent::CustomImageRequested {
            id: 17.0,
            width: 64.0,
            height: 32.0,
            url: String::from("https://www.plazmaburst2.com/mimage_cache.php?image_id=17"),
            approval_url: String::from(
                "https://www.plazmaburst2.com/mimage_cache.php?image_id=17&approved_status_only=1"
            ),
        }]
    );
    Ok(())
}

#[test]
fn image_beyond_the_limit_throws() {
    let mut level = Level {
        custom_images: alloc::vec![1.0; 2001],
        ..Level::default()
    };
    let mut events = Vec::new();
    assert_eq!(
        run(
            r#"<image id="2" width="1" height="1"/>"#,
            &mut level,
            &mut events
        ),
        Err(LoadError::Thrown(414))
    );
}

#[test]
fn background_waits_for_its_custom_image() -> Result<(), LoadError> {
    let mut level = Level::default();
    let mut events = Vec::new();
    run(
        r##"<image id="5" width="8" height="8"/><bg x="1" y="2" w="3" h="4" m="c5" c="#ff8000"/><bg x="1" y="2" w="3" h="4" m="c5"/>"##,
        &mut level,
        &mut events,
    )?;
    assert_eq!(level.backgrounds_total.to_bits(), 2.0_f64.to_bits());
    let images: Vec<&MapEvent> = events
        .iter()
        .filter(|event| matches!(event, MapEvent::BackgroundCustomImage { .. }))
        .collect();
    assert_eq!(
        images,
        [
            &MapEvent::BackgroundCustomImage {
                index: 0.0,
                image: 5.0,
                tint: Some(16_744_448.0),
            },
            &MapEvent::BackgroundCustomImage {
                index: 1.0,
                image: 5.0,
                tint: None,
            },
        ]
    );
    let drawn = events
        .iter()
        .filter(|event| matches!(event, MapEvent::Background { .. }))
        .count();
    assert_eq!(drawn, 2);
    Ok(())
}

#[test]
fn background_without_its_custom_image_throws() {
    let mut level = Level::default();
    let mut events = Vec::new();
    assert_eq!(
        run(
            r#"<bg x="1" y="2" w="3" h="4" m="c9"/>"#,
            &mut level,
            &mut events
        ),
        Err(LoadError::Thrown(701))
    );
}
