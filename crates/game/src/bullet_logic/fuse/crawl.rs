//! A living crawling grenade (frame 14) in a pass of `bullet_logic`
//! (frame2.js:30740–30843, inside the block of
//! [`crate::bullet_logic::fuse::fuse`]): it spins and stays awake; in the
//! air it sometimes leaps at the nearest enemy it sees, or slows down;
//! on the ground it clings to each enemy it touches and sometimes bites.
use crate::atom::{World, slot};
use crate::atom_life::{SleepTimer, wake_up_atom};
use crate::bullet_logic::fuse::bite::bite;
use crate::bullet_logic::pass::Pass;
use crate::contact::{Events, Sound, State, Subject};
use crate::line_trace::trace_line;
use crate::physics::dist2_d;
use crate::projectile::{projectile, projectile_mut};
use crate::trace::trace_point_no_ragdolls;

/// How far below the grenade the ground test looks.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30746–30746
const GROUND_PROBE: f64 = 10.0;

/// Chance per unit of `gspeed` that a grenade in the air leaps.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30748–30748
const LEAP_CHANCE: f64 = 0.5;

/// How far above the grenade its line of sight starts.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:30758–30792
const GRENADE_SIGHT: f64 = 20.0;

/// Height of a character's middle above its position: where the line of
/// sight and the touch test aim, and where a bite comes from.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:30758–30838
pub(crate) const CHARACTER_MIDDLE: f64 = 40.0;

/// Least distance of a target the grenade leaps at.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30770–30770
const LEAST_LEAP_DISTANCE: f64 = 1.0;

/// Speed of a leap, its horizontal and vertical shares, and the lift.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:30772–30773
const LEAP: (f64, f64, f64, f64) = (15.0, 0.8, 1.3, 4.0);

/// Share of its speed a grenade in the air keeps when it sees no enemy.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30779–30780
const AIR_DRAG: f64 = 0.5;

/// Vertical scale of the touch test and its reach.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:30791–30791
const TOUCH: (f64, f64) = (0.5, 25.0);

/// The living crawling grenade's turn. `clock` is `getTimer()`, read
/// once per bite for `whenlastshot` and once for `hurt`. `None` where
/// the original throws or a draw is missing.
#[expect(clippy::if_not_else, reason = "Keep the original branch order")]
pub(crate) fn crawl(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    pass: &Pass,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let grenade = projectile_mut(world, pass.index)?;
    grenade.rotation += grenade.spx;
    let attached = grenade.attached;
    wake_up_atom(world, attached, SleepTimer::Reset)?;
    let grenade = projectile(world, pass.index)?;
    let (horizontal, vertical) = (grenade.position_horizontal, grenade.position_vertical);
    if !trace_point_no_ragdolls(state, horizontal, vertical + GROUND_PROBE)? {
        if state.random()? < LEAP_CHANCE * state.gspeed {
            leap(state, world, events, pass)?;
        }
    } else {
        cling(state, world, events, pass, clock)?;
    }
    Some(())
}

/// The nearest enemy in sight, in the globals `i3` (-1 for none) and
/// `xx` (its distance), each candidate in `mc2` and its distance in
/// `yy`; the loop variable is `bullet_logic`'s local `i2`. The grenade
/// leaps at an enemy farther than 1, or slows down without one
/// (frame2.js:30752–30781).
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    clippy::if_not_else,
    reason = "Keep the original exact comparisons, nested tests and branch order"
)]
fn leap(state: &mut State, world: &mut World, events: &mut Events, pass: &Pass) -> Option<()> {
    state.i3 = -1.0;
    state.xx = 0.0;
    let mut target = 0.0;
    while target < state.playerstotal {
        let character = world.mens.get(slot(target)?)?;
        if character.io {
            if !character.dead {
                let master = projectile(world, pass.index)?.master;
                let master_team = world.mens.get(slot(master)?)?.team;
                let character = world.mens.get(slot(target)?)?;
                if character.team != master_team {
                    let grenade = projectile(world, pass.index)?;
                    let (horizontal, vertical) =
                        (grenade.position_horizontal, grenade.position_vertical);
                    let (target_horizontal, target_vertical) =
                        (character.position_horizontal, character.position_vertical);
                    if trace_line(
                        state,
                        world,
                        horizontal,
                        vertical - GRENADE_SIGHT,
                        target_horizontal,
                        target_vertical - CHARACTER_MIDDLE,
                    )? {
                        state.mc2 = Some(Subject::Character(slot(target)?));
                        let seen = world.mens.get(slot(target)?)?;
                        state.yy = dist2_d(
                            horizontal,
                            vertical,
                            seen.position_horizontal,
                            seen.position_vertical,
                        );
                        if state.i3 == -1.0 || state.yy < state.xx {
                            state.i3 = target;
                            state.xx = state.yy;
                        }
                    }
                }
            }
        }
        target += 1.0;
    }
    let attached = projectile(world, pass.index)?.attached;
    if state.i3 != -1.0 {
        if state.xx > LEAST_LEAP_DISTANCE {
            let (speed, horizontal_share, vertical_share, lift) = LEAP;
            let nearest = world.mens.get(slot(state.i3)?)?;
            let (target_horizontal, target_vertical) =
                (nearest.position_horizontal, nearest.position_vertical);
            let grenade = projectile(world, pass.index)?;
            let (horizontal, vertical) = (grenade.position_horizontal, grenade.position_vertical);
            *world.atoms.atox.get_mut(slot(attached)?)? =
                (target_horizontal - horizontal) / state.xx * speed * horizontal_share;
            *world.atoms.atoy.get_mut(slot(attached)?)? =
                (target_vertical - vertical) / state.xx * speed * vertical_share - lift;
            crate::positioned_sound::play_sound(
                state,
                events,
                Sound::RoboBugJump,
                horizontal,
                vertical,
            )?;
        }
    } else {
        *world.atoms.atox.get_mut(slot(attached)?)? *= AIR_DRAG;
        *world.atoms.atoy.get_mut(slot(attached)?)? *= AIR_DRAG;
    }
    Some(())
}

/// Each living enemy with health whose position, halved vertically, is
/// within 25 of the grenade's and in sight takes the grenade along and
/// may be bitten; the loop variable is `bullet_logic`'s local `i2`
/// (frame2.js:30786–30842).
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
fn cling(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    pass: &Pass,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let (vertical_scale, reach) = TOUCH;
    let mut target = 0.0;
    while target < state.playerstotal {
        let character = world.mens.get(slot(target)?)?;
        if character.io {
            if !character.dead {
                if character.hea > 0.0 {
                    let master = projectile(world, pass.index)?.master;
                    let master_team = world.mens.get(slot(master)?)?.team;
                    let character = world.mens.get(slot(target)?)?;
                    if character.team != master_team {
                        let grenade = projectile(world, pass.index)?;
                        let (horizontal, vertical) =
                            (grenade.position_horizontal, grenade.position_vertical);
                        let (target_horizontal, target_vertical) =
                            (character.position_horizontal, character.position_vertical);
                        if dist2_d(
                            horizontal,
                            vertical * vertical_scale,
                            target_horizontal,
                            (target_vertical - CHARACTER_MIDDLE) * vertical_scale,
                        ) < reach
                        {
                            if trace_line(
                                state,
                                world,
                                horizontal,
                                vertical - GRENADE_SIGHT,
                                target_horizontal,
                                target_vertical - CHARACTER_MIDDLE,
                            )? {
                                bite(state, world, events, pass, target, clock)?;
                            }
                        }
                    }
                }
            }
        }
        target += 1.0;
    }
    Some(())
}
