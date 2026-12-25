//! A lamp's break: `shot_light`, the lamp going out with its flares
//! (`$О1ОOA`), and the redraw of the light map (`update_lightmap`),
//! whose drawing is display only but whose loop variable is the shared
//! global `i4`.
use crate::atom::{World, slot};
use crate::barrel::number_at;
use crate::bullet_logic::events::BulletEvent;
use crate::contact::{Event, Events, Sound, State};
use crate::effect::{METAL_EFFECT, SPARK_EFFECT, effect};
use crate::swim::TEAM_MODE;

/// Spread of the speed of `shot_light`'s sparks around 0.
///
/// Original: literals in `$eoТеMр`, game/scripts/frame2.js:10271–10273
const SPARK_SPREAD: f64 = 0.5;

/// Number of metal sparks of `shot_light`.
///
/// Original: statements in `$eoТеMр`, game/scripts/frame2.js:10271–10273
const SHOT_LIGHT_SPARKS: usize = 3;

/// A draw above this plays the first glass sound.
///
/// Original: literal in `$eoТеMр`, game/scripts/frame2.js:10275–10275
const SOUND_CHOICE: f64 = 0.5;

/// Milliseconds a light map redraw may take in multiplayer, and in single
/// player, before `optimalupd` gives up.
///
/// Original: literals in `$IpорHр`, game/scripts/frame2.js:10212–10212
const REDRAW_LIMITS: (f64, f64) = (50.0, 250.0);

/// `shot_light(lamp)`: with lamps breakable, a spark and three metal
/// sparks of random speeds at the lamp, a glass sound, and the lamp goes
/// out. `None` where the original throws: a failing effect, a missing
/// draw, or a missing flare.
///
/// Original: `$eoТеMр`, game/scripts/frame2.js:10265–10282
pub(crate) fn shot_light(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    lamp: f64,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    if state.allow_light_break {
        let horizontal = number_at(&state.lamps_x, lamp);
        let vertical = number_at(&state.lamps_y, lamp);
        effect(
            state,
            world,
            events,
            horizontal,
            vertical,
            SPARK_EFFECT,
            0.0,
            0.0,
        )?;
        for _ in 0..SHOT_LIGHT_SPARKS {
            let horizontal = number_at(&state.lamps_x, lamp);
            let vertical = number_at(&state.lamps_y, lamp);
            let first = state.random()? - SPARK_SPREAD;
            let second = state.random()? - SPARK_SPREAD;
            effect(
                state,
                world,
                events,
                horizontal,
                vertical,
                METAL_EFFECT,
                first,
                second,
            )?;
        }
        let horizontal = number_at(&state.lamps_x, lamp);
        let vertical = number_at(&state.lamps_y, lamp);
        if state.random()? > SOUND_CHOICE {
            crate::positioned_sound::play_sound(
                state,
                events,
                Sound::Glass1,
                horizontal,
                vertical,
            )?;
        } else {
            crate::positioned_sound::play_sound(
                state,
                events,
                Sound::Glass2,
                horizontal,
                vertical,
            )?;
        }
        turn_off_lamp(state, world, events, lamp, clock)?;
    }
    Some(())
}

/// A lamp's power once `$О1ОOA` switches it off.
///
/// Original: literal in `$О1ОOA`, game/scripts/frame2.js:10234–10234
const LAMP_OFF_POWER: f64 = 0.0;

/// `$О1ОOA(lamp)`: the lamp's power drops to 0, each flare at the lamp
/// hides and shrinks to nothing (the loop variable is the global
/// `a_int`), and the light map is redrawn outside multiplayer or in a
/// team match. `None` where the original throws, a missing flare, and
/// where the power cannot be kept ([`set_lamp_power`]).
///
/// Original: `$О1ОOA`, game/scripts/frame2.js:10232–10248
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    clippy::nonminimal_bool,
    reason = "Keep the original exact comparisons, nested tests and conditions"
)]
pub(crate) fn turn_off_lamp(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    lamp: f64,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    set_lamp_power(state, lamp, LAMP_OFF_POWER)?;
    state.a_int = 0.0;
    while state.a_int < world.flares.flarestotal {
        let flare = world.flares.flare.get(slot(state.a_int)?)?;
        if flare.position_horizontal == number_at(&state.lamps_x, lamp) {
            if flare.position_vertical == number_at(&state.lamps_y, lamp) {
                world.flares.flare.get_mut(slot(state.a_int)?)?.visible = false;
                events.push(Event::Bullet(BulletEvent::HideFlare(state.a_int)));
            }
        }
        state.a_int += 1.0;
    }
    if !state.mp_mode || (state.mp_mode && state.game_mode == TEAM_MODE) {
        update_lightmap(state, events, clock);
    }
    Some(())
}

/// `lamps_power2[lamp]=power`: the element past the last one is added;
/// `None` for an index that is no array index or further out, which
/// would add a property or holes.
fn set_lamp_power(state: &mut State, lamp: f64, power: f64) -> Option<()> {
    let at = slot(lamp)?;
    if at == state.lamps_power2.len() {
        state.lamps_power2.push(power);
        return Some(());
    }
    *state.lamps_power2.get_mut(at)? = power;
    Some(())
}

/// A lamp's power once `$TTОpс` switches it on.
///
/// Original: literal in `$TTОpс`, game/scripts/frame2.js:10251–10251
const LAMP_ON_POWER: f64 = 1.0;

/// `$TTОpс(lamp)`: the lamp's power goes back to 1, each flare at the
/// lamp grows back to its size (`scaleX` written twice, as `$О1ОOA`
/// does; `visible` stays as a break left it; the loop variable is the
/// global `a_int`), and the light map is redrawn outside multiplayer or
/// in a team match. `None` where the original throws, a missing flare,
/// and where the power cannot be kept ([`set_lamp_power`]).
///
/// Original: `$TTОpс`, game/scripts/frame2.js:10249–10264
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    clippy::nonminimal_bool,
    reason = "Keep the original exact comparisons, nested tests and conditions"
)]
pub(crate) fn turn_on_lamp(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    lamp: f64,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    set_lamp_power(state, lamp, LAMP_ON_POWER)?;
    state.a_int = 0.0;
    while state.a_int < world.flares.flarestotal {
        let flare = world.flares.flare.get(slot(state.a_int)?)?;
        if flare.position_horizontal == number_at(&state.lamps_x, lamp) {
            if flare.position_vertical == number_at(&state.lamps_y, lamp) {
                events.push(Event::Bullet(BulletEvent::ShowFlare(state.a_int)));
            }
        }
        state.a_int += 1.0;
    }
    if !state.mp_mode || (state.mp_mode && state.game_mode == TEAM_MODE) {
        update_lightmap(state, events, clock);
    }
    Some(())
}

/// `update_lightmap(false)`, its other two arguments at their default
/// `null`, as `$О1ОOA`, `$TTОpс` and `$MрHMрI` call it (frame2.js:10246,
/// 10262, 15898); the level load (frame2.js:14207) alone passes `true` and the other two. With high
/// quality while redraws are fast (`optimalupd`), the light map is
/// redrawn from each lit lamp (the loop variable is the global `i4`), a
/// display step ([`BulletEvent::RedrawLightmap`]); `optimalupd` stays set
/// while the redraw took less than the limit by `clock`, unless light
/// physics is on, and once it is cleared the lamp sprites are dropped
/// (the loop over `i4` again). With `null` as its second argument the
/// cached bitmap is never used (frame2.js:10161). The tests of the
/// first argument `false` (10157, 10212) are kept as written.
///
/// Original: `$IpорHр`, game/scripts/frame2.js:10155–10231
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub(crate) fn update_lightmap(state: &mut State, events: &mut Events, clock: &dyn Fn() -> f64) {
    let is_forced = false;
    if is_forced || state.optimalupd {
        if state.hq {
            state.lightmap_cache = false;
            let started = clock();
            state.i4 = 0.0;
            while state.i4 < state.lampstotal {
                state.i4 += 1.0;
            }
            events.push(Event::Bullet(BulletEvent::RedrawLightmap));
            state.optimalupd = is_forced || is_redraw_fast(state, started, clock);
            if state.lite_phys {
                state.optimalupd = false;
            }
            if !state.optimalupd {
                let took = clock() - started;
                events.push(Event::Bullet(BulletEvent::LightmapGivenUp(took)));
                state.i4 = 0.0;
                while state.i4 < state.lampstotal {
                    state.i4 += 1.0;
                }
            }
        }
    }
}

/// `(mp_mode ? getTimer()-a<50 : getTimer()-a<250)`: the redraw that
/// started at `started` took less than the limit; one read of `clock`.
fn is_redraw_fast(state: &State, started: f64, clock: &dyn Fn() -> f64) -> bool {
    let (multiplayer_limit, single_limit) = REDRAW_LIMITS;
    if state.mp_mode {
        clock() - started < multiplayer_limit
    } else {
        clock() - started < single_limit
    }
}
