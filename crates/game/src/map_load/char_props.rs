//! `update_char_props`, which gives a character the armor, voice, name,
//! mobility, blood color and atom sizes of its character number.
use crate::atom::{ElementKey, World, slot};
use crate::contact::{Events, Player, State};
use crate::map_load::LoadError;
use crate::map_load::character::{CharacterRecord, CharacterValue, character_value};
use crate::map_load::events::MapEvent;
use crate::map_load::first_pass::custom_image::{find_or_request_skin_image, parse_hexadecimal};
use crate::map_load::first_pass::skin_properties::{SkinProperties, SkinValue};
use crate::map_load::level::{Level, MapText};
use crate::map_load::voices::{assign_voice, voice};
use crate::number_text::number_to_string;
use crate::script_text::{after_first_unit, parse_int};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use pb2_js_number::to_int32;

/// The first statement that reads the character, `mc[nick]`; a missing
/// character fails here.
///
/// Original: `$pНTс1`, game/scripts/frame2.js:9176–9176
const CHARACTER_LINE: u32 = 9176;

/// The name a custom character shows while its skin loads.
///
/// Original: `$0lepc`, game/_strings.js
const LOADING_NAME: &str = "Loading...";

/// The requesting user of a custom skin before a login is found:
/// `"!Error[2]:"` and the `typeof` of `login_name`.
///
/// Original: `$ОlOHe`, game/_strings.js
const LOGIN_ERROR: &str = "!Error[2]:";

/// The `typeof` of `login_name`, which [`CharacterRecord::login_name`]
/// always holds as text.
const STRING_TYPE: &str = "string";

/// A display blending mode, `Blending.ADDITIVE`, `NORMAL` or `MULTIPLY`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blending {
    /// `Blending.ADDITIVE`.
    Additive,
    /// `Blending.NORMAL`.
    Normal,
    /// `Blending.MULTIPLY`.
    Multiply,
}

/// What `update_char_props` reads that [`State`] does not hold.
#[derive(Debug, Clone, PartialEq)]
pub struct CharPropsInput {
    /// Elements 0 and 1 of the global `skin_model` (`$рHоеН`,
    /// frame2.js:2475): the head model the player chose for the marine
    /// and for the proxy; an element never set is `undefined`, which the
    /// part models then hold and which compares with no number.
    pub skin_model: [CharacterValue; 2],
}

/// The blood color factors `blood_red`, `blood_green` and `blood_blue`
/// of red blood.
///
/// Original: literal in `$pНTс1`, game/scripts/frame2.js:9319–9321
const RED_BLOOD: [f64; 3] = [1.0, 0.0, 0.0];

/// Blood of the Usurpation Destroyer.
///
/// Original: literal in `$pНTс1`, game/scripts/frame2.js:9340–9342
const USURPATION_DESTROYER_BLOOD: [f64; 3] = [1.0, 2.0, 0.0];

/// Blood of the Usurpation Soldier Major.
///
/// Original: literal in `$pНTс1`, game/scripts/frame2.js:9349–9351
const SOLDIER_MAJOR_BLOOD: [f64; 3] = [0.2, 0.9, 1.0];

/// Blood of the Usurpation Ranger and Soldier.
///
/// Original: literal in `$pНTс1`, game/scripts/frame2.js:9358–9360
const USURPATION_BLOOD: [f64; 3] = [0.3, 1.3, 2.0];

/// No blood, of the androids.
///
/// Original: literal in `$pНTс1`, game/scripts/frame2.js:9456–9458
const NO_BLOOD: [f64; 3] = [0.0, 0.0, 0.0];

/// Blood of the Advanced Usurpation Soldier.
///
/// Original: literal in `$pНTс1`, game/scripts/frame2.js:9510–9512
const ADVANCED_USURPATION_BLOOD: [f64; 3] = [0.1, 0.8, 1.0];

/// Blood of the Civil Security Ghost.
///
/// Original: literal in `$pНTс1`, game/scripts/frame2.js:9661–9663
const GHOST_BLOOD: [f64; 3] = [1.0, 0.8, 0.8];

/// Blood of character 38.
///
/// Original: literal in `$pНTс1`, game/scripts/frame2.js:9828–9830
const YELLOW_BLOOD: [f64; 3] = [2.0, 2.0, 0.0];

/// Blood of the Falkoks.
///
/// Original: literal in `$pНTс1`, game/scripts/frame2.js:9911–9913
const FALKOK_BLOOD: [f64; 3] = [0.31, 0.62, 1.88];

/// Blood of the Reakhohsha Operative.
///
/// Original: literal in `$pНTс1`, game/scripts/frame2.js:9934–9936
const REAKHOHSHA_BLOOD: [f64; 3] = [222.0 / 127.0, 129.0 / 127.0, 223.0 / 127.0];

/// Blood of the Grubs.
///
/// Original: literal in `$pНTс1`, game/scripts/frame2.js:9962–9964
const GRUB_BLOOD: [f64; 3] = [1.8, 1.5, 0.4];

/// Mobility of the marine with a chosen skin model of 49 or more.
///
/// Original: literal in `$pНTс1`, game/scripts/frame2.js:9299–9299
const SKIN_MOBILITY: f64 = 0.75;

/// Mobility of the Civil Security Heavy.
///
/// Original: literal in `$pНTс1`, game/scripts/frame2.js:9526–9526
const HEAVY_MOBILITY: f64 = 0.5;

/// The usual mobility.
///
/// Original: literal in `$pНTс1`, game/scripts/frame2.js:9620–9620
const NORMAL_MOBILITY: f64 = 1.0;

/// Mobility of the Civil Security Ghost.
///
/// Original: literal in `$pНTс1`, game/scripts/frame2.js:9652–9652
const GHOST_MOBILITY: f64 = 1.25;

/// Mobility of character 9, an Android SLC-56.
///
/// Original: literal in `$pНTс1`, game/scripts/frame2.js:9752–9752
const FAST_ANDROID_MOBILITY: f64 = 2.0;

/// Mobility of character 13, Noir Lime.
///
/// Original: literal in `$pНTс1`, game/scripts/frame2.js:9820–9820
const NOIR_MOBILITY: f64 = 0.85;

/// Mobility of the Falkoks.
///
/// Original: literal in `$pНTс1`, game/scripts/frame2.js:9906–9906
const FALKOK_MOBILITY: f64 = 0.6;

/// Mobility of the Reakhohsha Operative.
///
/// Original: literal in `$pНTс1`, game/scripts/frame2.js:9929–9929
const REAKHOHSHA_MOBILITY: f64 = 0.9;

/// Mobility of the Grubs.
///
/// Original: literal in `$pНTс1`, game/scripts/frame2.js:9960–9960
const GRUB_MOBILITY: f64 = 0.6;

/// Radius of a heavy character's body atom.
///
/// Original: literal in `$pНTс1`, game/scripts/frame2.js:9306–9306
const HEAVY_BODY_RADIUS: f64 = 8.0 * 2.0;

/// Radius of a heavy character's toe atom.
///
/// Original: literal in `$pНTс1`, game/scripts/frame2.js:9307–9307
const HEAVY_TOE_RADIUS: f64 = 7.0 * 2.0;

/// Radius of a heavy character's arm atoms.
///
/// Original: literal in `$pНTс1`, game/scripts/frame2.js:9310–9311
const HEAVY_ARM_RADIUS: f64 = 3.0 * 1.5;

/// Radius of a heavy character's head atoms.
///
/// Original: literal in `$pНTс1`, game/scripts/frame2.js:9312–9313
const HEAVY_HEAD_RADIUS: f64 = 8.0 * 1.5;

/// The skin the proxy's colors are set to, written to the global `i3`.
///
/// Original: literal in `$pНTс1`, game/scripts/frame2.js:9425–9425
const PROXY_SKIN: f64 = 1.0;

/// The head model whose proxy speaks without a helmet.
///
/// Original: literal in `$pНTс1`, game/scripts/frame2.js:9418–9418
const HELMETLESS_HEAD: f64 = 61.0;

/// The first chosen skin model that also sets the body, legs and arms
/// and makes the marine heavier.
///
/// Original: literal in `$pНTс1`, game/scripts/frame2.js:9280–9280
const FULL_SKIN_MODEL: f64 = 49.0;

/// `$ММ.$рocoТ`, the game mode in which a multiplayer character keeps
/// the mobility and ghost state of its character number.
///
/// Original: `$ММ.$рocoТ`, game/scripts/libs/flash.js:38–38
const TEAM_MODE: f64 = 2.0;

/// The global `proxy_name` (`$0АIcc`), never assigned after its
/// declaration.
///
/// Original: `$0АIcc`, game/scripts/frame2.js:2396–2396
const PROXY_NAME: &str = "Proxy";

/// The global `noir_name` (`$O0рсc`), never assigned after its
/// declaration.
///
/// Original: `$O0рсc`, game/scripts/frame2.js:2395–2395
const NOIR_NAME: &str = "Noir Lime";

/// The character `mc` of `update_char_props` and what its writes reach.
struct Target<'call> {
    /// The globals.
    state: &'call mut State,
    /// `mens` and `arad`.
    world: &'call mut World,
    /// The records of the characters.
    level: &'call mut Level,
    /// The character's index in `mens`.
    index: usize,
    /// The loader's events.
    events: &'call mut Vec<MapEvent>,
}

impl Target<'_> {
    /// The character's [`Player`].
    fn player(&mut self) -> Result<&mut Player, LoadError> {
        self.world
            .mens
            .get_mut(self.index)
            .ok_or(LoadError::Unrepresentable(CHARACTER_LINE))
    }

    /// The character's [`CharacterRecord`].
    fn record(&mut self) -> Result<&mut CharacterRecord, LoadError> {
        self.level
            .characters
            .get_mut(self.index)
            .ok_or(LoadError::Unrepresentable(CHARACTER_LINE))
    }

    /// `mc[voice] = voices[name]`.
    fn voice(&mut self, name: &'static str, line: u32) -> Result<(), LoadError> {
        let player = self
            .world
            .mens
            .get_mut(self.index)
            .ok_or(LoadError::Unrepresentable(CHARACTER_LINE))?;
        let record = self
            .level
            .characters
            .get_mut(self.index)
            .ok_or(LoadError::Unrepresentable(CHARACTER_LINE))?;
        assign_voice(player, record, name).ok_or(LoadError::Unrepresentable(line))
    }

    /// `mc[nick] = name`.
    fn nickname(&mut self, name: &str) -> Result<(), LoadError> {
        self.record()?.nickname = String::from(name);
        Ok(())
    }

    /// `mc[armored] = armored`.
    fn armored(&mut self, armored: f64) -> Result<(), LoadError> {
        self.player()?.armored = armored;
        Ok(())
    }

    /// `mc.mobility = mobility`.
    fn mobility(&mut self, mobility: f64) -> Result<(), LoadError> {
        self.player()?.mobility = mobility;
        Ok(())
    }

    /// `mc.blood_red`, `mc.blood_green` and `mc.blood_blue`, in that
    /// order.
    fn blood(&mut self, [red, green, blue]: [f64; 3]) -> Result<(), LoadError> {
        let player = self.player()?;
        player.blood_red = red;
        player.blood_green = green;
        player.blood_blue = blue;
        Ok(())
    }

    /// `redraw_psi(mc.idd)`, its events passed on in order.
    fn redraw_psi(&mut self, line: u32) -> Result<(), LoadError> {
        let idd = self.player()?.idd;
        let mut buffer = Events::default();
        crate::weapon::redraw_psi(self.state, self.world, &mut buffer, idd)
            .ok_or(LoadError::Unrepresentable(line))?;
        self.events
            .extend(buffer.0.into_iter().map(MapEvent::Simulation));
        Ok(())
    }

    /// `arad[atom] = radius`.
    fn radius(&mut self, atom: impl ElementKey, radius: f64, line: u32) -> Result<(), LoadError> {
        let at = slot(atom).ok_or(LoadError::Unrepresentable(line))?;
        let entry = self
            .world
            .atoms
            .arad
            .get_mut(at)
            .ok_or(LoadError::Unrepresentable(line))?;
        *entry = radius;
        Ok(())
    }

    /// The heavy body, toe and arm atoms, `arad[mc.b_body]` to
    /// `arad[mc.b_arm2]`, written from `first_line` on.
    fn heavy_atoms(&mut self, first_line: u32) -> Result<(), LoadError> {
        let player = self.player()?;
        let (body, toe, arm1, arm2) = (player.b_body, player.b_toe, player.b_arm1, player.b_arm2);
        self.radius(body, HEAVY_BODY_RADIUS, first_line)?;
        self.radius(toe, HEAVY_TOE_RADIUS, first_line + 1)?;
        self.radius(arm1, HEAVY_ARM_RADIUS, first_line + 4)?;
        self.radius(arm2, HEAVY_ARM_RADIUS, first_line + 5)
    }

    /// `mc.$Hpc1е(blending)`: the blending of the clips on both lower
    /// arms (frame2.js:7577–7590), display only.
    fn blending(&mut self, blending: Blending) {
        self.events.push(MapEvent::ArmBlending {
            character: self.index,
            blending,
        });
    }
}

/// `typeof mc.char === "string" && mc.char.charAt(0) === "c"`.
///
/// Original: `$pНTс1`, game/scripts/frame2.js:9181–9181
fn is_custom_character(character: &CharacterValue) -> bool {
    match character {
        CharacterValue::Text(text) => crate::script_text::starts_with_unit(text, 'c'),
        CharacterValue::Script(_) => false,
    }
}

/// Set the armor, voice, name, mobility, ghost state, blood color, part
/// models and atom sizes of character `index` from its character number
/// `char`, then undo the mobility and ghost state of a character the
/// player chose or of a multiplayer character outside the team mode, and
/// give a player back its own name in multiplayer or when it chose its
/// character. `custom_check` is the parameter `$сA1pс`, read only by the
/// custom character branch ([`custom_character`]), which chooses with it
/// the login whose image it loads (frame2.js:9188–9197).
///
/// # Errors
/// [`LoadError::Unrepresentable`] where the character, its record or an
/// atom it sizes is missing, or `redraw_psi` reads a missing character;
/// [`LoadError::Thrown`] where a custom skin is past the image limit.
///
/// Original: `$pНTс1`, game/scripts/frame2.js:9172–10051
/// Flash: `UpdateCharProps`, `flash/pb2_re34_fla/MainTimeline.as:10885`
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub(crate) fn update_char_props(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    index: usize,
    custom_check: bool,
    input: &CharPropsInput,
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    let mut target = Target {
        state,
        world,
        level,
        index,
        events,
    };
    let saved_nickname = target.record()?.nickname.clone();
    target.voice("usurpation", 9178)?;
    target.player()?.is_ghost = false;
    let value = character_value(target.player()?);
    if is_custom_character(&value) {
        custom_character(&mut target, &value, custom_check)?;
    } else {
        let character = (value.to_number(), value.strict_number());
        set_builtin_character(&mut target, character, input)?;
    }
    let charset_by_user = target.record()?.charset_by_user;
    if charset_by_user || (target.state.mp_mode && target.state.game_mode != TEAM_MODE) {
        target.mobility(NORMAL_MOBILITY)?;
        target.player()?.is_ghost = false;
    }
    if target.player()?.isplayer {
        if target.state.mp_mode || charset_by_user {
            target.record()?.nickname = saved_nickname;
        }
    }
    Ok(())
}

/// The custom character branch: the skin's image id after the `c`, the
/// user it is requested for when `custom_check` is set (the local
/// player's connection user or saved login, another character's
/// `login_name`), the image found or requested, the name `Loading...`,
/// and the callback queued on the image
/// ([`MapEvent::CustomCharacterQueued`]): images load after the loader,
/// so the callback, [`custom_character_loaded`], always waits.
///
/// # Errors
/// As [`find_or_request_skin_image`].
///
/// Original: `$pНTс1`, game/scripts/frame2.js:9182–9251
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
fn custom_character(
    target: &mut Target<'_>,
    value: &CharacterValue,
    custom_check: bool,
) -> Result<(), LoadError> {
    let text = match value {
        CharacterValue::Text(text) => text.clone(),
        CharacterValue::Script(_) => String::new(),
    };
    let id = parse_int(&after_first_unit(&text));
    let mut requesting_user: Option<String> = None;
    if custom_check {
        let login_type = STRING_TYPE;
        requesting_user = Some(format!("{LOGIN_ERROR}{login_type}"));
        if target.player()?.idd == target.state.mp_myid {
            requesting_user = match &target.level.connection_user_uid {
                Some(MapText::Text(uid)) => Some(uid.clone()),
                Some(MapText::Undefined | MapText::Method) => None,
                None => Some(target.state.def_login.clone()),
            };
        } else if login_type == STRING_TYPE {
            requesting_user = Some(target.record()?.login_name.clone());
        }
    }
    let image = find_or_request_skin_image(target.level, id, requesting_user, target.events)?;
    target.record()?.nickname = String::from(LOADING_NAME);
    target.events.push(MapEvent::CustomCharacterQueued {
        character: target.index,
        image,
    });
    Ok(())
}

/// The callback a custom character queued on its skin's image
/// (frame2.js:9208–9250), which the image's load handler runs with the
/// skin properties `img.$OAAМ1()` read
/// ([`crate::map_load::first_pass::skin_properties::skin_properties`]):
/// if the character still shows skin `c` and `id`, its armor, its name
/// while it is `Loading...`, its voice where the skin names one in
/// `voices`, its blood color when `blood_color` is text (otherwise the
/// `try` fails silently), and the blending of its swords.
///
/// # Errors
/// [`LoadError::Unrepresentable`] where the character or its record is
/// missing.
///
/// Original: `$pНTс1`, game/scripts/frame2.js:9209–9249
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
pub fn custom_character_loaded(
    world: &mut World,
    level: &mut Level,
    index: usize,
    id: f64,
    skin: &SkinProperties,
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    let player = world
        .mens
        .get_mut(index)
        .ok_or(LoadError::Unrepresentable(9211))?;
    let record = level
        .characters
        .get_mut(index)
        .ok_or(LoadError::Unrepresentable(9211))?;
    let expected = CharacterValue::Text(format!("c{}", number_to_string(id)));
    if expected != character_value(player) {
        return Ok(());
    }
    player.armored = parse_int(&skin.get("armored").to_text());
    if record.nickname == LOADING_NAME {
        record.nickname = skin.get("name").to_text();
    }
    if let Some(entry) = voice(&skin.get("voice").to_text()) {
        assign_voice(player, record, entry.name).ok_or(LoadError::Unrepresentable(9221))?;
    }
    if let SkinValue::Text(color) = skin.get("blood_color") {
        let parsed = to_int32(parse_hexadecimal(&after_first_unit(&color)));
        player.blood_red = f64::from((parsed >> 16) & 0xFF) / 255.0 * 2.0;
        player.blood_green = f64::from((parsed >> 8) & 0xFF) / 255.0 * 2.0;
        player.blood_blue = f64::from(parsed & 0xFF) / 255.0 * 2.0;
    }
    let mut swords = parse_int(&skin.get("swords").to_text());
    if swords.is_nan() || swords == 0.0 {
        swords = 0.0;
    }
    let mut blending = Blending::Additive;
    if swords == 1.0 {
        blending = Blending::Normal;
    }
    if swords == 2.0 {
        blending = Blending::Multiply;
    }
    events.push(MapEvent::ArmBlending {
        character: index,
        blending,
    });
    Ok(())
}

/// Whether `character` is one of `numbers`, each compared with `==`.
fn is_one_of(character: f64, numbers: &[f64]) -> bool {
    numbers.contains(&character)
}

/// The branch of a character number that is not a custom character: the
/// arm blending, then the armor, voice, name, mobility, blood color and
/// atom sizes of each group of character numbers.
///
/// # Errors
/// As [`update_char_props`].
///
/// Original: `$pНTс1`, game/scripts/frame2.js:9252–10026
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    clippy::manual_range_contains,
    clippy::too_many_lines,
    reason = "Keep the original exact comparisons, nested tests and statement order"
)]
fn set_builtin_character(
    target: &mut Target<'_>,
    (character, strict): (f64, Option<f64>),
    input: &CharPropsInput,
) -> Result<(), LoadError> {
    target.blending(Blending::Additive);
    let is_player = target.player()?.isplayer;
    let is_marine = character == 1.0 || (character >= 40.0 && character <= 49.0);
    if is_marine || is_one_of(character, &[83.0, 84.0, 36.0, 37.0, 22.0]) {
        target.armored(1.0)?;
        target.voice("marine", 9260)?;
        if character == 37.0 {
            target.voice("hexagon", 9263)?;
        }
        target.redraw_psi(9265)?;
        if strict == Some(36.0) {
            target.nickname("Hermes")?;
        }
        if strict == Some(37.0) {
            target.nickname("Hexagon")?;
        }
        if !target.state.mp_mode {
            if is_marine {
                let [head_model, _] = &input.skin_model;
                target.player()?.models.head = head_model.clone();
                if head_model.to_number() >= FULL_SKIN_MODEL {
                    let models = &mut target.player()?.models;
                    models.body = head_model.clone();
                    models.leg1_upper = head_model.clone();
                    models.leg1_middle = head_model.clone();
                    models.leg1_lower = head_model.clone();
                    models.leg2_upper = head_model.clone();
                    models.leg2_middle = head_model.clone();
                    models.leg2_lower = head_model.clone();
                    models.arm1_upper = head_model.clone();
                    models.arm1_lower = head_model.clone();
                    models.arm2_upper = head_model.clone();
                    models.arm2_lower = head_model.clone();
                    target.mobility(SKIN_MOBILITY)?;
                    target.heavy_atoms(9306)?;
                    let player = target.player()?;
                    let (head_start, head_end) = (player.b_head_start, player.b_head_end);
                    target.radius(head_start, HEAVY_HEAD_RADIUS, 9312)?;
                    target.radius(head_end, HEAVY_HEAD_RADIUS, 9313)?;
                }
            }
        }
        target.blood(RED_BLOOD)?;
    } else if is_one_of(character, &[2.0, 70.0, 71.0, 79.0, 80.0, 69.0]) {
        target.armored(1.0)?;
        target.redraw_psi(9331)?;
        if character == 70.0 {
            target.nickname("Usurpation Destroyer")?;
            target.voice("usurpation_destroyer", 9338)?;
            target.blood(USURPATION_DESTROYER_BLOOD)?;
        } else if character == 71.0 {
            target.nickname("Usurpation Soldier Major")?;
            target.blood(SOLDIER_MAJOR_BLOOD)?;
        } else if character == 69.0 {
            target.nickname("Usurpation Ranger")?;
            target.blood(USURPATION_BLOOD)?;
        } else {
            target.nickname("Usurpation Soldier")?;
            target.blood(USURPATION_BLOOD)?;
        }
    } else if is_one_of(
        character,
        &[
            3.0, 61.0, 72.0, 75.0, 76.0, 35.0, 132.0, 135.0, 136.0, 138.0,
        ],
    ) {
        target.armored(1.0)?;
        target.redraw_psi(9383)?;
        target.voice("proxy", 9385)?;
        if character == 35.0 {
            target.nickname("Zephyr")?;
        } else if character == 132.0 {
            target.nickname("Crossfire Headhunter")?;
        } else if character == 135.0 || character == 136.0 {
            target.nickname("Silk")?;
            target.voice("silk", 9398)?;
        } else if character == 138.0 {
            target.nickname("Avre")?;
            target.voice("proxy_helmetless", 9404)?;
        } else {
            target.nickname(PROXY_NAME)?;
        }
        target.blood(RED_BLOOD)?;
        if !target.state.mp_mode && !target.state.force_custom_map && character == 3.0 {
            let [_, proxy_head] = &input.skin_model;
            target.player()?.models.head = proxy_head.clone();
        }
        if target.player()?.models.head.strict_number() == Some(HELMETLESS_HEAD) {
            target.voice("proxy_helmetless", 9420)?;
        }
        if !target.state.mp_mode {
            target.state.i3 = PROXY_SKIN;
            let skin = target.state.i3;
            target.events.push(MapEvent::SkinColors {
                character: target.index,
                skin,
            });
        }
    } else if character == 4.0 {
        target.armored(2.0)?;
        target.voice("android", 9447)?;
        target.redraw_psi(9451)?;
        target.nickname("Android T-01187")?;
        target.blood(NO_BLOOD)?;
    } else if character == 33.0 {
        target.armored(2.0)?;
        target.voice("android", 9465)?;
        target.redraw_psi(9469)?;
        target.nickname("Android ATM-105")?;
        target.blood(NO_BLOOD)?;
    } else if character == 5.0 {
        target.armored(2.0)?;
        target.voice("mute", 9483)?;
        target.redraw_psi(9487)?;
        if !is_player {
            target.nickname("Drone Controller")?;
        }
        target.blood(NO_BLOOD)?;
    } else if character == 6.0 {
        target.armored(1.0)?;
        target.redraw_psi(9503)?;
        if !is_player {
            target.nickname("Advanced Usurpation Soldier")?;
        }
        target.blood(ADVANCED_USURPATION_BLOOD)?;
    } else if character == 7.0 {
        target.armored(1.0)?;
        target.voice("cs", 9519)?;
        target.redraw_psi(9523)?;
        target.mobility(HEAVY_MOBILITY)?;
        if !is_player {
            target.nickname("Civil Security Heavy")?;
            target.heavy_atoms(9532)?;
        }
        target.blood(RED_BLOOD)?;
    } else if character == 131.0 {
        target.armored(1.0)?;
        target.voice("crossfire_sentinel", 9550)?;
        target.redraw_psi(9554)?;
        if !is_player {
            target.nickname("Crossfire Sentinel")?;
            target.heavy_atoms(9563)?;
        }
        target.blood(RED_BLOOD)?;
    } else if character == 133.0 {
        target.armored(1.0)?;
        target.voice("cs", 9581)?;
        target.redraw_psi(9585)?;
        if !is_player {
            target.nickname("Federation Soldier")?;
            target.heavy_atoms(9594)?;
        }
        target.blood(RED_BLOOD)?;
    } else if character == 11.0 {
        target.armored(1.0)?;
        target.voice("cs", 9612)?;
        target.redraw_psi(9616)?;
        target.mobility(NORMAL_MOBILITY)?;
        target.nickname("Civil Security Boss")?;
        target.heavy_atoms(9626)?;
        target.blood(RED_BLOOD)?;
    } else if character == 12.0 || character == 17.0 {
        target.armored(1.0)?;
        target.voice("ghost", 9643)?;
        target.redraw_psi(9647)?;
        if character == 12.0 {
            target.player()?.is_ghost = true;
        }
        target.mobility(GHOST_MOBILITY)?;
        target.nickname("Civil Security Ghost")?;
        target.blood(GHOST_BLOOD)?;
    } else if is_one_of(character, &[8.0, 77.0, 78.0]) {
        target.armored(1.0)?;
        target.voice("cs", 9670)?;
        target.redraw_psi(9674)?;
        if !is_player {
            target.nickname("Civil Security Lite")?;
        }
        target.blood(RED_BLOOD)?;
    } else if character == 137.0 {
        target.armored(1.0)?;
        target.voice("cs", 9688)?;
        target.redraw_psi(9692)?;
        if !is_player {
            target.nickname("Civil Security Riot")?;
        }
        target.blood(RED_BLOOD)?;
    } else if character == 134.0 {
        target.armored(1.0)?;
        target.voice("vulture", 9706)?;
        target.redraw_psi(9710)?;
        if !is_player {
            target.nickname("Vulture")?;
        }
        target.blood(RED_BLOOD)?;
    } else if is_one_of(character, &[32.0, 89.0, 90.0]) {
        target.armored(1.0)?;
        target.voice("cs", 9724)?;
        target.redraw_psi(9728)?;
        if !is_player {
            target.nickname("Civil Protector")?;
        }
        target.blood(RED_BLOOD)?;
    } else if is_one_of(character, &[9.0, 81.0, 82.0]) {
        target.armored(2.0)?;
        target.voice("android", 9742)?;
        target.redraw_psi(9746)?;
        if !is_player {
            target.nickname("Android SLC-56")?;
        }
        if character == 9.0 {
            target.mobility(FAST_ANDROID_MOBILITY)?;
        } else {
            target.mobility(NORMAL_MOBILITY)?;
        }
        target.blood(NO_BLOOD)?;
    } else if character == 130.0 {
        target.armored(2.0)?;
        target.voice("mine_droid", 9765)?;
        target.redraw_psi(9767)?;
        if !is_player {
            target.nickname("Mining Android")?;
        }
        target.mobility(NORMAL_MOBILITY)?;
        target.blood(NO_BLOOD)?;
    } else if character == 34.0 {
        target.armored(2.0)?;
        target.voice("hum_droid", 9783)?;
        target.redraw_psi(9787)?;
        if !is_player {
            target.nickname("Android DT-148")?;
        }
        target.mobility(NORMAL_MOBILITY)?;
        target.blood(NO_BLOOD)?;
    } else if is_one_of(character, &[13.0, 73.0, 74.0, 38.0, 39.0]) {
        target.armored(1.0)?;
        target.voice("noir_lime", 9805)?;
        target.redraw_psi(9811)?;
        target.nickname(NOIR_NAME)?;
        if character == 13.0 {
            target.mobility(NOIR_MOBILITY)?;
        } else {
            target.mobility(NORMAL_MOBILITY)?;
        }
        if character == 38.0 {
            target.blood(YELLOW_BLOOD)?;
        } else {
            target.blood(RED_BLOOD)?;
        }
    } else if is_one_of(character, &[23.0, 24.0, 25.0, 26.0]) {
        target.armored(1.0)?;
        target.voice("cs", 9845)?;
        target.redraw_psi(9847)?;
        target.nickname("Guard")?;
        target.mobility(NORMAL_MOBILITY)?;
        target.blood(RED_BLOOD)?;
    } else if character == 18.0 || character == 21.0 {
        target.armored(1.0)?;
        if character == 18.0 {
            target.voice("star_defender", 9863)?;
        } else {
            target.voice("marine", 9865)?;
        }
        target.redraw_psi(9867)?;
        target.nickname("Star Defender")?;
        target.mobility(NORMAL_MOBILITY)?;
        target.blood(RED_BLOOD)?;
    } else if is_one_of(character, &[14.0, 15.0, 29.0, 85.0, 86.0]) {
        target.armored(1.0)?;
        target.redraw_psi(9884)?;
        if character == 15.0 {
            target.voice("falkok_phoenix", 9890)?;
            target.nickname("Phoenix Falkok")?;
        } else if character == 29.0 {
            target.voice("falkok_phoenix", 9896)?;
            target.nickname("Falkok Boss")?;
        } else {
            target.voice("falkok", 9901)?;
            target.nickname("Falkok")?;
        }
        target.mobility(FALKOK_MOBILITY)?;
        if character == 85.0 || character == 86.0 {
            target.mobility(NORMAL_MOBILITY)?;
        }
        target.blood(FALKOK_BLOOD)?;
    } else if character == 31.0 {
        target.armored(1.0)?;
        target.voice("reakhohsha", 9920)?;
        target.redraw_psi(9922)?;
        if !is_player {
            target.nickname("Reakhohsha Operative")?;
        }
        target.mobility(REAKHOHSHA_MOBILITY)?;
        target.blood(REAKHOHSHA_BLOOD)?;
    } else if is_one_of(character, &[16.0, 27.0, 28.0]) {
        target.armored(1.0)?;
        target.voice("grub", 9943)?;
        target.redraw_psi(9947)?;
        if !is_player {
            if character == 27.0 {
                target.nickname("Armored Grub")?;
            } else if character == 28.0 {
                target.nickname("Elite Grub")?;
            } else {
                target.nickname("Grub")?;
            }
        }
        target.mobility(GRUB_MOBILITY)?;
        target.blood(GRUB_BLOOD)?;
    } else if is_one_of(character, &[19.0, 87.0, 88.0]) {
        target.armored(1.0)?;
        target.voice("cs", 9971)?;
        target.redraw_psi(9975)?;
        if !is_player {
            target.nickname("Raven")?;
        }
        target.blood(RED_BLOOD)?;
    } else if character >= 139.0 && character <= 150.0 {
        let armored = if character >= 149.0 {
            1.0
        } else {
            0.0
        };
        target.armored(armored)?;
        if character >= 149.0 {
            target.voice("noir_lime", 9990)?;
        } else if strict.is_some_and(|number| is_one_of(number, &[142.0, 143.0, 144.0, 148.0])) {
            target.voice("proxy_helmetless", 9993)?;
        } else {
            target.voice("civilian_male", 9995)?;
        }
        target.redraw_psi(9999)?;
        if !is_player {
            if strict == Some(147.0) || strict == Some(148.0) {
                target.nickname("Worker")?;
            } else if strict == Some(149.0) || strict == Some(150.0) {
                target.nickname("S.W.A.T.")?;
            } else {
                target.nickname("Civilian")?;
            }
        }
        target.blood(RED_BLOOD)?;
    } else {
        target.armored(0.0)?;
        target.voice("usurpation", 10020)?;
        target.blood(RED_BLOOD)?;
    }
    Ok(())
}
