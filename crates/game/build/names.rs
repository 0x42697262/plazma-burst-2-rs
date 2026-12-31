//! The identifiers of the game build whose text the game's behavior
//! depends on: where the original keys an object by its own identifier and
//! a map's data can name the same key, the Rust code needs that exact text.
//! The Rust sources name none of them; this writes each as a constant from
//! the build's names table, `mapping/<build>/names.json`.
use crate::json::Json;
use std::fmt::Write;

/// Each generated constant: its Rust name, the readable name the names
/// table gives the identifier, and its doc comment.
const OBSERVABLE: [(&str, &str, &str); 6] = [
    (
        "TAG_KEY",
        "tag_key",
        "The key the XML reader gives an element's tag name: the identifier the build gives the \
         property `tag_key`. An attribute of the same name replaces the tag name, and the \
         attribute list lists it under this key.",
    ),
    (
        "HEALTH_KEY",
        "hea",
        "The key of a relayed barrel message's health in the multiplayer log: the identifier \
         the build gives the property `hea`, which the handler uses as the detail's key.",
    ),
    (
        "LIST_ONLY_KEY",
        "list_only",
        "The key of a stand-in player's `list_only`, the identifier the build gives the \
         property: the server's first state of a spectator can name any key of the stand-in.",
    ),
    (
        "DEAD_KEY",
        "dead",
        "The key of a stand-in player's `dead`, the identifier the build gives the property.",
    ),
    (
        "ALIVE_PING_KEY",
        "mp_aliveping",
        "The key of a stand-in player's `mp_aliveping`, the identifier the build gives the \
         property, which the received state writes.",
    ),
    (
        "IS_PLAYER_KEY",
        "isplayer",
        "The key of a stand-in player's `isplayer`, the identifier the build gives the \
         property.",
    ),
];

/// The identifier whose entry in `names` reads `readable`.
///
/// # Errors
/// No entry, or more than one, reads so.
fn identifier<'table>(
    names: &'table [(String, Json)],
    readable: &str,
) -> Result<&'table str, String> {
    let mut found = names
        .iter()
        .filter(|(_, entry)| entry.get("name").and_then(Json::as_text) == Some(readable))
        .map(|(identifier, _)| identifier.as_str());
    let first = found
        .next()
        .ok_or_else(|| format!("the names table has no identifier named {readable}"))?;
    if found.next().is_some() {
        return Err(format!(
            "the names table has two identifiers named {readable}"
        ));
    }
    Ok(first)
}

/// The Rust source of the constants, from the names table's JSON.
///
/// # Errors
/// The table has no `names`, or a name is missing or not unique.
pub(crate) fn source(table: &Json) -> Result<String, String> {
    let names = table
        .get("names")
        .and_then(Json::members)
        .ok_or("the names table has no names")?;
    let mut source = String::new();
    for (constant, readable, doc) in OBSERVABLE {
        let value = identifier(names, readable)?;
        writeln!(source, "/// {doc}").map_err(|error| error.to_string())?;
        writeln!(source, "pub const {constant}: &str = {value:?};")
            .map_err(|error| error.to_string())?;
    }
    Ok(source)
}
