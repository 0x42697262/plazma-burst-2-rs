//! Launched and hand grenades in a pass of `bullet_logic`
//! (frame2.js:30692–30931): a sticky grenade (frame 52) burns what is
//! around it and splashes when it goes; a crawling grenade (frame 14)
//! splashes when it dies and otherwise hunts ([`crawl`]); any other
//! grenade explodes once hidden, a teleport grenade moving its thrower
//! ([`teleport`]), and spins while it flies.
pub(crate) mod bite;
pub(crate) mod crawl;
pub(crate) mod teleport;

use crate::atom::World;
use crate::atom_life::dispose_atom;
use crate::bullet_logic::kinds::{HAND_GRENADE, LAUNCHED_GRENADE};
use crate::bullet_logic::pass::Pass;
use crate::contact::{Events, Sound, State};
use crate::explosion::{ExplosionShake, physics_explosion_no_sprite};
use crate::flow::{FlowSync, flow_at};
use crate::map_load::level::Level;
use crate::projectile::{projectile, projectile_mut};
use crate::vehicle_kinds::blast::{explosion_sound, physics_explosion};

/// Frame of a sticky grenade.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30694–30694
const STICKY_FRAME: f64 = 52.0;

/// Ticks over the step a sticky grenade lives before it burns around it.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30696–30696
const STICKY_ARMING_TICKS: f64 = 6.0;

/// Size of a sticky grenade's burn, and its damage per unit of
/// `maxpower` and of the step.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:30699–30699
const STICKY_BURN: (f64, f64) = (100.0, 2.0);

/// Frame of a crawling grenade.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30717–30717
const CRAWLER_FRAME: f64 = 14.0;

/// The three splashes of a dying grenade: the least speed, the range
/// of the speed, how far up they are thrown, and their count.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:30707–30709
const SPLASHES: [(f64, f64, f64, f64); 3] = [
    (30.0, 60.0, 5.0, 2.0),
    (30.0, 60.0, 10.0, 2.0),
    (40.0, 80.0, 10.0, 3.0),
];

/// Chance of the first of the two splash sounds.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30711–30711
const SPLASH_SOUND_CHANCE: f64 = 0.5;

/// Share of the speed an explosion is moved back by.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:30854–30868
const HALF_STEP: f64 = 0.5;

/// Size, power and damage of a launched grenade's explosion per unit of
/// `maxpower`.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:30854–30854
const LAUNCHED_BLAST: (f64, f64, f64) = (50.0, 5.0, 40.0);

/// Size and power of a hand grenade's explosion per unit of `maxpower`,
/// and its damage in multiplayer and in single player.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:30864–30866
const HAND_BLAST: (f64, f64, f64, f64) = (50.0, 5.0, 50.0, 100.0);

/// `nadekind` of an explosive hand grenade, and of a teleport grenade.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:30860–30871
const NADE_KINDS: (f64, f64) = (1.0, 2.0);

/// The grenades of the pass. `clock` is `getTimer()`, read once per
/// explosion and once per bite. `None` where the original throws (a
/// missing projectile, character, atom or gun; `$eeМНl`, which no script
/// defines, for a teleported thrower in a vehicle), a draw is missing, or
/// a callee returns `None`.
///
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:30692–30931
#[expect(clippy::if_not_else, reason = "Keep the original branch order")]
pub(crate) fn fuse(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    pass: &mut Pass,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let cclass = projectile(world, pass.index)?.cclass;
    if cclass == LAUNCHED_GRENADE || cclass == HAND_GRENADE {
        if projectile(world, pass.index)?.current_frame == STICKY_FRAME {
            if projectile(world, pass.index)?.life > STICKY_ARMING_TICKS / state.thispulspeed {
                state.expl_hurt_full = true;
                let step = state.thispulspeed;
                let grenade = projectile(world, pass.index)?;
                let (size, damage) = STICKY_BURN;
                let center = (grenade.position_horizontal, grenade.position_vertical);
                let strength = (size, 0.0, damage * grenade.maxpower * step);
                let (by, source) = (grenade.master, grenade.thisis);
                physics_explosion_no_sprite(
                    state,
                    world,
                    events,
                    center,
                    strength,
                    by,
                    ExplosionShake::Quiet,
                    source,
                    clock,
                )?;
                state.expl_hurt_full = false;
            }
            if !projectile(world, pass.index)?.visible {
                splash(state, world, events, pass)?;
            }
        }
        if projectile(world, pass.index)?.current_frame == CRAWLER_FRAME {
            if projectile(world, pass.index)?.dead {
                projectile_mut(world, pass.index)?.visible = false;
            }
            if !projectile(world, pass.index)?.visible {
                let attached = projectile(world, pass.index)?.attached;
                dispose_atom(state, world, attached)?;
                projectile_mut(world, pass.index)?.attached = -1.0;
                splash(state, world, events, pass)?;
            } else {
                crate::bullet_logic::fuse::crawl::crawl(state, world, events, pass, clock)?;
            }
        } else if !projectile(world, pass.index)?.visible {
            go_off(state, world, level, events, pass, clock)?;
        } else {
            let grenade = projectile_mut(world, pass.index)?;
            grenade.rotation += grenade.spx;
        }
    }
    Some(())
}

/// A hidden grenade other than a crawler drops its atom, then a launched
/// grenade explodes, a hand grenade explodes or teleports its thrower by
/// its `nadekind` (frame2.js:30849–30924).
#[expect(clippy::float_cmp, reason = "Keep the original exact comparisons")]
fn go_off(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    pass: &Pass,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let attached = projectile(world, pass.index)?.attached;
    dispose_atom(state, world, attached)?;
    projectile_mut(world, pass.index)?.attached = -1.0;
    let cclass = projectile(world, pass.index)?.cclass;
    if cclass == LAUNCHED_GRENADE {
        blast(state, world, events, pass, LAUNCHED_BLAST, clock)?;
        blast_sound(state, world, events, pass)?;
    } else if cclass == HAND_GRENADE {
        let (explosive, teleporting) = NADE_KINDS;
        if projectile(world, pass.index)?.nadekind == explosive {
            let (size, power, multiplayer_damage, single_damage) = HAND_BLAST;
            if state.mp_mode {
                let strength = (size, power, multiplayer_damage);
                blast(state, world, events, pass, strength, clock)?;
            } else {
                let strength = (size, power, single_damage);
                blast(state, world, events, pass, strength, clock)?;
            }
            blast_sound(state, world, events, pass)?;
        }
        if projectile(world, pass.index)?.nadekind == teleporting {
            crate::bullet_logic::fuse::teleport::teleport(state, world, level, events, pass)?;
        }
    }
    Some(())
}

/// The explosion of a hidden grenade half a step back, with `blast`
/// (size, power, damage) per unit of `maxpower` (frame2.js:30854,
/// 30864, 30866).
fn blast(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    pass: &Pass,
    blast: (f64, f64, f64),
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let (size, power, damage) = blast;
    let step = state.thispulspeed;
    let grenade = projectile(world, pass.index)?;
    let center = (
        grenade.position_horizontal - grenade.spx * HALF_STEP * step,
        grenade.position_vertical - grenade.spy * HALF_STEP * step,
    );
    let strength = (
        size * grenade.maxpower,
        power * grenade.maxpower * grenade.knockback_multiplier,
        damage * grenade.maxpower,
    );
    let (by, source) = (grenade.master, grenade.thisis);
    physics_explosion(state, world, events, center, strength, by, source, clock)
}

/// The explosion sound of a hidden grenade half a step back
/// (frame2.js:30855, 30868).
fn blast_sound(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    pass: &Pass,
) -> Option<()> {
    let step = state.thispulspeed;
    let grenade = projectile(world, pass.index)?;
    let horizontal = grenade.position_horizontal - grenade.spx * HALF_STEP * step;
    let vertical = grenade.position_vertical - grenade.spy * HALF_STEP * step;
    explosion_sound(state, world, events, horizontal, vertical)
}

/// A dying grenade's three splashes without a bleeding character, two
/// draws each, then one of the two head blood sounds by a draw
/// (frame2.js:30705–30714, 30728–30737).
fn splash(state: &mut State, world: &mut World, events: &mut Events, pass: &Pass) -> Option<()> {
    state.effcolor = Some(-1.0);
    for (least, range, lift, count) in SPLASHES {
        let grenade = projectile(world, pass.index)?;
        let origin = (grenade.position_horizontal, grenade.position_vertical);
        let horizontal = -least + state.random()? * range;
        let vertical = -least + state.random()? * range - lift;
        flow_at(
            state,
            world,
            events,
            origin,
            0.0,
            (horizontal, vertical),
            count,
            FlowSync::Quiet,
        )?;
    }
    if state.random()? > SPLASH_SOUND_CHANCE {
        let grenade = projectile(world, pass.index)?;
        crate::positioned_sound::play_sound(
            state,
            events,
            Sound::BloodHead,
            grenade.position_horizontal,
            grenade.position_vertical,
        )?;
    } else {
        let grenade = projectile(world, pass.index)?;
        crate::positioned_sound::play_sound(
            state,
            events,
            Sound::BloodHead2,
            grenade.position_horizontal,
            grenade.position_vertical,
        )?;
    }
    Some(())
}
