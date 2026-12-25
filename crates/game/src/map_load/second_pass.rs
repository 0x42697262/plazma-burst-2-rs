//! The second pass of `LoadMap` over the elements: decorations, guns,
//! songs, infos, lamps and characters.
#![expect(
    clippy::collapsible_if,
    clippy::nonminimal_bool,
    clippy::manual_range_contains,
    reason = "Keep the original's nested tests and its comparisons as written"
)]
use crate::atom::{World, slot};
use crate::contact::{Event, Events, Player, State};
use crate::map_load::attributes::Attributes;
use crate::map_load::char_props::{CharPropsInput, update_char_props};
use crate::map_load::character::{
    CharacterRecord, CharacterValue, SpawnMemory, character_value, set_character_value,
};
use crate::map_load::create_player::create_player;
use crate::map_load::decor::add_decor;
use crate::map_load::events::MapEvent;
use crate::map_load::first_pass::push_synonym;
use crate::map_load::gun::add_gun;
use crate::map_load::info::{MapColors, add_info};
use crate::map_load::lamp::add_lamp;
use crate::map_load::level::{ClipRef, Level, MapText};
use crate::map_load::prologue::check_deadline;
use crate::map_load::song::add_song;
use crate::map_load::stop_address;
use crate::map_load::{LoadError, LoadInput};
use crate::map_xml::XmlElement;
use crate::region::UseTarget;
use crate::script_text::parse_int;
use crate::script_value::ScriptValue;
use crate::spawn::spawn_player_immediately;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// The line of the second pass that calls an element's `name` method.
///
/// Original: `$ееААT`, game/scripts/frame2.js:11672–11672
const ELEMENT_NAME_LINE: u32 = 11672;

/// The line of the second pass that calls an element's `attributes`
/// method.
///
/// Original: `$ееААT`, game/scripts/frame2.js:11677–11677
const ATTRIBUTES_LINE: u32 = 11677;

/// The color of the local player's name, `$Aoppе`.
///
/// Original: literal in `$Aoppе`, game/scripts/frame2.js:4165–4165
const COLOR_PLAYER: &str = "#AAFFAA";

/// The color of an ally's name, `$TНА1l`.
///
/// Original: literal in `$TНА1l`, game/scripts/frame2.js:4166–4166
const COLOR_FRIENDLY: &str = "#FFFF22";

/// The color of an enemy's name, `$AНMee`.
///
/// Original: literal in `$AНMee`, game/scripts/frame2.js:4167–4167
const COLOR_ENEMY: &str = "#FF8888";

/// The palette text of the blue team, `$MHсA`.
///
/// Original: literal in `$MHсA`, game/scripts/frame2.js:12355–12355
const BLUE: &str = "B";

/// The palette text of the red team, `$eНOc`.
///
/// Original: literal in `$eНOc`, game/scripts/frame2.js:12364–12364
const RED: &str = "R";

/// The level whose hero keeps 10000 health with low health on,
/// `$HTHОo`.
///
/// Original: literal in `$HTHОo`, game/scripts/frame2.js:12627–12627
const BOSS_LEVEL: &str = "c38a";

/// `$ММ.$IсОeо`, `$ММ.$рocoТ` and `$ММ.$eHTНT`: the game modes the
/// loader tests.
///
/// Original: `$ММ`, game/scripts/libs/flash.js:37–39
const GAME_MODE_ONE: f64 = 1.0;
/// See [`GAME_MODE_ONE`].
///
/// Original: `$ММ`, game/scripts/libs/flash.js:38–38
const GAME_MODE_TWO: f64 = 2.0;
/// See [`GAME_MODE_ONE`].
///
/// Original: `$ММ`, game/scripts/libs/flash.js:39–39
const GAME_MODE_THREE: f64 = 3.0;

/// The second loop over the elements: decorations, guns, songs,
/// settings, lamps and characters; it returns the loader's locals
/// `$eMс1TТ` and `$НМееec` (11661–11662), which start as `""` and which
/// only an `inf` element writes.
///
/// # Incomplete
/// A `gun` of a class whose `onmade` script is not translated stops at
/// frame2.js:9039 (see [`crate::map_load::gun::make_gun_by_class`]).
///
/// # Errors
/// As the blocks of each kind.
///
/// Original: `$ееААT`, game/scripts/frame2.js:11659–11682
/// Original: `$ееААT`, game/scripts/frame2.js:12660–12663
#[expect(
    clippy::too_many_arguments,
    reason = "The loop reads the loader's own inputs"
)]
pub(crate) fn second_pass(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    input: &LoadInput,
    elements: &[XmlElement],
    deadline: f64,
    date_now: &mut dyn FnMut() -> f64,
    events: &mut Vec<MapEvent>,
) -> Result<MapColors, LoadError> {
    stop_address::note("L-map 4");
    let mut colors = MapColors::default();
    for element in elements {
        check_deadline(state, deadline, date_now, events)?;
        let name = element
            .name()
            .map_err(|_| LoadError::Thrown(ELEMENT_NAME_LINE))?;
        let attributes = Attributes::of(element, ATTRIBUTES_LINE)?;
        if name == "decor" {
            add_decor(level, &attributes, events)?;
        }
        if name == "gun" {
            add_gun(state, world, level, input, &attributes, events)?;
        }
        if name == "song" {
            add_song(state, level, &attributes, date_now, events)?;
        }
        if name == "inf" {
            add_info(state, world, level, input, &attributes, &mut colors, events)?;
        }
        if name == "lamp" {
            add_lamp(state, level, &attributes)?;
        }
        if name == "player" || name == "enemy" {
            add_character(state, world, level, input, (name, &attributes), events)?;
        }
    }
    stop_address::set(&mut level.stop_address, 5.0);
    stop_address::append(
        &mut level.stop_address,
        "; Player does not exist. Can't display team table",
    );
    Ok(colors)
}

/// The value of `int(text)` (`$Нecрl`): a number, or a custom
/// character's `c` text.
pub(crate) enum CharacterNumber {
    /// A number.
    Number(f64),
    /// The text itself, `c` and digits.
    Custom(String),
}

/// `int(value)`: the integer of a text that is exactly the integer's
/// own text (`"NaN"` included), the text of a custom character `c` and
/// an integer, otherwise 1. Reading `charAt` of `undefined` or of a
/// method's value throws.
///
/// Original: `$Нecрl`, game/scripts/frame2.js:703–719
fn int(value: &MapText) -> Result<CharacterNumber, LoadError> {
    let MapText::Text(text) = value else {
        return Err(LoadError::Thrown(710));
    };
    Ok(int_of_text(text))
}

/// `int(value)` of a value whose text, `value+''`, is `text`: a value
/// that is not text is a number here, whose text never starts with `c`,
/// so the custom character's value is the text itself.
///
/// Original: `$Нecрl`, game/scripts/frame2.js:705–718
pub(crate) fn int_of_text(text: &str) -> CharacterNumber {
    let number = parse_int(text);
    if *text == integer_text(number) {
        return CharacterNumber::Number(number);
    }
    if let Some(rest) = text.strip_prefix('c') {
        if *rest == integer_text(parse_int(rest)) {
            return CharacterNumber::Custom(String::from(text));
        }
    }
    CharacterNumber::Number(1.0)
}

/// `String(number)` of a `parseInt` result: NaN, an integer, or one of at
/// least 1e21 in exponent form.
fn integer_text(number: f64) -> String {
    if number.is_nan() {
        return String::from("NaN");
    }
    if number == 0.0 {
        return String::from("0");
    }
    let is_exponent = number.abs() >= 1e21;
    if is_exponent {
        return format!("{number:e}").replace('e', "e+");
    }
    format!("{number}")
}

/// `mens[at]` and its record.
fn character_at<'world>(
    world: &'world mut World,
    level: &'world mut Level,
    at: usize,
    line: u32,
) -> Result<(&'world mut Player, &'world mut CharacterRecord), LoadError> {
    let player = world
        .mens
        .get_mut(at)
        .ok_or(LoadError::Unrepresentable(line))?;
    let record = level
        .characters
        .get_mut(at)
        .ok_or(LoadError::Unrepresentable(line))?;
    Ok((player, record))
}

/// `$рHоеН[index]`: `undefined` past the end.
fn skin_model(input: &LoadInput, index: usize) -> CharacterValue {
    input.skin_model.get(index).cloned().unwrap_or_default()
}

/// `$рHоеН[0]>=49`; `null` reads as 0 and `undefined` as NaN, both
/// false.
fn chose_proxy(input: &LoadInput) -> bool {
    skin_model(input, 0).to_number() >= 49.0
}

/// A `player` or `enemy` element: its clip and start values, then
/// `create_player`, its speed, death trigger, team, bot action, facing,
/// vehicle and character; the local player's character; the part models;
/// `isplayer`; `update_char_props`; the label; the name color and the
/// armor; `spawn_player_immediately`; the low-health limit; and what a
/// multiplayer bot keeps for its next spawn.
///
/// A custom character's `char` (`int` returns `c` and digits, 12315)
/// and a missing `$рHоеН` entry (`undefined`) are kept in
/// [`Player::char_value`]; an `incar` that names a vehicle with `#`
/// (12303) in [`Player::incar_text`].
///
/// # Errors
/// [`LoadError::Thrown`] where the original reads `charAt` of a missing
/// attribute or a missing character.
///
/// Original: `$ееААT`, game/scripts/frame2.js:12241–12433
#[expect(
    clippy::too_many_lines,
    clippy::float_cmp,
    reason = "One statement per line of the original; it compares exactly"
)]
fn add_character(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    input: &LoadInput,
    (name, attributes): (&str, &Attributes),
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    stop_address::set(&mut level.stop_address, 4005.0);
    let index = state.playerstotal;
    let at = slot(index).ok_or(LoadError::Unrepresentable(12250))?;
    state.mc = ClipRef::Character(at);
    events.push(MapEvent::ClipMade(ClipRef::Character(at)));
    let mut character = Player::default();
    let mut record = CharacterRecord::default();
    character.position_horizontal = attributes.float("x");
    character.position_vertical = attributes.float("y");
    record.startx = character.position_horizontal;
    record.starty = character.position_vertical;
    push_synonym(level, &attributes.get("uid"), index)?;
    create_player(
        state,
        world,
        level,
        (
            character,
            record,
            &attributes.get("hea"),
            &attributes.get("hmax"),
        ),
        input,
        events,
    )?;
    let (player, _) = character_at(world, level, at, 12266)?;
    player.tox = attributes.float("tox");
    player.toy = attributes.float("toy");
    let atoms = [
        player.b_head_end,
        player.b_head_start,
        player.b_brk2,
        player.b_brk1,
        player.b_body,
        player.b_arm2,
        player.b_arm1,
        player.b_leg2,
        player.b_leg1,
        player.b_toe,
    ];
    let (tox, toy) = (player.tox, player.toy);
    for atom in atoms {
        let speed = slot(atom)
            .and_then(|found| world.atoms.atox.get_mut(found))
            .ok_or(LoadError::Unrepresentable(12269))?;
        *speed = tox;
    }
    for atom in atoms {
        let speed = slot(atom)
            .and_then(|found| world.atoms.atoy.get_mut(found))
            .ok_or(LoadError::Unrepresentable(12273))?;
        *speed = toy;
    }
    let (player, record) = character_at(world, level, at, 12278)?;
    let ondeath = attributes.get("ondeath");
    if ondeath.starts_with('#', 12278)? {
        if let MapText::Text(text) = &ondeath {
            player.ondeath = UseTarget::Name(text.clone());
        }
    } else {
        player.ondeath = UseTarget::Index(ondeath.parse_int());
    }
    player.team = attributes.int("team");
    player.botaction = attributes.int("botaction");
    if state.mp_mode && state.game_mode == GAME_MODE_ONE {
        player.team = state.mp_myid + 1.0;
    }
    player.side = attributes.float("side");
    player.tarx = player.position_horizontal + player.side * 100.0;
    player.tary = player.position_vertical;
    player.armored = 0.0;
    let incar = attributes.get("incar");
    if incar.starts_with('#', 12301)? {
        if let MapText::Text(text) = &incar {
            player.incar_text = Some(text.clone());
        }
    } else {
        player.incar_text = None;
        player.incar = incar.parse_int();
    }
    let character = match int(&attributes.get("char"))? {
        CharacterNumber::Number(number) => CharacterValue::number(number),
        CharacterNumber::Custom(text) => CharacterValue::Text(text),
    };
    set_character_value(player, character);
    if !state.mp_mode || (state.mp_mode && state.game_mode == GAME_MODE_TWO) {
        if character_value(player).to_number() == 2.0 {
            if player.hmax > 325.0 {
                set_character_value(player, CharacterValue::number(70.0));
            } else if player.hmax > 170.0 {
                set_character_value(player, CharacterValue::number(71.0));
            }
        }
    }
    record.charset_by_user = false;
    if state.mp_myid == player.idd && !state.mp_spectator {
        local_character(state, world, level, input, attributes, at)?;
    }
    let (player, _) = character_at(world, level, at, 12409)?;
    let head_model = character_value(player);
    player.models.head = head_model;
    let number = character_value(player).to_number();
    if number >= 40.0 && number <= 48.0 {
        set_character_value(player, CharacterValue::number(1.0));
    }
    if character_value(player).to_number() == 61.0 {
        set_character_value(player, CharacterValue::number(3.0));
    }
    let model = character_value(player);
    player.models.leg1_upper = model.clone();
    player.models.leg1_middle = model.clone();
    player.models.leg1_lower = model.clone();
    player.models.leg2_upper = model.clone();
    player.models.leg2_middle = model.clone();
    player.models.leg2_lower = model.clone();
    player.models.arm1_upper = model.clone();
    player.models.arm1_lower = model.clone();
    player.models.arm2_upper = model.clone();
    player.models.arm2_lower = model.clone();
    player.models.toe = model.clone();
    player.models.body = model;
    if name == "player" {
        if state.mp_myid == player.idd {
            state.game_horizontal = -player.position_horizontal + state.hscreen_x;
            state.game_vertical = -player.position_vertical + state.hscreen_y;
        }
        player.isplayer = true;
    } else {
        player.isplayer = false;
    }
    finish_character(state, world, level, input, at, events)
}

/// The local player's character: the chosen character of the game mode,
/// and in a two-team match the team, its palette and the first
/// character's health.
///
/// Original: `$ееААT`, game/scripts/frame2.js:12336–12408
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
fn local_character(
    state: &State,
    world: &mut World,
    level: &mut Level,
    input: &LoadInput,
    attributes: &Attributes,
    at: usize,
) -> Result<(), LoadError> {
    let first = world.mens.first().map(|player| (player.hea, player.hmax));
    let (player, record) = character_at(world, level, at, 12338)?;
    if state.mp_mode {
        if state.game_mode == GAME_MODE_ONE {
            set_character_value(player, skin_model(input, 2));
        } else if state.game_mode == GAME_MODE_THREE {
            if state.mp_myid % 2.0 == 0.0 {
                player.team = 13.0;
                set_character_value(player, skin_model(input, 3));
                paint(record, BLUE);
            } else {
                player.team = 12.0;
                set_character_value(player, skin_model(input, 3));
                paint(record, RED);
            }
            let (health, most_health) = first.ok_or(LoadError::Thrown(12366))?;
            player.hea = health;
            player.hmax = most_health;
        } else {
            let chosen = attributes.float("char");
            if chosen == -1.0 {
                set_character_value(player, skin_model(input, 2));
                record.charset_by_user = true;
            } else if chosen == 73.0 {
                set_character_value(player, skin_model(input, 3));
                paint(record, BLUE);
            } else if chosen == 74.0 {
                set_character_value(player, skin_model(input, 3));
                paint(record, RED);
            }
        }
    } else if attributes.float("char") == -1.0 {
        set_character_value(player, skin_model(input, 2));
        record.charset_by_user = true;
        record.nickname.clone_from(&input.nickname);
    }
    Ok(())
}

/// `palette[0]=palette[1]=palette[2]=palette[3]=color`.
fn paint(record: &mut CharacterRecord, color: &str) {
    for entry in record.palette.iter_mut().take(4) {
        *entry = String::from(color);
    }
}

/// After `isplayer`: `update_char_props`, the label, the name color and
/// armor, the spawn, the mobility of mode 1, the low-health limit and
/// what a multiplayer bot keeps.
///
/// Original: `$ееААT`, game/scripts/frame2.js:12434–12659
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
fn finish_character(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    input: &LoadInput,
    at: usize,
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    let skin = CharPropsInput {
        skin_model: [skin_model(input, 0), skin_model(input, 1)],
    };
    update_char_props(state, world, level, at, false, &skin, events)?;
    let local_team = slot(state.mp_myid)
        .and_then(|found| world.mens.get(found))
        .map(|player| player.team);
    let (player, _) = character_at(world, level, at, 12455)?;
    let index = player.idd;
    if state.mp_mode {
        if !player.isplayer || (state.anonymous_mode && state.mp_myid != player.idd) {
            events.push(MapEvent::Simulation(Event::GuiVisible(index, false)));
        }
    } else if player.team != local_team.ok_or(LoadError::Thrown(12462))? {
        events.push(MapEvent::Simulation(Event::GuiVisible(index, false)));
    }
    name_color(state, world, level, input, at, local_team)?;
    let (player, _) = character_at(world, level, at, 12549)?;
    if player.isplayer {
        let mut called = Events(Vec::new());
        let spawned = spawn_player_immediately(state, world, &mut called, index);
        events.extend(called.0.into_iter().map(MapEvent::Simulation));
        if spawned.is_none() {
            return match crate::thrown::catch(state) {
                Some(_) => Err(LoadError::Thrown(12551)),
                None => Err(LoadError::Unrepresentable(12551)),
            };
        }
    }
    let (player, record) = character_at(world, level, at, 12554)?;
    if state.mp_mode && state.game_mode == GAME_MODE_ONE {
        if player.isplayer {
            player.mobility = 1.0;
        }
    }
    if !state.force_custom_map {
        if !state.mp_mode {
            if state.low_hps {
                limit_health(player, input);
            }
        }
    }
    if state.mp_mode {
        if !player.isplayer {
            record.spawn_memory = Some(SpawnMemory {
                team: player.team,
                side: player.side,
                botaction: player.botaction,
                char: character_value(player),
            });
        }
    }
    Ok(())
}

/// The name color, and in single player the local character's armor.
///
/// Original: `$ееААT`, game/scripts/frame2.js:12467–12545
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
fn name_color(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    input: &LoadInput,
    at: usize,
    local_team: Option<f64>,
) -> Result<(), LoadError> {
    let (player, record) = character_at(world, level, at, 12467)?;
    if state.mp_mode {
        if player.isplayer {
            if player.idd != state.mp_myid || state.mp_spectator {
                player.hea = 0.0;
                player.dead = true;
                player.alpha = 1.0;
                player.io = false;
                player.visible = false;
            }
            let color = if player.idd == state.mp_myid && !state.mp_spectator {
                COLOR_PLAYER
            } else {
                team_zero_color(state, player.team)
            };
            record.nick_color = String::from(color);
        } else if player.team != 0.0 {
            record.nick_color = String::from(COLOR_ENEMY);
        } else {
            record.nick_color = String::from(COLOR_FRIENDLY);
        }
        return Ok(());
    }
    let character = character_value(player).to_number();
    if player.idd == state.mp_myid || character == 3.0 {
        record.nick_color = String::from(COLOR_PLAYER);
        if !state.force_custom_map {
            state.xx = 0.0;
            if character == 1.0 {
                state.xx = input.armor_a;
            }
            if character == 3.0 {
                state.xx = input.armor_b;
            }
            if !state.mp_mode || (state.mp_mode && state.game_mode == GAME_MODE_TWO) {
                let is_marine = character == 3.0
                    || character == 1.0
                    || (character >= 40.0 && character <= 49.0);
                if is_marine {
                    player.hea *= (500.0 + state.xx * 50.0) / player.hmax;
                    player.hmax = 500.0 + state.xx * 50.0;
                    if chose_proxy(input) {
                        player.hea *= 1.5;
                        player.hmax *= 1.5;
                    }
                }
            }
        }
    } else if player.team != local_team.ok_or(LoadError::Thrown(12537))? {
        record.nick_color = String::from(COLOR_ENEMY);
    } else {
        record.nick_color = String::from(COLOR_FRIENDLY);
    }
    Ok(())
}

/// A player character's name color in multiplayer when it is not the
/// local one: an ally on team 0 outside mode 1, otherwise an enemy.
///
/// Original: `$ееААT`, game/scripts/frame2.js:12492–12495
fn team_zero_color(state: &State, team: f64) -> &'static str {
    if team == 0.0 && state.game_mode != GAME_MODE_ONE {
        COLOR_FRIENDLY
    } else {
        COLOR_ENEMY
    }
}

/// The health limit of single player with low health on, by character.
///
/// Original: `$ееААT`, game/scripts/frame2.js:12572–12643
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
fn limit_health(player: &mut Player, input: &LoadInput) {
    let character = character_value(player).to_number();
    let mut limit = 130.0;
    if character == 3.0 || character == 1.0 || (character >= 40.0 && character <= 49.0) {
        limit = 130.0;
    }
    if character == 49.0 || (character == 1.0 && first_skin_is(input, 49.0)) {
        limit = 150.0;
    }
    let limits = [
        (13.0, 150.0),
        (2.0, 130.0),
        (4.0, 100.0),
        (6.0, 150.0),
        (7.0, 210.0),
        (8.0, 130.0),
        (9.0, 190.0),
        (11.0, 300.0),
        (14.0, 170.0),
        (15.0, 350.0),
        (16.0, 200.0),
        (70.0, 150.0),
        (71.0, 130.0),
    ];
    for (model, value) in limits {
        if character == model {
            limit = value;
        }
    }
    if input.cur_loading == BOSS_LEVEL {
        if character == 3.0 {
            limit = 10000.0;
        }
    }
    if player.hea < 2000.0 {
        if player.hea > limit {
            player.hea = limit;
        }
        if player.hmax > limit {
            player.hmax = limit;
        }
    }
}

/// `$рHоеН[0]==value`, with the loose equality of a number.
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
fn first_skin_is(input: &LoadInput, value: f64) -> bool {
    match skin_model(input, 0) {
        CharacterValue::Script(ScriptValue::Null | ScriptValue::Undefined) => false,
        other => other.to_number() == value,
    }
}
