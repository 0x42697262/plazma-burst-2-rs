//! Actions that end a campaign level: case 7, the level is complete, and
//! case 47, the game is beaten. Each keeps the heroes' guns or counts the
//! level passed, gives the badges the level earned, saves and starts the
//! fade of the death screen; the main loop then ends the level
//! (frame2.js:42199).
use crate::badge::inc_badge;
use crate::campaign::{add_item_to_hero1, add_item_to_hero2, update_cur_gun};
use crate::contact::{Event, LevelEnd, Sound};
use crate::trigger::target::{Side, parse_integer};
use crate::trigger::{Action, Game, Stop};
use pb2_js_number::js_ceil;

/// The marine and Noir Lime, whose guns a completed level keeps.
///
/// Original: literals in `$pАTIТ`, game/scripts/actions.js:262–289
const HEROES: (f64, f64) = (1.0, 3.0);

/// The fewest barrels for the badge of blowing up every barrel.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:308
const BARREL_BADGE_LEAST: f64 = 5.0;

/// The badges a level's end counts: every barrel blown up, level 42
/// beaten above Easy, the pro bots, no shots above Easy, no kills, five
/// times the damage taken.
///
/// Original: literals in `$pАTIТ`, game/scripts/actions.js:316–356
const LEVEL_BADGES: LevelBadges = LevelBadges {
    barrels: 6.0,
    last_level: 12.0,
    pro_bots: 16.0,
    no_shots: 21.0,
    no_kills: 10.0,
    damage: 22.0,
};

/// The badges of beating the game: above Easy, on Hard with pro bots, and
/// every level.
///
/// Original: literals in `$pАTIТ`, game/scripts/actions.js:1362–1368
const GAME_BADGES: (f64, f64, f64) = (14.0, 13.0, 11.0);

/// The level whose end gives 10000 and no money cap: level 42.
///
/// Original: literals in `$pАTIТ`, game/scripts/actions.js:323–358
const LAST_LEVEL: f64 = 41.0;

/// The money of beating level 42 above Easy, and of beating the game.
///
/// Original: literals in `$pАTIТ`, game/scripts/actions.js:328 and 1380
const BIG_AWARD: f64 = 10000.0;

/// The money of a level with no shot, no damage taken or no kill.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:338
const MODEST_AWARD: f64 = 300.0;

/// Money per kill, and per hundredth of the ratio of damage made to taken.
///
/// Original: literals in `$pАTIТ`, game/scripts/actions.js:349
const AWARD_FACTORS: (f64, f64) = (8.0, 80.0);

/// The damage made from which the damage badge counts, and the factor it
/// must exceed the damage taken by.
///
/// Original: literals in `$pАTIТ`, game/scripts/actions.js:352–353
const DAMAGE_BADGE: (f64, f64) = (100.0, 5.0);

/// The most money of a level other than 42.
///
/// Original: literals in `$pАTIТ`, game/scripts/actions.js:357–359
const MONEY_CAP: f64 = 500.0;

/// The experience task of a completed level, `$МТНОc`.
///
/// Original: `$МТНОc`, game/scripts/frame2.js:43795
const LEVEL_COMPLETE_TASK: f64 = 8.0;

/// `mp_fps` at a level's end.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:375 and 1370
const ENDING_MP_FPS: f64 = 1.0;

/// The badges of [`LEVEL_BADGES`].
#[derive(Debug, Clone, Copy)]
struct LevelBadges {
    /// Every barrel of the level blown up.
    barrels: f64,
    /// Level 42 above Easy.
    last_level: f64,
    /// Pro bots.
    pro_bots: f64,
    /// No shot above Easy.
    no_shots: f64,
    /// No kill.
    no_kills: f64,
    /// Five times the damage taken.
    damage: f64,
}

/// `mens[index].char` as `==` with a number reads it.
fn character_number(game: &Game, index: f64) -> Result<f64, Stop> {
    let mover = crate::atom::slot(index)
        .and_then(|at| game.world.mens.get(at))
        .ok_or(Stop::Thrown(262))?;
    Ok(crate::map_load::character::character_value(mover).to_number())
}

/// Keep the guns character `index` holds, for the marine or Noir Lime:
/// the inventory of its hero empties where it is the local player or the
/// local player is another hero, and each gun it holds that is not a
/// vehicle's is added.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:254–292
#[expect(clippy::float_cmp, reason = "The original compares with == and ===")]
fn keep_guns(game: &mut Game, index: f64) -> Result<(), Stop> {
    let (marine, noir) = HEROES;
    game.state.ok = false;
    update_cur_gun(game.state, game.world).ok_or(Stop::Thrown(257))?;
    let local = game.state.mp_myid;
    let is_local = local == index;
    if character_number(game, index)? == marine
        && (is_local || character_number(game, local)? != marine)
    {
        game.state.campaign.inventory_a.clear();
        game.state.ok = true;
    }
    if character_number(game, index)? == noir
        && (is_local || character_number(game, local)? != noir)
    {
        game.state.campaign.inventory_b.clear();
        game.state.ok = true;
    }
    if game.state.ok {
        game.state.action_loop_index = 0.0;
        while game.state.action_loop_index < game.state.gunstotal {
            let gun = crate::atom::slot(game.state.action_loop_index)
                .and_then(|at| game.world.guns.get(at))
                .ok_or(Stop::Thrown(276))?;
            if gun.io && gun.picken_by == index && !gun.forcars {
                let (model, upg) = (gun.model.clone(), gun.clip.upg);
                if character_number(game, index)? == marine {
                    add_item_to_hero1(&mut game.state.campaign, &model, upg);
                }
                if character_number(game, index)? == noir {
                    add_item_to_hero2(&mut game.state.campaign, &model, upg);
                }
            }
            game.state.action_loop_index += 1.0;
        }
    }
    Ok(())
}

/// `inc_badge(id)` of the runner; `None` there becomes a stop at `line`.
fn badge(game: &mut Game, id: f64, line: u32) -> Result<(), Stop> {
    inc_badge(game.state, game.events, game.clock.0, id).ok_or(Stop::Thrown(line))
}

/// `levels_passed` grows when the level played is the next one, and the
/// level pointer moves on.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:299–304 and 1373–1378
#[expect(clippy::float_cmp, reason = "The original compares with ==")]
fn pass_level(game: &mut Game) {
    let campaign = &mut game.state.campaign;
    if campaign.cmpg_this_level == campaign.levels_passed {
        campaign.levels_passed += 1.0;
    }
    campaign.level_pointer += 1.0;
}

/// The death screen starts to fade in: `darkness.alpha=0;
/// darkness.visible=true;`, with `mp_fps` 1 before it.
fn fade_out(game: &mut Game) {
    game.state.frame_rate.mp_fps = ENDING_MP_FPS;
    game.state.darkness_alpha = 0.0;
    game.state.darkness_visible = true;
}

/// The badge of a level whose barrels are all blown up, with at least
/// five barrels.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:306–315
fn count_barrels(game: &mut Game) -> Result<(), Stop> {
    if game.state.barrelstotal >= BARREL_BADGE_LEAST {
        game.state.ok = true;
        game.state.i4 = 0.0;
        while game.state.i4 < game.state.barrelstotal {
            let barrel = crate::atom::slot(game.state.i4)
                .and_then(|at| game.world.barrels.get(at))
                .ok_or(Stop::Thrown(310))?;
            if barrel.hea > 0.0 {
                game.state.ok = false;
            }
            game.state.i4 += 1.0;
        }
        if game.state.ok {
            badge(game, LEVEL_BADGES.barrels, 314)?;
        }
    }
    Ok(())
}

/// The money of the level in `i4`, and its badges.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:317–359
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
fn reckon(game: &mut Game) -> Result<(), Stop> {
    game.state.i4 = 0.0;
    if game.state.campaign.cmpg_this_level == LAST_LEVEL {
        if !game.state.easy_mode {
            badge(game, LEVEL_BADGES.last_level, 325)?;
            game.state.i4 += BIG_AWARD;
        }
    }
    if game.state.pro_bots {
        badge(game, LEVEL_BADGES.pro_bots, 333)?;
    }
    let state = &game.state;
    if state.fun_spent_bullets < 1.0 || state.fun_damage_taken < 1.0 || state.fun_eliminated < 1.0 {
        game.state.i4 += MODEST_AWARD;
    }
    if game.state.fun_spent_bullets == 0.0 {
        if !game.state.easy_mode {
            badge(game, LEVEL_BADGES.no_shots, 342)?;
        }
    }
    if game.state.fun_eliminated == 0.0 {
        badge(game, LEVEL_BADGES.no_kills, 345)?;
    }
    if game.state.fun_damage_taken < 1.0 {
        game.state.fun_damage_taken = 1.0;
    }
    let state = &game.state;
    let (per_kill, per_ratio) = AWARD_FACTORS;
    game.state.i4 += js_ceil(
        (state.fun_eliminated * per_kill + state.fun_headshots_made)
            + (state.fun_damage_made / state.fun_damage_taken) * per_ratio,
    );
    let (least, factor) = DAMAGE_BADGE;
    if game.state.fun_damage_made >= least {
        if game.state.fun_damage_made > game.state.fun_damage_taken * factor {
            badge(game, LEVEL_BADGES.damage, 354)?;
        }
    }
    if game.state.campaign.cmpg_this_level != LAST_LEVEL {
        if game.state.i4 > MONEY_CAP {
            game.state.i4 = MONEY_CAP;
        }
    }
    Ok(())
}

/// Case 7: the level is complete, outside a custom map and a match and
/// while the level goes on. Every character in use keeps its hero's guns,
/// the level is passed, its badges are counted and its money given where
/// the campaign awards it, the game is saved, the next level is chosen,
/// `level_end_force` becomes `"complete"` and the death screen starts to
/// fade in with the mission sound. Its second target is not read.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:244–384
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub(crate) fn complete_level(game: &mut Game, action: Action) -> Result<(), Stop> {
    parse_integer(game.level, action, Side::First, 246)?;
    if !game.state.force_custom_map {
        if game.state.level_end_force == LevelEnd::Continue {
            if !game.state.mp_mode {
                game.state.action_player_loop = 0.0;
                while game.state.action_player_loop < game.state.playerstotal {
                    let index = game.state.action_player_loop;
                    let is_used = crate::atom::slot(index)
                        .and_then(|at| game.world.mens.get(at))
                        .ok_or(Stop::Thrown(253))?
                        .io;
                    if is_used {
                        keep_guns(game, index)?;
                    }
                    game.state.action_player_loop += 1.0;
                }
                pass_level(game);
                count_barrels(game)?;
                reckon(game)?;
                if game.state.campaign.award {
                    crate::limb_break::exp_task(game.events, LEVEL_COMPLETE_TASK);
                } else {
                    game.state.i4 = 0.0;
                }
                game.state.campaign.cmpg_money += game.state.i4;
                game.events.push(Event::SaveGame);
                game.state.campaign.cmpg_this_level += 1.0;
                game.state.level_end_force = LevelEnd::Complete;
                fade_out(game);
                crate::positioned_sound::play_sound_full(
                    game.state,
                    game.events,
                    Sound::MissionDone,
                )
                .ok_or(Stop::Thrown(380))?;
            }
        }
    }
    Ok(())
}

/// Case 47: the game is beaten, outside a custom map and a match:
/// `level_end_force` becomes `"credits"`, the badges of beating it are
/// counted, the death screen starts to fade in, the level is passed with
/// 10000 money, the game is saved and the next level is chosen. Neither
/// target is read.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:1354–1384
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub(crate) fn beat_game(game: &mut Game) -> Result<(), Stop> {
    if !game.state.force_custom_map {
        if !game.state.mp_mode {
            game.state.level_end_force = LevelEnd::Credits;
            game.state.campaign.game_beaten = true;
            let (hard, normal, every) = GAME_BADGES;
            if game.state.pro_bots {
                badge(game, hard, 1362)?;
            }
            if !game.state.easy_mode {
                badge(game, normal, 1365)?;
            }
            badge(game, every, 1367)?;
            fade_out(game);
            pass_level(game);
            game.state.campaign.cmpg_money += BIG_AWARD;
            game.events.push(Event::SaveGame);
            game.state.campaign.cmpg_this_level += 1.0;
        }
    }
    Ok(())
}

/// Case 286: where the local player started the trigger
/// (`trigger_player_initiator===mp_myid`), the level is done for
/// experience ([`crate::limb_break::exp_level_done`]).
///
/// Original: `$pАTIТ`, game/scripts/actions.js:3794–3800
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
pub(crate) fn level_done_by_starter(game: &mut Game) {
    if game.state.trigger_player_initiator == game.state.mp_myid {
        crate::limb_break::exp_level_done(game.state, game.events);
    }
}
