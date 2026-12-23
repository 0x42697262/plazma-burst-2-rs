//! What follows every hit on a character, applied or not: the hurt, a
//! bot's health report, the heal gun and damage over time, the alert of
//! the victim's allies when it goes down, badges, and the victim's hunt
//! of the shooter.
use crate::alert::alerted;
use crate::atom::{World, slot};
use crate::bullet_logic::limb_damage::{HEAD, HEAL_FRAME, LimbHit, sound::report_health};
use crate::contact::{EffectKind, Events, State, StatusEffect};
use crate::death::SWORDS;
use crate::heal::heal_gun_applied;
use crate::hurt::{DEFAULT_HURT_POWER, hurt};
use crate::line_trace::trace_line;

/// The match state while the match runs, `$ММ.$ОeрoT`.
///
/// Original: `$ММ.$ОeрoT`, game/scripts/libs/flash.js:41–41
const MATCH_RUNNING: f64 = 0.0;

/// The frame of a projectile that leaves damage over time.
///
/// Original: literal in `$eМcМlТ`, game/scripts/frame2.js:32798–32798
const DAMAGE_OVER_TIME_FRAME: f64 = 48.0;

/// Share of the power the damage over time does.
///
/// Original: literal in `$eМcМlТ`, game/scripts/frame2.js:32805–32805
const DAMAGE_OVER_TIME_SHARE: f64 = 0.5;

/// Ticks the damage over time lasts.
///
/// Original: literals in `$eМcМlТ`, game/scripts/frame2.js:32805, 32807
const DAMAGE_OVER_TIME_DURATION: f64 = 110.0;

/// Horizontal and vertical reach within which allies notice the victim
/// go down.
///
/// Original: literals in `$eМcМlТ`, game/scripts/frame2.js:32826–32829
const ALLY_REACH: (f64, f64) = (500.0, 300.0);

/// Height above the feet at which allies look at the victim.
///
/// Original: literals in `$eМcМlТ`, game/scripts/frame2.js:32830–32830
const EYE_HEIGHT: f64 = 50.0;

/// An ally's contact clock is at most the victim's plus this.
///
/// Original: literals in `$eМcМlТ`, game/scripts/frame2.js:32840–32842
const CONTACT_LEAD: f64 = 10.0;

/// The ally aims back along the projectile's speed times this.
///
/// Original: literals in `$eМcМlТ`, game/scripts/frame2.js:32846–32847
const AIM_BACK: f64 = 6.0;

/// The ally's aim, horizontal: offset and random spread.
///
/// Original: literals in `$eМcМlТ`, game/scripts/frame2.js:32846–32846
const AIM_HORIZONTAL: (f64, f64) = (100.0, 200.0);

/// The ally's aim, vertical: offset and random spread.
///
/// Original: literals in `$eМcМlТ`, game/scripts/frame2.js:32847–32847
const AIM_VERTICAL: (f64, f64) = (50.0, 100.0);

/// Badge for killing a dying enemy with swords.
///
/// Original: literal in `$eМcМlТ`, game/scripts/frame2.js:32866–32866
const SWORD_KILL_BADGE: f64 = 7.0;

/// Badge for a headshot that kills an enemy.
///
/// Original: literal in `$eМcМlТ`, game/scripts/frame2.js:32871–32871
const HEADSHOT_KILL_BADGE: f64 = 2.0;

/// The end of a hit: returns the projectile's power left, 0 after the
/// heal gun. `clock` is `getTimer()`: the hurt and the heal gun each get
/// one call. `None` where the original throws on a missing character, a
/// draw is missing, or a callee returns `None`.
///
/// Original: block in `$eМcМlТ`, game/scripts/frame2.js:32778–32886
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    clippy::unnecessary_semicolon,
    reason = "Keep the original exact comparisons and nested tests; the semicolon marks a statement"
)]
pub(crate) fn after_hit(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    hit: &LimbHit,
    clock: &mut impl FnMut() -> f64,
) -> Option<f64> {
    let character = slot(hit.character)?;
    let mut power = hit.power;
    if hit.is_applied || world.mens.get(character)?.dead {
        let date_now = clock();
        hurt(
            state,
            world,
            events,
            hit.character,
            DEFAULT_HURT_POWER,
            date_now,
        )?;
    }
    if state.mp_gamestate == MATCH_RUNNING {
        if state.mp_mode && !world.mens.get(character)?.isplayer && hit.owner == state.mp_myid {
            report_health(events, hit.character);
        }
    }
    if hit.frame == HEAL_FRAME {
        if hit.is_applied {
            let date_now = clock();
            heal_gun_applied(
                state,
                world,
                events,
                hit.character,
                slot(hit.owner)?,
                (power, true, hit.thisis),
                date_now,
            )?;
        }
        power = 0.0;
    }
    if hit.frame == DAMAGE_OVER_TIME_FRAME {
        if hit.is_applied {
            let isplayer = world.mens.get(character)?.isplayer;
            let found = world.mens.get_mut(character)?;
            if (!state.mp_mode || !isplayer || hit.character == state.mp_myid) && hit.flag {
                found.effects.push(StatusEffect {
                    kind: EffectKind::Dot,
                    power: power * DAMAGE_OVER_TIME_SHARE,
                    duration: DAMAGE_OVER_TIME_DURATION,
                });
            } else {
                found.effects.push(StatusEffect {
                    kind: EffectKind::Dot,
                    power: 0.0,
                    duration: DAMAGE_OVER_TIME_DURATION,
                });
            }
        }
    }
    let found = world.mens.get(character)?;
    if !found.dead {
        if found.hea <= 0.0 {
            if hit.owner != found.team {
                alert_allies(state, world, events, hit)?;
            }
            let found = world.mens.get(character)?;
            if found.team != world.mens.get(slot(state.mp_myid)?)?.team {
                if hit.owner == state.mp_myid {
                    if hit.thisis == SWORDS {
                        if found.dying {
                            crate::trigger::shared_clock(clock, |now| {
                                crate::badge::inc_badge(state, events, now, SWORD_KILL_BADGE)
                            })?;
                        };
                    } else if hit.part == HEAD {
                        crate::trigger::shared_clock(clock, |now| {
                            crate::badge::inc_badge(state, events, now, HEADSHOT_KILL_BADGE)
                        })?;
                    }
                }
            }
        }
    }
    if !world.mens.get(slot(hit.owner)?)?.dead {
        let found = world.mens.get(character)?;
        if !found.dead {
            if !found.isplayer || !state.mp_mode {
                if hit.frame != HEAL_FRAME
                    || world.mens.get(slot(hit.owner)?)?.team != world.mens.get(character)?.team
                {
                    alerted(state, world, events, character)?;
                    let found = world.mens.get_mut(character)?;
                    found.hunt = hit.owner;
                    found.last_contact = 0.0;
                }
            }
        }
    }
    Some(power)
}

/// The loop over every character (the global `i5`) that alerts the
/// victim's living allies near it who see it and hunt nobody, and points
/// them at its last shooter: frame2.js:32818–32857 of [`after_hit`]'s
/// block.
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
fn alert_allies(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    hit: &LimbHit,
) -> Option<()> {
    let character = slot(hit.character)?;
    let (horizontal, vertical) = hit.position;
    let (speed_horizontal, speed_vertical) = hit.speed;
    let (reach_horizontal, reach_vertical) = ALLY_REACH;
    state.i5 = 0.0;
    while state.i5 < state.playerstotal {
        if state.i5 != hit.character {
            let ally_index = slot(state.i5)?;
            let ally = world.mens.get(ally_index)?;
            let victim = world.mens.get(character)?;
            if ally.io {
                if ally.hea > 0.0 {
                    if ally.team == victim.team {
                        if ally.hunt == -1.0 {
                            if ally.position_horizontal
                                > victim.position_horizontal - reach_horizontal
                            {
                                if ally.position_horizontal
                                    < victim.position_horizontal + reach_horizontal
                                {
                                    if ally.position_vertical
                                        > victim.position_vertical - reach_vertical
                                    {
                                        if ally.position_vertical
                                            < victim.position_vertical + reach_vertical
                                        {
                                            let from = (
                                                ally.position_horizontal,
                                                ally.position_vertical - EYE_HEIGHT,
                                            );
                                            let to = (
                                                victim.position_horizontal,
                                                victim.position_vertical - EYE_HEIGHT,
                                            );
                                            if trace_line(state, world, from.0, from.1, to.0, to.1)?
                                            {
                                                alert_ally(
                                                    state,
                                                    world,
                                                    events,
                                                    (ally_index, character),
                                                    (horizontal, vertical),
                                                    (speed_horizontal, speed_vertical),
                                                )?;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        state.i5 += 1.0;
    }
    Some(())
}

/// One ally who sees the victim: alerted if it lost contact, and pointed
/// near where the projectile came from if its contact clock is behind
/// the victim's: frame2.js:32836–32852 of [`after_hit`]'s block.
fn alert_ally(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    ally_and_victim: (usize, usize),
    position: (f64, f64),
    speed: (f64, f64),
) -> Option<()> {
    let (ally_index, character) = ally_and_victim;
    let (horizontal, vertical) = position;
    let (speed_horizontal, speed_vertical) = speed;
    if world.mens.get(ally_index)?.last_contact > state.hunt_lost {
        alerted(state, world, events, ally_index)?;
    }
    let victim_contact = world.mens.get(character)?.last_contact;
    if world.mens.get(ally_index)?.last_contact > victim_contact + CONTACT_LEAD {
        let victim_contact = world.mens.get(character)?.last_contact;
        world.mens.get_mut(ally_index)?.last_contact = victim_contact + CONTACT_LEAD;
        let lastshotby = world.mens.get(character)?.lastshotby;
        world.mens.get_mut(ally_index)?.hunt = lastshotby;
        let (offset_horizontal, spread_horizontal) = AIM_HORIZONTAL;
        let aim_horizontal = horizontal - speed_horizontal * AIM_BACK - offset_horizontal
            + state.random()? * spread_horizontal;
        world.mens.get_mut(ally_index)?.tarx = aim_horizontal;
        let (offset_vertical, spread_vertical) = AIM_VERTICAL;
        let aim_vertical = vertical - speed_vertical * AIM_BACK - offset_vertical
            + state.random()? * spread_vertical;
        world.mens.get_mut(ally_index)?.tary = aim_vertical;
        let victim_vis = world.mens.get(character)?.enemy_vis_tim;
        if world.mens.get(ally_index)?.enemy_vis_tim > victim_vis {
            world.mens.get_mut(ally_index)?.enemy_vis_tim = victim_vis;
        }
    }
    Some(())
}
