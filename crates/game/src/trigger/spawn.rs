//! Cases 28 and 53: a copy of a character appears, with a copy of its
//! gun.
use crate::atom::slot;
use crate::contact::{Event, Player};
use crate::map_load::character::CharacterRecord;
use crate::map_load::level::MapText;
use crate::number_text::number_to_string;
use crate::physics::dist2_d;
use crate::script_text::parse_float;
use crate::trigger::target::{Side, parse_integer};
use crate::trigger::{Action, Game, Stop};
use alloc::vec::Vec;

/// The case that places the copy in a random point of region B.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:771–771
const RANDOM_PLACE_CASE: f64 = 53.0;

/// Tries of a random place before the copy takes the last one.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:781–781
const MOST_TRIES: f64 = 10000.0;

/// How far below a free point the floor must be.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:793–793
const FLOOR_DEPTH: f64 = 100.0;

/// How far from water a place must be.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:800–803
const WATER_MARGIN: f64 = 100.0;

/// How near an enemy copy may appear to the local player before a new
/// place is drawn.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:809–809
const PLAYER_MARGIN: f64 = 400.0;

/// Places too near the local player redrawn at most.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:811–811
const MOST_REDRAWS: f64 = 10.0;

/// Height above the copy of the effect it appears with.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:899–899
const EFFECT_HEIGHT: f64 = 41.0;

/// `$1cМоо.$АMHоA`, the effect kind `eff_teleport`.
///
/// Original: `$1cМоо`, game/scripts/frame2.js:6068–6068
const TELEPORT_EFFECT: f64 = 14.0;

/// How far ahead of the copy it faces.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:853–853
const TARGET_DISTANCE: f64 = 100.0;

/// The copy is a new `player` clip (actions.js:752), which starts shown
/// (game/scripts/flash.js:666).
///
/// Original: `MovieClip`, game/scripts/flash.js:666–666
const NEW_CLIP_VISIBLE: bool = true;

/// A new clip's opacity (game/scripts/flash.js:695).
///
/// Original: `MovieClip`, game/scripts/flash.js:695–695
const NEW_CLIP_ALPHA: f64 = 1.0;

/// `parseFloat(number)`: the number through its text.
fn parse_number(number: f64) -> f64 {
    parse_float(&number_to_string(number))
}

/// Case 28: a copy of character A appears at the middle of region B, or,
/// for a B below 0 (and always for case 53, with region B), at a random
/// point of region `i4` above a floor, away from water and, if an enemy,
/// from the local player; then it is made with A's health, scale, team,
/// look and bot action, spawned, and given a copy of A's gun. `i3`,
/// `ok`, `u`, `v` and the try count are locals of the case; `i2`, `i4`,
/// `i7`, `xx` and `yy` are globals.
///
/// # Quirk
/// The copy's `startx` and `starty`, which the original never sets, read
/// `undefined`; its record holds 0. A character's arms always hold a psi
/// blade clip, so the tests `arm1.lower.psi!=null` (884, 886) hold and
/// the blades' visibility is copied.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:741–941
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub(crate) fn copy_character(game: &mut Game, action: Action, kind: f64) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 744)?;
    let second = parse_integer(game.level, action, Side::Second, 745)?;
    let source_at = first.slot().ok_or(Stop::Thrown(747))?;
    let source = game
        .world
        .mens
        .get(source_at)
        .cloned()
        .ok_or(Stop::Thrown(747))?;
    if !source.io {
        return Ok(());
    }
    let source_record = game
        .level
        .characters
        .get(source_at)
        .cloned()
        .ok_or(Stop::Untranslated(750))?;
    game.events.push(Event::Trigger(
        crate::trigger::events::TriggerEvent::NewCharacterClip,
    ));
    let mut redraws = 0.0;
    let mut ok;
    let mut horizontal = f64::NAN;
    let mut vertical = f64::NAN;
    let region_b = second.to_number();
    if region_b < 0.0 {
        ok = true;
        game.state.i4 = -region_b;
    } else {
        ok = false;
        let place = region_at(game, region_b, 767)?;
        horizontal = place.position_horizontal + place.width / 2.0;
        vertical = place.position_vertical + place.height / 2.0;
    }
    if kind == RANDOM_PLACE_CASE {
        ok = true;
        game.state.i4 = region_b;
    }
    let mut tries = 0.0;
    while ok {
        tries += 1.0;
        if tries > MOST_TRIES {
            break;
        }
        ok = true;
        let place = region_at(game, game.state.i4, 787)?;
        let draw = game.state.random().ok_or(Stop::Untranslated(787))?;
        horizontal = place.position_horizontal + draw * place.width;
        let draw = game.state.random().ok_or(Stop::Untranslated(788))?;
        vertical = game.state.g_miny + (game.state.g_maxy - game.state.g_miny) * draw;
        if crate::trace::trace_point_no_ragdolls(game.state, horizontal, vertical)
            .ok_or(Stop::Untranslated(792))?
        {
            if !crate::trace::trace_point_no_ragdolls(
                game.state,
                horizontal,
                vertical + FLOOR_DEPTH,
            )
            .ok_or(Stop::Untranslated(793))?
            {
                ok = false;
            }
        }
        if is_near_water(game, horizontal, vertical) {
            ok = true;
        }
        let local = slot(game.state.mp_myid)
            .and_then(|at| game.world.mens.get(at))
            .cloned()
            .ok_or(Stop::Thrown(808))?;
        if local.team != source.team {
            let distance = dist2_d(
                horizontal,
                vertical,
                local.position_horizontal,
                local.position_vertical,
            );
            if distance < PLAYER_MARGIN {
                if redraws < MOST_REDRAWS {
                    game.events.push(Event::Trigger(
                        crate::trigger::events::TriggerEvent::DebugText(" but too close to player"),
                    ));
                    ok = true;
                    redraws += 1.0;
                }
            }
        }
    }
    let copy = Player {
        position_horizontal: parse_number(horizontal),
        position_vertical: parse_number(vertical),
        visible: NEW_CLIP_VISIBLE,
        alpha: NEW_CLIP_ALPHA,
        ..Player::default()
    };
    make_copy(game, copy, &source, &source_record)?;
    Ok(())
}

/// `regions[index]`, copied.
fn region_at(game: &Game, index: f64, line: u32) -> Result<crate::region::Region, Stop> {
    slot(index)
        .and_then(|at| game.world.regions.get(at))
        .cloned()
        .ok_or(Stop::Thrown(line))
}

/// The water loop on the global `i2`: whether the point is within 100 of
/// a water area, each such area tracing " but in water".
///
/// Original: `$pАTIТ`, game/scripts/actions.js:799–807
fn is_near_water(game: &mut Game, horizontal: f64, vertical: f64) -> bool {
    let mut is_near = false;
    game.state.i2 = 0.0;
    while game.state.i2 < game.state.watertotal {
        let water = &game.world.water;
        let at = game.state.i2;
        let left =
            crate::atom::element(&water.wax, at).unwrap_or(crate::script_value::UNDEFINED_NUMBER);
        let top =
            crate::atom::element(&water.way, at).unwrap_or(crate::script_value::UNDEFINED_NUMBER);
        let width =
            crate::atom::element(&water.waw, at).unwrap_or(crate::script_value::UNDEFINED_NUMBER);
        let height =
            crate::atom::element(&water.wah, at).unwrap_or(crate::script_value::UNDEFINED_NUMBER);
        let is_inside = horizontal > left - WATER_MARGIN
            && horizontal < left + width + WATER_MARGIN
            && vertical > top - WATER_MARGIN
            && vertical < top + height + WATER_MARGIN;
        if is_inside {
            game.events.push(Event::Trigger(
                crate::trigger::events::TriggerEvent::DebugText(" but in water"),
            ));
            is_near = true;
        }
        game.state.i2 += 1.0;
    }
    is_near
}

/// Make the copy: `create_player` with the source's health, its scale,
/// the properties it copies, the effect, `spawn_player_immediately`, then
/// the gun.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:822–938
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
fn make_copy(
    game: &mut Game,
    copy: Player,
    source: &Player,
    source_record: &CharacterRecord,
) -> Result<(), Stop> {
    let at = slot(game.state.playerstotal).ok_or(Stop::Untranslated(825))?;
    let input = game.state.main_timeline.load_input.clone();
    let mut made = Vec::new();
    crate::map_load::create_player::create_player(
        game.state,
        game.world,
        game.level,
        (
            copy,
            CharacterRecord::default(),
            &MapText::Text(number_to_string(source.hea)),
            &MapText::Text(number_to_string(source.hmax)),
        ),
        &input,
        &mut made,
    )
    .map_err(|_| Stop::Untranslated(825))?;
    game.events.push(Event::LoadMap(made));
    crate::character_scale::set_player_scale(
        game.state,
        game.world,
        game.level,
        game.events,
        at,
        source.scale,
    )
    .ok_or(Stop::Untranslated(826))?;
    let local_team = slot(game.state.mp_myid)
        .and_then(|local| game.world.mens.get(local))
        .map(|local| local.team);
    let copy = game.world.mens.get_mut(at).ok_or(Stop::Untranslated(828))?;
    copy.tox = 0.0;
    copy.toy = 0.0;
    copy.mobility = source.mobility;
    copy.antigravity = source.antigravity;
    copy.antigravity_radius = source.antigravity_radius;
    copy.can_be_hit = source.can_be_hit;
    copy.can_drop_guns = source.can_drop_guns;
    copy.voice_hurt_lines = source.voice_hurt_lines;
    copy.voice_enemy_spotted_lines = source.voice_enemy_spotted_lines;
    copy.voice_enemy_down_lines = source.voice_enemy_down_lines;
    copy.voice_death_lines = source.voice_death_lines;
    copy.voice_dying_lines = source.voice_dying_lines;
    copy.voice_enemy_down_chance = source.voice_enemy_down_chance;
    copy.is_ghost = source.is_ghost;
    copy.team = parse_number(source.team);
    let team = copy.team;
    let record = game
        .level
        .characters
        .get_mut(at)
        .ok_or(Stop::Untranslated(836))?;
    record.voice = source_record.voice;
    record.nickname.clone_from(&source_record.nickname);
    game.events.push(Event::Trigger(
        crate::trigger::events::TriggerEvent::CopyLabel(slot_number(at)?, source.idd),
    ));
    let local_team = local_team.ok_or(Stop::Thrown(844))?;
    if team != local_team {
        game.events.push(Event::GuiVisible(slot_number(at)?, false));
    }
    crate::spawn::update_team_color(game.state, game.world, game.events, slot_number(at)?)
        .ok_or(Stop::Untranslated(847))?;
    let record = game
        .level
        .characters
        .get_mut(at)
        .ok_or(Stop::Untranslated(849))?;
    record.palette.clone_from(&source_record.palette);
    let copy = game.world.mens.get_mut(at).ok_or(Stop::Untranslated(851))?;
    copy.side = parse_number(source.side);
    copy.tarx = copy.position_horizontal + copy.side * TARGET_DISTANCE;
    copy.tary = copy.position_vertical;
    copy.armored = parse_number(source.armored);
    copy.incar = parse_number(-1.0);
    copy.char = source.char;
    copy.char_value.clone_from(&source.char_value);
    copy.models = source.models.clone();
    copy.arm1_psi_visible = source.arm1_psi_visible;
    copy.arm2_psi_visible = source.arm2_psi_visible;
    copy.blood_red = source.blood_red;
    copy.blood_green = source.blood_green;
    copy.blood_blue = source.blood_blue;
    copy.botaction = source.botaction;
    copy.ondeath = source.ondeath.clone();
    let (horizontal, vertical) = (copy.position_horizontal, copy.position_vertical);
    crate::effect::effect(
        game.state,
        game.world,
        game.events,
        horizontal,
        vertical - EFFECT_HEIGHT,
        TELEPORT_EFFECT,
        0.0,
        0.0,
    )
    .ok_or(Stop::Untranslated(899))?;
    crate::spawn::spawn_player_immediately(game.state, game.world, game.events, slot_number(at)?)
        .ok_or(Stop::Untranslated(901))?;
    game.state.i7 = game.world.mens.get(at).ok_or(Stop::Untranslated(902))?.idd;
    if source.curwea != -1.0 {
        copy_gun(game, source, at)?;
    }
    Ok(())
}

/// The number of an array slot.
fn slot_number(at: usize) -> Result<f64, Stop> {
    crate::atom::index_value(at).ok_or(Stop::Untranslated(825))
}

/// The copy `mens[i7]` takes a gun of the class and model of the source's
/// gun, made where the copy stands (`xx`, `yy`) and holding the source
/// gun's statistics.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:903–938
fn copy_gun(game: &mut Game, source: &Player, copy_at: usize) -> Result<(), Stop> {
    let copy = game
        .world
        .mens
        .get(copy_at)
        .ok_or(Stop::Untranslated(905))?;
    game.state.xx = copy.position_horizontal;
    game.state.yy = copy.position_vertical;
    let gun_at = slot(source.curwea).ok_or(Stop::Thrown(907))?;
    let gun = game
        .world
        .guns
        .get(gun_at)
        .cloned()
        .ok_or(Stop::Thrown(907))?;
    let record = game
        .level
        .guns
        .get(gun_at)
        .cloned()
        .ok_or(Stop::Untranslated(919))?;
    let params = crate::map_load::gun::GunParams {
        position_horizontal: gun.position_horizontal,
        position_vertical: gun.position_vertical,
        upg: gun.clip.upg,
        command: gun.command,
        onshot: Some(gun.onshot.clone()),
        speed_multiplier: Some(gun.speed_multiplier),
        recoil_multiplier: Some(gun.recoil_multiplier),
        knockback_multiplier: Some(gun.knockback_multiplier),
        projectile_scale: Some(gun.projectile_scale),
        start: Some((record.startx, record.starty)),
    };
    let mut made = Vec::new();
    let new_gun = crate::map_load::gun::make_gun_by_class(
        game.state,
        game.world,
        game.level,
        &MapText::Text(gun.model.clone()),
        &params,
        &mut made,
    )
    .map_err(|_| Stop::Untranslated(919))?;
    game.events.push(Event::LoadMap(made));
    let new_gun = new_gun.ok_or(Stop::Thrown(923))?;
    let holder = game.state.i7;
    let holder_at = slot(holder).ok_or(Stop::Thrown(923))?;
    let idd = game.world.guns.get(new_gun).ok_or(Stop::Thrown(923))?.idd;
    game.world
        .mens
        .get_mut(holder_at)
        .ok_or(Stop::Thrown(923))?
        .curwea = idd;
    crate::gun_pickup::set_picken_by(game.state, game.world, game.events, new_gun, holder)
        .ok_or(Stop::Untranslated(924))?;
    let holder = game
        .world
        .mens
        .get_mut(holder_at)
        .ok_or(Stop::Thrown(925))?;
    holder.arm1_psi_visible = false;
    holder.arm2_psi_visible = false;
    let made = game.world.guns.get_mut(new_gun).ok_or(Stop::Thrown(928))?;
    made.stat_bullets = gun.stat_bullets;
    made.recoil_multiplier = gun.recoil_multiplier;
    made.speed_multiplier = gun.speed_multiplier;
    made.projectile_scale = gun.projectile_scale;
    made.knockback_multiplier = gun.knockback_multiplier;
    made.stat_power = gun.stat_power;
    made.stat_averange = gun.stat_averange;
    made.stat_count = gun.stat_count;
    made.forcars = gun.forcars;
    made.stat_class = gun.stat_class;
    Ok(())
}
