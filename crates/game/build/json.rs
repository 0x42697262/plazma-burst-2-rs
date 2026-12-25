//! A reader of the JSON the mapping's files hold, so that the build script
//! needs no dependency: objects keep their keys in order, numbers stay text.
use std::iter::Peekable;
use std::str::Chars;

/// A JSON value.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Json {
    /// `null`.
    Null,
    /// `true` or `false`.
    Boolean(bool),
    /// A number, as written.
    Number(String),
    /// A string.
    Text(String),
    /// An array.
    Array(Vec<Json>),
    /// An object, its members in order.
    Object(Vec<(String, Json)>),
}

impl Json {
    /// The member `key` of an object.
    pub(crate) fn get(&self, key: &str) -> Option<&Self> {
        match self {
            Self::Object(members) => members
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value),
            Self::Null | Self::Boolean(_) | Self::Number(_) | Self::Text(_) | Self::Array(_) => {
                None
            }
        }
    }

    /// The text of a string.
    pub(crate) fn as_text(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text),
            Self::Null | Self::Boolean(_) | Self::Number(_) | Self::Array(_) | Self::Object(_) => {
                None
            }
        }
    }

    /// The members of an object.
    pub(crate) fn members(&self) -> Option<&[(String, Self)]> {
        match self {
            Self::Object(members) => Some(members),
            Self::Null | Self::Boolean(_) | Self::Number(_) | Self::Text(_) | Self::Array(_) => {
                None
            }
        }
    }
}

/// Parse one JSON text.
///
/// # Errors
/// The text is no JSON, or has more after its value.
pub(crate) fn parse(text: &str) -> Result<Json, String> {
    let mut reader = text.chars().peekable();
    let value = value(&mut reader)?;
    skip_space(&mut reader);
    match reader.next() {
        None => Ok(value),
        Some(character) => Err(format!("unexpected {character:?} after the value")),
    }
}

fn skip_space(reader: &mut Peekable<Chars<'_>>) {
    while reader
        .peek()
        .is_some_and(|character| matches!(character, ' ' | '\t' | '\n' | '\r'))
    {
        reader.next();
    }
}

fn expect(reader: &mut Peekable<Chars<'_>>, wanted: char) -> Result<(), String> {
    skip_space(reader);
    match reader.next() {
        Some(character) if character == wanted => Ok(()),
        Some(character) => Err(format!("expected {wanted:?}, found {character:?}")),
        None => Err(format!("expected {wanted:?} at the end")),
    }
}

fn word(reader: &mut Peekable<Chars<'_>>, rest: &str, value: Json) -> Result<Json, String> {
    for wanted in rest.chars() {
        if reader.next() != Some(wanted) {
            return Err(format!("misspelled literal, expected {rest:?}"));
        }
    }
    Ok(value)
}

fn value(reader: &mut Peekable<Chars<'_>>) -> Result<Json, String> {
    skip_space(reader);
    match reader.next() {
        Some('{') => object(reader),
        Some('[') => array(reader),
        Some('"') => text(reader).map(Json::Text),
        Some('t') => word(reader, "rue", Json::Boolean(true)),
        Some('f') => word(reader, "alse", Json::Boolean(false)),
        Some('n') => word(reader, "ull", Json::Null),
        Some(first) if first == '-' || first.is_ascii_digit() => {
            let mut number = String::from(first);
            while let Some(next) = reader.next_if(|character| {
                character.is_ascii_digit() || matches!(character, '.' | 'e' | 'E' | '+' | '-')
            }) {
                number.push(next);
            }
            Ok(Json::Number(number))
        }
        Some(character) => Err(format!("unexpected {character:?}")),
        None => Err(String::from("unexpected end")),
    }
}

fn object(reader: &mut Peekable<Chars<'_>>) -> Result<Json, String> {
    let mut members = Vec::new();
    skip_space(reader);
    if reader.next_if_eq(&'}').is_some() {
        return Ok(Json::Object(members));
    }
    loop {
        expect(reader, '"')?;
        let key = text(reader)?;
        expect(reader, ':')?;
        members.push((key, value(reader)?));
        skip_space(reader);
        match reader.next() {
            Some(',') => {}
            Some('}') => return Ok(Json::Object(members)),
            Some(character) => return Err(format!("unexpected {character:?} in an object")),
            None => return Err(String::from("an object does not end")),
        }
    }
}

fn array(reader: &mut Peekable<Chars<'_>>) -> Result<Json, String> {
    let mut elements = Vec::new();
    skip_space(reader);
    if reader.next_if_eq(&']').is_some() {
        return Ok(Json::Array(elements));
    }
    loop {
        elements.push(value(reader)?);
        skip_space(reader);
        match reader.next() {
            Some(',') => {}
            Some(']') => return Ok(Json::Array(elements)),
            Some(character) => return Err(format!("unexpected {character:?} in an array")),
            None => return Err(String::from("an array does not end")),
        }
    }
}

/// Four hexadecimal digits of a `\u` escape.
fn code_unit(reader: &mut Peekable<Chars<'_>>) -> Result<u32, String> {
    let mut unit = 0;
    for _ in 0..4 {
        let digit = reader
            .next()
            .and_then(|character| character.to_digit(16))
            .ok_or("bad \\u escape")?;
        unit = unit * 16 + digit;
    }
    Ok(unit)
}

/// The rest of a string after its opening quote.
fn text(reader: &mut Peekable<Chars<'_>>) -> Result<String, String> {
    let mut units: Vec<u16> = Vec::new();
    loop {
        let character = reader.next().ok_or("a string does not end")?;
        match character {
            '"' => return String::from_utf16(&units).map_err(|error| error.to_string()),
            '\\' => {
                let escaped = match reader.next().ok_or("an escape does not end")? {
                    '"' => u32::from('"'),
                    '\\' => u32::from('\\'),
                    '/' => u32::from('/'),
                    'b' => 8,
                    'f' => 12,
                    'n' => u32::from('\n'),
                    'r' => u32::from('\r'),
                    't' => u32::from('\t'),
                    'u' => code_unit(reader)?,
                    other => return Err(format!("unknown escape {other:?}")),
                };
                units.push(u16::try_from(escaped).map_err(|error| error.to_string())?);
            }
            other => {
                let mut buffer = [0; 2];
                units.extend_from_slice(other.encode_utf16(&mut buffer));
            }
        }
    }
}
