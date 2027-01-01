//! Actions that end a campaign level: case 7, the level is complete, and
//! case 47, the game is beaten. Each keeps the heroes' guns or counts the
//! level passed, gives the badges the level earned, saves and starts the
//! fade of the death screen; the main loop then ends the level.
use crate::badge::inc_badge;
use crate::campaign::{add_item_to_hero1, add_item_to_hero2, update_cur_gun};
use crate::contact::{Event, LevelEnd, Sound};
use crate::site::Site;
use crate::trigger::events::TriggerEvent;
use crate::trigger::target::{Side, parse_integer, read};
use crate::trigger::{Action, Game, Stop};
use pb2_js_number::js_ceil;

/// The marine and Noir Lime, whose guns a completed level keeps.
const HEROES: (f64, f64) = (1.0, 3.0);

/// The fewest barrels for the badge of blowing up every barrel.
const BARREL_BADGE_LEAST: f64 = 5.0;

/// The badges a level's end counts: every barrel blown up, level 42
/// beaten above Easy, the pro bots, no shots above Easy, no kills, five
/// times the damage taken.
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
const GAME_BADGES: (f64, f64, f64) = (14.0, 13.0, 11.0);

/// The level whose end gives 10000 and no money cap: level 42.
const LAST_LEVEL: f64 = 41.0;

/// The money of beating level 42 above Easy, and of beating the game.
const BIG_AWARD: f64 = 10000.0;

/// The money of a level with no shot, no damage taken or no kill.
const MODEST_AWARD: f64 = 300.0;

/// Money per kill, and per hundredth of the ratio of damage made to taken.
const AWARD_FACTORS: (f64, f64) = (8.0, 80.0);

/// The damage made from which the damage badge counts, and the factor it
/// must exceed the damage taken by.
const DAMAGE_BADGE: (f64, f64) = (100.0, 5.0);

/// The most money of a level other than 42.
const MONEY_CAP: f64 = 500.0;

/// The experience task of a completed level,
/// `level_complete_task`.
const LEVEL_COMPLETE_TASK: f64 = 8.0;

/// `mp_fps` at a level's end.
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
        .ok_or(Stop::Thrown(Site::CharacterNumber))?;
    Ok(crate::map_load::character::character_value(mover).to_number())
}

/// Keep the guns character `index` holds, for the marine or Noir Lime:
/// the inventory of its hero empties where it is the local player or the
/// local player is another hero, and each gun it holds that is not a
/// vehicle's is added.
#[expect(clippy::float_cmp, reason = "The original compares with == and ===")]
fn keep_guns(game: &mut Game, index: f64) -> Result<(), Stop> {
    let (marine, noir) = HEROES;
    game.state.ok = false;
    update_cur_gun(game.state, game.world).ok_or(Stop::Thrown(Site::KeepGuns1))?;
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
                .ok_or(Stop::Thrown(Site::KeepGuns2))?;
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
fn badge(game: &mut Game, id: f64, line: Site) -> Result<(), Stop> {
    inc_badge(game.state, game.events, game.clock.0, id).ok_or(Stop::Thrown(line))
}

/// `levels_passed` grows when the level played is the next one, and the
/// level pointer moves on.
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
fn count_barrels(game: &mut Game) -> Result<(), Stop> {
    if game.state.barrelstotal >= BARREL_BADGE_LEAST {
        game.state.ok = true;
        game.state.i4 = 0.0;
        while game.state.i4 < game.state.barrelstotal {
            let barrel = crate::atom::slot(game.state.i4)
                .and_then(|at| game.world.barrels.get(at))
                .ok_or(Stop::Thrown(Site::CountBarrels1))?;
            if barrel.hea > 0.0 {
                game.state.ok = false;
            }
            game.state.i4 += 1.0;
        }
        if game.state.ok {
            badge(game, LEVEL_BADGES.barrels, Site::CountBarrels2)?;
        }
    }
    Ok(())
}

/// The money of the level in `i4`, and its badges.
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
fn reckon(game: &mut Game) -> Result<(), Stop> {
    game.state.i4 = 0.0;
    if game.state.campaign.cmpg_this_level == LAST_LEVEL {
        if !game.state.easy_mode {
            badge(game, LEVEL_BADGES.last_level, Site::Reckon1)?;
            game.state.i4 += BIG_AWARD;
        }
    }
    if game.state.pro_bots {
        badge(game, LEVEL_BADGES.pro_bots, Site::Reckon2)?;
    }
    let state = &game.state;
    if state.fun_spent_bullets < 1.0 || state.fun_damage_taken < 1.0 || state.fun_eliminated < 1.0 {
        game.state.i4 += MODEST_AWARD;
    }
    if game.state.fun_spent_bullets == 0.0 {
        if !game.state.easy_mode {
            badge(game, LEVEL_BADGES.no_shots, Site::Reckon3)?;
        }
    }
    if game.state.fun_eliminated == 0.0 {
        badge(game, LEVEL_BADGES.no_kills, Site::Reckon4)?;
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
            badge(game, LEVEL_BADGES.damage, Site::Reckon5)?;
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
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub(crate) fn complete_level(game: &mut Game, action: Action) -> Result<(), Stop> {
    parse_integer(game.level, action, Side::First, Site::CompleteLevel1)?;
    if !game.state.force_custom_map {
        if game.state.level_end_force == LevelEnd::Continue {
            if !game.state.mp_mode {
                game.state.action_player_loop = 0.0;
                while game.state.action_player_loop < game.state.playerstotal {
                    let index = game.state.action_player_loop;
                    let is_used = crate::atom::slot(index)
                        .and_then(|at| game.world.mens.get(at))
                        .ok_or(Stop::Thrown(Site::CompleteLevel2))?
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
                .ok_or(Stop::Thrown(Site::CompleteLevel3))?;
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
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub(crate) fn beat_game(game: &mut Game) -> Result<(), Stop> {
    if !game.state.force_custom_map {
        if !game.state.mp_mode {
            game.state.level_end_force = LevelEnd::Credits;
            game.state.campaign.game_beaten = true;
            let (hard, normal, every) = GAME_BADGES;
            if game.state.pro_bots {
                badge(game, hard, Site::BeatGame1)?;
            }
            if !game.state.easy_mode {
                badge(game, normal, Site::BeatGame2)?;
            }
            badge(game, every, Site::BeatGame3)?;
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
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
pub(crate) fn level_done_by_starter(game: &mut Game) {
    if game.state.trigger_player_initiator == game.state.mp_myid {
        crate::limb_break::exp_level_done(game.state, game.events);
    }
}

/// Case 308: the death screen `darkness` hides (`visible` false, `alpha`
/// 0) and the level goes on (`level_end_force` `""`).
pub(crate) fn hide_darkness(game: &mut Game) {
    game.state.darkness_visible = false;
    game.state.darkness_alpha = 0.0;
    game.state.level_end_force = LevelEnd::Continue;
}

/// Whom cases 309 to 311 end the level for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Leaver {
    /// Case 309: anyone.
    Anyone,
    /// Case 310: the local player where it started the trigger
    /// (`trigger_player_initiator===mp_myid`).
    Starter,
    /// Case 311: the local player where it is the killer the trigger
    /// names (`trigger_player_killer===mp_myid`).
    Killer,
}

/// Cases 309 to 311: the death screen shows (`visible` true, `alpha` 1)
/// and the level ends to the menu (`level_end_force` `"exit"`); in a
/// match its connection closes ([`TriggerEvent::Disconnect`]) and
/// `MP_mode` turns off. Case 310 does it only for the trigger's starter,
/// 311 only for its killer, as the local player.
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
pub(crate) fn leave_level(game: &mut Game, leaver: Leaver) {
    let is_chosen = match leaver {
        Leaver::Anyone => true,
        Leaver::Starter => game.state.trigger_player_initiator == game.state.mp_myid,
        Leaver::Killer => game.state.trigger_player_killer == game.state.mp_myid,
    };
    if is_chosen {
        game.state.darkness_visible = true;
        game.state.darkness_alpha = 1.0;
        game.state.level_end_force = LevelEnd::Exit;
        if game.state.mp_mode {
            game.events.push(Event::Trigger(TriggerEvent::Disconnect));
            game.state.mp_mode = false;
        }
    }
}

/// `mp_fps` while the next map loads.
const NEXT_MAP_FPS: f64 = 1.0;

/// Case 50: the next map is a custom map (`force_custom_map`); in a
/// match its connection closes ([`TriggerEvent::Disconnect`]) and
/// `MP_mode` turns off; then the frame rate drops to 1, the mission
/// sound plays and the map named A loads ([`crate::next_map::goto_map`]).
pub(crate) fn load_next_map(game: &mut Game, action: Action) -> Result<(), Stop> {
    game.state.force_custom_map = true;
    if game.state.mp_mode {
        let mut now = || (game.clock.0)();
        crate::multiplayer::leave::close_connection(
            game.state,
            game.events,
            &mut crate::multiplayer::SendClock(&mut now),
        )
        .map_err(|stop| match stop.kind {
            crate::multiplayer::StopKind::Throws => Stop::Thrown(stop.site),
            crate::multiplayer::StopKind::Untranslated | crate::multiplayer::StopKind::Callee => {
                Stop::Untranslated(Site::LoadNextMap1)
            }
        })?;
        game.events.push(Event::Trigger(TriggerEvent::Disconnect));
        game.state.mp_mode = false;
    }
    game.state.frame_rate.mp_fps = NEXT_MAP_FPS;
    crate::positioned_sound::play_sound_full(game.state, game.events, Sound::MissionDone)
        .ok_or(Stop::Thrown(Site::LoadNextMap2))?;
    let name = read(game.level, action, Side::First, Site::LoadNextMap3)?
        .to_text()
        .ok_or(Stop::Untranslated(Site::LoadNextMap3))?;
    let clock = game.clock.0;
    crate::next_map::goto_map(
        game.state,
        game.world,
        game.level,
        game.events,
        &name,
        &mut || clock(),
    )
    .ok_or(Stop::Untranslated(Site::LoadNextMap3))
}
