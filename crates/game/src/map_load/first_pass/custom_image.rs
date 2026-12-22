//! Custom images: the `image` element, which requests one through
//! `$НcpОc`, `find_custom_image_object`, which the background and
//! decoration elements use to find one, and the background material that
//! names one. The download is network work, so it is a
//! [`MapEvent::CustomImageRequested`]; the loader keeps each image's id
//! and size.
use crate::map_load::LoadError;
use crate::map_load::attributes::Attributes;
use crate::map_load::events::MapEvent;
use crate::map_load::level::{Level, MapText};
use crate::map_load::number_text::number_text;
use crate::script_text::{after_first_unit, is_string_space, parse_int, utf16_length};
use alloc::format;
use alloc::vec::Vec;

/// Most custom images a level holds before the next one throws, `$cАIАp`.
///
/// Original: `$cАIАp`, game/scripts/frame2.js:402–402
const CUSTOM_IMAGE_LIMIT: usize = 2000;

/// Address of a custom image without its id.
///
/// Original: `$0TрН`, game/_strings.js
const IMAGE_ADDRESS: &str = "https://www.plazmaburst2.com/mimage_cache.php?image_id=";

/// Suffix of the approval check's address.
///
/// Original: `$сMТр`, game/_strings.js
const APPROVED_ONLY: &str = "&approved_status_only=1";

/// The text a missing `c` attribute becomes, `""+undefined`.
///
/// Original: `$АMAр`, game/_strings.js
const UNDEFINED_TEXT: &str = "undefined";

/// Length of a color `#` and six hexadecimal digits, which tints a
/// custom image.
///
/// Original: literal in `$ееААT`, game/scripts/frame2.js:10964–10964
const COLOR_LENGTH: usize = 7;

/// An `image` element: `$НcpОc(b["#id"], b["#width"], b["#height"])`.
///
/// # Errors
/// As [`request_custom_image`].
///
/// Original: `$ееААT`, game/scripts/frame2.js:10781–10785
pub(crate) fn add_image(
    level: &mut Level,
    attributes: &Attributes,
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    request_custom_image(
        level,
        [
            &attributes.get("id"),
            &attributes.get("width"),
            &attributes.get("height"),
        ],
        events,
    )
}

/// `$НcpОc(id, width, height)` with the defaults the loader leaves: the
/// image keeps the given size (`$оОМlA` false), more than
/// [`CUSTOM_IMAGE_LIMIT`] images throw (`$1МоОH` false), and no
/// requesting user is named (`$Mo1Ip` undefined). Counts the request in
/// `$HTрМp`, makes the image object, asks for the download and the
/// approval check, and appends the image to `custom_images`.
///
/// The image object's other properties (frame2.js:425–436, 438–577) are
/// its loading state and the methods `$OAAМ1`, `$1рТ1М` and `$оlAe0`,
/// which the loader does not call; the listeners (583–632, 660–677) run
/// when the network answers, after the loader. `$ТТсМ.load(request)`
/// (680), whose failure would throw at 685, only starts a request.
///
/// # Errors
/// [`LoadError::Thrown`] when `custom_images` already holds more than
/// [`CUSTOM_IMAGE_LIMIT`] images.
///
/// # Incomplete
/// Only the loader's call form is translated; the skin loading form
/// (`find_custom_image_object` with `$Н0рpT` true, which passes
/// `$оОМlA` and `$1МоОH` true) is not called by the loader.
///
/// Original: `$НcpОc`, game/scripts/frame2.js:403–691
pub(crate) fn request_custom_image(
    level: &mut Level,
    [id, width, height]: [&MapText; 3],
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    if level.custom_images.len() > CUSTOM_IMAGE_LIMIT {
        return Err(LoadError::Thrown(414));
    }
    let id = id.parse_int();
    let width = width.parse_int();
    let height = height.parse_int();
    level.custom_images_requested += 1.0;
    let url = format!("{IMAGE_ADDRESS}{}", number_text(id));
    let approval_url = format!("{IMAGE_ADDRESS}{}{APPROVED_ONLY}", number_text(id));
    events.push(MapEvent::CustomImageRequested {
        id,
        width,
        height,
        url,
        approval_url,
    });
    level.custom_images.push(id);
    level.custom_image_sizes.push((width, height));
    Ok(())
}

/// `find_custom_image_object(id)`: the custom image of that id, compared
/// with `===`, so a NaN id finds none. The form that makes a missing
/// image (`$Н0рpT` true) is not called by the loader.
///
/// # Errors
/// [`LoadError::Thrown`] where no custom image has the id.
///
/// Original: `$сМсlc`, game/scripts/frame2.js:692–702
/// Flash: `FindCustomImageObject`, `flash/pb2_re34_fla/MainTimeline.as:5386`
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
pub(crate) fn find_custom_image_object(level: &Level, id: f64) -> Result<f64, LoadError> {
    level
        .custom_images
        .iter()
        .copied()
        .find(|known| *known == id)
        .ok_or(LoadError::Thrown(701))
}

/// A background whose material `text` (already `""+b["#m"]`, longer
/// than one unit and starting with `c`) names a custom image: the image
/// is found, the missing image's bitmap is drawn until it loads, and the
/// callback queued on it (`$1рТ1М`) swaps in its bitmap, tinted by the
/// color `c` of the background. The image was requested by this load
/// and is still loading, so the callback is queued, as
/// [`MapEvent::BackgroundCustomImage`]. `$c1АOcA`, the shape's count of
/// drawing operations (10955), is read and never used: a dead
/// candidate.
///
/// # Errors
/// As [`find_custom_image_object`].
///
/// Original: `$ееААT`, game/scripts/frame2.js:10947–10986
pub(crate) fn background_custom_image(
    level: &Level,
    text: &str,
    color: &MapText,
    index: f64,
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    let id = parse_int(&after_first_unit(text));
    let image = find_custom_image_object(level, id)?;
    events.push(MapEvent::BackgroundCustomImage {
        index,
        image,
        tint: tint(color),
    });
    Ok(())
}

/// The tint of the callback: `$1AрOАA` is `""+b["#c"]`; when it is not
/// `"undefined"` and is seven units long, `parseInt($1AрOАA.substr(1),
/// 16)`. An element's method, the only other value, is longer.
///
/// Original: `$ееААT`, game/scripts/frame2.js:10962–10966
fn tint(color: &MapText) -> Option<f64> {
    match color {
        MapText::Text(text) if text != UNDEFINED_TEXT && utf16_length(text) == COLOR_LENGTH => {
            Some(parse_hexadecimal(&after_first_unit(text)))
        }
        MapText::Text(_) | MapText::Undefined | MapText::Method => None,
    }
}

/// `parseInt(text, 16)`: white space, a sign, an optional `0x`, then the
/// longest run of hexadecimal digits; NaN without one.
fn parse_hexadecimal(text: &str) -> f64 {
    let trimmed = text.trim_start_matches(is_string_space);
    let (sign, unsigned) = match trimmed.strip_prefix('-') {
        Some(rest) => (-1.0, rest),
        None => (1.0, trimmed.strip_prefix('+').unwrap_or(trimmed)),
    };
    let digits = unsigned
        .strip_prefix("0x")
        .or_else(|| unsigned.strip_prefix("0X"))
        .unwrap_or(unsigned);
    let mut value: Option<f64> = None;
    for character in digits.chars() {
        let Some(digit) = character.to_digit(16) else {
            break;
        };
        value = Some(value.unwrap_or(0.0) * 16.0 + f64::from(digit));
    }
    value.map_or(f64::NAN, |number| sign * number)
}
