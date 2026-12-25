//! The first pass's `image` element, a background showing a custom
//! image, the skin properties of a custom character and its branch of
//! `update_char_props`, checked against values worked out by hand.
use crate::atom::World;
use crate::contact::{Player, State};
use crate::map_load::char_props::{
    Blending, CharPropsInput, custom_character_loaded, update_char_props,
};
use crate::map_load::character::{CharacterRecord, CharacterValue, set_character_value};
use crate::map_load::events::MapEvent;
use crate::map_load::first_pass::custom_image::find_or_request_skin_image;
use crate::map_load::first_pass::first_pass;
use crate::map_load::first_pass::skin_properties::{SKIN_PIXEL_BYTES, SkinValue, skin_properties};
use crate::map_load::level::Level;
use crate::map_load::{LoadError, LoadInput};
use crate::map_xml::{XmlError, read_xml};
use crate::site::Site;
use alloc::string::String;
use alloc::vec::Vec;

/// Run the first pass over the elements of `xml`.
fn run(xml: &str, level: &mut Level, events: &mut Vec<MapEvent>) -> Result<(), LoadError> {
    let wrapped = alloc::format!("<r>{xml}</r>");
    let elements = read_xml(&wrapped).map_err(|_| LoadError::Xml(XmlError::NeverEnds))?;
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
            fits_bitmap: false,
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
        Err(LoadError::Thrown(Site::RequestCustomImage2))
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
        Err(LoadError::Thrown(Site::FindCustomImageObject))
    );
}

/// The 16 by 128 RGBA pixels that hide `text`: three bits a pixel, a
/// set bit as a byte of 255.
fn skin_pixels(text: &str) -> Vec<u8> {
    let mut bits: Vec<bool> = Vec::new();
    for byte in text.bytes() {
        for shift in (0..8).rev() {
            bits.push((byte >> shift) & 1 == 1);
        }
    }
    let mut pixels = alloc::vec![0_u8; SKIN_PIXEL_BYTES];
    for (position, bit) in bits.iter().enumerate() {
        let byte = position / 3 * 4 + position % 3;
        if let Some(slot) = pixels.get_mut(byte) {
            *slot = 255 * u8::from(*bit);
        }
    }
    pixels
}

/// A character with its record, for `update_char_props`.
fn character_world(char_text: &str) -> (World, Level) {
    let mut player = Player::default();
    set_character_value(&mut player, CharacterValue::Text(String::from(char_text)));
    let world = World {
        mens: alloc::vec![player],
        ..World::default()
    };
    let level = Level {
        characters: alloc::vec![CharacterRecord::default()],
        ..Level::default()
    };
    (world, level)
}

#[test]
fn skin_text_is_read_over_the_defaults() {
    let skin = skin_properties(&skin_pixels(
        r##"{"name":"Bob","armored":"0","voice":"android","blood_color":"#336699","swords":"2","alive_frames":"2","alive_duration0":"5","alive_duration1":3,"x":"5.0"}"##,
    ));
    assert!(skin.is_parsed);
    assert_eq!(skin.get("name"), SkinValue::Text(String::from("Bob")));
    assert_eq!(skin.get("armored"), SkinValue::Number(0.0));
    assert_eq!(skin.get("dead_frames"), SkinValue::Number(0.0));
    assert_eq!(skin.get("x"), SkinValue::Text(String::from("5.0")));
    assert_eq!(skin.alive_total, SkinValue::Number(8.0));
    assert_eq!(skin.dead_total, SkinValue::Number(0.0));
}

/// The sums of the frame durations are fields of the game's own, written
/// after the skin's keys are read: a skin text naming them in words is one
/// more key and leaves the sums alone.
#[test]
fn skin_keys_named_like_the_sums_stay_apart() {
    let skin = skin_properties(&skin_pixels(
        r#"{"alive_frames":"1","alive_duration0":"4","alive_total":"99","dead_total":"x"}"#,
    ));
    assert_eq!(skin.get("alive_total"), SkinValue::Number(99.0));
    assert_eq!(skin.get("dead_total"), SkinValue::Text(String::from("x")));
    assert_eq!(skin.alive_total, SkinValue::Number(4.0));
    assert_eq!(skin.dead_total, SkinValue::Number(0.0));
}

#[test]
fn skin_without_json_keeps_the_defaults() {
    let skin = skin_properties(&skin_pixels("not json"));
    assert!(!skin.is_parsed);
    assert_eq!(skin.get("name"), SkinValue::Text(String::from("?")));
    assert_eq!(skin.get("alive_frames"), SkinValue::Number(1.0));
    assert_eq!(
        skin.get("blood_color"),
        SkinValue::Text(String::from("#00ff00"))
    );
    assert_eq!(skin.alive_total, SkinValue::Number(0.0));
}

#[test]
fn custom_character_requests_its_skin_once_and_waits() -> Result<(), LoadError> {
    let (mut world, mut level) = character_world("c42");
    world.mens.push(
        world
            .mens
            .first()
            .cloned()
            .ok_or(LoadError::Xml(XmlError::NeverEnds))?,
    );
    level.characters.push(
        level
            .characters
            .first()
            .cloned()
            .ok_or(LoadError::Xml(XmlError::NeverEnds))?,
    );
    let mut state = State::default();
    let mut events = Vec::new();
    let input = CharPropsInput {
        skin_model: [CharacterValue::default(), CharacterValue::default()],
    };
    for index in 0..2 {
        update_char_props(
            &mut state,
            &mut world,
            &mut level,
            index,
            false,
            &input,
            &mut events,
        )?;
    }
    assert_eq!(level.custom_images, [42.0]);
    assert_eq!(level.custom_image_sizes, [(2.0, 2.0)]);
    let requests = events
        .iter()
        .filter(|event| {
            matches!(
                event,
                MapEvent::CustomImageRequested {
                    fits_bitmap: true,
                    ..
                }
            )
        })
        .count();
    assert_eq!(requests, 1);
    let queued: Vec<&MapEvent> = events
        .iter()
        .filter(|event| matches!(event, MapEvent::CustomCharacterQueued { .. }))
        .collect();
    assert_eq!(
        queued,
        [
            &MapEvent::CustomCharacterQueued {
                character: 0,
                image: 42.0
            },
            &MapEvent::CustomCharacterQueued {
                character: 1,
                image: 42.0
            },
        ]
    );
    let record = level
        .characters
        .first()
        .ok_or(LoadError::Xml(XmlError::NeverEnds))?;
    assert_eq!(record.nickname, "Loading...");
    Ok(())
}

#[test]
fn loaded_skin_sets_armor_name_voice_blood_and_blending() -> Result<(), LoadError> {
    let (mut world, mut level) = character_world("c42");
    if let Some(record) = level.characters.first_mut() {
        record.nickname = String::from("Loading...");
    }
    let skin = skin_properties(&skin_pixels(
        r##"{"name":"Bob","armored":"0","voice":"android","blood_color":"#336699","swords":"2"}"##,
    ));
    let mut events = Vec::new();
    custom_character_loaded(&mut world, &mut level, 0, 42.0, &skin, &mut events)?;
    let player = world
        .mens
        .first()
        .ok_or(LoadError::Xml(XmlError::NeverEnds))?;
    let record = level
        .characters
        .first()
        .ok_or(LoadError::Xml(XmlError::NeverEnds))?;
    assert_eq!(player.armored.to_bits(), 0.0_f64.to_bits());
    assert_eq!(record.nickname, "Bob");
    assert_eq!(record.voice, "android");
    assert_eq!(
        player.blood_green.to_bits(),
        (102.0_f64 / 255.0 * 2.0).to_bits()
    );
    assert_eq!(
        events,
        [MapEvent::ArmBlending {
            character: 0,
            blending: Blending::Multiply
        }]
    );
    let mut other = Vec::new();
    custom_character_loaded(&mut world, &mut level, 0, 7.0, &skin, &mut other)?;
    assert!(other.is_empty());
    Ok(())
}

#[test]
fn skin_request_names_its_user() -> Result<(), LoadError> {
    let mut level = Level::default();
    let mut events = Vec::new();
    let image = find_or_request_skin_image(
        &mut level,
        1e21,
        Some(String::from("a b/\u{fc}")),
        &mut events,
    )?;
    assert_eq!(image.to_bits(), 1.0_f64.to_bits());
    assert_eq!(
        events,
        [MapEvent::CustomImageRequested {
            id: 1.0,
            width: 2.0,
            height: 2.0,
            url: String::from(
                "https://www.plazmaburst2.com/mimage_cache.php?image_id=1&requesting_user=a%20b%2F%C3%BC"
            ),
            approval_url: String::from(
                "https://www.plazmaburst2.com/mimage_cache.php?image_id=1&approved_status_only=1&requesting_user=a%20b%2F%C3%BC"
            ),
            fits_bitmap: true,
        }]
    );
    Ok(())
}
