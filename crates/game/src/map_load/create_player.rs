//! `create_player`, the character constructor: the character's start
//! values, its ten atoms and twenty-two constraints.
#![expect(
    clippy::collapsible_if,
    clippy::manual_midpoint,
    reason = "Keep the original's nested tests and its arithmetic as written"
)]
use crate::atom::{World, slot};
use crate::constraint::{Link, connect};
use crate::contact::{Events, Hit, Player, State, js_max};
use crate::last_shot_by_gun::LastShotByGun;
use crate::map_load::character::{CharacterRecord, CharacterValue, PartModels};
use crate::map_load::events::MapEvent;
use crate::map_load::level::{Level, MapText};
use crate::map_load::voices::assign_voice;
use crate::map_load::{LoadError, LoadInput};
use crate::projectile::{PointShape, create_point, put};
use crate::script_value::ScriptValue;
use crate::site::Site;
use crate::weapon::redraw_psi;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use pb2_js_number::parse_int_of_number;

/// `lastshotbygun` of a character nothing has hurt, the global `no_gun`.
const NOTHING: f64 = -16.0;

/// The voice every character starts with, `voices.usurpation`.
const START_VOICE: &str = "usurpation";

/// The name of a character in multiplayer, `multiplayer_name`.
const MULTIPLAYER_NAME: &str = "Marine";

/// The start values of the character the caller made (`character` and
/// what it wrote that [`Player`] does not hold, `record`), placed at
/// `mens[playerstotal]`, with `hea` and `hmax` the texts `health` and
/// `most_health`; then its atoms and constraints, and the count.
///
/// The closures the original stores on the character (`skin_snapshot`'s
/// accessor and its parts `part_models` and `set_part_models`; the
/// accessors `slot0` to `slot9`; `set_blending`; `redraw_character`;
/// `release_holds`; `stop_voice`; `report_health`) run when called;
/// making them changes only the closure variables `voice_stop_time` and
/// `report_timer`, kept in [`CharacterRecord`]. The local objects of
/// `redraw_character` are its own.
///
/// # Quirk
/// `if(1)` always stores the health as a number; the accessor in its
/// `else` and the one in `if(false)` are dead candidates.
/// `aactive[playerstotal]` writes the atom array at the character's index,
/// as Flash does.
///
/// # Errors
/// [`LoadError::Unrepresentable`] where an atom, a constraint or a slot
/// cannot be made.
#[expect(
    clippy::too_many_lines,
    reason = "One statement per line of the original constructor"
)]
pub(crate) fn create_player(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    (character, record, health, most_health): (Player, CharacterRecord, &MapText, &MapText),
    input: &LoadInput,
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    let health = health.parse_float();
    let most_health = most_health.parse_float();
    let index = state.playerstotal;
    let at = slot(index).ok_or(LoadError::Unrepresentable(Site::CreatePlayer1))?;
    put(&mut world.mens, at, Player::default(), character)
        .ok_or(LoadError::Unrepresentable(Site::CreatePlayer1))?;
    put(
        &mut level.characters,
        at,
        CharacterRecord::default(),
        record,
    )
    .ok_or(LoadError::Unrepresentable(Site::CreatePlayer1))?;
    let side_draw = state
        .random()
        .ok_or(LoadError::Unrepresentable(Site::CreatePlayer2))?;
    let (player, record) = character_at(world, level, at)?;
    player.idd = parse_int_of_number(index);
    player.respawns = 0.0;
    record.kills = 0.0;
    record.deaths = 0.0;
    record.info = ScriptValue::Undefined;
    record.skin_animating = false;
    record.skin_animation_time = 0.0;
    player.no_psi = false;
    player.sword_life = -1.0;
    player.fire_pending = false;
    record.exp_potential = 0.666;
    player.side = f64::NAN;
    if side_draw > 0.5 {
        player.side = 1.0;
    } else {
        player.side = -1.0;
    }
    player.hea = health;
    player.hmax = most_health;
    for gun in &mut player.weapon_slots {
        *gun = None;
    }
    player.real_hea = player.hea;
    player.last_shoot_chance = false;
    player.list_only = false;
    record.sync_owner = -1.0;
    player.boost = 0.0;
    player.defih = 0.0;
    player.voice_quiet_until = 0.0;
    player.antigravity = 0.0;
    player.antigravity_radius = 200.0;
    player.can_be_hit = true;
    player.can_drop_guns = true;
    player.is_ghost = false;
    assign_voice(player, record, START_VOICE)
        .ok_or(LoadError::Unrepresentable(Site::CreatePlayer3))?;
    player.jump_scale = 1.0;
    player.scale = crate::level_variables::VariableValue::Number(1.0);
    player.sword_spam_strength = 1.0;
    if !state.force_custom_map {
        if !state.mp_mode {
            if state.pro_bots {
                if !player.isplayer {
                    halve_toward_300(player);
                }
            }
        }
    }
    record.palette = vec![String::from("-"); 4];
    player.mp_controlled = false;
    record.mp_packets = -3.0;
    record.mp_aliveping = 0.0;
    player.mp_x = 0.0;
    player.mp_y = 0.0;
    player.mp_tox = 0.0;
    player.mp_toy = 0.0;
    if state.mp_favor_the_shooter && state.mp_mode {
        player.mp_shot_correct = None;
    } else {
        player.mp_offset_x = 0.0;
        player.mp_offset_y = 0.0;
    }
    player.mp_must_shoot_once = ScriptValue::Undefined;
    player.last_contact = 0.0;
    player.enemy_vis_tim = 0.0;
    player.lastshot = Hit::Name(String::new());
    player.lastshotby = parse_int_of_number(player.idd);
    player.whenlastshot = 0.0;
    player.lastshotbygun = LastShotByGun::Number(NOTHING);
    player.botaction = 0.0;
    player.io = true;
    player.deadtim = 0.0;
    if !state.mp_mode {
        if player.isplayer {
            player.hea = 800.0 / most_health * health;
            player.hmax = 800.0;
            put(
                &mut world.atoms.aactive,
                at,
                ScriptValue::Undefined,
                ScriptValue::Boolean(true),
            )
            .ok_or(LoadError::Unrepresentable(Site::CreatePlayer4))?;
        }
    }
    let (player, record) = character_at(world, level, at)?;
    record.login_name = String::new();
    record.auth_id = -1.0;
    let name = if state.mp_mode {
        MULTIPLAYER_NAME
    } else {
        input.nickname.as_str()
    };
    record.nickname = String::from(name);
    player.step_sound_phase = 0.0;
    player.pressure = 0.0;
    player.wep_pause = 0.0;
    player.idle_phase = 0.0;
    player.moving_speed = 0.0;
    player.stand = false;
    player.sit = 0.0;
    player.tox = 0.0;
    player.toy = 0.0;
    player.armored = 0.0;
    if input.nan_tracking {
        events.push(MapEvent::CharacterNanTracking(index));
    }
    let (player, _) = character_at(world, level, at)?;
    player.melee_ani = 0.0;
    player.melee_tim = 0.0;
    player.tarx = 0.0;
    player.tary = 0.0;
    player.regentim = 0.0;
    player.hunt = -1.0;
    player.mobility = 1.0;
    player.team = 0.0;
    let rand = state
        .random()
        .ok_or(LoadError::Unrepresentable(Site::CreatePlayer5))?;
    let rand2 = state
        .random()
        .ok_or(LoadError::Unrepresentable(Site::CreatePlayer6))?;
    let rand3 = state
        .random()
        .ok_or(LoadError::Unrepresentable(Site::CreatePlayer7))?;
    let (player, record) = character_at(world, level, at)?;
    player.rand = rand;
    player.rand2 = rand2;
    player.rand3 = rand3;
    player.randtim = 0.0;
    player.act_fire = false;
    player.act_movex = 0.0;
    player.act_movey = 0.0;
    player.key_fall = false;
    record.ltox = 0.0;
    record.ltoy = 0.0;
    player.ang = 0.0;
    player.incar = -1.0;
    player.holding_vehicle = -1.0;
    player.stability = 1.0;
    player.curwea = -1.0;
    player.waiting = 0.0;
    player.inwater = false;
    player.dead = false;
    player.blood_red = 1.0;
    player.blood_green = 0.0;
    player.blood_blue = 0.0;
    player.ping = 0.0;
    player.hp_head = js_max(player.hea * 0.4, 30.0);
    player.hp_body = js_max(player.hea * 0.6, 30.0);
    player.hp_legs = js_max(player.hea * 0.5, 30.0);
    player.hp_arms = js_max(player.hea * 0.4, 30.0);
    player.brk_head = false;
    player.brk_body = false;
    player.brk_legs = false;
    player.brk_arms = false;
    player.dying = false;
    player.notspawned = true;
    player.notseen = true;
    make_body(state, world, level, at)?;
    events.push(MapEvent::CharacterFrame(index));
    let (player, record) = character_at(world, level, at)?;
    player.models = PartModels::all(&CharacterValue::number(1.0));
    player.armored = 1.0;
    player.models = PartModels::all(&CharacterValue::number(1.0));
    record.position_sent_at = 0.0;
    record.health_report_pending = false;
    if player.hea <= 0.0 {
        player.dead = true;
    }
    player.effects = Vec::new();
    events.push(MapEvent::CharacterLabelHidden(index));
    let mut called = Events(Vec::new());
    redraw_psi(state, world, &mut called, index)
        .ok_or(LoadError::Unrepresentable(Site::CreatePlayer8))?;
    events.extend(called.0.into_iter().map(MapEvent::Simulation));
    state.playerstotal += 1.0;
    Ok(())
}

/// `mens[at]` and its record.
fn character_at<'world>(
    world: &'world mut World,
    level: &'world mut Level,
    at: usize,
) -> Result<(&'world mut Player, &'world mut CharacterRecord), LoadError> {
    let player = world
        .mens
        .get_mut(at)
        .ok_or(LoadError::Unrepresentable(Site::CreatePlayer1))?;
    let record = level
        .characters
        .get_mut(at)
        .ok_or(LoadError::Unrepresentable(Site::CreatePlayer1))?;
    Ok((player, record))
}

/// A bot's health and most health moved halfway to 300 in single player
/// with `PRO_BOTS`.
fn halve_toward_300(player: &mut Player) {
    if player.hmax > 0.0 {
        if player.hmax < 300.0 {
            if player.hea > 0.0 {
                player.hea = (player.hea + 300.0) / 2.0;
            }
            player.hmax = (player.hmax + 300.0) / 2.0;
        }
    }
}

/// The ten atoms and twenty-two constraints of the body, in the order the
/// original makes them; each atom's owner is `owner_base_players` plus
/// the character's index.
fn make_body(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    at: usize,
) -> Result<(), LoadError> {
    let owner = state.owner_base_players + state.playerstotal;
    let (player, _) = character_at(world, level, at)?;
    let horizontal = player.position_horizontal;
    let vertical = player.position_vertical;
    let point = |state: &mut State,
                 world: &mut World,
                 place: (f64, f64),
                 (radius, material): (f64, f64),
                 line: Site| {
        create_point(
            state,
            world,
            place.0,
            place.1,
            PointShape {
                speed_horizontal: 0.0,
                speed_vertical: 0.0,
                radius,
                round: false,
                material,
                owner,
            },
        )
        .ok_or(LoadError::Unrepresentable(line))
    };
    let b_toe = point(
        state,
        world,
        (horizontal, vertical - 31.0 - 3.0),
        (7.0, 1.0),
        Site::MakeBody1,
    )?;
    character_at(world, level, at)?.0.b_toe = Some(b_toe);
    let b_leg1 = point(
        state,
        world,
        (horizontal - 5.0, vertical - 3.0),
        (6.0, 0.0),
        Site::MakeBody2,
    )?;
    character_at(world, level, at)?.0.b_leg1 = Some(b_leg1);
    let b_leg2 = point(
        state,
        world,
        (horizontal + 5.0, vertical - 3.0),
        (6.0, 0.0),
        Site::MakeBody3,
    )?;
    character_at(world, level, at)?.0.b_leg2 = Some(b_leg2);
    let arm_height = vertical - 31.0 - 3.0 - 23.0 + 30.0;
    let b_arm1 = point(
        state,
        world,
        (horizontal - 5.0, arm_height),
        (3.0, -1.0),
        Site::MakeBody4,
    )?;
    character_at(world, level, at)?.0.b_arm1 = Some(b_arm1);
    let b_arm2 = point(
        state,
        world,
        (horizontal + 5.0, arm_height),
        (3.0, -1.0),
        Site::MakeBody5,
    )?;
    character_at(world, level, at)?.0.b_arm2 = Some(b_arm2);
    let b_body = point(
        state,
        world,
        (horizontal, vertical - 31.0 - 3.0 - 23.0),
        (8.0, 1.0),
        Site::MakeBody6,
    )?;
    let player = character_at(world, level, at)?.0;
    player.b_body = Some(b_body);
    player.b_brk1 = player.b_body;
    player.b_brk2 = player.b_toe;
    let b_head_start = point(
        state,
        world,
        (horizontal, vertical - 31.0 - 3.0 - 25.0 - 4.0),
        (8.0, -1.0),
        Site::MakeBody7,
    )?;
    character_at(world, level, at)?.0.b_head_start = Some(b_head_start);
    let b_head_end = point(
        state,
        world,
        (horizontal, vertical - 31.0 - 3.0 - 25.0 - 4.0 - 9.0),
        (8.0, 1.0),
        Site::MakeBody8,
    )?;
    character_at(world, level, at)?.0.b_head_end = Some(b_head_end);
    let link = |state: &mut State,
                world: &mut World,
                (first, second): (f64, f64),
                (kind, length, stiffness): (f64, f64, f64),
                line: Site| {
        connect(
            state,
            world,
            first,
            second,
            Link {
                kind,
                length,
                stiffness,
            },
        )
        .ok_or(LoadError::Unrepresentable(line))
    };
    let spine = state.normal_spine_length;
    let shoulder = state.normal_shoulder_length;
    let ch_leg1_max = link(
        state,
        world,
        (b_toe, b_leg1),
        (2.0, 31.0, -1.0),
        Site::MakeBody9,
    )?;
    character_at(world, level, at)?.0.ch_leg1_max = ch_leg1_max;
    let ch_leg2_max = link(
        state,
        world,
        (b_toe, b_leg2),
        (2.0, 31.0, -1.0),
        Site::MakeBody10,
    )?;
    character_at(world, level, at)?.0.ch_leg2_max = ch_leg2_max;
    let ch_leg1_min = link(
        state,
        world,
        (b_toe, b_leg1),
        (1.0, 20.0, -1.0),
        Site::MakeBody11,
    )?;
    character_at(world, level, at)?.1.ch_leg1_min = ch_leg1_min;
    let ch_leg2_min = link(
        state,
        world,
        (b_toe, b_leg2),
        (1.0, 20.0, -1.0),
        Site::MakeBody12,
    )?;
    character_at(world, level, at)?.1.ch_leg2_min = ch_leg2_min;
    let ch_leg1_damp = link(
        state,
        world,
        (b_toe, b_leg1),
        (0.0, 29.0, 0.1),
        Site::MakeBody13,
    )?;
    character_at(world, level, at)?.0.ch_leg1_damp = ch_leg1_damp;
    let ch_leg2_damp = link(
        state,
        world,
        (b_toe, b_leg2),
        (0.0, 29.0, 0.1),
        Site::MakeBody14,
    )?;
    character_at(world, level, at)?.0.ch_leg2_damp = ch_leg2_damp;
    let ch_arm1_max = link(
        state,
        world,
        (b_body, b_arm1),
        (2.0, 30.0, -1.0),
        Site::MakeBody15,
    )?;
    character_at(world, level, at)?.1.ch_arm1_max = ch_arm1_max;
    let ch_arm2_max = link(
        state,
        world,
        (b_body, b_arm2),
        (2.0, 30.0, -1.0),
        Site::MakeBody16,
    )?;
    character_at(world, level, at)?.1.ch_arm2_max = ch_arm2_max;
    let ch_arm1_min = link(
        state,
        world,
        (b_body, b_arm1),
        (1.0, 15.0, -1.0),
        Site::MakeBody17,
    )?;
    character_at(world, level, at)?.1.ch_arm1_min = ch_arm1_min;
    let ch_arm2_min = link(
        state,
        world,
        (b_body, b_arm2),
        (1.0, 15.0, -1.0),
        Site::MakeBody18,
    )?;
    character_at(world, level, at)?.1.ch_arm2_min = ch_arm2_min;
    let ch_body = link(
        state,
        world,
        (b_toe, b_body),
        (0.0, spine, -1.0),
        Site::MakeBody19,
    )?;
    character_at(world, level, at)?.0.ch_body = ch_body;
    let ch_spine = link(
        state,
        world,
        (b_toe, b_head_start),
        (0.0, spine + shoulder, -1.0),
        Site::MakeBody20,
    )?;
    character_at(world, level, at)?.0.ch_spine = ch_spine;
    let ch_shoulder = link(
        state,
        world,
        (b_body, b_head_start),
        (0.0, shoulder, -1.0),
        Site::MakeBody21,
    )?;
    character_at(world, level, at)?.1.ch_shoulder = ch_shoulder;
    let ch_head = link(
        state,
        world,
        (b_head_start, b_head_end),
        (0.0, 9.0, -1.0),
        Site::MakeBody22,
    )?;
    character_at(world, level, at)?.1.ch_head = ch_head;
    let ch_body_ang1 = link(
        state,
        world,
        (b_body, b_leg1),
        (1.0, 50.0, -1.0),
        Site::MakeBody23,
    )?;
    character_at(world, level, at)?.0.ch_body_ang1 = ch_body_ang1;
    let ch_body_ang2 = link(
        state,
        world,
        (b_body, b_leg2),
        (1.0, 50.0, -1.0),
        Site::MakeBody24,
    )?;
    character_at(world, level, at)?.0.ch_body_ang2 = ch_body_ang2;
    let ch_body_ang3 = link(
        state,
        world,
        (b_leg1, b_leg2),
        (1.0, 5.0, 0.4),
        Site::MakeBody25,
    )?;
    character_at(world, level, at)?.1.ch_body_ang3 = ch_body_ang3;
    let ch_body_ang4 = link(
        state,
        world,
        (b_leg1, b_leg2),
        (2.0, 30.0, -1.0),
        Site::MakeBody26,
    )?;
    character_at(world, level, at)?.1.ch_body_ang4 = ch_body_ang4;
    let ch_body_ang4b = link(
        state,
        world,
        (b_leg1, b_leg2),
        (2.0, 30.0, 0.4),
        Site::MakeBody27,
    )?;
    character_at(world, level, at)?.1.ch_body_ang4b = ch_body_ang4b;
    let ch_body_ang5 = link(
        state,
        world,
        (b_toe, b_head_end),
        (1.0, 36.0, -1.0),
        Site::MakeBody28,
    )?;
    character_at(world, level, at)?.1.ch_body_ang5 = ch_body_ang5;
    Ok(())
}
