//! The places of the original the translation names, `pb2_game::site::Site`:
//! one variant per entry of `mapping/<build>/sites.json` (where the original
//! throws, where a translation ends, a store site V8 keeps a cache for, the
//! start of a function a stop names) and one per case label of the trigger
//! runner's `switch` (`cases`, the label's first line). Each variant's script
//! and line come from the mapping, so the Rust sources name the place and
//! the mapping says where it is in this build.
use crate::json::Json;
use std::collections::BTreeMap;
use std::fmt::Write;

/// One place: its variant, script, line and doc.
struct Place {
    variant: String,
    script: String,
    line: u32,
    doc: String,
}

/// The case labels of the runner's `switch`, each with its variant.
type Cases = Vec<(u32, String)>;

/// The script of the trigger runner, whose `switch` the case labels are of.
const CASE_SCRIPT: &str = "triggers";

fn number(value: &Json, what: &str) -> Result<u32, String> {
    match value {
        Json::Number(text) => text
            .parse()
            .map_err(|_| format!("{what}: {text} is no line")),
        Json::Null | Json::Boolean(_) | Json::Text(_) | Json::Array(_) | Json::Object(_) => {
            Err(format!("{what}: the line is no number"))
        }
    }
}

fn is_variant_name(name: &str) -> bool {
    name.chars()
        .next()
        .is_some_and(|first| first.is_ascii_uppercase())
        && name
            .chars()
            .all(|character| character.is_ascii_alphanumeric())
}

/// The places of the sites table, and the case labels with their places.
fn places(sites: &Json, scripts: &BTreeMap<String, String>) -> Result<(Vec<Place>, Cases), String> {
    let mut found = Vec::new();
    for (variant, entry) in sites
        .get("sites")
        .and_then(Json::members)
        .ok_or("the sites table has no sites")?
    {
        if !is_variant_name(variant) {
            return Err(format!("site {variant} is no variant name"));
        }
        let script = entry
            .get("script")
            .and_then(Json::as_text)
            .ok_or_else(|| format!("site {variant} names no script"))?;
        if !scripts.contains_key(script) {
            return Err(format!(
                "site {variant}: no script {script} in scripts.json"
            ));
        }
        let line = number(
            entry
                .get("line")
                .ok_or_else(|| format!("site {variant} has no line"))?,
            variant,
        )?;
        let doc = entry
            .get("description")
            .and_then(Json::as_text)
            .ok_or_else(|| format!("site {variant} has no description"))?;
        found.push(Place {
            variant: variant.clone(),
            script: script.to_owned(),
            line,
            doc: doc.to_owned(),
        });
    }
    let mut cases = Vec::new();
    for (label, line) in sites
        .get("cases")
        .and_then(Json::members)
        .ok_or("the sites table has no cases")?
    {
        let label: u32 = label
            .parse()
            .map_err(|_| format!("case {label} is no label"))?;
        let variant = format!("Case{label}");
        found.push(Place {
            variant: variant.clone(),
            script: String::from(CASE_SCRIPT),
            line: number(line, &variant)?,
            doc: format!("The first line of case label {label} of the trigger runner's `switch`."),
        });
        cases.push((label, variant));
    }
    found.sort_by(|first, second| first.variant.cmp(&second.variant));
    if let Some(pair) = found.windows(2).find(|pair| {
        pair.first().map(|place| &place.variant) == pair.get(1).map(|place| &place.variant)
    }) {
        let name = pair
            .first()
            .map(|place| place.variant.as_str())
            .unwrap_or_default();
        return Err(format!("two sites named {name}"));
    }
    Ok((found, cases))
}

/// `match self { … }` of a function giving each variant a value, the
/// variants of one value in one arm, the arms in the order of their values.
fn arms<Value: Ord + std::fmt::Debug>(
    source: &mut String,
    places: &[Place],
    value: impl Fn(&Place) -> Value,
) -> std::fmt::Result {
    let mut grouped: BTreeMap<Value, Vec<&str>> = BTreeMap::new();
    for place in places {
        grouped
            .entry(value(place))
            .or_default()
            .push(&place.variant);
    }
    writeln!(source, "        match self {{")?;
    for (value, variants) in grouped {
        let pattern: Vec<String> = variants
            .iter()
            .map(|variant| format!("Self::{variant}"))
            .collect();
        writeln!(source, "            {} => {value:?},", pattern.join(" | "))?;
    }
    writeln!(source, "        }}")
}

/// The Rust source of `Site`, from the sites table and the scripts table.
///
/// # Errors
/// A table is malformed, a site names a script the scripts table lacks, or
/// two sites have one name.
pub(crate) fn source(sites: &Json, scripts: &Json) -> Result<String, String> {
    let scripts: BTreeMap<String, String> = scripts
        .get("scripts")
        .and_then(Json::members)
        .ok_or("the scripts table has no scripts")?
        .iter()
        .map(|(name, path)| {
            path.as_text()
                .map(|path| (name.clone(), path.to_owned()))
                .ok_or_else(|| format!("script {name} has no path"))
        })
        .collect::<Result<_, _>>()?;
    let (places, cases) = places(sites, &scripts)?;
    write_source(&places, &cases, &scripts).map_err(|error| error.to_string())
}

fn write_source(
    places: &[Place],
    cases: &[(u32, String)],
    scripts: &BTreeMap<String, String>,
) -> Result<String, std::fmt::Error> {
    let mut source = String::new();
    writeln!(
        source,
        "/// A place of the original the translation names; `mapping/<build>/sites.json` says where it is."
    )?;
    writeln!(
        source,
        "#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]"
    )?;
    writeln!(source, "pub enum Site {{")?;
    for place in places {
        writeln!(source, "    /// {}", place.doc)?;
        writeln!(source, "    {},", place.variant)?;
    }
    writeln!(source, "}}")?;
    writeln!(source, "impl Site {{")?;
    writeln!(
        source,
        "    /// The stable name of the place's script, as `mapping/<build>/scripts.json` gives it."
    )?;
    writeln!(source, "    #[must_use]")?;
    writeln!(source, "    pub const fn script(self) -> &'static str {{")?;
    arms(&mut source, places, |place| place.script.clone())?;
    writeln!(source, "    }}")?;
    writeln!(
        source,
        "    /// The path of the place's script among the game's scripts."
    )?;
    writeln!(source, "    #[must_use]")?;
    writeln!(source, "    pub const fn file(self) -> &'static str {{")?;
    arms(&mut source, places, |place| {
        scripts.get(&place.script).cloned().unwrap_or_default()
    })?;
    writeln!(source, "    }}")?;
    writeln!(source, "    /// The line of the place in its script.")?;
    writeln!(source, "    #[must_use]")?;
    writeln!(source, "    pub const fn line(self) -> u32 {{")?;
    arms(&mut source, places, |place| place.line)?;
    writeln!(source, "    }}")?;
    writeln!(source, "    /// The stable name of the place.")?;
    writeln!(source, "    #[must_use]")?;
    writeln!(source, "    pub const fn name(self) -> &'static str {{")?;
    arms(&mut source, places, |place| place.variant.clone())?;
    writeln!(source, "    }}")?;
    writeln!(
        source,
        "    /// The first line of case label `label` of the trigger runner's `switch`; `None` where no case has the label."
    )?;
    writeln!(source, "    #[must_use]")?;
    writeln!(
        source,
        "    pub const fn case_label(label: u32) -> Option<Self> {{"
    )?;
    writeln!(source, "        match label {{")?;
    for (label, variant) in cases {
        writeln!(source, "            {label} => Some(Self::{variant}),")?;
    }
    writeln!(source, "            _ => None,")?;
    writeln!(source, "        }}")?;
    writeln!(source, "    }}")?;
    writeln!(source, "}}")?;
    Ok(source)
}
