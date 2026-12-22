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
use crate::number_text::number_to_string;
use crate::script_text::{after_first_unit, is_string_space, parse_int, utf16_length};
use alloc::format;
use alloc::string::String;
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

/// Address part that names the user a skin is requested for.
///
/// Original: `$Тll1`, game/_strings.js
const REQUESTING_USER: &str = "&requesting_user=";

/// Size a skin's image is requested with before its bitmap gives the
/// real one.
///
/// Original: literal in `$сМсlc`, game/scripts/frame2.js:699–699
const SKIN_REQUEST_SIZE: f64 = 2.0;

/// An argument of `$НcpОc` before its `parseInt`: map text, or a number.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ImageArgument {
    /// An attribute of an `image` element.
    Text(MapText),
    /// A number, as the skin form passes.
    Number(f64),
}

impl ImageArgument {
    /// `parseInt(value)`: a number is first written as text.
    fn parse_int(&self) -> f64 {
        match self {
            Self::Text(text) => text.parse_int(),
            Self::Number(number) => parse_int(&number_to_string(*number)),
        }
    }
}

/// The optional parameters of `$НcpОc`.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct ImageOptions {
    /// `$оОМlA`: the image takes its bitmap's size once loaded.
    pub(crate) fits_bitmap: bool,
    /// `$1МоОH`: a skin; past the limit it reports instead of throwing.
    pub(crate) is_skin: bool,
    /// `$Mo1Ip`: the user the image is requested for; `None` while
    /// `undefined`.
    pub(crate) requesting_user: Option<String>,
}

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
            ImageArgument::Text(attributes.get("id")),
            ImageArgument::Text(attributes.get("width")),
            ImageArgument::Text(attributes.get("height")),
        ],
        &ImageOptions::default(),
        events,
    )?;
    Ok(())
}

/// `$НcpОc(id, width, height, $оОМlA, $1МоОH, $Mo1Ip)`: past
/// [`CUSTOM_IMAGE_LIMIT`] images it throws, or for a skin reports; then
/// it counts the request in `$HTрМp`, makes the image object, asks for
/// the download and the approval check, naming the requesting user when
/// there is one, appends the image to `custom_images` and returns its id.
///
/// The image object's other properties (frame2.js:425–436, 438–577) are
/// its loading state and the methods `$OAAМ1` (see
/// [`crate::map_load::first_pass::skin_properties`]), `$1рТ1М` and
/// `$оlAe0`; the listeners (583–632, 660–677) run when the network
/// answers, after the loader. `$ТТсМ.load(request)` (680), whose failure
/// would throw at 685, only starts a request.
///
/// # Errors
/// [`LoadError::Thrown`] when `custom_images` already holds more than
/// [`CUSTOM_IMAGE_LIMIT`] images: at 414, or for a skin at 410.
///
/// # Quirk
/// A skin past the limit calls `spawn_level_logic_error_if_needed(e, …)`
/// (410), where no `e` is declared: reading it throws a `ReferenceError`
/// before the report, so a skin throws too, one line earlier.
///
/// Original: `$НcpОc`, game/scripts/frame2.js:403–691
pub(crate) fn request_custom_image(
    level: &mut Level,
    [id, width, height]: [ImageArgument; 3],
    options: &ImageOptions,
    events: &mut Vec<MapEvent>,
) -> Result<f64, LoadError> {
    if level.custom_images.len() > CUSTOM_IMAGE_LIMIT {
        if options.is_skin {
            return Err(LoadError::Thrown(410));
        }
        return Err(LoadError::Thrown(414));
    }
    let id = id.parse_int();
    let width = width.parse_int();
    let height = height.parse_int();
    level.custom_images_requested += 1.0;
    let url = match &options.requesting_user {
        None => format!("{IMAGE_ADDRESS}{}", number_to_string(id)),
        Some(user) => format!(
            "{IMAGE_ADDRESS}{}{REQUESTING_USER}{}",
            number_to_string(id),
            encode_uri_component(user)
        ),
    };
    let approval_url = match &options.requesting_user {
        None => format!("{IMAGE_ADDRESS}{}{APPROVED_ONLY}", number_to_string(id)),
        Some(user) => format!(
            "{IMAGE_ADDRESS}{}{APPROVED_ONLY}{REQUESTING_USER}{}",
            number_to_string(id),
            encode_uri_component(user)
        ),
    };
    events.push(MapEvent::CustomImageRequested {
        id,
        width,
        height,
        url,
        approval_url,
        fits_bitmap: options.fits_bitmap,
    });
    level.custom_images.push(id);
    level.custom_image_sizes.push((width, height));
    Ok(id)
}

/// `find_custom_image_object(id, true, requesting_user)`: the custom
/// image of that id, or a new skin image requested for it,
/// `$НcpОc(id, 2, 2, true, true, requesting_user)`.
///
/// # Errors
/// As [`request_custom_image`].
///
/// Original: `$сМсlc`, game/scripts/frame2.js:692–702
pub(crate) fn find_or_request_skin_image(
    level: &mut Level,
    id: f64,
    requesting_user: Option<String>,
    events: &mut Vec<MapEvent>,
) -> Result<f64, LoadError> {
    if let Ok(found) = find_custom_image_object(level, id) {
        return Ok(found);
    }
    let options = ImageOptions {
        fits_bitmap: true,
        is_skin: true,
        requesting_user,
    };
    request_custom_image(
        level,
        [
            ImageArgument::Number(id),
            ImageArgument::Number(SKIN_REQUEST_SIZE),
            ImageArgument::Number(SKIN_REQUEST_SIZE),
        ],
        &options,
        events,
    )
}

/// `encodeURIComponent(text)`: every character but letters, digits and
/// `-_.!~*'()` becomes the percent escapes of its UTF-8 bytes.
fn encode_uri_component(text: &str) -> String {
    let mut encoded = String::new();
    for character in text.chars() {
        let is_kept = character.is_ascii_alphanumeric() || "-_.!~*'()".contains(character);
        if is_kept {
            encoded.push(character);
        } else {
            let mut buffer = [0_u8; 4];
            for byte in character.encode_utf8(&mut buffer).bytes() {
                encoded.push('%');
                for digit in [byte / 16, byte % 16] {
                    let hexadecimal = char::from_digit(u32::from(digit), 16).unwrap_or('0');
                    encoded.push(hexadecimal.to_ascii_uppercase());
                }
            }
        }
    }
    encoded
}

/// `find_custom_image_object(id)`: the custom image of that id, compared
/// with `===`, so a NaN id finds none; the form that makes a missing
/// image is [`find_or_request_skin_image`].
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
pub(crate) fn parse_hexadecimal(text: &str) -> f64 {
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
