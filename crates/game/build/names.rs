//! The identifiers of the game build whose text the game's behavior
//! depends on: where the original keys an object by its own identifier and
//! a map's data can name the same key, the Rust code needs that exact text.
//! The Rust sources name none of them; this writes each as a constant from
//! the build's names table, `mapping/<build>/names.json`.
use crate::json::Json;
use std::fmt::Write;

/// Each generated constant: its Rust name, the readable name the names
/// table gives the identifier, and its doc comment.
const OBSERVABLE: [(&str, &str, &str); 36] = [
    (
        "TAG_KEY",
        "tag_key",
        "The key the XML reader gives an element's tag name: the identifier the build gives the \
         property `tag_key`. An attribute of the same name replaces the tag name, and the \
         attribute list lists it under this key.",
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
    (
        "REAL_HEA_KEY",
        "real_hea",
        "The key of a stand-in player's `real_hea`, the identifier the build gives the property.",
    ),
    (
        "LAST_SHOOT_CHANCE_KEY",
        "last_shoot_chance",
        "The key of a stand-in player's `last_shoot_chance`, the identifier the build gives the \
         property.",
    ),
    (
        "IDD_KEY",
        "idd",
        "The key of a stand-in player's `idd`, the identifier the build gives the property.",
    ),
    (
        "STABILITY_KEY",
        "stability",
        "The key of a stand-in player's `stability`, the identifier the build gives the property.",
    ),
    (
        "HOLDING_VEHICLE_KEY",
        "holding_vehicle",
        "The key of a stand-in player's `holding_vehicle`, the identifier the build gives the \
         property.",
    ),
    (
        "ACT_MOVEX_KEY",
        "act_movex",
        "The key of a stand-in player's `act_movex`, the identifier the build gives the property.",
    ),
    (
        "ACT_MOVEY_KEY",
        "act_movey",
        "The key of a stand-in player's `act_movey`, the identifier the build gives the property.",
    ),
    (
        "ACT_FIRE_KEY",
        "act_fire",
        "The key of a stand-in player's `act_fire`, the identifier the build gives the property.",
    ),
    (
        "KEY_FALL_KEY",
        "key_fall#2",
        "The key of a stand-in player's `key_fall`, the identifier the build gives the property.",
    ),
    (
        "DYING_KEY",
        "dying",
        "The key of a stand-in player's `dying`, the identifier the build gives the property.",
    ),
    (
        "HP_HEAD_KEY",
        "hp_head",
        "The key of a stand-in player's `hp_head`, the identifier the build gives the property.",
    ),
    (
        "BRK_HEAD_KEY",
        "brk_head",
        "The key of a stand-in player's `brk_head`, the identifier the build gives the property.",
    ),
    (
        "HP_BODY_KEY",
        "hp_body",
        "The key of a stand-in player's `hp_body`, the identifier the build gives the property.",
    ),
    (
        "BRK_BODY_KEY",
        "brk_body",
        "The key of a stand-in player's `brk_body`, the identifier the build gives the property.",
    ),
    (
        "HP_ARMS_KEY",
        "hp_arms",
        "The key of a stand-in player's `hp_arms`, the identifier the build gives the property.",
    ),
    (
        "BRK_ARMS_KEY",
        "brk_arms",
        "The key of a stand-in player's `brk_arms`, the identifier the build gives the property.",
    ),
    (
        "HP_LEGS_KEY",
        "hp_legs",
        "The key of a stand-in player's `hp_legs`, the identifier the build gives the property.",
    ),
    (
        "BRK_LEGS_KEY",
        "brk_legs",
        "The key of a stand-in player's `brk_legs`, the identifier the build gives the property.",
    ),
    (
        "NOT_SPAWNED_KEY",
        "notspawned",
        "The key of a stand-in player's `notspawned`, the identifier the build gives the \
         property.",
    ),
    (
        "VOICE_KEY",
        "voice",
        "The key of a stand-in player's `voice`, the identifier the build gives the property.",
    ),
    (
        "VOICE_QUIET_UNTIL_KEY",
        "voice_quiet_until",
        "The key of a stand-in player's `voice_quiet_until`, the identifier the build gives the \
         property.",
    ),
    (
        "ATOM_TOE_KEY",
        "b_toe",
        "The key of a player's toe atom index `b_toe`, the identifier the build gives the \
         property.",
    ),
    (
        "ATOM_LEG1_KEY",
        "b_leg1",
        "The key of a player's first leg atom index `b_leg1`, the identifier the build gives \
         the property.",
    ),
    (
        "ATOM_LEG2_KEY",
        "b_leg2",
        "The key of a player's second leg atom index `b_leg2`, the identifier the build gives \
         the property.",
    ),
    (
        "ATOM_ARM1_KEY",
        "b_arm1",
        "The key of a player's first arm atom index `b_arm1`, the identifier the build gives \
         the property.",
    ),
    (
        "ATOM_ARM2_KEY",
        "b_arm2",
        "The key of a player's second arm atom index `b_arm2`, the identifier the build gives \
         the property.",
    ),
    (
        "ATOM_BODY_KEY",
        "b_body",
        "The key of a player's body atom index `b_body`, the identifier the build gives the \
         property.",
    ),
    (
        "ATOM_HEAD_START_KEY",
        "b_head_start",
        "The key of a player's head start atom index `b_head_start`, the identifier the build \
         gives the property.",
    ),
    (
        "ATOM_HEAD_END_KEY",
        "b_head_end",
        "The key of a player's head end atom index `b_head_end`, the identifier the build gives \
         the property.",
    ),
    (
        "ATOM_BRK1_KEY",
        "b_brk1",
        "The key of a player's first break atom index `b_brk1`, the identifier the build gives \
         the property.",
    ),
    (
        "ATOM_BRK2_KEY",
        "b_brk2",
        "The key of a player's second break atom index `b_brk2`, the identifier the build gives \
         the property.",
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
