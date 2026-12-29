//! The server's report of a player's death, on a client
//! (`RELIABLE_PLAYER_DIES`): the killer's kills and the victim's deaths,
//! the death of a player whose client is another (its health, its death
//! line, its death trigger), the experience of the kill, the frag report
//! of the local player's kill and the kill feed's line in the chat.
use crate::atom::{World, element, slot};
use crate::contact::{Events, State, VoiceList};
use crate::experience::types;
use crate::map_load::character::CharacterRecord;
use crate::map_load::first_pass::skin_properties::SkinValue;
use crate::map_load::level::Level;
use crate::multiplayer::{NetworkClock, NetworkStop, StopKind, decode_field};
use crate::site::Site;
use alloc::format;
use alloc::string::String;
use pb2_js_number::js_floor;

/// The killer's slot of a death with no killer.
const NO_KILLER: f64 = -1.0;

/// The sources of a death that are no gun index.
mod sources {
    /// `swords`.
    pub(super) const SWORDS: f64 = crate::death::SWORDS;
    /// An explosive barrel.
    pub(super) const BARREL: f64 = -12.0;
    /// The level's logic.
    pub(super) const LEVEL_LOGIC: f64 = -13.0;
    /// `acid`.
    pub(super) const ACID: f64 = -14.0;
    /// A wall.
    pub(super) const WALL: f64 = -15.0;
    /// `no_gun`.
    pub(super) const NO_GUN: f64 = -16.0;
    /// `fell`.
    pub(super) const FELL: f64 = -17.0;
    /// `no_model`: a hand grenade.
    pub(super) const NO_MODEL: f64 = -1.0;
}

/// The limb type `head`.
const HEAD: f64 = 0.0;

/// The model of the defibrillator.
const DEFIBRILLATOR: &str = "gun_defibrillator";

/// The keys the handler adds to the logged message's details.
mod details {
    /// `killer_login`.
    pub(super) const KILLER_LOGIN: &str = "killer_login";
    /// `killer_nickname`.
    pub(super) const KILLER_NICKNAME: &str = "killer_nickname";
    /// `victim_login`.
    pub(super) const VICTIM_LOGIN: &str = "victim_login";
    /// `victim_nickname`.
    pub(super) const VICTIM_NICKNAME: &str = "victim_nickname";
    /// `damage_source`.
    pub(super) const DAMAGE_SOURCE: &str = "damage_source";
    /// `damaged_limb_type`.
    pub(super) const DAMAGED_LIMB_TYPE: &str = "damaged_limb_type";
    /// A detail of nobody.
    pub(super) const NOBODY: &str = "-";
}

/// The chat line of a death at a slot with no player, around the slot.
const NO_PLAYER: (&str, &str) = (
    "Error: Player at slot ",
    " dies, but there is no player at that slot. Report?",
);

/// The font tags that color the kill feed's line.
mod colors {
    /// The local player died, or a teammate killed the victim.
    pub(super) const RED: &str = "<font color=\"#FF4444\">";
    /// A teammate of the local player died.
    pub(super) const DARK_RED: &str = "<font color=\"#a61b1b\">";
    /// The local player killed an enemy.
    pub(super) const GREEN: &str = "<font color=\"#44FF44\">";
    /// An enemy of the local player died.
    pub(super) const DARK_GREEN: &str = "<font color=\"#207933\">";
    /// The end of a color.
    pub(super) const END: &str = "</font>";
}

/// The killer's name of a death with no killer.
const NOTHING: &str = "nothing";

/// `<`, which names show as `&lt;`.
const LESS_THAN: (&str, &str) = ("<", "&lt;");

/// The name a source of a death gives: [`sources`] by name, else the
/// model of the gun of that index, else this.
const UNKNOWN_SOURCE: &str = "Unknown source";

/// `source==="wave"`: the source is a number, never strictly equal to a
/// text.
const SOURCE_IS_WAVE: bool = false;

/// `display_chat` from which every kill shows, and from which the local
/// player's own show.
const DISPLAY_CHAT: (f64, f64) = (2.0, 1.0);

/// Where a death's handling stopped: the exception a callee recorded
/// (the original throws there), else a callee that stopped.
fn stopped(state: &mut State) -> NetworkStop {
    match crate::thrown::catch(state) {
        Some(exception) => NetworkStop::new(StopKind::Throws, exception.site),
        None => NetworkStop::new(StopKind::Callee, Site::PlayerDies),
    }
}

/// A callee that found no value it needs.
const CALLEE: NetworkStop = NetworkStop::new(StopKind::Callee, Site::PlayerDies);

/// The character at the slot `index`: `mens[index]` when it is one.
fn character_at(world: &World, index: f64) -> Option<usize> {
    slot(index).filter(|at| *at < world.mens.len())
}

/// The character's properties the record keeps.
fn record(level: &Level, index: usize) -> Result<&CharacterRecord, NetworkStop> {
    level.characters.get(index).ok_or(CALLEE)
}

/// The character's properties the record keeps, to change.
fn record_mut(level: &mut Level, index: usize) -> Result<&mut CharacterRecord, NetworkStop> {
    level.characters.get_mut(index).ok_or(CALLEE)
}

/// The team of the character at `index`.
fn team(world: &World, index: usize) -> Result<f64, NetworkStop> {
    world
        .mens
        .get(index)
        .map(|player| player.team)
        .ok_or(CALLEE)
}

/// A name as the chat shows it: `name.split("<").join("&lt;")`.
fn escaped(name: &str) -> String {
    let (less_than, entity) = LESS_THAN;
    name.replace(less_than, entity)
}

/// `RELIABLE_PLAYER_DIES` on a client: the victim, killer, limb, source,
/// line number, kills and deaths of `parts`. The logged message
/// (`is_logged`) gets the killer's and the victim's login and nickname,
/// the source and the limb; the killer takes its kills and the victim its
/// deaths. A victim no player is a chat line; else another client's
/// victim dies ([`die_remotely`]), the page forgets both players' info
/// text later, a killer at a slot above 0 gains potential as an
/// experience source, the kill feed's color and the kill's experience
/// follow from who died and who killed ([`feed_color`]), and the line
/// ([`kill_feed_text`]) shows in the chat as `display_chat` lets it.
///
/// # Errors
/// [`NetworkStop`] where the original throws (a field read past the
/// message's end, a player's property of a slot with no player, a voice
/// with no lists, the acid's name `undefined`) or a translated callee
/// stops.
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
pub(crate) fn player_dies(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    parts: &[String],
    is_logged: bool,
    clock: &mut impl NetworkClock,
) -> Result<(), NetworkStop> {
    let field = |at: usize| decode_field(parts.get(at).map(String::as_str));
    let victim = field(1)?;
    let killer = field(2)?;
    let limb = field(3)?;
    let source = field(4)?;
    let killer_player = if killer == NO_KILLER {
        None
    } else {
        character_at(world, killer)
    };
    let victim_player = character_at(world, victim);
    if is_logged {
        log_details(state, level, (killer_player, victim_player), (source, limb))?;
    }
    if let Some(index) = killer_player {
        record_mut(level, index)?.kills = field(6)?;
    }
    if let Some(index) = victim_player {
        record_mut(level, index)?.deaths = field(7)?;
    }
    let Some(victim_index) = victim_player else {
        let (before, after) = NO_PLAYER;
        let slot_text = crate::number_text::number_to_string(victim);
        let text = format!("{before}{slot_text}{after}");
        return crate::chat_message::chat_new_message(state, events, &text)
            .ok_or_else(|| stopped(state));
    };
    if victim != state.mp_myid || state.mp_spectator {
        let is_dead = world.mens.get(victim_index).ok_or(CALLEE)?.dead;
        if !is_dead {
            die_remotely(
                state,
                world,
                level,
                events,
                (victim, victim_index, killer),
                clock,
            )?;
        }
    }
    let count = field(5)?;
    crate::experience::maybe_info_update_for(state, world, victim);
    crate::experience::maybe_info_update_for(state, world, killer);
    if killer > 0.0 {
        let Some(index) = character_at(world, killer) else {
            return Err(NetworkStop::new(StopKind::Throws, Site::ExpSourceValue));
        };
        crate::experience::give_potential_exp_source_value(record_mut(level, index)?, 1.0);
    }
    let mut color = feed_color(
        state,
        world,
        level,
        events,
        (victim, victim_index, killer),
        (source, limb),
        clock,
    )?;
    let killer_name = killer_name(world, level, (victim, victim_index, killer))?;
    let mut text = kill_feed_text(
        state,
        world,
        level,
        (victim, victim_index, killer, &killer_name),
        (source, limb, count),
    )?;
    add_killer(
        world,
        (victim, victim_index, killer, &killer_name),
        count,
        &mut text,
        &mut color,
    )?;
    let mut end = "";
    if !color.is_empty() {
        end = colors::END;
    }
    let line = format!("{color}{text}{end}");
    if level.show_frag_messages {
        let (every, own) = DISPLAY_CHAT;
        let display_chat = state.chat.display_chat;
        let is_own = killer == state.mp_myid || victim == state.mp_myid;
        if display_chat >= every || (display_chat >= own && is_own) {
            crate::chat_message::chat_new_message(state, events, &line)
                .ok_or_else(|| stopped(state))?;
        }
    }
    Ok(())
}

/// The logged message's details: the killer's and the victim's login and
/// nickname (`-` for no player), the source and the limb.
fn log_details(
    state: &mut State,
    level: &Level,
    (killer, victim): (Option<usize>, Option<usize>),
    (source, limb): (f64, f64),
) -> Result<(), NetworkStop> {
    let text_of = |player: Option<usize>, read: fn(&CharacterRecord) -> String| {
        player.map_or(
            Ok(SkinValue::Text(String::from(details::NOBODY))),
            |index| record(level, index).map(|found| SkinValue::Text(read(found))),
        )
    };
    let login = |found: &CharacterRecord| found.login_name.clone();
    let nickname = |found: &CharacterRecord| found.nickname.clone();
    let written = [
        (details::KILLER_LOGIN, text_of(killer, login)?),
        (details::KILLER_NICKNAME, text_of(killer, nickname)?),
        (details::VICTIM_LOGIN, text_of(victim, login)?),
        (details::VICTIM_NICKNAME, text_of(victim, nickname)?),
        (details::DAMAGE_SOURCE, SkinValue::Number(source)),
        (details::DAMAGED_LIMB_TYPE, SkinValue::Number(limb)),
    ];
    let entry = state.multiplayer.message_log.last_mut().ok_or(CALLEE)?;
    for (key, value) in written {
        entry.set_detail(key, value);
    }
    Ok(())
}

/// The death of a player another client plays, not dead yet: its health
/// goes to 0, it says a death line of its voice, and its death trigger
/// runs with it as the initiator and `killer` as the killer.
fn die_remotely(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    (victim, index, killer): (f64, usize, f64),
    clock: &mut impl NetworkClock,
) -> Result<(), NetworkStop> {
    let player = world.mens.get_mut(index).ok_or(CALLEE)?;
    if player.hea > 0.0 {
        player.hea = 0.0;
    }
    if !player.voice_held.has_lists() {
        return Err(NetworkStop::new(StopKind::Throws, Site::PlayerDiesVoice));
    }
    let lines = player.voice_death_lines;
    if lines > 0.0 {
        let draw = state.random().ok_or(CALLEE)?;
        let line = js_floor(draw * lines);
        let time = clock.timer();
        crate::positioned_sound::say(
            state,
            world,
            events,
            (victim, VoiceList::Death, line),
            time,
            crate::positioned_sound::Speech::Always,
        )
        .ok_or_else(|| stopped(state))?;
    }
    let ondeath = world.mens.get(index).ok_or(CALLEE)?.ondeath.clone();
    if ondeath.is_not_strictly_minus_one() {
        state.trigger_player_initiator = victim;
        state.trigger_player_killer = killer;
        let shared = core::cell::RefCell::new(clock);
        let read = || shared.borrow_mut().timer();
        let performance = || shared.borrow_mut().performance_now();
        let ran = crate::trigger::exec_trigger(
            &mut crate::trigger::Game {
                state,
                world,
                level,
                events,
                clock: crate::trigger::Clock(&read, Some(&performance)),
            },
            &ondeath,
        );
        if ran.is_none() {
            return Err(stopped(state));
        }
    }
    Ok(())
}

/// The kill feed's color, after what the death means to the local
/// player: its own death (counted, and an experience task in the app),
/// a teammate's, an enemy's it killed ([`killed_by_me`]) or another
/// enemy's.
///
/// # Errors
/// [`NetworkStop`] where there is no local player (the original reads
/// its team) or a callee stops.
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
fn feed_color(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    (victim, victim_index, killer): (f64, usize, f64),
    (source, limb): (f64, f64),
    clock: &mut impl NetworkClock,
) -> Result<&'static str, NetworkStop> {
    if victim == state.mp_myid {
        state.mp_real_deaths += 1.0;
        if state.mp_app {
            crate::limb_break::exp_task(events, types::DEATH_IN_APPROVED);
        }
        return Ok(colors::RED);
    }
    let Some(me) = character_at(world, state.mp_myid) else {
        return Err(NetworkStop::new(StopKind::Throws, Site::PlayerDiesTeam));
    };
    if team(world, victim_index)? == team(world, me)? {
        return Ok(colors::DARK_RED);
    }
    if killer == state.mp_myid {
        killed_by_me(
            state,
            world,
            level,
            events,
            (victim_index, me),
            (source, limb),
            clock,
        )?;
        return Ok(colors::GREEN);
    }
    Ok(colors::DARK_GREEN)
}

/// The local player killed the victim: an enemy player of an app match
/// that can still give experience gives the experience of the kill's
/// kind, of a kill without legs, of a kill in midair (both of the lines
/// from beside the victim's toe down to the left and to the right are
/// clear) and of a longer streak of kills; one that cannot is an idle
/// kill; a teammate player is a teammate's kill. Then the frag report.
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
fn killed_by_me(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    (victim_index, me): (usize, usize),
    (source, limb): (f64, f64),
    clock: &mut impl NetworkClock,
) -> Result<(), NetworkStop> {
    let is_enemy = team(world, victim_index)? != team(world, me)?;
    let is_app_player =
        state.mp_app && state.mp_mode && world.mens.get(victim_index).ok_or(CALLEE)?.isplayer;
    if is_enemy {
        if is_app_player {
            if crate::experience::player_can_give_exp(record_mut(level, victim_index)?) {
                crate::limb_break::exp_task(events, kill_type(world, source, limb));
                if world.mens.get(me).ok_or(CALLEE)?.brk_legs {
                    crate::limb_break::exp_task(events, types::KILL_WITHOUT_LEGS);
                }
                let toe = world.mens.get(victim_index).ok_or(CALLEE)?.b_toe;
                let toe_horizontal = element(&world.atoms.ax, toe).unwrap_or(f64::NAN);
                let toe_vertical = element(&world.atoms.ay, toe).unwrap_or(f64::NAN);
                if clear_below(state, (toe_horizontal, toe_vertical), -1.0)? {
                    if clear_below(state, (toe_horizontal, toe_vertical), 1.0)? {
                        crate::limb_break::exp_task(events, types::KILL_MIDAIR);
                    }
                }
                count_streak(state, events);
            } else {
                crate::limb_break::exp_task(events, types::AFK_KILL);
            }
        }
    } else if is_app_player {
        crate::limb_break::exp_task(events, types::KILL_TEAMMATE);
    }
    let is_teammate = team(world, victim_index)? == team(world, me)?;
    let target = crate::atom::index_value(victim_index).ok_or(CALLEE)?;
    crate::frag_report::frag_report(state, world, events, (is_teammate, target), &mut || {
        clock.timer()
    })
    .ok_or_else(|| stopped(state))
}

/// One more kill in a row: a streak longer than the longest so far is
/// the longest and an experience task.
fn count_streak(state: &mut State, events: &mut Events) {
    state.mp_kills_in_a_row += 1.0;
    if state.mp_kills_in_a_row > state.mp_kills_in_a_row_top {
        state.mp_kills_in_a_row_top = state.mp_kills_in_a_row;
        crate::limb_break::exp_task(events, types::STREAK);
    }
}

/// The offsets of the midair test's line from the toe: its start beside
/// the toe, its end beside and below.
const MIDAIR_LINE: (f64, f64, f64) = (5.0, 50.0, 200.0);

/// Whether the line from beside the toe (`side` -1 left, 1 right) down to
/// the side is clear of walls and doors.
fn clear_below(state: &mut State, toe: (f64, f64), side: f64) -> Result<bool, NetworkStop> {
    let (start, end, depth) = MIDAIR_LINE;
    let (horizontal, vertical) = toe;
    crate::trace::trace_line_f_nopushers(
        state,
        horizontal + side * start,
        vertical,
        horizontal + side * end,
        vertical + depth,
        crate::trace::ThinRectangles::Test,
    )
    .ok_or(CALLEE)
}

/// The experience type of the local player's kill: by grenade, by a wall,
/// acid or falling, by the defibrillator, by swords, else a headshot or a
/// plain kill.
fn kill_type(world: &World, source: f64, limb: f64) -> f64 {
    if source == sources::NO_MODEL {
        return types::KILL_USING_GRENADE;
    }
    let is_surroundings = source == sources::NO_GUN
        || source == sources::FELL
        || source == sources::WALL
        || source == sources::BARREL
        || source == sources::LEVEL_LOGIC
        || source == sources::ACID;
    if is_surroundings {
        return types::KILL_USING_WALL_OR_ACID;
    }
    let is_defibrillator = gun_model(world, source).is_some_and(|model| model == DEFIBRILLATOR);
    if is_defibrillator {
        return types::KILL_WITH_DEFIBRILLATOR;
    }
    if source == sources::SWORDS {
        return types::KILL_USING_SWORDS;
    }
    if limb == HEAD {
        return types::KILL_WITH_HEADSHOT;
    }
    types::KILL_IN_APPROVED
}

/// The model of the gun of index `source`, where `guns[source]` is one.
fn gun_model(world: &World, source: f64) -> Option<&str> {
    world.guns.get(slot(source)?).map(|gun| gun.model.as_str())
}

/// The name of a death's source (`switch(source)`): the named sources,
/// else the model of the gun of that index, else [`UNKNOWN_SOURCE`].
#[expect(clippy::float_cmp, reason = "The original's cases compare strictly")]
fn source_name(world: &World, source: f64) -> String {
    let named = [
        (sources::SWORDS, "swords"),
        (sources::BARREL, "barrel"),
        (sources::LEVEL_LOGIC, "level logic"),
        (sources::ACID, "acid"),
        (sources::WALL, "wall"),
        (sources::NO_GUN, "nothing"),
        (sources::NO_MODEL, "item_grenade"),
    ];
    for (case, name) in named {
        if source == case {
            return String::from(name);
        }
    }
    let mut name = String::from(UNKNOWN_SOURCE);
    if let Some(model) = gun_model(world, source) {
        name = String::from(model);
    }
    name
}

/// Which of `cases` lines `number` picks: the first `case` with
/// `number===case` (NaN picks none, -0 picks 0).
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
fn case_of(number: f64, cases: u8) -> Option<u8> {
    (0..cases).find(|case| number == f64::from(*case))
}

/// The kill feed's text by the source: a suicide or a death by nothing,
/// a fall out of bounds, a wall, a barrel, the level's logic, acid, a
/// teammate's or an enemy's kill (by swords, else by the gun, with a
/// headshot named), else a death. A line is picked by the message's line
/// number; with no case picked the text stays empty.
///
/// # Errors
/// [`NetworkStop`] where the original throws: the killer's slot has no
/// player, the acid's name is `undefined`.
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
fn kill_feed_text(
    state: &State,
    world: &World,
    level: &Level,
    (victim, victim_index, killer, killer_name): (f64, usize, f64, &str),
    (source, limb, count): (f64, f64, f64),
) -> Result<String, NetworkStop> {
    let victim_name = escaped(&record(level, victim_index)?.nickname);
    let mut text = String::new();
    let is_unarmed =
        (source == sources::NO_GUN || victim == killer) && killer != NO_KILLER && killer != victim;
    if is_unarmed {
        if victim == killer {
            if let Some(case) = case_of(count % 4.0, 4) {
                text = suicide_line(case, &victim_name);
            }
        } else {
            text = format!("{victim_name} died");
        }
    } else if source == sources::FELL {
        text = format!("{victim_name} flew out of bounds");
    } else if source == sources::WALL {
        if let Some(case) = case_of(count % 30.0, 30) {
            text = wall_line(case, &victim_name, &state.map_id);
        }
    } else if source == sources::BARREL {
        if let Some(case) = case_of(count % 3.0, 3) {
            text = barrel_line(case, &victim_name);
        }
    } else if source == sources::LEVEL_LOGIC {
        text = format!("{victim_name} has died due to unexpected circumstances");
    } else if source == sources::ACID {
        if let Some(case) = case_of(count % 5.0, 5) {
            text = acid_line(case, &victim_name, state.tooltip.acid_name.as_deref())?;
        }
    } else if killer != NO_KILLER {
        let Some(killer_index) = character_at(world, killer) else {
            return Err(NetworkStop::new(
                StopKind::Throws,
                Site::PlayerDiesKillerTeam,
            ));
        };
        if team(world, victim_index)? == team(world, killer_index)? {
            text = teammate_line((victim, killer), killer_name, &victim_name);
        } else if source == sources::SWORDS {
            text = sword_line(count % 2.0, killer_name, &victim_name);
        } else if SOURCE_IS_WAVE {
            text = format!("{killer_name} eliminated {victim_name}");
        } else {
            let model = source_name(world, source);
            let gun_name = crate::gun_name::gun_model_to_gun_name(&model);
            text = format!("{killer_name} eliminated {victim_name} via {gun_name}");
            if limb == HEAD {
                text.push_str(" [ Headshot ]");
            }
        }
    } else {
        text = format!("{victim_name} died");
    }
    Ok(text)
}

/// The killer's name in the kill feed: the victim's own for a suicide,
/// [`NOTHING`] with no killer.
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
fn killer_name(
    world: &World,
    level: &Level,
    (victim, victim_index, killer): (f64, usize, f64),
) -> Result<String, NetworkStop> {
    if killer == NO_KILLER {
        return Ok(String::from(NOTHING));
    }
    if victim == killer {
        return Ok(escaped(&record(level, victim_index)?.nickname));
    }
    let Some(index) = character_at(world, killer) else {
        return Err(NetworkStop::new(
            StopKind::Throws,
            Site::PlayerDiesKillerName,
        ));
    };
    Ok(escaped(&record(level, index)?.nickname))
}

/// The killer the text does not name yet: a teammate's kill names it
/// (and turns the line red), an enemy's adds it in one of six ways by
/// the line number.
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
fn add_killer(
    world: &World,
    (victim, victim_index, killer, killer_name): (f64, usize, f64, &str),
    count: f64,
    text: &mut String,
    color: &mut &'static str,
) -> Result<(), NetworkStop> {
    if killer == NO_KILLER || killer == victim {
        return Ok(());
    }
    let Some(killer_index) = character_at(world, killer) else {
        return Err(NetworkStop::new(
            StopKind::Throws,
            Site::PlayerDiesKillerTeamAgain,
        ));
    };
    if team(world, victim_index)? == team(world, killer_index)? {
        if !text.contains(killer_name) {
            *text = format!("{text} because of its teammate {killer_name}");
        }
        *color = colors::RED;
    } else if !text.contains(killer_name) {
        if let Some(case) = case_of(count % 6.0, 6) {
            *text = blame_line(case, text, killer_name);
        }
    }
    Ok(())
}

/// A teammate's kill's line, or a suicide's (the victim's slot is the
/// killer's).
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
fn teammate_line((victim_slot, killer_slot): (f64, f64), killer: &str, victim: &str) -> String {
    if victim_slot == killer_slot {
        return format!("{killer} killed itself");
    }
    format!("{killer} killed its teammate {victim}")
}

/// A swords kill's line, by `count%2`.
fn sword_line(case: f64, killer: &str, victim: &str) -> String {
    if case == 0.0 {
        return format!("{killer} sliced {victim}");
    }
    format!("{killer} cut {victim}")
}

/// A suicide's line.
fn suicide_line(case: u8, victim: &str) -> String {
    match case {
        0 => format!("{victim} suicided"),
        1 => format!("{victim} killed itself"),
        2 => format!("{victim} become a victim of itself"),
        _ => format!("{victim} made a mistake"),
    }
}

/// A barrel's line.
fn barrel_line(case: u8, victim: &str) -> String {
    match case {
        0 => format!("{victim} hugs an explosive barrel"),
        1 => format!("{victim} has been blown up by explosive barrel"),
        _ => format!("{victim} has lost to explosive barrel"),
    }
}

/// An acid's line, with the acid's name in lower case.
///
/// # Errors
/// [`NetworkStop`] where the line reads the acid's name and it is
/// `undefined` (the original calls its `toLowerCase`).
fn acid_line(case: u8, victim: &str, acid_name: Option<&str>) -> Result<String, NetworkStop> {
    if case == 0 {
        return Ok(format!("{victim} dissolved"));
    }
    let Some(name) = acid_name else {
        return Err(NetworkStop::new(StopKind::Throws, Site::PlayerDiesAcid));
    };
    let acid = name.to_lowercase();
    Ok(match case {
        1 => format!("{victim} drank {acid}"),
        2 => format!("{victim} has studied the properties of {acid}"),
        3 => format!("{victim} bathed in {acid}"),
        _ => format!("{victim} tried {acid} on taste"),
    })
}

/// The killer added to an enemy kill's line.
fn blame_line(case: u8, text: &str, killer: &str) -> String {
    match case {
        0 => format!("{text} thanks to {killer}"),
        1 => format!("{text} because of {killer}"),
        2 => format!("{text} due to {killer}'s harmful influence"),
        3 => format!("{text}, which is all {killer}'s fault"),
        4 => format!("{text} and {killer} is to blame"),
        _ => format!("{killer} did something and then {text}"),
    }
}

/// A wall's line.
fn wall_line(case: u8, victim: &str, map_id: &str) -> String {
    match case {
        0 => format!("{victim} killed itself against the wall"),
        1 => format!("{victim} rushed too fast"),
        2 => format!("{victim} tried to go glitch through the wall"),
        3 => format!("{victim} smeared on the wall"),
        4 => format!("{victim}'s new form of abstract art is... questionable"),
        5 => format!("The wall has won against {victim} in an unfair fight."),
        6 => format!("{victim} forgot its parachute"),
        7 => format!("{victim} almost goes through the wall"),
        8 => format!("{victim} met the wall at high speed"),
        9 => format!("{victim}'s guts now adorn the wall"),
        10 => format!("{victim} flew into the wall"),
        11 => format!("{victim} has been attacked by a wall"),
        12 => format!("{victim} met the wall like its fate"),
        13 => format!("{victim}'s flight plan took an unexpected detour"),
        14 => format!("{victim} fell painfully"),
        15 => format!("{victim} has been hammered like a nail"),
        16 => format!("{victim} did a faceplant"),
        17 => format!("{victim} couldn't break through the wall"),
        18 => format!("{victim} smacks into a wall"),
        19 => format!("Wall was much stronger than {victim}'s unstoppable force"),
        20 => format!("{victim} is now one with the wall"),
        21 => format!("{victim} decided to do a little impromptu wall art"),
        22 => format!("{victim} has had enough"),
        23 => format!("{victim} goes for a nap"),
        24 => format!("{victim} goes on a speed date with a wall"),
        25 => format!("{victim} leaves a huge spot on a wall"),
        26 => format!("{victim} is no match for {} walls", map_maker(map_id)),
        27 => format!("{victim}'s attempt at flight was a masterpiece of chaos theory"),
        28 => format!("{victim} discovers fall damage"),
        _ => format!("That grotesque splatter was {victim}"),
    }
}

/// The map maker's name in a wall's line: the map id up to its first `-`,
/// possessive (`'` after an `s`, else `'s`), its first UTF-16 unit in
/// upper case.
///
/// # Quirk
/// The original reads it in a `try` whose `catch` (the error reported,
/// `map maker's` taken) is a `dead_candidate`: `map_id` is a text, whose
/// `split`, `charAt`, `toUpperCase` and `substr` do not throw.
fn map_maker(map_id: &str) -> String {
    let mut maker = String::from(map_id.split('-').next().unwrap_or_default());
    if maker.ends_with('s') {
        maker.push('\'');
    } else {
        maker.push_str("'s");
    }
    let mut characters = maker.chars();
    let Some(first) = characters.next() else {
        return maker;
    };
    if first.len_utf16() > 1 {
        return maker;
    }
    let mut upper: String = first.to_uppercase().collect();
    upper.push_str(characters.as_str());
    upper
}
