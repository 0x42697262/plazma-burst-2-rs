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
use crate::site::Site;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use pb2_js_number::to_int32;

/// The first statement that reads the character, `mc[nick]`; a missing
/// character fails here.
const CHARACTER_LINE: Site = Site::Character;

/// The name a custom character shows while its skin loads.
const LOADING_NAME: &str = "Loading...";

/// The requesting user of a custom skin before a login is found:
/// `"!Error[2]:"` and the `typeof` of `login_name`.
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
    /// Elements 0 and 1 of the global `skin_model`: the head model the
    /// player chose for the marine and for the proxy; an element never
    /// set is `undefined`, which the part models then hold and which
    /// compares with no number.
    pub skin_model: [CharacterValue; 2],
}

/// The blood color factors `blood_red`, `blood_green` and `blood_blue`
/// of red blood.
const RED_BLOOD: [f64; 3] = [1.0, 0.0, 0.0];

/// Blood of the Usurpation Destroyer.
const USURPATION_DESTROYER_BLOOD: [f64; 3] = [1.0, 2.0, 0.0];

/// Blood of the Usurpation Soldier Major.
const SOLDIER_MAJOR_BLOOD: [f64; 3] = [0.2, 0.9, 1.0];

/// Blood of the Usurpation Ranger and Soldier.
const USURPATION_BLOOD: [f64; 3] = [0.3, 1.3, 2.0];

/// No blood, of the androids.
const NO_BLOOD: [f64; 3] = [0.0, 0.0, 0.0];

/// Blood of the Advanced Usurpation Soldier.
const ADVANCED_USURPATION_BLOOD: [f64; 3] = [0.1, 0.8, 1.0];

/// Blood of the Civil Security Ghost.
const GHOST_BLOOD: [f64; 3] = [1.0, 0.8, 0.8];

/// Blood of character 38.
const YELLOW_BLOOD: [f64; 3] = [2.0, 2.0, 0.0];

/// Blood of the Falkoks.
const FALKOK_BLOOD: [f64; 3] = [0.31, 0.62, 1.88];

/// Blood of the Reakhohsha Operative.
const REAKHOHSHA_BLOOD: [f64; 3] = [222.0 / 127.0, 129.0 / 127.0, 223.0 / 127.0];

/// Blood of the Grubs.
const GRUB_BLOOD: [f64; 3] = [1.8, 1.5, 0.4];

/// Mobility of the marine with a chosen skin model of 49 or more.
const SKIN_MOBILITY: f64 = 0.75;

/// Mobility of the Civil Security Heavy.
const HEAVY_MOBILITY: f64 = 0.5;

/// The usual mobility.
const NORMAL_MOBILITY: f64 = 1.0;

/// Mobility of the Civil Security Ghost.
const GHOST_MOBILITY: f64 = 1.25;

/// Mobility of character 9, an Android SLC-56.
const FAST_ANDROID_MOBILITY: f64 = 2.0;

/// Mobility of character 13, Noir Lime.
const NOIR_MOBILITY: f64 = 0.85;

/// Mobility of the Falkoks.
const FALKOK_MOBILITY: f64 = 0.6;

/// Mobility of the Reakhohsha Operative.
const REAKHOHSHA_MOBILITY: f64 = 0.9;

/// Mobility of the Grubs.
const GRUB_MOBILITY: f64 = 0.6;

/// Radius of a heavy character's body atom.
const HEAVY_BODY_RADIUS: f64 = 8.0 * 2.0;

/// Radius of a heavy character's toe atom.
const HEAVY_TOE_RADIUS: f64 = 7.0 * 2.0;

/// Radius of a heavy character's arm atoms.
const HEAVY_ARM_RADIUS: f64 = 3.0 * 1.5;

/// Radius of a heavy character's head atoms.
const HEAVY_HEAD_RADIUS: f64 = 8.0 * 1.5;

/// The skin the proxy's colors are set to, written to the global `i3`.
const PROXY_SKIN: f64 = 1.0;

/// The head model whose proxy speaks without a helmet.
const HELMETLESS_HEAD: f64 = 61.0;

/// The first chosen skin model that also sets the body, legs and arms
/// and makes the marine heavier.
const FULL_SKIN_MODEL: f64 = 49.0;

/// `multiplayer.team_mode`, the game mode in which a multiplayer
/// character keeps the mobility and ghost state of its character
/// number.
const TEAM_MODE: f64 = 2.0;

/// The global `proxy_name`, never assigned after its
/// declaration.
const PROXY_NAME: &str = "Proxy";

/// The global `noir_name`, never assigned after its
/// declaration.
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
    fn voice(&mut self, name: &'static str, line: Site) -> Result<(), LoadError> {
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
    fn redraw_psi(&mut self, line: Site) -> Result<(), LoadError> {
        let idd = self.player()?.idd;
        let mut buffer = Events::default();
        crate::weapon::redraw_psi(self.state, self.world, &mut buffer, idd)
            .ok_or(LoadError::Unrepresentable(line))?;
        self.events
            .extend(buffer.0.into_iter().map(MapEvent::Simulation));
        Ok(())
    }

    /// `arad[atom] = radius`.
    fn radius(&mut self, atom: impl ElementKey, radius: f64, line: Site) -> Result<(), LoadError> {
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
    /// `arad[mc.b_arm2]`, each written at its place of `sites`.
    fn heavy_atoms(&mut self, sites: (Site, Site, Site, Site)) -> Result<(), LoadError> {
        let player = self.player()?;
        let (body, toe, arm1, arm2) = (player.b_body, player.b_toe, player.b_arm1, player.b_arm2);
        self.radius(body, HEAVY_BODY_RADIUS, sites.0)?;
        self.radius(toe, HEAVY_TOE_RADIUS, sites.1)?;
        self.radius(arm1, HEAVY_ARM_RADIUS, sites.2)?;
        self.radius(arm2, HEAVY_ARM_RADIUS, sites.3)
    }

    /// `mc.set_blending(blending)`: the blending of the clips on both
    /// lower arms, display only.
    fn blending(&mut self, blending: Blending) {
        self.events.push(MapEvent::ArmBlending {
            character: self.index,
            blending,
        });
    }
}

/// `typeof mc.char === "string" && mc.char.charAt(0) === "c"`.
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
/// character. `custom_check` is the parameter `custom_check`, read only
/// by the custom character branch ([`custom_character`]), which chooses
/// with it the login whose image it loads.
///
/// # Errors
/// [`LoadError::Unrepresentable`] where the character, its record or an
/// atom it sizes is missing, or `redraw_psi` reads a missing character;
/// [`LoadError::Thrown`] where a custom skin is past the image limit.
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
    target.voice("usurpation", Site::UpdateCharProps)?;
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

/// The callback a custom character queued on its skin's image, which
/// the image's load handler runs with the skin properties
/// `img.read_skin_properties()` read
/// ([`crate::map_load::first_pass::skin_properties::skin_properties`]):
/// if the character still shows skin `c` and `id`, its armor, its name
/// while it is `Loading...`, its voice where the skin names one in
/// `voices`, its blood color when `blood_color` is text (otherwise the
/// `try` fails silently), and the blending of its swords.
///
/// # Errors
/// [`LoadError::Unrepresentable`] where the character or its record is
/// missing.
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
        .ok_or(LoadError::Unrepresentable(Site::CustomCharacterLoaded1))?;
    let record = level
        .characters
        .get_mut(index)
        .ok_or(LoadError::Unrepresentable(Site::CustomCharacterLoaded1))?;
    let expected = CharacterValue::Text(format!("c{}", number_to_string(id)));
    if expected != character_value(player) {
        return Ok(());
    }
    player.armored = parse_int(&skin.get("armored").to_text());
    if record.nickname == LOADING_NAME {
        record.nickname = skin.get("name").to_text();
    }
    if let Some(entry) = voice(&skin.get("voice").to_text()) {
        assign_voice(player, record, entry.name)
            .ok_or(LoadError::Unrepresentable(Site::CustomCharacterLoaded2))?;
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
        target.voice("marine", Site::SetBuiltinCharacter1)?;
        if character == 37.0 {
            target.voice("hexagon", Site::SetBuiltinCharacter2)?;
        }
        target.redraw_psi(Site::SetBuiltinCharacter3)?;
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
                    target.heavy_atoms((
                        Site::SetBuiltinCharacter4,
                        Site::SetBuiltinCharacter5,
                        Site::SetBuiltinCharacter6,
                        Site::SetBuiltinCharacter7,
                    ))?;
                    let player = target.player()?;
                    let (head_start, head_end) = (player.b_head_start, player.b_head_end);
                    target.radius(head_start, HEAVY_HEAD_RADIUS, Site::SetBuiltinCharacter8)?;
                    target.radius(head_end, HEAVY_HEAD_RADIUS, Site::SetBuiltinCharacter9)?;
                }
            }
        }
        target.blood(RED_BLOOD)?;
    } else if is_one_of(character, &[2.0, 70.0, 71.0, 79.0, 80.0, 69.0]) {
        target.armored(1.0)?;
        target.redraw_psi(Site::SetBuiltinCharacter10)?;
        if character == 70.0 {
            target.nickname("Usurpation Destroyer")?;
            target.voice("usurpation_destroyer", Site::SetBuiltinCharacter11)?;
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
        target.redraw_psi(Site::SetBuiltinCharacter12)?;
        target.voice("proxy", Site::SetBuiltinCharacter13)?;
        if character == 35.0 {
            target.nickname("Zephyr")?;
        } else if character == 132.0 {
            target.nickname("Crossfire Headhunter")?;
        } else if character == 135.0 || character == 136.0 {
            target.nickname("Silk")?;
            target.voice("silk", Site::SetBuiltinCharacter14)?;
        } else if character == 138.0 {
            target.nickname("Avre")?;
            target.voice("proxy_helmetless", Site::SetBuiltinCharacter15)?;
        } else {
            target.nickname(PROXY_NAME)?;
        }
        target.blood(RED_BLOOD)?;
        if !target.state.mp_mode && !target.state.force_custom_map && character == 3.0 {
            let [_, proxy_head] = &input.skin_model;
            target.player()?.models.head = proxy_head.clone();
        }
        if target.player()?.models.head.strict_number() == Some(HELMETLESS_HEAD) {
            target.voice("proxy_helmetless", Site::SetBuiltinCharacter16)?;
        }
        if !target.state.mp_mode {
            target.state.i3 = PROXY_SKIN;
            let skin = target.state.i3;
            let colors = crate::contact::SkinPartColors::of_skin(&target.state.main_timeline, skin);
            target.events.push(MapEvent::SkinColors {
                character: target.index,
                skin,
                colors,
            });
        }
    } else if character == 4.0 {
        target.armored(2.0)?;
        target.voice("android", Site::SetBuiltinCharacter17)?;
        target.redraw_psi(Site::SetBuiltinCharacter18)?;
        target.nickname("Android T-01187")?;
        target.blood(NO_BLOOD)?;
    } else if character == 33.0 {
        target.armored(2.0)?;
        target.voice("android", Site::SetBuiltinCharacter19)?;
        target.redraw_psi(Site::SetBuiltinCharacter20)?;
        target.nickname("Android ATM-105")?;
        target.blood(NO_BLOOD)?;
    } else if character == 5.0 {
        target.armored(2.0)?;
        target.voice("mute", Site::SetBuiltinCharacter21)?;
        target.redraw_psi(Site::SetBuiltinCharacter22)?;
        if !is_player {
            target.nickname("Drone Controller")?;
        }
        target.blood(NO_BLOOD)?;
    } else if character == 6.0 {
        target.armored(1.0)?;
        target.redraw_psi(Site::SetBuiltinCharacter23)?;
        if !is_player {
            target.nickname("Advanced Usurpation Soldier")?;
        }
        target.blood(ADVANCED_USURPATION_BLOOD)?;
    } else if character == 7.0 {
        target.armored(1.0)?;
        target.voice("cs", Site::SetBuiltinCharacter24)?;
        target.redraw_psi(Site::SetBuiltinCharacter25)?;
        target.mobility(HEAVY_MOBILITY)?;
        if !is_player {
            target.nickname("Civil Security Heavy")?;
            target.heavy_atoms((
                Site::SetBuiltinCharacter26,
                Site::SetBuiltinCharacter27,
                Site::SetBuiltinCharacter28,
                Site::SetBuiltinCharacter29,
            ))?;
        }
        target.blood(RED_BLOOD)?;
    } else if character == 131.0 {
        target.armored(1.0)?;
        target.voice("crossfire_sentinel", Site::SetBuiltinCharacter30)?;
        target.redraw_psi(Site::SetBuiltinCharacter31)?;
        if !is_player {
            target.nickname("Crossfire Sentinel")?;
            target.heavy_atoms((
                Site::SetBuiltinCharacter32,
                Site::SetBuiltinCharacter33,
                Site::SetBuiltinCharacter34,
                Site::SetBuiltinCharacter35,
            ))?;
        }
        target.blood(RED_BLOOD)?;
    } else if character == 133.0 {
        target.armored(1.0)?;
        target.voice("cs", Site::SetBuiltinCharacter36)?;
        target.redraw_psi(Site::SetBuiltinCharacter37)?;
        if !is_player {
            target.nickname("Federation Soldier")?;
            target.heavy_atoms((
                Site::SetBuiltinCharacter38,
                Site::SetBuiltinCharacter39,
                Site::SetBuiltinCharacter40,
                Site::SetBuiltinCharacter41,
            ))?;
        }
        target.blood(RED_BLOOD)?;
    } else if character == 11.0 {
        target.armored(1.0)?;
        target.voice("cs", Site::SetBuiltinCharacter42)?;
        target.redraw_psi(Site::SetBuiltinCharacter43)?;
        target.mobility(NORMAL_MOBILITY)?;
        target.nickname("Civil Security Boss")?;
        target.heavy_atoms((
            Site::SetBuiltinCharacter44,
            Site::SetBuiltinCharacter45,
            Site::SetBuiltinCharacter46,
            Site::SetBuiltinCharacter47,
        ))?;
        target.blood(RED_BLOOD)?;
    } else if character == 12.0 || character == 17.0 {
        target.armored(1.0)?;
        target.voice("ghost", Site::SetBuiltinCharacter48)?;
        target.redraw_psi(Site::SetBuiltinCharacter49)?;
        if character == 12.0 {
            target.player()?.is_ghost = true;
        }
        target.mobility(GHOST_MOBILITY)?;
        target.nickname("Civil Security Ghost")?;
        target.blood(GHOST_BLOOD)?;
    } else if is_one_of(character, &[8.0, 77.0, 78.0]) {
        target.armored(1.0)?;
        target.voice("cs", Site::SetBuiltinCharacter50)?;
        target.redraw_psi(Site::SetBuiltinCharacter51)?;
        if !is_player {
            target.nickname("Civil Security Lite")?;
        }
        target.blood(RED_BLOOD)?;
    } else if character == 137.0 {
        target.armored(1.0)?;
        target.voice("cs", Site::SetBuiltinCharacter52)?;
        target.redraw_psi(Site::SetBuiltinCharacter53)?;
        if !is_player {
            target.nickname("Civil Security Riot")?;
        }
        target.blood(RED_BLOOD)?;
    } else if character == 134.0 {
        target.armored(1.0)?;
        target.voice("vulture", Site::SetBuiltinCharacter54)?;
        target.redraw_psi(Site::SetBuiltinCharacter55)?;
        if !is_player {
            target.nickname("Vulture")?;
        }
        target.blood(RED_BLOOD)?;
    } else if is_one_of(character, &[32.0, 89.0, 90.0]) {
        target.armored(1.0)?;
        target.voice("cs", Site::SetBuiltinCharacter56)?;
        target.redraw_psi(Site::SetBuiltinCharacter57)?;
        if !is_player {
            target.nickname("Civil Protector")?;
        }
        target.blood(RED_BLOOD)?;
    } else if is_one_of(character, &[9.0, 81.0, 82.0]) {
        target.armored(2.0)?;
        target.voice("android", Site::SetBuiltinCharacter58)?;
        target.redraw_psi(Site::SetBuiltinCharacter59)?;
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
        target.voice("mine_droid", Site::SetBuiltinCharacter60)?;
        target.redraw_psi(Site::SetBuiltinCharacter61)?;
        if !is_player {
            target.nickname("Mining Android")?;
        }
        target.mobility(NORMAL_MOBILITY)?;
        target.blood(NO_BLOOD)?;
    } else if character == 34.0 {
        target.armored(2.0)?;
        target.voice("hum_droid", Site::SetBuiltinCharacter62)?;
        target.redraw_psi(Site::SetBuiltinCharacter63)?;
        if !is_player {
            target.nickname("Android DT-148")?;
        }
        target.mobility(NORMAL_MOBILITY)?;
        target.blood(NO_BLOOD)?;
    } else if is_one_of(character, &[13.0, 73.0, 74.0, 38.0, 39.0]) {
        target.armored(1.0)?;
        target.voice("noir_lime", Site::SetBuiltinCharacter64)?;
        target.redraw_psi(Site::SetBuiltinCharacter65)?;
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
        target.voice("cs", Site::SetBuiltinCharacter66)?;
        target.redraw_psi(Site::SetBuiltinCharacter67)?;
        target.nickname("Guard")?;
        target.mobility(NORMAL_MOBILITY)?;
        target.blood(RED_BLOOD)?;
    } else if character == 18.0 || character == 21.0 {
        target.armored(1.0)?;
        if character == 18.0 {
            target.voice("star_defender", Site::SetBuiltinCharacter68)?;
        } else {
            target.voice("marine", Site::SetBuiltinCharacter69)?;
        }
        target.redraw_psi(Site::SetBuiltinCharacter70)?;
        target.nickname("Star Defender")?;
        target.mobility(NORMAL_MOBILITY)?;
        target.blood(RED_BLOOD)?;
    } else if is_one_of(character, &[14.0, 15.0, 29.0, 85.0, 86.0]) {
        target.armored(1.0)?;
        target.redraw_psi(Site::SetBuiltinCharacter71)?;
        if character == 15.0 {
            target.voice("falkok_phoenix", Site::SetBuiltinCharacter72)?;
            target.nickname("Phoenix Falkok")?;
        } else if character == 29.0 {
            target.voice("falkok_phoenix", Site::SetBuiltinCharacter73)?;
            target.nickname("Falkok Boss")?;
        } else {
            target.voice("falkok", Site::SetBuiltinCharacter74)?;
            target.nickname("Falkok")?;
        }
        target.mobility(FALKOK_MOBILITY)?;
        if character == 85.0 || character == 86.0 {
            target.mobility(NORMAL_MOBILITY)?;
        }
        target.blood(FALKOK_BLOOD)?;
    } else if character == 31.0 {
        target.armored(1.0)?;
        target.voice("reakhohsha", Site::SetBuiltinCharacter75)?;
        target.redraw_psi(Site::SetBuiltinCharacter76)?;
        if !is_player {
            target.nickname("Reakhohsha Operative")?;
        }
        target.mobility(REAKHOHSHA_MOBILITY)?;
        target.blood(REAKHOHSHA_BLOOD)?;
    } else if is_one_of(character, &[16.0, 27.0, 28.0]) {
        target.armored(1.0)?;
        target.voice("grub", Site::SetBuiltinCharacter77)?;
        target.redraw_psi(Site::SetBuiltinCharacter78)?;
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
        target.voice("cs", Site::SetBuiltinCharacter79)?;
        target.redraw_psi(Site::SetBuiltinCharacter80)?;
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
            target.voice("noir_lime", Site::SetBuiltinCharacter81)?;
        } else if strict.is_some_and(|number| is_one_of(number, &[142.0, 143.0, 144.0, 148.0])) {
            target.voice("proxy_helmetless", Site::SetBuiltinCharacter82)?;
        } else {
            target.voice("civilian_male", Site::SetBuiltinCharacter83)?;
        }
        target.redraw_psi(Site::SetBuiltinCharacter84)?;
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
        target.voice("usurpation", Site::SetBuiltinCharacter85)?;
        target.blood(RED_BLOOD)?;
    }
    Ok(())
}
