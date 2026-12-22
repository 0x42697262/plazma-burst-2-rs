//! The skin properties of a custom character image, `img.$OAAМ1()`: a
//! JSON text hidden in the bits of the image's top left 16 by 128 pixels,
//! read over defaults. The values are JavaScript values, so they are
//! [`SkinValue`]s, with the conversions the callers apply to them.
use crate::number_text::number_to_string;
use crate::script_text::parse_float;
use crate::script_value::string_to_number;
use alloc::string::String;
use alloc::vec::Vec;

/// Bytes of the pixels the skin text is read from: a 16 by 128 canvas,
/// four bytes a pixel (frame2.js:466–467).
///
/// Original: literal in `$НcpОc`, game/scripts/frame2.js:466–467
pub const SKIN_PIXEL_BYTES: usize = 16 * 128 * 4;

/// The defaults the skin's JSON is read over, in their order.
///
/// Original: `$НcpОc`, game/scripts/frame2.js:449–456
const DEFAULTS: [(&str, &str); 6] = [
    ("name", "?"),
    ("alive_frames", "1"),
    ("dead_frames", "0"),
    ("blood_color", "#00ff00"),
    ("armored", "1"),
    ("voice", "marine"),
];

/// The key prefix of each alive frame's duration.
///
/// Original: `$pМНH`, game/_strings.js
const ALIVE_DURATION: &str = "alive_duration";

/// The key prefix of each dead frame's duration.
///
/// Original: `$pНОр`, game/_strings.js
const DEAD_DURATION: &str = "dead_duration";

/// A JavaScript value of the skin's properties: what `JSON.parse` makes,
/// and the numbers the property loop makes of it.
#[derive(Debug, Clone, PartialEq)]
pub enum SkinValue {
    /// `undefined`, a key the object does not have.
    Undefined,
    /// `null`.
    Null,
    /// A boolean.
    Boolean(bool),
    /// A number.
    Number(f64),
    /// A string.
    Text(String),
    /// An array.
    Array(Vec<SkinValue>),
    /// An object, its keys in order.
    Object(Vec<(String, SkinValue)>),
}

impl SkinValue {
    /// `value + ""`, `String(value)`: an array joins its elements with
    /// commas, `null` and `undefined` elements as empty text; an object is
    /// `[object Object]`.
    #[must_use]
    pub fn to_text(&self) -> String {
        match self {
            Self::Undefined => String::from("undefined"),
            Self::Null => String::from("null"),
            Self::Boolean(true) => String::from("true"),
            Self::Boolean(false) => String::from("false"),
            Self::Number(number) => number_to_string(*number),
            Self::Text(text) => text.clone(),
            Self::Array(elements) => {
                let parts: Vec<String> = elements
                    .iter()
                    .map(|element| match element {
                        Self::Undefined | Self::Null => String::new(),
                        Self::Boolean(_)
                        | Self::Number(_)
                        | Self::Text(_)
                        | Self::Array(_)
                        | Self::Object(_) => element.to_text(),
                    })
                    .collect();
                parts.join(",")
            }
            Self::Object(_) => String::from("[object Object]"),
        }
    }

    /// `Number(value)` as a relational comparison with a number applies it.
    #[must_use]
    pub fn to_number(&self) -> f64 {
        match self {
            Self::Undefined | Self::Object(_) => f64::NAN,
            Self::Null | Self::Boolean(false) => 0.0,
            Self::Boolean(true) => 1.0,
            Self::Number(number) => *number,
            Self::Text(_) | Self::Array(_) => string_to_number(&self.to_text()),
        }
    }

    /// `Boolean(value)`.
    #[must_use]
    pub fn is_truthy(&self) -> bool {
        match self {
            Self::Undefined | Self::Null => false,
            Self::Boolean(flag) => *flag,
            Self::Number(number) => *number != 0.0 && !number.is_nan(),
            Self::Text(text) => !text.is_empty(),
            Self::Array(_) | Self::Object(_) => true,
        }
    }

    /// `self + other`: numbers add; once either side is text, or an array
    /// or object, which become text, the texts join.
    #[must_use]
    pub fn add(&self, other: &Self) -> Self {
        let is_text =
            |value: &Self| matches!(value, Self::Text(_) | Self::Array(_) | Self::Object(_));
        if is_text(self) || is_text(other) {
            let mut joined = self.to_text();
            joined.push_str(&other.to_text());
            return Self::Text(joined);
        }
        Self::Number(self.to_number() + other.to_number())
    }
}

/// The skin's properties: the object `$OAAМ1` caches in `img.$сToоe`.
#[derive(Debug, Clone, PartialEq)]
pub struct SkinProperties {
    /// Its keys and values, in order.
    pub entries: Vec<(String, SkinValue)>,
    /// `$e00АТ`: the sum of the alive frames' durations.
    pub alive_total: SkinValue,
    /// `$eTеeM`: the sum of the dead frames' durations.
    pub dead_total: SkinValue,
    /// `img.$eеo0о`: the hidden text was read; false where reading it
    /// threw, which `spawn_level_logic_error_if_needed` reports
    /// (frame2.js:535–537).
    pub is_parsed: bool,
}

impl SkinProperties {
    /// `json[key]`.
    #[must_use]
    pub fn get(&self, key: &str) -> SkinValue {
        lookup(&self.entries, key)
    }
}

/// `entries[key]`, `undefined` for a key it does not have.
fn lookup(entries: &[(String, SkinValue)], key: &str) -> SkinValue {
    entries
        .iter()
        .find(|(known, _)| known == key)
        .map_or(SkinValue::Undefined, |(_, value)| value.clone())
}

/// `entries[key] = value`, keeping the position of a key it has.
fn assign(entries: &mut Vec<(String, SkinValue)>, key: String, value: SkinValue) {
    match entries.iter_mut().find(|(known, _)| *known == key) {
        Some((_, slot)) => *slot = value,
        None => entries.push((key, value)),
    }
}

/// `img.$OAAМ1()` the first time, from `pixels`, the RGBA bytes
/// `getImageData` returns after the image is drawn at the origin of a 16
/// by 128 canvas with the `copy` operation. Each pixel gives three bits,
/// set where its red, green and blue byte exceeds 127; each eight bits
/// give a character code, up to the first zero; the text is JSON, whose
/// own keys are copied over the defaults. Then every value whose text
/// equals the text of its `parseFloat` becomes that number, and the
/// durations of the alive and dead frames are summed. The clock reads
/// (463–523) only time the steps and are never used.
///
/// Where the pixels are not as many as the canvas holds, or the text is
/// no JSON, the original's `try` fails: the defaults stay and the image
/// is marked as not parsed.
///
/// Original: `$НcpОc`, game/scripts/frame2.js:449–557
#[must_use]
pub fn skin_properties(pixels: &[u8]) -> SkinProperties {
    let mut entries: Vec<(String, SkinValue)> = DEFAULTS
        .iter()
        .map(|(key, value)| (String::from(*key), SkinValue::Text(String::from(*value))))
        .collect();
    let parsed = hidden_text(pixels).and_then(|text| parse_json(&text));
    let is_parsed = parsed.is_some();
    if let Some(value) = parsed {
        for (key, element) in own_entries(value) {
            assign(&mut entries, key, element);
        }
    }
    for (_, value) in &mut entries {
        let number = parse_float(&value.to_text());
        if value.to_text() == number_to_string(number) {
            *value = SkinValue::Number(number);
        }
    }
    let alive_total = duration_total(&entries, "alive_frames", ALIVE_DURATION);
    let dead_total = duration_total(&entries, "dead_frames", DEAD_DURATION);
    SkinProperties {
        entries,
        alive_total,
        dead_total,
        is_parsed,
    }
}

/// `total=0; for(i=0;i<json[frames];i++) total+=json[prefix+i]||0`.
fn duration_total(entries: &[(String, SkinValue)], frames: &str, prefix: &str) -> SkinValue {
    let mut total = SkinValue::Number(0.0);
    let count = lookup(entries, frames).to_number();
    let mut index = 0.0;
    while index < count {
        let key = alloc::format!("{prefix}{}", number_to_string(index));
        let duration = lookup(entries, &key);
        let addend = if duration.is_truthy() {
            duration
        } else {
            SkinValue::Number(0.0)
        };
        total = total.add(&addend);
        index += 1.0;
    }
    total
}

/// The own enumerable keys `Object.assign` copies from a parsed value:
/// an object's, an array's indices, a string's code units; none of
/// `null`, a boolean or a number.
fn own_entries(value: SkinValue) -> Vec<(String, SkinValue)> {
    match value {
        SkinValue::Object(entries) => entries,
        SkinValue::Array(elements) => elements
            .into_iter()
            .enumerate()
            .map(|(index, element)| (alloc::format!("{index}"), element))
            .collect(),
        SkinValue::Text(text) => text
            .encode_utf16()
            .enumerate()
            .map(|(index, unit)| {
                let character = String::from_utf16_lossy(&[unit]);
                (alloc::format!("{index}"), SkinValue::Text(character))
            })
            .collect(),
        SkinValue::Undefined | SkinValue::Null | SkinValue::Boolean(_) | SkinValue::Number(_) => {
            Vec::new()
        }
    }
}

/// The text the pixels hide (frame2.js:482–516): three bits a pixel,
/// eight bits a character, ending at the first zero; `None` where the
/// pixels are not the canvas's.
fn hidden_text(pixels: &[u8]) -> Option<String> {
    if pixels.len() != SKIN_PIXEL_BYTES {
        return None;
    }
    let mut bits: Vec<bool> = Vec::new();
    for pixel in pixels.chunks(4) {
        for channel in pixel.iter().take(3) {
            bits.push(*channel > 127);
        }
    }
    let mut text = String::new();
    for byte in bits.chunks(8) {
        let mut code: u32 = 0;
        for bit in byte {
            code = code * 2 + u32::from(*bit);
        }
        if code == 0 {
            break;
        }
        text.push(char::from_u32(code)?);
    }
    Some(text)
}

/// `JSON.parse(text)`; `None` where it throws.
fn parse_json(text: &str) -> Option<SkinValue> {
    let characters: Vec<char> = text.chars().collect();
    let mut reader = JsonReader {
        characters: &characters,
        position: 0,
    };
    let value = reader.value()?;
    reader.skip_space();
    if reader.position == characters.len() {
        return Some(value);
    }
    None
}

/// The position of `JSON.parse` in its text.
struct JsonReader<'text> {
    /// The text's characters.
    characters: &'text [char],
    /// The next character's index.
    position: usize,
}

impl JsonReader<'_> {
    /// The character at the position.
    fn peek(&self) -> Option<char> {
        self.characters.get(self.position).copied()
    }

    /// Skip JSON white space: space, tab, line feed, carriage return.
    fn skip_space(&mut self) {
        while matches!(self.peek(), Some(' ' | '\t' | '\n' | '\r')) {
            self.position += 1;
        }
    }

    /// Read `word` exactly.
    fn word(&mut self, word: &str) -> Option<()> {
        for expected in word.chars() {
            if self.peek()? != expected {
                return None;
            }
            self.position += 1;
        }
        Some(())
    }

    /// One value after optional white space.
    fn value(&mut self) -> Option<SkinValue> {
        self.skip_space();
        match self.peek()? {
            '{' => self.object(),
            '[' => self.array(),
            '"' => self.text().map(SkinValue::Text),
            't' => self.word("true").map(|()| SkinValue::Boolean(true)),
            'f' => self.word("false").map(|()| SkinValue::Boolean(false)),
            'n' => self.word("null").map(|()| SkinValue::Null),
            _ => self.number(),
        }
    }

    /// An object; a repeated key keeps its first position and its last
    /// value.
    fn object(&mut self) -> Option<SkinValue> {
        self.position += 1;
        let mut entries: Vec<(String, SkinValue)> = Vec::new();
        self.skip_space();
        if self.peek()? == '}' {
            self.position += 1;
            return Some(SkinValue::Object(entries));
        }
        loop {
            self.skip_space();
            if self.peek()? != '"' {
                return None;
            }
            let key = self.text()?;
            self.skip_space();
            self.word(":")?;
            let value = self.value()?;
            assign(&mut entries, key, value);
            self.skip_space();
            match self.peek()? {
                ',' => self.position += 1,
                '}' => {
                    self.position += 1;
                    return Some(SkinValue::Object(entries));
                }
                _ => return None,
            }
        }
    }

    /// An array.
    fn array(&mut self) -> Option<SkinValue> {
        self.position += 1;
        let mut elements = Vec::new();
        self.skip_space();
        if self.peek()? == ']' {
            self.position += 1;
            return Some(SkinValue::Array(elements));
        }
        loop {
            elements.push(self.value()?);
            self.skip_space();
            match self.peek()? {
                ',' => self.position += 1,
                ']' => {
                    self.position += 1;
                    return Some(SkinValue::Array(elements));
                }
                _ => return None,
            }
        }
    }

    /// A string with its escapes; a control character inside fails.
    fn text(&mut self) -> Option<String> {
        self.position += 1;
        let mut units: Vec<u16> = Vec::new();
        loop {
            let character = self.peek()?;
            self.position += 1;
            match character {
                '"' => return Some(String::from_utf16_lossy(&units)),
                '\\' => {
                    let escaped = self.peek()?;
                    self.position += 1;
                    let unit = match escaped {
                        '"' => 0x22,
                        '\\' => 0x5c,
                        '/' => 0x2f,
                        'b' => 0x08,
                        'f' => 0x0c,
                        'n' => 0x0a,
                        'r' => 0x0d,
                        't' => 0x09,
                        'u' => self.hexadecimal_unit()?,
                        _ => return None,
                    };
                    units.push(unit);
                }
                _ if u32::from(character) < 0x20 => return None,
                _ => {
                    let mut buffer = [0_u16; 2];
                    units.extend_from_slice(character.encode_utf16(&mut buffer));
                }
            }
        }
    }

    /// The four hexadecimal digits of a `\u` escape.
    fn hexadecimal_unit(&mut self) -> Option<u16> {
        let mut unit: u16 = 0;
        for _ in 0..4 {
            let digit = self.peek()?.to_digit(16)?;
            self.position += 1;
            unit = unit
                .checked_mul(16)?
                .checked_add(u16::try_from(digit).ok()?)?;
        }
        Some(unit)
    }

    /// A number: an optional minus, an integer part without leading
    /// zeros, an optional fraction and exponent.
    fn number(&mut self) -> Option<SkinValue> {
        let start = self.position;
        if self.peek() == Some('-') {
            self.position += 1;
        }
        match self.peek()? {
            '0' => self.position += 1,
            '1'..='9' => self.digits(),
            _ => return None,
        }
        if self.peek() == Some('.') {
            self.position += 1;
            if !self.peek()?.is_ascii_digit() {
                return None;
            }
            self.digits();
        }
        if matches!(self.peek(), Some('e' | 'E')) {
            self.position += 1;
            if matches!(self.peek(), Some('+' | '-')) {
                self.position += 1;
            }
            if !self.peek()?.is_ascii_digit() {
                return None;
            }
            self.digits();
        }
        let literal: String = self.characters.get(start..self.position)?.iter().collect();
        Some(SkinValue::Number(string_to_number(&literal)))
    }

    /// Skip decimal digits.
    fn digits(&mut self) {
        while self
            .peek()
            .is_some_and(|character| character.is_ascii_digit())
        {
            self.position += 1;
        }
    }
}
