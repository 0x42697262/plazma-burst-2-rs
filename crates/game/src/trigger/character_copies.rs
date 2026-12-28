//! Actions that make one character like another: the global `mc3` takes
//! the character that changes, `mc2` the one it copies. Both throw where
//! the runner's `new Number(…)` makes a number object: the runner's block
//! declares `Number` as an arrow function (`parseFloat`), which is no
//! constructor.
use crate::atom::slot;
use crate::contact::{Event, Subject, ThirdClip};
use crate::level_variables::VariableValue;
use crate::script_text::parse_float;
use crate::site::Site;
use crate::trigger::events::TriggerEvent;
use crate::trigger::placements::{EdgeRead, PlacementLines, draw_place};
use crate::trigger::target::TargetValue;
use crate::trigger::variables::variable_of;
use crate::trigger::{Action, Game, Stop};
use pb2_js_number::js_floor;

/// `hunt` of a character that hunts nobody.
const HUNTS_NOBODY: f64 = -1.0;

/// The shares of the health the head, body and legs take, of a value
/// that reads NaN (`Number(mc3)`), and the arms' of the health.
const PART_SHARES: (f64, f64, f64, f64) = (0.4, 0.6, 0.5, 0.4);

/// The least health of a part.
const PART_FLOOR: f64 = 30.0;

/// `String(object)` of a character clip, which has no `toString` of its
/// own: `Number(mc3)` parses it.
///
/// Original: ECMA-262 `Object.prototype.toString`
const CLIP_TEXT: &str = "[object Object]";

/// The case that always places at a random point of region B; 514 places
/// at its middle for a B of 0 or more.
const RANDOM_CASE: f64 = 515.0;

/// `to_int(level_variables[v])`.
fn floored_variable(game: &Game, target: &TargetValue, line: Site) -> Result<f64, Stop> {
    let value = variable_of(game, target, line)?;
    Ok(js_floor(
        value.to_number(&game.state.level_variables.arrays),
    ))
}

/// `mens[index]` where it exists.
fn character_at(game: &Game, index: f64) -> Option<usize> {
    slot(index).filter(|at| game.world.mens.get(*at).is_some())
}

/// Case 404: character `to_int` of variable A (`mc3`) takes the health,
/// the most health and, alive, a revival as case 59 gives it (its parts'
/// health from `Number(mc3)`, NaN but for the arms'), then the scale,
/// traits, label and chat name of character `to_int` of variable B
/// (`mc2`); it throws at its team, `new Number(mc2.team)`. A and B are the
/// values the runner read before the `switch`; a character that does not
/// exist throws at the health.
#[expect(clippy::float_cmp, reason = "The original compares loosely")]
pub(crate) fn copy_traits(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let changed = floored_variable(game, first, Site::CopyTraits1)?;
    let changed_at = character_at(game, changed);
    game.state.mc3 = changed_at.map_or(ThirdClip::Undefined, |at| {
        ThirdClip::Subject(Subject::Character(at))
    });
    let copied = floored_variable(game, second, Site::CopyTraits2)?;
    let copied_at = character_at(game, copied);
    game.state.mc2 = copied_at.map(Subject::Character);
    let source = copied_at
        .and_then(|at| game.world.mens.get(at))
        .cloned()
        .ok_or(Stop::Thrown(Site::CopyTraits3))?;
    let at = changed_at.ok_or(Stop::Thrown(Site::CopyTraits3))?;
    let target = game
        .world
        .mens
        .get_mut(at)
        .ok_or(Stop::Thrown(Site::CopyTraits3))?;
    target.hmax = source.hmax;
    target.hea = source.hmax;
    if target.hea > 0.0 {
        target.dead = false;
        target.dying = false;
        let index = floored_variable(game, first, Site::CopyTraits4)?;
        crate::weapon::changed_gun(game.state, game.world, game.events, index)
            .ok_or(Stop::Untranslated(Site::CopyTraits4))?;
        let target = game
            .world
            .mens
            .get(at)
            .ok_or(Stop::Thrown(Site::CopyTraits5))?;
        let is_shown = target.isplayer || {
            let team = target.team;
            let local = slot(game.state.mp_myid)
                .and_then(|me| game.world.mens.get(me))
                .ok_or(Stop::Thrown(Site::CopyTraits5))?;
            team == local.team
        };
        let at_number =
            crate::atom::index_value(at).ok_or(Stop::Untranslated(Site::CopyTraits5))?;
        if is_shown {
            game.events.push(Event::ShowGui(at_number));
            game.world
                .mens
                .get_mut(at)
                .ok_or(Stop::Thrown(Site::CopyTraits5))?
                .hunt = HUNTS_NOBODY;
        }
        let target = game
            .world
            .mens
            .get_mut(at)
            .ok_or(Stop::Thrown(Site::CopyTraits6))?;
        target.deadtim = 0.0;
        let (head, body, legs, arms) = PART_SHARES;
        let clip_number = parse_float(CLIP_TEXT);
        target.hp_head = crate::contact::js_max(clip_number * head, PART_FLOOR);
        target.hp_body = crate::contact::js_max(clip_number * body, PART_FLOOR);
        target.hp_legs = crate::contact::js_max(clip_number * legs, PART_FLOOR);
        let health = parse_float(&crate::number_text::number_to_string(target.hea));
        target.hp_arms = crate::contact::js_max(health * arms, PART_FLOOR);
        let index = floored_variable(game, first, Site::CopyTraits7)?;
        crate::limb_break::hurt_nopain(game.state, game.world, game.events, index, game.clock.0)
            .ok_or(Stop::Untranslated(Site::CopyTraits7))?;
    }
    crate::character_scale::set_player_scale(
        game.state,
        game.world,
        game.level,
        game.events,
        at,
        source.scale.clone(),
    )
    .ok_or(Stop::Untranslated(Site::CopyTraits8))?;
    copy_looks(game, at, (copied, &source), Site::CopyTraits9)?;
    Err(Stop::Thrown(Site::CopyTraits10))
}

/// From `mobility` to `chat_name`, the properties cases 404, 514 and 515
/// copy from `mc2` (character `copied`) before its team: mobility,
/// antigravity and its radius, `can_be_hit`, `can_drop_guns`, the voice,
/// `is_ghost`, the label's text and the chat name (`undefined` where the
/// copied one has none).
fn copy_looks(
    game: &mut Game,
    at: usize,
    (copied, source): (f64, &crate::contact::Player),
    line: Site,
) -> Result<(), Stop> {
    let source_record = slot(copied)
        .and_then(|found| game.level.characters.get(found))
        .cloned()
        .ok_or(Stop::Untranslated(line))?;
    let target = game.world.mens.get_mut(at).ok_or(Stop::Thrown(line))?;
    target.mobility = source.mobility;
    target.antigravity = source.antigravity;
    target.antigravity_radius = source.antigravity_radius;
    target.can_be_hit = source.can_be_hit;
    target.can_drop_guns = source.can_drop_guns;
    target.voice_hurt_lines = source.voice_hurt_lines;
    target.voice_enemy_spotted_lines = source.voice_enemy_spotted_lines;
    target.voice_enemy_down_lines = source.voice_enemy_down_lines;
    target.voice_death_lines = source.voice_death_lines;
    target.voice_dying_lines = source.voice_dying_lines;
    target.voice_enemy_down_chance = source.voice_enemy_down_chance;
    target.voice_held = source.voice_held;
    target.is_ghost = source.is_ghost;
    let record = game
        .level
        .characters
        .get_mut(at)
        .ok_or(Stop::Untranslated(line))?;
    record.voice = source_record.voice;
    let at_number = crate::atom::index_value(at).ok_or(Stop::Untranslated(line))?;
    game.events.push(Event::Trigger(TriggerEvent::CopyLabel(
        at_number, source.idd,
    )));
    let record = game
        .level
        .characters
        .get_mut(at)
        .ok_or(Stop::Untranslated(line))?;
    record.chat_name = Some(source_record.chat_name.unwrap_or(VariableValue::Undefined));
    Ok(())
}

/// The lines of the placement loop of cases 514 and 515.
const COPY_PLACE_LINES: PlacementLines = PlacementLines {
    region: Site::CopyAtRandom6,
    first_draw: Site::CopyAtRandom6,
    second_draw: Site::CopyAtRandom7,
    first_trace: Site::CopyAtRandom8,
    second_trace: Site::CopyAtRandom9,
    teams: Site::CopyAtRandom10,
};

/// Cases 514 and 515: where character `to_int` of variable A (`mc2`) is
/// in play, a new `player` clip (`mc3`) is added to the stage, `i3`
/// becomes 0, and its place is chosen as case 28 chooses it: the middle of
/// region `to_int(B)`, or for a B below 0 (and always for 515, with region
/// B) a random point of region `i4` ([`draw_place`], the values as they
/// are). It throws at its `x`, `new Number(u)`, before the clip becomes a
/// character. A and B are the runner's locals, floored in place; a
/// character or region that does not exist throws.
pub(crate) fn copy_at_random(
    game: &mut Game,
    action: Action,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let copied = floored_variable(game, first, Site::CopyAtRandom1)?;
    let region = js_floor(second.to_number());
    let at = character_at(game, copied).ok_or(Stop::Thrown(Site::CopyAtRandom2))?;
    let is_in_play = game
        .world
        .mens
        .get(at)
        .ok_or(Stop::Thrown(Site::CopyAtRandom2))?
        .io;
    if !is_in_play {
        return Ok(());
    }
    game.state.mc2 = Some(Subject::Character(at));
    game.events
        .push(Event::Trigger(TriggerEvent::NewCharacterClip));
    game.state.mc3 = ThirdClip::NewCharacterClip;
    game.state.i3 = 0.0;
    if region < 0.0 {
        game.state.ok = true;
        game.state.i4 = -region;
    } else {
        game.state.ok = false;
        let place = slot(region)
            .and_then(|found| game.world.regions.get(found))
            .cloned()
            .ok_or(Stop::Thrown(Site::CopyAtRandom3))?;
        game.state.horizontal_contact = place.position_horizontal + place.width / 2.0;
        game.state.vertical_contact = place.position_vertical + place.height / 2.0;
    }
    let kind = game
        .level
        .triggers
        .get(action.trigger)
        .ok_or(Stop::Thrown(Site::CopyAtRandom4))?
        .actions_type
        .get(action.position)
        .copied()
        .unwrap_or(crate::script_value::UNDEFINED_NUMBER);
    if kind == RANDOM_CASE {
        game.state.ok = true;
        game.state.i4 = region;
    }
    draw_place(
        game,
        (game.state.i4, copied),
        EdgeRead::Plain,
        COPY_PLACE_LINES,
    )?;
    Err(Stop::Thrown(Site::CopyAtRandom5))
}
