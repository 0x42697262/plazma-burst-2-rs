//! The identifiers of the game build whose text the game's behavior
//! depends on: where the original keys an object by its own identifier and
//! a map's data can name the same key, the Rust code needs that exact text.
//! The Rust sources name none of them; this writes each as a constant from
//! the build's names table, `mapping/<build>/names.json`.
use crate::json::Json;
use std::fmt::Write;

/// Each generated constant: its Rust name, the readable name the names
/// table gives the identifier, and its doc comment.
const OBSERVABLE: [(&str, &str, &str); 103] = [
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
    (
        "ANG_KEY",
        "ang",
        "The character field `ang` as named in a received state.",
    ),
    (
        "ANTIGRAVITY_RADIUS_KEY",
        "antigravity_radius",
        "The character field `antigravity_radius` as named in a received state.",
    ),
    (
        "BLOOD_BLUE_KEY",
        "blood_blue",
        "The character field `blood_blue` as named in a received state.",
    ),
    (
        "BLOOD_GREEN_KEY",
        "blood_green",
        "The character field `blood_green` as named in a received state.",
    ),
    (
        "BLOOD_RED_KEY",
        "blood_red",
        "The character field `blood_red` as named in a received state.",
    ),
    (
        "BOOST_KEY",
        "boost",
        "The character field `boost` as named in a received state.",
    ),
    (
        "CAN_BE_HIT_KEY",
        "can_be_hit",
        "The character field `can_be_hit` as named in a received state.",
    ),
    (
        "CAN_DROP_GUNS_KEY",
        "can_drop_guns",
        "The character field `can_drop_guns` as named in a received state.",
    ),
    (
        "CH_ARM1_MAX_KEY",
        "ch_arm1_max",
        "The character field `ch_arm1_max` as named in a received state.",
    ),
    (
        "CH_ARM1_MIN_KEY",
        "ch_arm1_min",
        "The character field `ch_arm1_min` as named in a received state.",
    ),
    (
        "CH_ARM2_MAX_KEY",
        "ch_arm2_max",
        "The character field `ch_arm2_max` as named in a received state.",
    ),
    (
        "CH_ARM2_MIN_KEY",
        "ch_arm2_min",
        "The character field `ch_arm2_min` as named in a received state.",
    ),
    (
        "CH_BODY_ANG1_KEY",
        "ch_body_ang1",
        "The character field `ch_body_ang1` as named in a received state.",
    ),
    (
        "CH_BODY_ANG2_KEY",
        "ch_body_ang2",
        "The character field `ch_body_ang2` as named in a received state.",
    ),
    (
        "CH_BODY_ANG3_KEY",
        "ch_body_ang3",
        "The character field `ch_body_ang3` as named in a received state.",
    ),
    (
        "CH_BODY_ANG4B_KEY",
        "ch_body_ang4b",
        "The character field `ch_body_ang4b` as named in a received state.",
    ),
    (
        "CH_BODY_ANG4_KEY",
        "ch_body_ang4",
        "The character field `ch_body_ang4` as named in a received state.",
    ),
    (
        "CH_BODY_ANG5_KEY",
        "ch_body_ang5",
        "The character field `ch_body_ang5` as named in a received state.",
    ),
    (
        "CH_BODY_KEY",
        "ch_body",
        "The character field `ch_body` as named in a received state.",
    ),
    (
        "CH_HEAD_KEY",
        "ch_head",
        "The character field `ch_head` as named in a received state.",
    ),
    (
        "CH_LEG1_DAMP_KEY",
        "ch_leg1_damp",
        "The character field `ch_leg1_damp` as named in a received state.",
    ),
    (
        "CH_LEG1_MAX_KEY",
        "ch_leg1_max",
        "The character field `ch_leg1_max` as named in a received state.",
    ),
    (
        "CH_LEG1_MIN_KEY",
        "ch_leg1_min",
        "The character field `ch_leg1_min` as named in a received state.",
    ),
    (
        "CH_LEG2_DAMP_KEY",
        "ch_leg2_damp",
        "The character field `ch_leg2_damp` as named in a received state.",
    ),
    (
        "CH_LEG2_MAX_KEY",
        "ch_leg2_max",
        "The character field `ch_leg2_max` as named in a received state.",
    ),
    (
        "CH_LEG2_MIN_KEY",
        "ch_leg2_min",
        "The character field `ch_leg2_min` as named in a received state.",
    ),
    (
        "CH_SHOULDER_KEY",
        "ch_shoulder",
        "The character field `ch_shoulder` as named in a received state.",
    ),
    (
        "CH_SPINE_KEY",
        "ch_spine",
        "The character field `ch_spine` as named in a received state.",
    ),
    (
        "DEADTIM_KEY",
        "deadtim",
        "The character field `deadtim` as named in a received state.",
    ),
    (
        "DEFIH_KEY",
        "defih",
        "The character field `defih` as named in a received state.",
    ),
    (
        "ENEMY_VIS_TIM_KEY",
        "enemy_vis_tim",
        "The character field `enemy_vis_tim` as named in a received state.",
    ),
    (
        "EXP_POTENTIAL_KEY",
        "exp_potential",
        "The character field `exp_potential` as named in a received state.",
    ),
    (
        "FIRE_PENDING_KEY",
        "fire_pending",
        "The character field `fire_pending` as named in a received state.",
    ),
    (
        "IDLE_PHASE_KEY",
        "idle_phase",
        "The character field `idle_phase` as named in a received state.",
    ),
    (
        "INCAR_KEY",
        "incar",
        "The character field `incar` as named in a received state.",
    ),
    (
        "INWATER_KEY",
        "inwater",
        "The character field `inwater` as named in a received state.",
    ),
    (
        "IS_GHOST_KEY",
        "is_ghost",
        "The character field `is_ghost` as named in a received state.",
    ),
    (
        "JUMP_SCALE_KEY",
        "jump_scale",
        "The character field `jump_scale` as named in a received state.",
    ),
    (
        "LASTSHOTBY_KEY",
        "lastshotby",
        "The character field `lastshotby` as named in a received state.",
    ),
    (
        "LAST_CONTACT_KEY",
        "last_contact",
        "The character field `last_contact` as named in a received state.",
    ),
    (
        "LTOX_KEY",
        "ltox",
        "The character field `ltox` as named in a received state.",
    ),
    (
        "LTOY_KEY",
        "ltoy",
        "The character field `ltoy` as named in a received state.",
    ),
    (
        "MELEE_ANI_KEY",
        "melee_ani",
        "The character field `melee_ani` as named in a received state.",
    ),
    (
        "MELEE_TIM_KEY",
        "melee_tim",
        "The character field `melee_tim` as named in a received state.",
    ),
    (
        "MOBILITY_KEY",
        "mobility",
        "The character field `mobility` as named in a received state.",
    ),
    (
        "MOVING_SPEED_KEY",
        "moving_speed",
        "The character field `moving_speed` as named in a received state.",
    ),
    (
        "MP_CONTROLLED_KEY",
        "mp_controlled",
        "The character field `mp_controlled` as named in a received state.",
    ),
    (
        "MP_MUST_SHOOT_ONCE_KEY",
        "mp_must_shoot_once",
        "The character field `mp_must_shoot_once` as named in a received state.",
    ),
    (
        "MP_OFFSET_X_KEY",
        "mp_offset_x",
        "The character field `mp_offset_x` as named in a received state.",
    ),
    (
        "MP_OFFSET_Y_KEY",
        "mp_offset_y",
        "The character field `mp_offset_y` as named in a received state.",
    ),
    (
        "MP_PACKETS_KEY",
        "mp_packets",
        "The character field `mp_packets` as named in a received state.",
    ),
    (
        "MP_TOX_KEY",
        "mp_tox",
        "The character field `mp_tox` as named in a received state.",
    ),
    (
        "MP_TOY_KEY",
        "mp_toy",
        "The character field `mp_toy` as named in a received state.",
    ),
    (
        "MP_X_KEY",
        "mp_x",
        "The character field `mp_x` as named in a received state.",
    ),
    (
        "MP_Y_KEY",
        "mp_y",
        "The character field `mp_y` as named in a received state.",
    ),
    (
        "NOTSEEN_KEY",
        "notseen",
        "The character field `notseen` as named in a received state.",
    ),
    (
        "NO_PSI_KEY",
        "no_psi#2",
        "The character field `no_psi` as named in a received state.",
    ),
    (
        "REGENTIM_KEY",
        "regentim",
        "The character field `regentim` as named in a received state.",
    ),
    (
        "SIDE_KEY",
        "side#3",
        "The character field `side` as named in a received state.",
    ),
    (
        "SKIN_ANIMATING_KEY",
        "skin_animating",
        "The character field `skin_animating` as named in a received state.",
    ),
    (
        "SKIN_ANIMATION_TIME_KEY",
        "skin_animation_time",
        "The character field `skin_animation_time` as named in a received state.",
    ),
    (
        "STEP_SOUND_PHASE_KEY",
        "step_sound_phase",
        "The character field `step_sound_phase` as named in a received state.",
    ),
    (
        "SWORD_LIFE_KEY",
        "sword_life",
        "The character field `sword_life` as named in a received state.",
    ),
    (
        "SWORD_SPAM_STRENGTH_KEY",
        "sword_spam_strength",
        "The character field `sword_spam_strength` as named in a received state.",
    ),
    (
        "SYNC_OWNER_KEY",
        "sync_owner",
        "The character field `sync_owner` as named in a received state.",
    ),
    (
        "WEP_PAUSE_KEY",
        "wep_pause",
        "The character field `wep_pause` as named in a received state.",
    ),
    (
        "WHENLASTSHOT_KEY",
        "whenlastshot",
        "The character field `whenlastshot` as named in a received state.",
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
