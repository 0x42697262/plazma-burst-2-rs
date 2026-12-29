//! `start_new_round`: a match starts a new round when the server moves
//! the co-op state from its first to its second state
//! ([`crate::multiplayer::match_update`]). The atoms and constraints go
//! back to their count at the map's start, the barrels are made again
//! from the map's start barrels, the lamps come back on, the bots and the
//! local player go back to their start, the doors, triggers and timers to
//! their starting values and the guns to their places, the projectiles
//! are disposed of, the ledges let go and the triggers that run at the
//! start run again.
use crate::atom::{World, element, slot};
use crate::barrel::number_at;
use crate::contact::{Event, Events, State};
use crate::last_shot_by_gun::LastShotByGun;
use crate::map_load::level::Level;
use crate::multiplayer::{NetworkClock, NetworkStop, StopKind};
use crate::site::Site;
use alloc::vec::Vec;

/// How far the fading clip copies fade at a new round: all of them.
const FADE_ALL: f64 = 1_000_000.0;

/// The barrel models a class names, in the order the round tests them.
const BARREL_MODELS: [&str; 3] = ["bar_orange", "bar_blue", "bar_red"];

/// `master` of a barrel driven by nobody.
const NOBODY: f64 = -1.0;

/// `tnds` after the lamps.
const ROUND_TNDS: f64 = 10.0;

/// `lastshotbygun` of a character nothing has hurt, the global `no_gun`.
const NO_GUN: f64 = -16.0;

/// The share of a bot's health each limb's health starts at, at least
/// 30: head, body, legs, arms.
const LIMB_SHARES: (f64, f64, f64, f64) = (0.4, 0.6, 0.5, 0.4);

/// The least health a bot's limb starts at.
const LEAST_LIMB_HEALTH: f64 = 30.0;

/// How far ahead of a bot its first target is.
const TARGET_AHEAD: f64 = 100.0;

/// `wep` of a gun no player picks up at a round's start.
const NOT_PICKED: f64 = -2.0;

/// How far from the local player a gun is given to it: left and right,
/// above and below.
const GIVE_REACH: (f64, f64, f64) = (40.0, 90.0, 30.0);

/// The vehicle kind whose `release_all` lets its riders go: the ledge.
const LEDGE: f64 = 6.0;

/// The round that starts the match, after which the local player keeps
/// the gun it held.
const FIRST_ROUND: f64 = 1.0;

/// The local player, or the original's throw at `site`.
fn local_player(state: &mut State, world: &World) -> Option<usize> {
    match slot(state.mp_myid).filter(|at| *at < world.mens.len()) {
        Some(at) => Some(at),
        None => crate::thrown::throw(state, Site::StartNewRound),
    }
}

/// A new round. `clock` gives `Date.now()` and `getTimer()`.
///
/// # Errors
/// [`NetworkStop`] where the original throws (a start barrel of a model no
/// class names before any barrel was made, a character, gun or atom that
/// does not exist) or a callee stops; where the translation ends (a bot
/// whose start the map did not keep, a gun whose atoms are `undefined`).
pub fn start_new_round(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl NetworkClock,
) -> Result<(), NetworkStop> {
    let clock = core::cell::RefCell::new(clock);
    let date_now = || clock.borrow_mut().date_now();
    let timer = || clock.borrow_mut().timer();
    let performance = || clock.borrow_mut().performance_now();
    let stop = |state: &mut State| match crate::thrown::catch(state) {
        Some(exception) => NetworkStop::new(StopKind::Throws, exception.site),
        None => NetworkStop::new(StopKind::Callee, Site::StartNewRound),
    };
    let untranslated = NetworkStop::new(StopKind::Untranslated, Site::StartNewRound);
    state.atotal = level.lighting.start_atotal;
    world.chains.chtotal = level.lighting.start_chtotal;
    events.push(Event::FadeClipCopies(FADE_ALL));
    state.main_timeline.level_start.mp_enc_restarts += 1.0;
    let (has_overlays, blood_mode) = (
        state.respawn.has_blood_overlays,
        state.hurt_feedback.psychoblood_mode,
    );
    crate::map_load::prologue::reset_blood_overlays(state, has_overlays, blood_mode);
    events.push(Event::BloodOverlaysReset);
    remove_barrels(state, world, events);
    make_start_barrels(state, world, level, events).map_err(|kind| match kind {
        StopKind::Untranslated => untranslated,
        StopKind::Throws | StopKind::Callee => stop(state),
    })?;
    light_lamps(state, world, level, events, &date_now).ok_or_else(|| stop(state))?;
    reset_bots(state, world, level, events, &date_now).map_err(|kind| match kind {
        StopKind::Untranslated => untranslated,
        StopKind::Throws | StopKind::Callee => stop(state),
    })?;
    if !state.mp_spectator {
        reset_local_player(state, world, level, events, &date_now).ok_or_else(|| stop(state))?;
        let mut send = crate::multiplayer::SendClock(&mut || date_now());
        let me = world
            .mens
            .get(local_player(state, world).ok_or_else(|| stop(state))?)
            .ok_or_else(|| stop(state))?;
        let (horizontal, vertical, health) = (me.position_horizontal, me.position_vertical, me.hea);
        crate::multiplayer::event(
            state,
            &[
                crate::multiplayer::SendPart::Number(
                    crate::multiplayer::MessageType::Resurrect.number(),
                ),
                crate::multiplayer::encoded(horizontal),
                crate::multiplayer::encoded(vertical),
                crate::multiplayer::encoded(health),
            ],
            &mut send,
        )?;
        let at = local_player(state, world).ok_or_else(|| stop(state))?;
        world.mens.get_mut(at).ok_or_else(|| stop(state))?.respawns += 1.0;
    }
    reset_doors(state, world, level, events).ok_or_else(|| stop(state))?;
    reset_triggers_and_timers(state, world, level).ok_or(untranslated)?;
    let given = reset_guns(state, world, level, events).map_err(|kind| match kind {
        StopKind::Untranslated => untranslated,
        StopKind::Throws | StopKind::Callee => stop(state),
    })?;
    if !state.mp_spectator {
        give_gun_in_hand(state, world, events, given).ok_or_else(|| stop(state))?;
    }
    crate::weapon_bar::update_weps(state, world, events).ok_or_else(|| stop(state))?;
    dispose_projectiles(state, world, events, &date_now).ok_or_else(|| stop(state))?;
    release_ledges(state, world).ok_or_else(|| stop(state))?;
    if state.hq && state.screen_effects {
        state.whitness_alpha = 1.0;
        state.whitness_visible = true;
    }
    run_start_triggers(state, world, level, events, (&timer, &performance))
        .ok_or_else(|| stop(state))?;
    crate::respawn::search::gc_time();
    Ok(())
}

/// Each barrel whose clip is still a child of `game` is hidden, removed
/// and its element set to `null`; an element whose clip an earlier element
/// shares and already removed is left. Then no barrel is counted. The
/// loop variable is a local.
fn remove_barrels(state: &mut State, world: &mut World, events: &mut Events) {
    let mut index = 0.0;
    while index < state.barrelstotal {
        if let Some(at) = slot(index) {
            let is_child = world.barrels.get(at).is_some_and(|barrel| barrel.in_game);
            if is_child {
                if let Some(barrel) = world.barrels.get_mut(at) {
                    barrel.visible = false;
                    barrel.in_game = false;
                }
                events.push(Event::RemoveBarrelClip(index));
                world.barrels.set_null(at);
            }
        }
        index += 1.0;
    }
    state.barrelstotal = 0.0;
}

/// The local `mc` of the start barrels: no clip yet, or the element whose
/// clip it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BarrelClip {
    /// `undefined`.
    Undefined,
    /// The clip `barrels[slot]` holds.
    Made(usize),
}

/// Each start barrel of the map: a new clip of its model, or for a model
/// no class names the clip the start barrel before made, takes the start
/// barrel's model, place and speed and is made a barrel driven by nobody
/// ([`crate::map_load::barrel::create_barrel_from_clip`]).
///
/// # Errors
/// The [`StopKind`] of a stop: where the original throws (the first start
/// barrel's model is named by no class, `no_mouse(undefined)`) or a draw
/// is missing, and where a model is no text, which a barrel's model does
/// not hold.
fn make_start_barrels(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
) -> Result<(), StopKind> {
    let mut clip = BarrelClip::Undefined;
    let mut index = 0;
    while index < level.mp_startbarrels.len() {
        let start = level
            .mp_startbarrels
            .get(index)
            .ok_or(StopKind::Throws)?
            .clone();
        for model in BARREL_MODELS {
            if start.mdl.is(model) {
                let at = slot(state.barrelstotal).ok_or(StopKind::Untranslated)?;
                let barrel_index = state.barrelstotal;
                let mut made = Vec::from([crate::map_load::events::MapEvent::ClipMade(
                    crate::map_load::level::ClipRef::Barrel(at),
                )]);
                let glass =
                    crate::map_load::barrel::make_barrel_clip(state, barrel_index, &mut made);
                events.push(Event::LoadMap(made));
                let glass = glass.map_err(|_| StopKind::Callee)?;
                crate::map_load::barrel::put_new_clip(world, level, at, &glass);
                clip = BarrelClip::Made(at);
            }
        }
        let BarrelClip::Made(from) = clip else {
            crate::thrown::throw::<()>(state, Site::StartBarrelClip);
            return Err(StopKind::Throws);
        };
        let crate::map_load::level::MapText::Text(model) = start.mdl.clone() else {
            return Err(StopKind::Untranslated);
        };
        let barrel = world.barrels.get_mut(from).ok_or(StopKind::Throws)?;
        barrel.mdl = model;
        barrel.position_horizontal = start.position_horizontal;
        barrel.position_vertical = start.position_vertical;
        let record = level.barrels.get_mut(from).ok_or(StopKind::Throws)?;
        record.tox = start.tox;
        record.toy = start.toy;
        world.barrels.get_mut(from).ok_or(StopKind::Throws)?.master = NOBODY;
        crate::map_load::barrel::create_barrel_from_clip(state, world, level, from)
            .map_err(|_| StopKind::Untranslated)?;
        index += 1;
    }
    Ok(())
}

/// Each lamp the round finds off (`lamps_power2` 0) comes on: its flares
/// grow back to their size (the global `a_int` the loop), the global `i2`
/// walking the lamps. Then `tnds` is 10 and, where a lamp came on, the
/// light map is redrawn.
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original loose comparisons of numbers and nested tests"
)]
fn light_lamps(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    date_now: &dyn Fn() -> f64,
) -> Option<()> {
    let mut is_lit = false;
    state.i2 = 0.0;
    while state.i2 < state.lampstotal {
        let lamp = state.i2;
        if number_at(&state.lamps_power2, lamp) == 0.0 {
            state.lamps_power2.store(lamp, 1.0);
            state.a_int = 0.0;
            while state.a_int < world.flares.flarestotal {
                let flare = world.flares.flare.get(slot(state.a_int)?)?;
                if flare.position_horizontal == number_at(&state.lamps_x, lamp) {
                    if flare.position_vertical == number_at(&state.lamps_y, lamp) {
                        events.push(Event::Bullet(
                            crate::bullet_logic::events::BulletEvent::ShowFlare(state.a_int),
                        ));
                    }
                }
                state.a_int += 1.0;
            }
            is_lit = true;
        }
        state.i2 += 1.0;
    }
    level.tnds = ROUND_TNDS;
    if is_lit {
        crate::bullet_logic::lamps::light::update_lightmap(state, events, date_now)?;
    }
    Some(())
}

/// Each character that is no player (a bot) goes back to its start: its
/// limbs mended, at its start place at rest, alive with full health, its
/// team, side, character and bot action as the map gave them, its aim
/// ahead of it, its limbs' health and random numbers new; its atoms go to
/// its start at rest; then its revival ends. The local `i4` walks the
/// characters, the global `i5` the atoms.
///
/// # Errors
/// The [`StopKind`] of a stop: where the original throws or a callee
/// stops, and where the map kept no start of a bot.
fn reset_bots(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    date_now: &dyn Fn() -> f64,
) -> Result<(), StopKind> {
    let mut index = 0.0;
    while index < state.playerstotal {
        let at = slot(index).ok_or(StopKind::Throws)?;
        let isplayer = world.mens.get(at).ok_or(StopKind::Throws)?.isplayer;
        if !isplayer {
            crate::limb_break::hurt_nopain(state, world, events, index, date_now)
                .ok_or(StopKind::Callee)?;
            let record = level.characters.get(at).ok_or(StopKind::Throws)?;
            let (start_horizontal, start_vertical) = (record.startx, record.starty);
            let memory = record.spawn_memory.clone().ok_or(StopKind::Untranslated)?;
            let bot = world.mens.get_mut(at).ok_or(StopKind::Throws)?;
            bot.position_horizontal = start_horizontal;
            bot.position_vertical = start_vertical;
            bot.tox = 0.0;
            bot.toy = 0.0;
            bot.stability = 1.0;
            bot.hunt = -1.0;
            bot.side = memory.side;
            bot.team = memory.team;
            crate::map_load::character::set_character_value(bot, memory.char);
            bot.botaction = memory.botaction;
            bot.dead = false;
            bot.hea = bot.hmax;
            bot.dying = false;
            bot.io = true;
            bot.visible = true;
            bot.alpha = 1.0;
            bot.tarx = bot.position_horizontal + bot.side * TARGET_AHEAD;
            bot.tary = bot.position_vertical;
            bot.lastshotbygun = LastShotByGun::Number(NO_GUN);
            bot.effects.clear();
            bot.act_movex = 0.0;
            bot.act_movey = 0.0;
            bot.act_fire = false;
            bot.deadtim = 0.0;
            let (head, body, legs, arms) = LIMB_SHARES;
            let health = bot.hea;
            bot.hp_head = crate::contact::js_max(health * head, LEAST_LIMB_HEALTH);
            bot.hp_body = crate::contact::js_max(health * body, LEAST_LIMB_HEALTH);
            bot.hp_legs = crate::contact::js_max(health * legs, LEAST_LIMB_HEALTH);
            bot.hp_arms = crate::contact::js_max(health * arms, LEAST_LIMB_HEALTH);
            let rand = state.random().ok_or(StopKind::Callee)?;
            world.mens.get_mut(at).ok_or(StopKind::Throws)?.rand = rand;
            let rand2 = state.random().ok_or(StopKind::Callee)?;
            world.mens.get_mut(at).ok_or(StopKind::Throws)?.rand2 = rand2;
            let rand3 = state.random().ok_or(StopKind::Callee)?;
            let bot = world.mens.get_mut(at).ok_or(StopKind::Throws)?;
            bot.rand3 = rand3;
            bot.randtim = 0.0;
            crate::limb_break::hurt_nopain(state, world, events, index, date_now)
                .ok_or(StopKind::Callee)?;
            state.i5 = 0.0;
            while state.i5 < state.atotal {
                if element(&world.atoms.aof, state.i5) == Some(index) {
                    let atom = slot(state.i5).ok_or(StopKind::Throws)?;
                    let atoms = &mut world.atoms;
                    *atoms.ax.get_mut(atom).ok_or(StopKind::Throws)? = start_horizontal;
                    *atoms.lax.get_mut(atom).ok_or(StopKind::Throws)? = start_horizontal;
                    *atoms.ay.get_mut(atom).ok_or(StopKind::Throws)? = start_vertical;
                    *atoms.lay.get_mut(atom).ok_or(StopKind::Throws)? = start_vertical;
                    *atoms.atox.get_mut(atom).ok_or(StopKind::Throws)? = 0.0;
                    *atoms.atoy.get_mut(atom).ok_or(StopKind::Throws)? = 0.0;
                    *atoms.ablood.get_mut(atom).ok_or(StopKind::Throws)? = 0.0;
                }
                state.i5 += 1.0;
            }
        }
        world.mens.get_mut(at).ok_or(StopKind::Throws)?.defih = 0.0;
        index += 1.0;
    }
    Ok(())
}

/// The local player goes back to its start: the gun it holds while alive
/// is kept (`mp_gbd`), its specials and shield grenades are dropped, it
/// is healed and placed at its start at rest with no gun in hand and its
/// starting grenades; its limbs mend, it spawns, and its atoms move by
/// where its toe was from its start (the globals `u` and `v`), at rest.
/// `None` where the original throws or a callee stops.
///
/// # Quirk
/// After an atom's horizontal place turned out NaN and was set, its
/// vertical place is set only where the horizontal one is NaN again,
/// which the setting before rules out.
fn reset_local_player(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    date_now: &dyn Fn() -> f64,
) -> Option<()> {
    let at = local_player(state, world)?;
    let me = world.mens.get(at)?;
    if !me.dead {
        state.mp_gbd = me.curwea;
    }
    world.mp_myspecials.clear();
    state.mp_myspecials_total = 0.0;
    state.mp_assigning_special = -1.0;
    world.mp_specials.clear();
    state.bullet_logic.shnades_next = 0.0;
    state.shnades_total = 0.0;
    state.shnades.clear();
    let record = level.characters.get(at)?;
    let (start_horizontal, start_vertical) = (record.startx, record.starty);
    let me = world.mens.get_mut(at)?;
    me.lastshotby = -1.0;
    me.whenlastshot = 0.0;
    me.hea = me.hmax;
    me.stability = 1.0;
    me.tox = 0.0;
    me.toy = 0.0;
    me.position_horizontal = start_horizontal;
    me.position_vertical = start_vertical;
    let health = me.hea;
    me.hp_head = health;
    me.hp_arms = health;
    me.hp_legs = health;
    me.hp_body = health;
    me.curwea = -1.0;
    me.dead = false;
    me.dying = false;
    me.effects.clear();
    state.grenades_total = state.respawn.mp_start_grenades_count;
    state.grenades_port_total = state.respawn.mp_start_grenades_port_count;
    state.grenades_sh_total = state.respawn.mp_start_grenades_sh_count;
    crate::weapon_bar::update_weps(state, world, events)?;
    let myid = state.mp_myid;
    crate::limb_break::hurt_nopain(state, world, events, myid, date_now)?;
    crate::spawn::spawn_player_immediately(state, world, events, myid)?;
    let toe = world.mens.get(at)?.b_toe;
    let toe_horizontal = toe
        .and_then(|atom| element(&world.atoms.ax, atom))
        .unwrap_or(f64::NAN);
    let toe_vertical = toe
        .and_then(|atom| element(&world.atoms.ay, atom))
        .unwrap_or(f64::NAN);
    state.horizontal_contact = toe_horizontal - start_horizontal;
    state.vertical_contact = toe_vertical - start_vertical;
    let mut atom = 0.0;
    while atom < state.atotal {
        if element(&world.atoms.aof, atom) == Some(myid) {
            let index = slot(atom)?;
            let (moved_horizontal, moved_vertical) =
                (state.horizontal_contact, state.vertical_contact);
            let atoms = &mut world.atoms;
            *atoms.ax.get_mut(index)? -= moved_horizontal;
            *atoms.ay.get_mut(index)? -= moved_vertical;
            *atoms.lax.get_mut(index)? -= moved_horizontal;
            *atoms.lay.get_mut(index)? -= moved_vertical;
            *atoms.ablood.get_mut(index)? = 0.0;
            *atoms.atox.get_mut(index)? = 0.0;
            *atoms.atoy.get_mut(index)? = 0.0;
            if atoms.ax.get(index)?.is_nan() {
                *atoms.ax.get_mut(index)? = start_horizontal;
                *atoms.lax.get_mut(index)? = start_horizontal;
            }
            if atoms.ax.get(index)?.is_nan() {
                *atoms.ay.get_mut(index)? = start_vertical;
                *atoms.lay.get_mut(index)? = start_vertical;
            }
        }
        atom += 1.0;
    }
    Some(())
}

/// Each door takes its starting target, place, motion and speed limit,
/// stands still, and what is attached to it follows
/// ([`crate::bullet_logic::attachments::move_attachments`] with no speed
/// at time 0). The loop variable is a local. `None` where a door or a
/// callee is missing.
fn reset_doors(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
) -> Option<()> {
    let mut index = 0.0;
    while index < state.doorstotal {
        let at = slot(index)?;
        let clip = level.doors.get_mut(at)?;
        clip.tarx = clip.start_tarx;
        clip.tary = clip.start_tary;
        clip.position_horizontal = clip.start_horizontal;
        clip.position_vertical = clip.start_vertical;
        clip.moving = clip.start_moving;
        clip.tox = 0.0;
        clip.toy = 0.0;
        clip.maxspeed = clip.start_maxspeed;
        let (horizontal, vertical, moving) = (
            clip.position_horizontal,
            clip.position_vertical,
            clip.moving,
        );
        let door = state.doors.get_mut(at)?;
        door.position_horizontal = horizontal;
        door.position_vertical = vertical;
        door.moving = moving;
        door.tox = 0.0;
        door.toy = 0.0;
        crate::bullet_logic::attachments::move_attachments(
            state, world, level, events, index, 0.0, 0.0,
        )?;
        index += 1.0;
    }
    Some(())
}

/// Each trigger takes its starting `enabledd` and `maxcalls`; each timer
/// those and its starting delay, its count of ticks 0. The loop variable
/// is a local. `None` where a trigger or timer is missing.
fn reset_triggers_and_timers(state: &State, world: &mut World, level: &Level) -> Option<()> {
    let mut index = 0.0;
    while index < level.triggerstotal {
        let at = slot(index)?;
        let record = level.triggers.get(at)?;
        let trigger = world.triggers.get_mut(at)?.as_mut()?;
        trigger.enabledd = record.s_enabledd;
        trigger.maxcalls = record.start_maxcalls;
        index += 1.0;
    }
    let mut index = 0.0;
    while index < state.timerstotal {
        let at = slot(index)?;
        let record = level.timers.get(at)?.as_ref()?;
        let timer = world.timers.get_mut(at)?.as_mut()?;
        timer.enabledd = record.s_enabledd;
        timer.maxcalls = record.start_maxcalls;
        timer.ddelay = record.start_delay;
        timer.ticknew = 0.0;
        index += 1.0;
    }
    Some(())
}

/// Each gun the map had at its start is back: shown, reloaded, out of its
/// holder's hand (unless a vehicle's), at full size, its spread at its
/// least, its atoms at its start at rest and awake, then made again by
/// its class; a gun near the local player's start that it holds no gun
/// of the same slot of is given to it. A gun past the map's count is
/// hidden, and the count drops past the hidden ones at the end. The
/// global `i2` walks the guns, the global `i3` the guns given, `ok` the
/// test. Returns the local `i4`: the last gun given that shoots, or -1.
///
/// # Errors
/// The [`StopKind`] of a stop: where the original throws or a callee
/// stops, and where a gun's atom is `undefined` (its write names a
/// property of the atom arrays).
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original comparisons and nested tests"
)]
fn reset_guns(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
) -> Result<f64, StopKind> {
    let mut given = -1.0;
    state.i2 = 0.0;
    while state.i2 < state.gunstotal {
        let gun_index = state.i2;
        let at = slot(gun_index).ok_or(StopKind::Throws)?;
        if gun_index >= level.lighting.mp_start_guns_total {
            let gun = world.guns.get_mut(at).ok_or(StopKind::Throws)?;
            gun.io = false;
            gun.clip.alpha = 0.0;
            state.i2 += 1.0;
            continue;
        }
        let gun = world.guns.get_mut(at).ok_or(StopKind::Throws)?;
        gun.io = true;
        gun.clip.alpha = 1.0;
        crate::gun_pickup::finish_reload(state, world, events, gun_index)
            .ok_or(StopKind::Callee)?;
        let gun = world.guns.get_mut(at).ok_or(StopKind::Throws)?;
        gun.clip.deadtim = 0.0;
        let holder = gun.picken_by;
        if holder != -1.0 {
            if !gun.forcars {
                let holder_at = slot(holder)
                    .filter(|found| *found < world.mens.len())
                    .ok_or(StopKind::Throws)?;
                let character = world.mens.get_mut(holder_at).ok_or(StopKind::Throws)?;
                if character.curwea == gun_index {
                    character.curwea = -1.0;
                }
                crate::gun_pickup::set_picken_by(state, world, events, at, -1.0)
                    .ok_or(StopKind::Callee)?;
            }
        }
        let gun = world.guns.get_mut(at).ok_or(StopKind::Throws)?;
        gun.clip.scale_x = crate::level_variables::VariableValue::Number(1.0);
        gun.clip.scale_y = crate::level_variables::VariableValue::Number(1.0);
        gun.av = gun.clip.stat_averange_min;
        let (front, rear) = (gun.b_p1, gun.b_p2);
        let (len1, len2) = (gun.len1, gun.len2);
        let record = level.guns.get(at).ok_or(StopKind::Throws)?;
        let (start_horizontal, start_vertical) = (record.startx, record.starty);
        let (Some(front), Some(rear)) = (front, rear) else {
            return Err(StopKind::Untranslated);
        };
        let front_at = slot(front).ok_or(StopKind::Untranslated)?;
        let rear_at = slot(rear).ok_or(StopKind::Untranslated)?;
        let atoms = &mut world.atoms;
        for (atom, offset) in [(front_at, len1), (rear_at, len2)] {
            *atoms.ax.get_mut(atom).ok_or(StopKind::Untranslated)? = start_horizontal + offset;
            *atoms.lax.get_mut(atom).ok_or(StopKind::Untranslated)? = start_horizontal + offset;
        }
        for atom in [front_at, rear_at] {
            *atoms.ay.get_mut(atom).ok_or(StopKind::Untranslated)? = start_vertical;
            *atoms.lay.get_mut(atom).ok_or(StopKind::Untranslated)? = start_vertical;
        }
        for atom in [front_at, rear_at] {
            *atoms.atox.get_mut(atom).ok_or(StopKind::Untranslated)? = 0.0;
        }
        for atom in [front_at, rear_at] {
            *atoms.atoy.get_mut(atom).ok_or(StopKind::Untranslated)? = 0.0;
        }
        crate::atom_life::wake_up_atom(world, front, crate::atom_life::SleepTimer::Reset)
            .ok_or(StopKind::Callee)?;
        crate::atom_life::wake_up_atom(world, rear, crate::atom_life::SleepTimer::Reset)
            .ok_or(StopKind::Callee)?;
        let model = world.guns.get(at).ok_or(StopKind::Throws)?.model.clone();
        let mut made = Vec::new();
        let rebuilt = crate::map_load::gun::rebuild_gun_by_class(
            state,
            world,
            level,
            Some(&model),
            Some(at),
            &mut made,
        );
        events.push(Event::LoadMap(made));
        match rebuilt {
            Ok(_) => {}
            Err(crate::map_load::LoadError::Thrown(_)) => return Err(StopKind::Throws),
            Err(_) => return Err(StopKind::Untranslated),
        }
        if !state.mp_spectator {
            let gun = world.guns.get(at).ok_or(StopKind::Throws)?;
            let me = world
                .mens
                .get(slot(state.mp_myid).ok_or(StopKind::Throws)?)
                .ok_or(StopKind::Throws)?;
            let record = level.guns.get(at).ok_or(StopKind::Throws)?;
            let (side, below, above) = GIVE_REACH;
            if gun.wep != NOT_PICKED {
                if record.startx > me.position_horizontal - side {
                    if record.startx < me.position_horizontal + side {
                        if record.starty > me.position_vertical - below {
                            if record.starty < me.position_vertical + above {
                                state.ok = true;
                                give_if_free(state, world, gun_index)?;
                                if state.ok {
                                    crate::gun_pickup::set_picken_by(
                                        state,
                                        world,
                                        events,
                                        at,
                                        state.mp_myid,
                                    )
                                    .ok_or(StopKind::Callee)?;
                                    let gun = world.guns.get(at).ok_or(StopKind::Throws)?;
                                    if gun.stat_power > 0.0 {
                                        given = gun_index;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        state.i2 += 1.0;
    }
    while state.gunstotal > level.lighting.mp_start_guns_total
        && state.gunstotal - 1.0 >= 0.0
        && !world
            .guns
            .get(slot(state.gunstotal - 1.0).ok_or(StopKind::Throws)?)
            .ok_or(StopKind::Throws)?
            .io
    {
        state.gunstotal -= 1.0;
    }
    Ok(given)
}

/// `ok` turns false where the local player holds another shown gun, not
/// a vehicle's, of the slot of gun `gun_index`; the global `i3` walks the
/// guns while `ok` holds.
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original loose comparisons of numbers and nested tests"
)]
fn give_if_free(state: &mut State, world: &World, gun_index: f64) -> Result<(), StopKind> {
    let weapon = world
        .guns
        .get(slot(gun_index).ok_or(StopKind::Throws)?)
        .ok_or(StopKind::Throws)?
        .wep;
    state.i3 = 0.0;
    while state.i3 < state.gunstotal && state.ok {
        let other = world
            .guns
            .get(slot(state.i3).ok_or(StopKind::Throws)?)
            .ok_or(StopKind::Throws)?;
        if other.io {
            if gun_index != state.i3 {
                if !other.forcars {
                    if other.picken_by == state.mp_myid && other.wep == weapon {
                        state.ok = false;
                    }
                }
            }
        }
        state.i3 += 1.0;
    }
    Ok(())
}

/// The local player's gun in hand: the gun given at the first round, or
/// where the gun it held is no longer its; else the gun it held. Its gun
/// changes. `None` where the original throws or the change stops.
#[expect(
    clippy::float_cmp,
    reason = "The original compares the round and the holder loosely, both numbers"
)]
fn give_gun_in_hand(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    given: f64,
) -> Option<()> {
    let is_lost = state.mp_gbd != -1.0 && {
        let Some(held) = slot(state.mp_gbd).and_then(|at| world.guns.get(at)) else {
            return crate::thrown::throw(state, Site::StartNewRound);
        };
        held.picken_by != state.mp_myid
    };
    let at = local_player(state, world)?;
    let in_hand = if state.main_timeline.level_start.mp_enc_restarts == FIRST_ROUND || is_lost {
        given
    } else {
        state.mp_gbd
    };
    world.mens.get_mut(at)?.curwea = in_hand;
    let myid = state.mp_myid;
    crate::weapon::changed_gun(state, world, events, myid)
}

/// Each shown projectile is disposed of. The loop variable is a local.
fn dispose_projectiles(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    date_now: &dyn Fn() -> f64,
) -> Option<()> {
    let mut index = 0.0;
    while index <= state.pulsmax {
        let is_shown = slot(index)
            .and_then(|at| world.puls.get(at))
            .and_then(Option::as_ref)
            .is_some_and(|projectile| projectile.visible);
        if is_shown {
            crate::projectile::dispose_projectile(state, world, events, index, date_now)?;
        }
        index += 1.0;
    }
    Some(())
}

/// Each working ledge lets go of its riders (`release_all`, which only a
/// ledge has). The loop variable is a local. `None` where a vehicle is
/// missing.
fn release_ledges(state: &State, world: &mut World) -> Option<()> {
    let mut index = 0.0;
    while index < state.vehiclestotal {
        let vehicle = world.vehicles.get(slot(index)?)?;
        if vehicle.io && vehicle.typ == LEDGE {
            crate::vehicle::drop_riders(world, index)?;
        }
        index += 1.0;
    }
    Some(())
}

/// Each trigger marked to run at the start runs
/// ([`crate::trigger::exec_trigger`]), on `getTimer()` and
/// `performance.now()` of the message's task. The loop variable is a
/// local. `None` where a trigger record is missing or the runner stops.
fn run_start_triggers(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    (timer, performance): (&dyn Fn() -> f64, &dyn Fn() -> f64),
) -> Option<()> {
    let mut index = 0.0;
    while index < level.triggerstotal {
        if level.triggers.get(slot(index)?)?.execute {
            crate::trigger::exec_trigger(
                &mut crate::trigger::Game {
                    state,
                    world,
                    level,
                    events,
                    clock: crate::trigger::Clock(timer, Some(performance)),
                },
                &crate::region::UseTarget::Index(index),
            )?;
        }
        index += 1.0;
    }
    Some(())
}
