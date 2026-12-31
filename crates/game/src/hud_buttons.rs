//! `HUD.make_coop_timer`: the multiplayer HUD's co-op timer and team
//! buttons, remade where the level starts and where the server changes the
//! teams' scores. The buttons' clips, places and listeners are display
//! ([`Event::TeamButtonsCleared`], [`Event::CoopTimerMade`],
//! [`Event::TeamButtonMade`]); this module keeps what the HUD's code reads
//! again: the timer, the buttons in the map's order with their texts,
//! colours and frames, the widest caption and the two buttons of the
//! second reduced mode.
use crate::atom::{World, slot};
use crate::contact::{Event, Events, State};
use crate::frame_close::{CoopTimer, TeamButton};
use crate::map_load::first_pass::skin_properties::SkinValue;
use crate::site::Site;
use alloc::string::String;
use alloc::vec::Vec;

/// Where the remaking of the buttons ends before its last statement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HudStop {
    /// The original throws at this place.
    Thrown(Site),
    /// The original reaches this place, which is not translated.
    Untranslated(Site),
}

/// The game mode with no team buttons, `first_reduced_mode`.
const FIRST_REDUCED_MODE: f64 = 1.0;

/// The game mode whose buttons are the players' teams, `team_mode`.
const TEAM_MODE: f64 = 2.0;

/// The game mode whose buttons are the blue and red teams,
/// `second_reduced_mode`.
const SECOND_REDUCED_MODE: f64 = 3.0;

/// The blue and red teams of the second reduced mode.
const BLUE_AND_RED: (f64, f64) = (13.0, 12.0);

/// The blue and red teams' button colours.
const BLUE_AND_RED_COLORS: (&str, &str) = ("#66C1FD", "#FF0000");

/// The team of a player not placed yet, which has no button.
const PENDING_TEAM: f64 = -123.0;

/// The co-op timer's and a team without a colour's text colour.
const WHITE: &str = "#ffffff";

/// The text after a team's name in its caption.
const CAPTION_END: &str = ":";

/// The local player's team's button frame, and any other's.
const BUTTON_FRAMES: (f64, f64) = (3.0, 1.0);

/// The seconds the co-op timer showed where the interface is remade.
const SECONDS_UNSEEN: f64 = -1.0;

/// The key of the match details' teams' scores.
const TEAM_SCORES: &str = "team_scores";

/// `HUD.make_coop_timer()`: the button layer loses its children and the
/// co-op timer is gone; in a match a new timer shows (its seconds unseen)
/// and updates ([`crate::frame_close::update_coop_timer`]); past the first
/// reduced mode the team buttons are remade, one per team of a player in
/// the team mode (a stand-in player's or a character's, not one listed
/// only nor pending), the blue and red ones in the second reduced mode;
/// their visibility updates ([`crate::frame_close::update_team_buttons`]);
/// where the widest caption changed the HUD is made again with it and
/// the timer updates once more. `clock` is `Date.now()`.
///
/// # Errors
/// [`HudStop::Thrown`] where the original throws: the timer's update with
/// no match details, the scores read with no match details or no teams'
/// scores. [`HudStop::Untranslated`] where a stand-in player holds the
/// slot (its team is not kept) and where the timer's update stops.
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
pub fn make_coop_timer(
    state: &mut State,
    world: &World,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Result<(), HudStop> {
    events.push(Event::TeamButtonsCleared);
    for button in &mut state.frame_close.team_buttons {
        button.removed = true;
    }
    state.frame_close.coop_timer = None;
    if !state.mp_mode {
        return Ok(());
    }
    state.frame_close.coop_timer_seconds = SECONDS_UNSEEN;
    state.frame_close.coop_timer = Some(CoopTimer {
        has_parent: true,
        visible: true,
        text: String::new(),
        color: String::from(WHITE),
    });
    events.push(Event::CoopTimerMade);
    update_timer(state, events, clock)?;
    if state.game_mode == FIRST_REDUCED_MODE {
        return Ok(());
    }
    state.frame_close.team_button_refs = (None, None);
    state.frame_close.team_buttons = Vec::new();
    let mut widest = 0.0;
    if state.game_mode == TEAM_MODE {
        let mut index = 0.0;
        while index < state.slots_total {
            let is_placeholder = slot(index)
                .and_then(|found| {
                    state
                        .main_timeline
                        .level_start
                        .placeholder_players
                        .get(found)
                        .map(Option::is_some)
                })
                .unwrap_or(false);
            if is_placeholder {
                return Err(HudStop::Untranslated(Site::MakeCoopTimerPlaceholder));
            }
            let player = slot(index).and_then(|found| world.mens.get(found));
            if let Some(player) = player
                && !player.list_only
            {
                let team = player.team;
                if team != PENDING_TEAM {
                    add_button(state, world, events, team, &mut widest)?;
                }
            }
            index += 1.0;
        }
    }
    if state.game_mode == SECOND_REDUCED_MODE {
        let (blue, red) = BLUE_AND_RED;
        add_button(state, world, events, blue, &mut widest)?;
        add_button(state, world, events, red, &mut widest)?;
    }
    crate::frame_close::update_team_buttons(state, events);
    if widest != state.frame_close.widest_team_caption {
        state.frame_close.widest_team_caption = widest;
        make_coop_timer(state, world, events, clock)?;
        update_timer(state, events, clock)?;
    }
    Ok(())
}

/// `HUD.update_coop_timer()`, its stops as the HUD's.
fn update_timer(
    state: &mut State,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Result<(), HudStop> {
    if crate::frame_close::update_coop_timer(state, events, clock).is_some() {
        return Ok(());
    }
    match crate::thrown::catch(state) {
        Some(exception) => Err(HudStop::Thrown(exception.site)),
        None => Err(HudStop::Untranslated(Site::MakeCoopTimerTimer)),
    }
}

/// The inner `add_team_button(team)`: a team with no button yet gets
/// one, in the button colour of its team (white for none; the blue and
/// red teams their own), with mouse over and out listeners (so the page
/// runs the mouse's listeners at the next tick), its caption the team's short name, its score
/// the match's score of the team or 0, its frame 3 where it is the local
/// player's team; in the second reduced mode the blue and red buttons are
/// kept; the widest caption grows to the button's measured caption
/// ([`caption_width`]).
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
fn add_button(
    state: &mut State,
    world: &World,
    events: &mut Events,
    team: f64,
    widest: &mut f64,
) -> Result<(), HudStop> {
    let buttons = &state.frame_close.team_buttons;
    if buttons.iter().any(|button| same_key(button.team, team)) {
        return Ok(());
    }
    let (blue, red) = BLUE_AND_RED;
    let (blue_color, red_color) = BLUE_AND_RED_COLORS;
    let mut color = crate::multiplayer::teams::team_color(team).unwrap_or(WHITE);
    if team == blue {
        color = blue_color;
    }
    if team == red {
        color = red_color;
    }
    let mut caption = crate::multiplayer::teams::team_name(team, true);
    caption.push_str(CAPTION_END);
    let place = state.frame_close.team_buttons.len();
    if state.game_mode == SECOND_REDUCED_MODE {
        if team == blue {
            state.frame_close.team_button_refs.0 = Some(place);
        }
        if team == red {
            state.frame_close.team_button_refs.1 = Some(place);
        }
    }
    let (own_frame, other_frame) = BUTTON_FRAMES;
    state.frame_close.team_buttons.push(TeamButton {
        team,
        caption: caption.clone(),
        caption_width: 0.0,
        color: String::from(color),
        score: SkinValue::Undefined,
        frame: other_frame,
        visible: true,
        removed: false,
    });
    events.push(Event::TeamButtonMade(place));
    state.schedule_mouse_move_event = true;
    let score = team_score(state, team)?;
    let missing = HudStop::Untranslated(Site::MakeCoopTimerMeasure);
    state
        .frame_close
        .team_buttons
        .get_mut(place)
        .ok_or(missing)?
        .score = score;
    let own_team = slot(state.mp_myid)
        .and_then(|found| world.mens.get(found))
        .map(|player| player.team);
    if own_team == Some(team) {
        state
            .frame_close
            .team_buttons
            .get_mut(place)
            .ok_or(missing)?
            .frame = own_frame;
    }
    let caption_width = caption_width(state, &caption).ok_or(missing)?;
    state
        .frame_close
        .team_buttons
        .get_mut(place)
        .ok_or(missing)?
        .caption_width = caption_width;
    if caption_width > *widest {
        *widest = caption_width;
    }
    Ok(())
}

/// The size of a team button's text, before the text quality scale.
const CAPTION_SIZE: f64 = 9.0;

/// The font after the size in a team button's text fields.
const CAPTION_FONT: &str = "px EuropeExt";

/// The width a team button's caption field measures (`(bounds.x2 -
/// bounds.x1) * scaleX`): the field's font is its size times the text
/// quality scale in the page's font, it is right aligned and scaled down
/// by the text quality scale, and its graphics' bounds are those its
/// `writeText` of `caption` measured with the graphics' canvas context
/// ([`pb2_text::WebFonts::field_bounds`]). `None` for a font the page
/// does not load.
fn caption_width(state: &State, caption: &str) -> Option<f64> {
    let quality = state.render_resolution.text_quality_scale();
    let mut font = crate::number_text::number_to_string(CAPTION_SIZE * quality);
    font.push_str(CAPTION_FONT);
    let mut fonts = pb2_text::WebFonts::default();
    let (left, _, right, _) = fonts.field_bounds(caption, &font, pb2_text::Align::Right)?;
    Some((right - left) * (1.0 / quality))
}

/// Two keys of the buttons' map are the same key: `SameValueZero`.
#[expect(clippy::float_cmp, reason = "SameValueZero compares exactly")]
fn same_key(first: f64, second: f64) -> bool {
    first.to_bits() == second.to_bits() || first == second || (first.is_nan() && second.is_nan())
}

/// `match_details.team_scores[team]||0`: the score the button shows.
///
/// # Errors
/// [`HudStop::Thrown`] with no match details or no teams' scores.
fn team_score(state: &State, team: f64) -> Result<SkinValue, HudStop> {
    let thrown = HudStop::Thrown(Site::MakeCoopTimerScores);
    let details = state.multiplayer.match_details.as_ref().ok_or(thrown)?;
    let scores = details.get(TEAM_SCORES);
    let key = crate::number_text::number_to_string(team);
    let score = match scores {
        SkinValue::Object(fields) => fields
            .iter()
            .find(|(found, _)| *found == key)
            .map_or(SkinValue::Undefined, |(_, value)| value.clone()),
        SkinValue::Array(elements) => slot(team)
            .and_then(|index| elements.get(index))
            .cloned()
            .unwrap_or(SkinValue::Undefined),
        SkinValue::Undefined | SkinValue::Null => return Err(thrown),
        SkinValue::Number(_) | SkinValue::Boolean(_) | SkinValue::Text(_) => {
            return Err(HudStop::Untranslated(Site::MakeCoopTimerScores));
        }
    };
    if score.is_truthy() {
        return Ok(score);
    }
    Ok(SkinValue::Number(0.0))
}

/// A button's score as its score field's `text` getter reads it: the
/// value set as text, or empty where it is falsy.
#[must_use]
pub fn score_text(score: &SkinValue) -> String {
    if !score.is_truthy() {
        return String::new();
    }
    score.to_text()
}
