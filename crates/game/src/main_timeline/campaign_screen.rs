//! The campaign screen (game/scripts/screens/Campaign.js), which the main
//! timeline's frame change builds on entering `campaign`: the level
//! buttons, the two heroes, the buttons and the score of the level just
//! played. What it builds is a screen event; what it changes that later
//! code reads is translated: the heroes' models and colors, the globals
//! `xx`, `str` and `i4`, the score's counters, the campaign's award, the
//! darkness, the sound volumes, the modes, the fire button, whether the
//! score panel shows and the saves.
use crate::atom::World;
use crate::contact::{Event, Events, State, StrValue};
use crate::main_timeline::events::ScreenEvent;
use crate::map_load::character::CharacterValue;
use crate::map_load::level::Level;
use crate::number_text::number_to_string;
use crate::script_value::ScriptValue;
use alloc::string::String;
use alloc::vec::Vec;
use pb2_js_number::{js_ceil, js_floor, js_round};

/// `levels_total` (`$сclpO`, Flash `LEVELS_TOTAL`), never assigned after
/// its declaration.
///
/// Original: `$сclpO`, game/scripts/frame2.js:2369–2369
const LEVELS_TOTAL: f64 = 42.0;

/// `$еMОHТс`, the developer mode: declared `false` and never assigned, so
/// the branch that opens every level (Campaign.js:253) is a dead
/// candidate.
///
/// Original: `$еMОHТс`, game/scripts/libs/errors.js:4–4
const DEV_MODE: bool = false;

/// The first and last index of the pink levels (30 to 36), the index the
/// orange levels follow and their last (37 to 41), the green level (42)
/// and the first and last index of the yellow levels (14 to 18).
///
/// Original: literals in `HUD.CreateCampaignScreen`, game/scripts/screens/Campaign.js:214–238
const LEVEL_RANGES: (f64, f64, f64, f64, f64, f64, f64) =
    (29.0, 35.0, 35.0, 40.0, 41.0, 13.0, 17.0);

/// The distance between two level buttons, the place past which a row
/// ends, the opacity of an open level, and the opacity of a locked one,
/// the levels past the next one before it fades and the step it fades by.
///
/// Original: literals in `HUD.CreateCampaignScreen`, game/scripts/screens/Campaign.js:294–302
const BUTTON_LAYOUT: (f64, f64, f64, f64, f64, f64) = (35.0, 730.0, 1.0, 0.5, 5.0, 0.1);

/// The levels passed from which the second hero's panel shows.
///
/// Original: literal in `HUD.CreateCampaignScreen`, game/scripts/screens/Campaign.js:430–430
const SECOND_HERO_LEVELS: f64 = 30.0;

/// The ids of the two heroes, `$eАeрe1(0,…)` and `$eАeрe1(1,…)`.
///
/// Original: literals in `HUD.CreateCampaignScreen`, game/scripts/screens/Campaign.js:428–431
const HEROES: (f64, f64) = (0.0, 1.0);

/// The first hero's models: the highest, the one past it wraps to, the
/// lowest and the one under it wraps to.
///
/// Original: literals in `$еeеАAp`, game/scripts/screens/Campaign.js:67–70
const FIRST_HERO_MODELS: (f64, f64, f64, f64) = (49.0, 40.0, 40.0, 49.0);

/// The second hero's models, as [`FIRST_HERO_MODELS`].
///
/// Original: literals in `$еeеАAp`, game/scripts/screens/Campaign.js:75–78
const SECOND_HERO_MODELS: (f64, f64, f64, f64) = (61.0, 60.0, 60.0, 61.0);

/// The frame of the second hero's body, the frame of the first hero's
/// body under the model it starts at, and that model.
///
/// Original: literals in `$еeеАAp`, game/scripts/screens/Campaign.js:88–92
const BODY_FRAMES: (f64, f64, f64) = (3.0, 1.0, 49.0);

/// `clrs.length` (`$ММТp1`): the page sets elements 0 to 8
/// (frame2.js:2582–2646), the last one here, and nothing writes the
/// global array again (`LoadMap`'s `$ММТp1` at 13986 is a local of its
/// own).
///
/// Original: `$ММТp1[8]`, game/scripts/frame2.js:2646–2646
const CLRS_LENGTH: f64 = 9.0;

/// `GAMEPLAY_MODIFICATIONS` (`$М1оAО`) of the campaign.
///
/// Original: `$poесT`, game/_strings.js
const SINGLEPLAYER_CUSTOM_MAP: &str = "singleplayer-custom-map";

/// The ticks a level must have lasted for its score to show.
///
/// Original: literal in `$HI1еoI`, game/scripts/screens/Campaign.js:567–567
const SCORE_TICKS: f64 = 3.0;

/// Ticks per second, seconds per minute and minutes per hour, and the
/// value under which a part of the time gets a leading zero.
///
/// Original: literals in `$HI1еoI`, game/scripts/screens/Campaign.js:573–585
const TIME_UNITS: (f64, f64, f64) = (30.0, 60.0, 10.0);

/// The accuracy's scale and its divisor: a percentage with one decimal.
///
/// Original: literals in `$HI1еoI`, game/scripts/screens/Campaign.js:597–597
const ACCURACY_SCALE: (f64, f64) = (1000.0, 10.0);

/// The money a level gives: the bonus with no shot, no damage taken or no
/// kill, the least value a counter takes, the money per kill and per
/// damage ratio, and the most.
///
/// Original: literals in `$HI1еoI`, game/scripts/screens/Campaign.js:603–615
const MONEY: (f64, f64, f64, f64, f64) = (300.0, 1.0, 8.0, 80.0, 500.0);

/// Texts of the score: a leading zero, the separator of the time, the end
/// of a line and the empty line after it, the accuracy with no shot, the
/// sign after the accuracy, the money's sign, its end and the note of a
/// level finished before.
///
/// Original: `$ТlМe`, `$0HAТО`, `$MTeOl`, `$сMT0e`, `$ТАelI`, `$сcAOО`, `$lсcе` and `$OcОlH`, game/_strings.js
const SCORE_TEXTS: [&str; 8] = [
    "0",
    ":",
    "\n\n",
    "0 %\n\n",
    " %\n\n",
    "$",
    " ",
    "(finished before)",
];

/// `proxy_name` (`$0АIcc`), never assigned after its declaration.
///
/// Original: `$0АIcc`, game/scripts/frame2.js:2396–2396
const PROXY_NAME: &str = "Proxy";

/// The colors of a level button by its part of the campaign: the
/// caption's color `$о0lрpО` and the fill and stroke colors `$АIеооМ` and
/// `$TрcоOо` of its three states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LevelColors {
    /// Levels 30 to 36 (Campaign.js:214–220), caption `#FFCEEE`.
    Pink,
    /// Levels 37 to 41 (Campaign.js:222–228), caption `#FFCA88`.
    Orange,
    /// Level 42 (Campaign.js:230–236), caption `#D5FFD2`.
    Green,
    /// Levels 14 to 18 (Campaign.js:238–244), caption `#FFFF88`.
    Yellow,
    /// Every other level (Campaign.js:246–251), caption `#88D0FF`.
    Blue,
}

/// One level button of the campaign screen, `$0lIl0А[i]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LevelButton {
    /// `i`, the level's index; the caption is `i+1`.
    pub level: f64,
    /// The button's colors; a locked level's three states all take the
    /// first (Campaign.js:256–260).
    pub colors: LevelColors,
    /// `$0IОррc`: the level is open, so the button has its click action.
    pub is_open: bool,
    /// Its `x` in the list.
    pub horizontal: f64,
    /// Its `y` in the list.
    pub vertical: f64,
    /// Its `alpha`.
    pub alpha: f64,
}

/// `HUD.CreateCampaignScreen()`: the screen is built, the heroes take
/// their skins, the score panel shows, then the block's `$HI1еoI` shows
/// the score of the level just played. `clock` is `getTimer()`. `None`
/// where [`update_skin`] or [`show_campaign`] returns `None`.
///
/// Original: `HUD.CreateCampaignScreen`, game/scripts/screens/Campaign.js:165–537
pub fn create_campaign_screen(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    events.push(Event::Screen(ScreenEvent::CreateCampaignScreen));
    add_level_buttons(state, events);
    events.push(Event::Screen(ScreenEvent::CampaignTexts));
    let (first_hero, second_hero) = HEROES;
    add_hero_panel(state, events, first_hero)?;
    if state.campaign.levels_passed >= SECOND_HERO_LEVELS {
        add_hero_panel(state, events, second_hero)?;
    }
    events.push(Event::Screen(ScreenEvent::CampaignButtons));
    events.push(Event::Screen(ScreenEvent::CreateCampaignScore));
    state.main_timeline.camp_score_shown = Some(true);
    show_campaign(state, world, level, events, clock)
}

/// The level buttons, one per level, in rows of 21: each with the colors
/// of its part of the campaign, open up to the next level to play, a
/// locked one faded more the further it lies.
///
/// Original: block in `HUD.CreateCampaignScreen`, game/scripts/screens/Campaign.js:195–305
fn add_level_buttons(state: &State, events: &mut Events) {
    let (step, row_end, open_alpha, locked_alpha, fade_start, fade_step) = BUTTON_LAYOUT;
    let mut column = 0.0;
    let mut row = 0.0;
    let mut index = 0.0;
    while index < LEVELS_TOTAL {
        let colors = level_colors(index);
        let is_open = index <= state.campaign.levels_passed || DEV_MODE;
        let alpha = if is_open {
            open_alpha
        } else {
            let levels_ahead = index - state.campaign.levels_passed - fade_start;
            locked_alpha - crate::contact::js_max(0.0, levels_ahead) * fade_step
        };
        events.push(Event::Screen(ScreenEvent::CampaignLevelButton(
            LevelButton {
                level: index,
                colors,
                is_open,
                horizontal: column,
                vertical: row,
                alpha,
            },
        )));
        column += step;
        if column > row_end {
            column = 0.0;
            row += step;
        }
        index += 1.0;
    }
}

/// The colors of the level of this index.
///
/// Original: block in `HUD.CreateCampaignScreen`, game/scripts/screens/Campaign.js:209–251
#[expect(clippy::float_cmp, reason = "The original compares with ==")]
fn level_colors(index: f64) -> LevelColors {
    let (pink_first, pink_last, orange_after, orange_last, green, yellow_first, yellow_last) =
        LEVEL_RANGES;
    if index >= pink_first && index <= pink_last {
        return LevelColors::Pink;
    }
    if index > orange_after && index <= orange_last {
        return LevelColors::Orange;
    }
    if index == green {
        return LevelColors::Green;
    }
    if index >= yellow_first && index <= yellow_last {
        return LevelColors::Yellow;
    }
    LevelColors::Blue
}

/// `$eАeрe1(id,x,y)`: the hero's panel is built, `globalThis.char<id>`
/// among it, then the hero's skin takes its model and colors. `None`
/// where [`update_skin`] returns `None`. Its local `$MсрТMT`, which
/// places each part of the skin, writes only the new clip's parts
/// ([`ScreenEvent::CampaignHeroPanel`]).
///
/// Original: `$eАeрe1`, game/scripts/screens/Campaign.js:332–426
/// Original: `$MсрТMT`, game/scripts/screens/Campaign.js:338–343
#[expect(clippy::float_cmp, reason = "The original names the global by the id")]
fn add_hero_panel(state: &mut State, events: &mut Events, hero: f64) -> Option<()> {
    events.push(Event::Screen(ScreenEvent::CampaignHeroPanel(hero)));
    let (_, second_hero) = HEROES;
    if hero == second_hero {
        state.main_timeline.has_char1 = true;
    }
    update_skin(state, events, hero)
}

/// `$еeеАAp(i)`: the hero's model wraps into its range, the skin takes its
/// frames, each color wraps into `clrs`, and the skin takes the colors.
/// `None` where the original throws: a hero other than 0 and 1 has no
/// skin clip (`mc` stays `undefined`).
///
/// Original: `$еeеАAp`, game/scripts/screens/Campaign.js:43–156
#[expect(clippy::float_cmp, reason = "The original compares with ==")]
pub fn update_skin(state: &mut State, events: &mut Events, hero: f64) -> Option<()> {
    let (first_hero, second_hero) = HEROES;
    if hero == first_hero {
        wrap_model(state, hero, FIRST_HERO_MODELS)?;
    }
    if hero == second_hero {
        wrap_model(state, hero, SECOND_HERO_MODELS)?;
    }
    let has_skin = hero == first_hero || hero == second_hero;
    if !has_skin {
        return None;
    }
    let (second_body, first_body, first_model) = BODY_FRAMES;
    let head = model(state, hero);
    let mut body = head.clone();
    if hero == second_hero {
        body = CharacterValue::number(second_body);
    }
    if hero == first_hero && model(state, hero).to_number() < first_model {
        body = CharacterValue::number(first_body);
    }
    events.push(Event::Screen(ScreenEvent::CampaignHeroFrames {
        hero,
        head,
        body,
    }));
    let timeline = &mut state.main_timeline;
    wrap_color(&mut timeline.skin_color_head, hero)?;
    wrap_color(&mut timeline.skin_color_body, hero)?;
    wrap_color(&mut timeline.skin_color_arms, hero)?;
    wrap_color(&mut timeline.skin_color_legs, hero)?;
    events.push(Event::Screen(ScreenEvent::CampaignHeroFilters {
        hero,
        head: crate::script_value::read(&timeline.skin_color_head, hero),
        body: crate::script_value::read(&timeline.skin_color_body, hero),
        arms: crate::script_value::read(&timeline.skin_color_arms, hero),
        legs: crate::script_value::read(&timeline.skin_color_legs, hero),
    }));
    Some(())
}

/// `$рHоеН[i]`: `undefined` past the end.
fn model(state: &State, hero: f64) -> CharacterValue {
    crate::atom::slot(hero)
        .and_then(|index| state.main_timeline.load_input.skin_model.get(index))
        .cloned()
        .unwrap_or_default()
}

/// `$рHоеН[i]=value`, growing the array with holes.
fn set_model(state: &mut State, hero: f64, value: f64) -> Option<()> {
    let index = crate::atom::slot(hero)?;
    let models = &mut state.main_timeline.load_input.skin_model;
    if index >= models.len() {
        models.resize(index.checked_add(1)?, CharacterValue::default());
    }
    *models.get_mut(index)? = CharacterValue::number(value);
    Some(())
}

/// A model above the highest becomes the lowest, then one under the lowest
/// the highest.
///
/// Original: block in `$еeеАAp`, game/scripts/screens/Campaign.js:64–80
fn wrap_model(state: &mut State, hero: f64, models: (f64, f64, f64, f64)) -> Option<()> {
    let (highest, past_highest, lowest, under_lowest) = models;
    if model(state, hero).to_number() > highest {
        set_model(state, hero, past_highest)?;
    }
    if model(state, hero).to_number() < lowest {
        set_model(state, hero, under_lowest)?;
    }
    Some(())
}

/// A color past the last filter of `clrs` becomes the first, then one
/// under the first the last.
///
/// Original: block in `$еeеАAp`, game/scripts/screens/Campaign.js:116–134
fn wrap_color(colors: &mut Vec<ScriptValue>, hero: f64) -> Option<()> {
    if crate::script_value::read(colors, hero).to_number() >= CLRS_LENGTH {
        crate::script_value::write(colors, hero, ScriptValue::Number(0.0))?;
    }
    if crate::script_value::read(colors, hero).to_number() < 0.0 {
        crate::script_value::write(colors, hero, ScriptValue::Number(CLRS_LENGTH - 1.0))?;
    }
    Some(())
}

/// The campaign screen's start, the block's `$HI1еoI`: the death screen
/// hides, the volumes reset, the game leaves multiplayer and custom maps,
/// the score of a level played for long enough shows (or the panel
/// hides), the award is spent, the heroes' names and the money show, the
/// fire button is released and the game is saved. `None` where
/// `update_gravitator_vol` returns `None`.
///
/// Original: `$HI1еoI`, game/scripts/screens/Campaign.js:543–1075
pub fn show_campaign(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    state.darkness_visible = false;
    state.darkness_alpha = 0.0;
    events.push(Event::Screen(ScreenEvent::HideLevelTitle));
    events.push(Event::Screen(ScreenEvent::RewindLevelTitle));
    events.push(Event::Screen(ScreenEvent::StageScaleShowAll));
    events.push(Event::Screen(ScreenEvent::StageAlignDefault));
    crate::main_timeline::screens::reset_vol(state);
    crate::gravitator_sound::update_gravitator_vol(state, world, level, events, clock)?;
    events.push(Event::Screen(ScreenEvent::StageQualityHigh));
    events.push(Event::Screen(ScreenEvent::StageFocus));
    state.force_custom_map = false;
    state.mp_mode = false;
    state.mp_spectator = false;
    state.main_timeline.load_input.match_settings = String::from(SINGLEPLAYER_CUSTOM_MAP);
    if state.fun_time_spend < SCORE_TICKS {
        state.main_timeline.camp_score_shown = Some(false);
    } else {
        show_score(state, events);
    }
    state.campaign.award = false;
    events.push(Event::Screen(ScreenEvent::CampaignHeroName(
        0.0,
        state.main_timeline.load_input.nickname.clone(),
    )));
    if state.main_timeline.has_char1 {
        events.push(Event::Screen(ScreenEvent::CampaignHeroName(
            1.0,
            PROXY_NAME.to_uppercase(),
        )));
    }
    state.is_fire_held = false;
    events.push(Event::Screen(ScreenEvent::CampaignMoneyText(
        state.campaign.cmpg_money,
    )));
    events.push(Event::Screen(ScreenEvent::CampaignScoreButtons));
    events.push(Event::SaveGame);
    Some(())
}

/// `String(str)`: the text `str` holds, `"undefined"` before it is set.
fn str_text(state: &State) -> String {
    state
        .str_value
        .as_ref()
        .map_or_else(|| String::from("undefined"), StrValue::to_text)
}

/// `str=text`.
fn set_str(state: &mut State, text: String) {
    state.str_value = Some(StrValue::Text(text));
}

/// The score of the level just played: the time it took as `h:mm:ss` in
/// `str`, the kills, headshots, damage taken and made, the shots and the
/// accuracy, then the money it gives in `i4` (none for a level finished
/// before, which the text says), saved when given.
///
/// The text starts with the time twice over (587–588): the second
/// assignment replaces the first with the same value.
///
/// Original: block in `$HI1еoI`, game/scripts/screens/Campaign.js:570–632
#[expect(
    unused_assignments,
    reason = "The original assigns the text's start twice (Campaign.js:587–588)"
)]
fn show_score(state: &mut State, events: &mut Events) {
    let (ticks_per_second, sixty, two_digits) = TIME_UNITS;
    let [
        zero,
        colon,
        paragraph,
        no_accuracy,
        percent,
        dollar,
        space,
        finished_before,
    ] = SCORE_TEXTS;
    state.xx = js_ceil(state.fun_time_spend / ticks_per_second);
    let seconds = state.xx - js_floor(state.xx / sixty) * sixty;
    set_str(state, number_to_string(seconds));
    if state.xx - js_floor(state.xx / sixty) * sixty < two_digits {
        let text = String::from(zero) + &str_text(state);
        set_str(state, text);
    }
    let minutes = js_floor(state.xx / sixty) - js_floor(state.xx / sixty / sixty) * sixty;
    let text = number_to_string(minutes) + colon + &str_text(state);
    set_str(state, text);
    if js_floor(state.xx / sixty) - js_floor(state.xx / sixty / sixty) * sixty < two_digits {
        let text = String::from(zero) + &str_text(state);
        set_str(state, text);
    }
    let hours = js_floor(state.xx / sixty / sixty);
    let text = number_to_string(hours) + colon + &str_text(state);
    set_str(state, text);
    let mut html_text = str_text(state) + paragraph;
    html_text = str_text(state) + paragraph;
    html_text += &(number_to_string(state.fun_eliminated) + paragraph);
    html_text += &(number_to_string(state.fun_headshots_made) + paragraph);
    html_text += &(number_to_string(js_round(state.fun_damage_taken)) + paragraph);
    html_text += &(number_to_string(js_round(state.fun_damage_made)) + paragraph);
    html_text += &(number_to_string(state.fun_spent_bullets) + paragraph);
    if state.fun_spent_bullets == 0.0 {
        html_text += no_accuracy;
    } else {
        let (scale, divisor) = ACCURACY_SCALE;
        let accuracy = js_round(state.fun_nice_bullets / state.fun_spent_bullets * scale) / divisor;
        html_text += &(number_to_string(accuracy) + percent);
    }
    give_money(state);
    html_text += &(String::from(dollar) + &number_to_string(state.i4) + space);
    if state.campaign.award {
        events.push(Event::SaveGame);
    } else {
        html_text += finished_before;
    }
    events.push(Event::Screen(ScreenEvent::CampaignScoreText(html_text)));
    events.push(Event::Screen(ScreenEvent::CampaignScoreCaption(
        state.campaign.cmpg_this_level,
    )));
}

/// `i4` becomes the money the level gives: a bonus without a shot, a
/// hit taken or a kill, then 8 per kill, 1 per headshot and 80 per ratio
/// of damage made to damage taken, at most 500, none unless the campaign
/// awards it. The shots and the damage taken become at least 1.
///
/// Original: block in `$HI1еoI`, game/scripts/screens/Campaign.js:600–618
fn give_money(state: &mut State) {
    let (bonus, least, per_kill, per_ratio, most) = MONEY;
    state.i4 = 0.0;
    if state.fun_spent_bullets < least
        || state.fun_damage_taken < least
        || state.fun_eliminated < least
    {
        state.i4 += bonus;
    }
    if state.fun_spent_bullets < least {
        state.fun_spent_bullets = least;
    }
    if state.fun_damage_taken < least {
        state.fun_damage_taken = least;
    }
    state.i4 += js_ceil(
        (state.fun_eliminated * per_kill + state.fun_headshots_made)
            + (state.fun_damage_made / state.fun_damage_taken) * per_ratio,
    );
    if state.i4 > most {
        state.i4 = most;
    }
    if !state.campaign.award {
        state.i4 = 0.0;
    }
}
