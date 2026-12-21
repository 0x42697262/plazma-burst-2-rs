//! Flat authored and campaign map records in original insertion order.
#![cfg(feature = "campaign")]
mod packed;
use std::collections::BTreeMap;

/// Failures before loading any simulation state.
#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    /// Decoded data exceeds the reader limit.
    Oversized,
    /// Expected a self-closing tag with quoted attributes.
    Syntax,
    /// Missing or malformed numeric property.
    Number,
}

/// Tag names from `game/scripts/frame2.js:10633–14566` and
/// `flash/pb2_re34_fla/MainTimeline.as:12396–13991`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// The `box` element.
    Wall,
    /// The `player` element.
    Player,
    /// The `enemy` element.
    Enemy,
    /// The `gun` element.
    Gun,
    /// The `lamp` element.
    Lamp,
    /// The `barrel` element.
    Barrel,
    /// The `region` element.
    Region,
    /// The `trigger` element.
    Trigger,
    /// The `door` element.
    Door,
    /// The `bg` element.
    Background,
    /// The `pushf` element.
    Pusher,
    /// The `decor` element.
    Decoration,
    /// The `water` element.
    Water,
    /// The `inf` element.
    Information,
    /// The `timer` element.
    Timer,
    /// The `vehicle` element.
    Vehicle,
    /// Preserve unfamiliar names for diagnostics.
    Other(String),
}
impl Kind {
    fn parse(name: &str) -> Self {
        match name {
            "box" => Self::Wall,
            "player" => Self::Player,
            "enemy" => Self::Enemy,
            "gun" => Self::Gun,
            "lamp" => Self::Lamp,
            "barrel" => Self::Barrel,
            "region" => Self::Region,
            "trigger" => Self::Trigger,
            "door" => Self::Door,
            "bg" => Self::Background,
            "pushf" => Self::Pusher,
            "decor" => Self::Decoration,
            "water" => Self::Water,
            "inf" => Self::Information,
            "timer" => Self::Timer,
            "vehicle" => Self::Vehicle,
            other => Self::Other(other.to_owned()),
        }
    }
    /// Original XML element name.
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            Self::Wall => "box",
            Self::Player => "player",
            Self::Enemy => "enemy",
            Self::Gun => "gun",
            Self::Lamp => "lamp",
            Self::Barrel => "barrel",
            Self::Region => "region",
            Self::Trigger => "trigger",
            Self::Door => "door",
            Self::Background => "bg",
            Self::Pusher => "pushf",
            Self::Decoration => "decor",
            Self::Water => "water",
            Self::Information => "inf",
            Self::Timer => "timer",
            Self::Vehicle => "vehicle",
            Self::Other(name) => name,
        }
    }
}

/// One element. All values remain text until consumed by a typed loader.
#[derive(Debug)]
pub struct Element {
    /// Dispatch kind.
    pub kind: Kind,
    /// Unmodified attribute strings, including unresolved object references.
    pub attributes: BTreeMap<String, String>,
}
impl Element {
    /// Read a finite coordinate or scalar.
    /// # Errors
    /// Rejects missing, nonnumeric or nonfinite properties.
    pub fn number(&self, key: &str) -> Result<f64, Error> {
        self.attributes
            .get(key)
            .and_then(|value| value.parse::<f64>().ok())
            .filter(|number| number.is_finite())
            .ok_or(Error::Number)
    }
}

/// Read flat tags in file order. Quoted values may contain tag delimiters.
/// `game/scripts/libs/xml.js:8–145`, `game/scripts/frame2.js:10612–10634`
/// and `flash/pb2_re34_fla/MainTimeline.as:12389–12403`.
/// # Errors
/// Rejects malformed or oversized documents before returning records.
pub fn decode(source: &str) -> Result<Vec<Element>, Error> {
    let expanded = crate::packed::expand(source)?;
    let mut rest = expanded.trim();
    let mut records = Vec::new();
    while !rest.is_empty() {
        rest = rest.strip_prefix('<').ok_or(Error::Syntax)?;
        let end = rest.find([' ', '/', '\t', '\n']).ok_or(Error::Syntax)?;
        let (name, tail) = rest.split_at(end);
        if name.is_empty() {
            return Err(Error::Syntax);
        }
        rest = tail.trim_start();
        let mut attributes = BTreeMap::new();
        while !rest.starts_with("/>") {
            let (key, quoted) = rest.split_once("=\"").ok_or(Error::Syntax)?;
            if key.is_empty() || key.contains([' ', '<', '>', '"']) {
                return Err(Error::Syntax);
            }
            let (value, tail) = quoted.split_once('"').ok_or(Error::Syntax)?;
            attributes.insert(key.to_owned(), value.to_owned());
            rest = tail.trim_start();
        }
        records.push(Element {
            kind: Kind::parse(name),
            attributes,
        });
        rest = rest.strip_prefix("/>").ok_or(Error::Syntax)?.trim_start();
    }
    Ok(records)
}

#[test]
fn nested_substitutions_preserve_attributes() -> Result<(), Error> {
    let decoded = decode("<q.^f35^*179^A0^B2\" />")?;
    let player = decoded.first().ok_or(Error::Syntax)?;
    assert_eq!(player.kind, Kind::Player);
    assert_eq!(player.number("x")?.to_bits(), 350_f64.to_bits());
    assert_eq!(player.number("y")?.to_bits(), (-179_f64).to_bits());
    assert!(decode("<box x=\"1\"").is_err());
    Ok(())
}

#[test]
fn quoted_delimiters_and_unfamiliar_elements_are_preserved() -> Result<(), Error> {
    let elements = decode(r#"<region uid="a/>b" /><future value="42" />"#)?;
    assert_eq!(
        elements
            .first()
            .and_then(|entry| entry.attributes.get("uid"))
            .map(String::as_str),
        Some("a/>b")
    );
    assert_eq!(
        elements.last().map(|entry| entry.kind.name()),
        Some("future")
    );
    Ok(())
}

#[test]
fn campaign_starts_with_the_authored_spawn() -> Result<(), Error> {
    let elements = decode(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../maps/campaign/c24a.map"
    )))?;
    let player = elements.first().ok_or(Error::Syntax)?;
    assert_eq!(player.kind, Kind::Player);
    assert_eq!(player.number("x")?.to_bits(), (-720_f64).to_bits());
    assert_eq!(player.number("toy")?.to_bits(), 4_f64.to_bits());
    assert_eq!(
        elements
            .iter()
            .filter(|item| item.kind == Kind::Wall)
            .count(),
        39
    );
    Ok(())
}

mod geometry;
pub use crate::geometry::{Geometry, Mode, inspect};
