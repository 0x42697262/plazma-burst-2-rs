//! `respawn_at`: the local player respawns at a point. Its clip leaves
//! a copy behind; it is healed and moved there with its atoms, gets
//! its starting grenades and guns, and the server hears of it. Four
//! timers give it guns again later.
use crate::atom::{World, element, slot};
use crate::contact::{Event, Events, Player, State};
use crate::last_shot_by_gun::LastShotByGun;
use crate::map_load::level::Level;
use crate::respawn::{Timeout, TimeoutCall};
use pb2_js_number::js_round;

/// `lastshotbygun` of a respawned player, `no_gun`, which
/// `lastshotbygun_name` reads as `"nothing"`.
const NOTHING: f64 = -16.0;

/// `lastshotby` of a player no one has shot.
const NO_SHOOTER: f64 = -1.0;

/// `curwea` of a player holding no gun.
const NO_GUN: f64 = -1.0;

/// `tnds` after a respawn.
const RESPAWN_TNDS: f64 = 10.0;

/// The effect a respawn shows, and its two arguments.
pub(crate) const RESPAWN_EFFECT: (f64, f64, f64) = (14.0, 0.0, 0.0);

/// Milliseconds after which each timer gives guns again.
const GUN_TIMERS: [f64; 4] = [500.0, 1000.0, 1500.0, 2000.0];

/// Milliseconds a respawn point of the model `"v2"` is remembered.
const REMEMBERED_FOR: f64 = 7000.0;

/// The local player.
fn me<'world>(state: &State, world: &'world mut World) -> Option<&'world mut Player> {
    world.mens.get_mut(slot(state.mp_myid)?)
}

/// The local player respawns at `point`, or at (0, 0) with a chat note
/// when there is none. `clock` is `getTimer()`, `date_now` is
/// `Date.now()` for `hurt_nopain`.
///
/// With the respawn model `"v2"` the point is remembered for seven
/// seconds in [`Level::timed_entries`].
///
pub fn respawn_at(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    point: Option<(f64, f64)>,
    clock: &mut impl FnMut() -> f64,
    date_now: &mut impl FnMut() -> f64,
) -> Option<()> {
    let (horizontal, vertical) = if let Some(found) = point {
        found
    } else {
        crate::chat_message::chat_new_message(
            state,
            events,
            crate::respawn::text::NO_RESPAWN_POINTS,
        )?;
        (0.0, 0.0)
    };
    level.frame_guard = false;
    if state.multiplayer.is_respawn_queued()? {
        level
            .timed_entries
            .push(crate::map_load::level::TimedEntry {
                position_horizontal: horizontal,
                position_vertical: vertical,
                respawn_expiry: date_now() + REMEMBERED_FOR,
            });
    }
    state.respawn.grenade_refill_calls = 0.0;
    events.push(Event::CopyCharacterClip(state.mp_myid));
    heal_and_move(state, world, (horizontal, vertical), clock)?;
    state.grenades_total = state.respawn.mp_start_grenades_count;
    state.grenades_port_total = state.respawn.mp_start_grenades_port_count;
    state.grenades_sh_total = state.respawn.mp_start_grenades_sh_count;
    crate::weapon_bar::update_weps(state, world, events)?;
    let player = me(state, world)?;
    let health = player.hea;
    player.hp_head = health;
    player.hp_arms = health;
    player.hp_legs = health;
    player.hp_body = health;
    player.curwea = NO_GUN;
    player.dead = false;
    player.dying = false;
    player.defih = 0.0;
    let (has_overlays, blood_mode) = (
        state.respawn.has_blood_overlays,
        state.hurt_feedback.psychoblood_mode,
    );
    crate::map_load::prologue::reset_blood_overlays(state, has_overlays, blood_mode);
    events.push(Event::BloodOverlaysReset);
    let myid = state.mp_myid;
    crate::trigger::shared_clock(date_now, |now| {
        crate::limb_break::hurt_nopain(state, world, events, myid, now)
    })?;
    crate::spawn::spawn_player_immediately(state, world, events, myid)?;
    move_atoms(state, world, (horizontal, vertical))?;
    level.tnds = RESPAWN_TNDS;
    let toe = me(state, world)?.b_toe;
    state.game_horizontal =
        js_round(-element(&world.atoms.ax, toe)? * state.game_scale + state.hscreen_x);
    state.game_vertical =
        js_round(-element(&world.atoms.ay, toe)? * state.game_scale + state.hscreen_y);
    events.push(Event::MoveView(state.game_horizontal, state.game_vertical));
    let health = me(state, world)?.hea;
    events.push(Event::SendRespawn(horizontal, vertical, health));
    crate::multiplayer::event(
        state,
        &[
            crate::multiplayer::SendPart::Number(crate::multiplayer::MessageType::Respawn.number()),
            crate::multiplayer::encoded(horizontal),
            crate::multiplayer::encoded(vertical),
            crate::multiplayer::encoded(health),
        ],
        &mut crate::multiplayer::SendClock(date_now),
    )
    .ok()?;
    me(state, world)?.respawns += 1.0;
    let (kind, first, second) = RESPAWN_EFFECT;
    crate::effect::effect(
        state, world, events, horizontal, vertical, kind, first, second,
    )?;
    crate::respawn::spawn_guns::spawn_guns(
        state,
        world,
        level,
        events,
        (horizontal, vertical),
        Some(myid),
        clock,
    )?;
    for delay in GUN_TIMERS {
        set_timeout(state, TimeoutCall::SpawnGunsLater, delay, clock);
    }
    Some(())
}

/// The player forgets who shot it, is healed and stands still at the
/// point, out of water and without effects.
fn heal_and_move(
    state: &State,
    world: &mut World,
    (horizontal, vertical): (f64, f64),
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    let player = me(state, world)?;
    player.lastshotby = NO_SHOOTER;
    player.lastshotbygun = LastShotByGun::Number(NOTHING);
    player.whenlastshot = clock();
    player.hea = player.hmax;
    player.stability = 1.0;
    player.sit = 0.0;
    player.tox = 0.0;
    player.toy = 0.0;
    player.inwater = false;
    player.position_horizontal = horizontal;
    player.position_vertical = vertical;
    player.effects.clear();
    Some(())
}

/// Each atom of the local player moves to the point, at rest and
/// without blood. The loop variable is a local `i4`.
fn move_atoms(state: &State, world: &mut World, (horizontal, vertical): (f64, f64)) -> Option<()> {
    let mut atom = 0.0;
    while atom < state.atotal {
        let index = slot(atom)?;
        if element(&world.atoms.aof, atom) == Some(state.mp_myid) {
            let atoms = &mut world.atoms;
            *atoms.ax.get_mut(index)? = horizontal;
            *atoms.lax.get_mut(index)? = horizontal;
            *atoms.ay.get_mut(index)? = vertical;
            *atoms.lay.get_mut(index)? = vertical;
            *atoms.ablood.get_mut(index)? = 0.0;
            *atoms.atox.get_mut(index)? = 0.0;
            *atoms.atoy.get_mut(index)? = 0.0;
        }
        atom += 1.0;
    }
    Some(())
}

/// `setTimeout` of the game: `call` runs once `getTimer()` reaches `t`
/// milliseconds from now.
///
/// # Quirk
/// In a multiplayer match the original first looks for a cheat tool in
/// the page's call stack (`new Error().stack`, 42154–42156), which this
/// crate has no equivalent of: the test never finds it.
pub fn set_timeout(
    state: &mut State,
    call: TimeoutCall,
    delay: f64,
    clock: &mut impl FnMut() -> f64,
) {
    let time = clock() + delay;
    state.respawn.timeouts.push(Timeout { call, time });
}

/// The timer of a respawn: unless the drop key is held, a living local
/// player gets guns again where it stands.
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub fn spawn_guns_later(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    if !state.key_grab {
        let myid = state.mp_myid;
        if let Some(player) = slot(myid).and_then(|index| world.mens.get(index)) {
            if player.hea > 0.0 {
                let point = (player.position_horizontal, player.position_vertical);
                crate::respawn::spawn_guns::spawn_guns(
                    state,
                    world,
                    level,
                    events,
                    point,
                    Some(myid),
                    clock,
                )?;
            }
        }
    }
    Some(())
}
