//! The multiplayer respawn once the death screen is dark
//! (frame2.js:42257–42811): in the two reduced game modes, unless a
//! respawn is already pending, random points are drawn until one is
//! accepted. The local `ok` holds while the search goes on: a point clear
//! above with a floor below clears it, the tests of enemies or guns near
//! it and of water, pushers or enemies that see it set it again.
use crate::atom::{World, element, slot};
use crate::contact::{Events, FIRST_REDUCED_MODE, SECOND_REDUCED_MODE, State};
use crate::line_trace::trace_line;
use crate::map_load::level::Level;
use crate::physics::math_abs;
use crate::respawn::RESPAWN_MODEL_V2;
use crate::trace::trace_point_no_ragdolls;

/// Tries of the search, and the tries below which it tests enemies or
/// guns near the point.
///
/// Original: literals in `$АрH0рс`, game/scripts/frame2.js:42733–42753
const TRIES: (f64, f64) = (3000.0, 1500.0);

/// Margin kept from the level's edges.
///
/// Original: literals in `$АрH0рс`, game/scripts/frame2.js:42738–42739
const EDGE_MARGIN: (f64, f64) = (100.0, 200.0);

/// Height above and below the point of the wall and floor tests, and
/// their horizontal offsets.
///
/// Original: literals in `$АрH0рс`, game/scripts/frame2.js:42741–42746
const CLEARANCE: (f64, f64) = (50.0, 10.0);

/// Half the tries, past which an enemy that hunts counts too.
///
/// Original: literal in `$АрH0рс`, game/scripts/frame2.js:42762–42762
const HALF_TRIES_DIVISOR: f64 = 2.0;

/// `hunt` of a character hunting no one.
///
/// Original: literal in `$АрH0рс`, game/scripts/frame2.js:42762–42762
const NO_HUNT: f64 = -1.0;

/// The distance of the enemy test. The original compares its square with
/// the sum of the two distances along the axes.
///
/// Original: literals in `$АрH0рс`, game/scripts/frame2.js:42764–42764
const ENEMY_DISTANCE: f64 = 500.0;

/// The distance of the gun test, squared as [`ENEMY_DISTANCE`].
///
/// Original: literals in `$АрH0рс`, game/scripts/frame2.js:42776–42776
const GUN_DISTANCE: f64 = 300.0;

/// Margin around water and pushers within which a point is drawn again.
///
/// Original: literals in `$АрH0рс`, game/scripts/frame2.js:42786–42796
const AREA_MARGIN: f64 = 100.0;

/// The distance of the test of enemies that see the point, squared as
/// [`ENEMY_DISTANCE`].
///
/// Original: literals in `$АрH0рс`, game/scripts/frame2.js:42803–42803
const SEEN_DISTANCE: f64 = 1500.0;

/// `System.pauseForGCIfCollectionImminent(0.1)`, which the page defines
/// as a function that does nothing (game/scripts/flash.js:3974).
///
/// Original: `$ОНAMр`, game/scripts/frame2.js:358–361
/// Flash: `GCTime`
pub fn gc_time() {}

/// The respawn of the local player in the two reduced game modes,
/// unless one is pending (`$0рAОТ1`). The copy `$1MАТAО` of the maps
/// loaded (frame2.js:42270) only the model `"v2"` reads.
///
/// Original: block in `$АрH0рс`, game/scripts/frame2.js:42257–42811
///
/// # Incomplete
/// The respawn model `"v2"`, its server queue request and the search in
/// its answer (frame2.js:42274–42724), is not translated: this returns
/// `None` there.
pub fn respawn(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
    date_now: &mut impl FnMut() -> f64,
) -> Option<()> {
    gc_time();
    if state.game_mode == FIRST_REDUCED_MODE || state.game_mode == SECOND_REDUCED_MODE {
        if level.frame_guard {
            return Some(());
        }
        level.frame_guard = true;
        if state.respawn.respawn_model == RESPAWN_MODEL_V2 {
            return None;
        }
        let (horizontal, vertical) = search_point(state, world)?;
        crate::respawn::respawn_at::respawn_at(
            state,
            world,
            level,
            events,
            Some((horizontal, vertical)),
            clock,
            date_now,
        )?;
    }
    Some(())
}

/// A random position inside the level, `margin` from its edges.
fn random_position(state: &mut State) -> Option<(f64, f64)> {
    let (margin, both_margins) = EDGE_MARGIN;
    let horizontal =
        state.g_minx + margin + (state.g_maxx - state.g_minx - both_margins) * state.random()?;
    let vertical =
        state.g_miny + margin + (state.g_maxy - state.g_miny - both_margins) * state.random()?;
    Some((horizontal, vertical))
}

/// Random points while `ok` holds and tries remain; the last one drawn
/// is the respawn point.
///
/// Original: block in `$АрH0рс`, game/scripts/frame2.js:42728–42808
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
fn search_point(state: &mut State, world: &World) -> Option<(f64, f64)> {
    let mut ok = true;
    let mut tries = 0.0;
    let mut point = (f64::NAN, f64::NAN);
    while ok && tries < TRIES.0 {
        tries += 1.0;
        ok = true;
        point = random_position(state)?;
        let (horizontal, vertical) = point;
        let (height, side) = CLEARANCE;
        if trace_point_no_ragdolls(state, horizontal, vertical - height)? {
            if trace_point_no_ragdolls(state, horizontal - side, vertical - height)? {
                if trace_point_no_ragdolls(state, horizontal + side, vertical - height)? {
                    if !trace_point_no_ragdolls(state, horizontal - side, vertical + height)? {
                        if !trace_point_no_ragdolls(state, horizontal + side, vertical + height)? {
                            if !trace_point_no_ragdolls(state, horizontal, vertical + height)? {
                                ok = false;
                            }
                        }
                    }
                }
            }
        }
        if !ok {
            if tries < TRIES.1 {
                ok = test_neighbors(state, world, point, tries)?;
            }
        }
        if !ok {
            ok = accept_fallbacks(state, world, point, ok)?;
        }
    }
    Some(point)
}

/// Below `TRIES.1` tries, the new `ok`: `ok2`, cleared in the second
/// reduced mode by a living enemy near the point (before half of those
/// tries only one that hunts no one), in the first by a lying gun with
/// power near it.
///
/// Original: block in `$АрH0рс`, game/scripts/frame2.js:42754–42780
#[expect(
    clippy::collapsible_if,
    clippy::float_cmp,
    reason = "Keep the original nested tests and comparisons"
)]
fn test_neighbors(
    state: &mut State,
    world: &World,
    (horizontal, vertical): (f64, f64),
    tries: f64,
) -> Option<bool> {
    if state.game_mode == SECOND_REDUCED_MODE {
        state.ok2 = true;
        let my_team = world.mens.get(slot(state.mp_myid)?)?.team;
        state.i5 = 0.0;
        while state.i5 < state.playerstotal {
            let enemy = world.mens.get(slot(state.i5)?)?;
            if enemy.team != my_team {
                if !enemy.dead {
                    if !enemy.dying {
                        if enemy.hunt == NO_HUNT || tries > TRIES.1 / HALF_TRIES_DIVISOR {
                            let distance = math_abs(enemy.position_horizontal - horizontal)
                                + math_abs(enemy.position_vertical - vertical);
                            if distance < ENEMY_DISTANCE * ENEMY_DISTANCE {
                                state.ok2 = false;
                            }
                        }
                    }
                }
            }
            state.i5 += 1.0;
        }
        return Some(state.ok2);
    }
    state.ok2 = true;
    state.i5 = 0.0;
    while state.i5 < state.gunstotal {
        let lying = world.guns.get(slot(state.i5)?)?;
        if lying.picken_by == -1.0 {
            if lying.stat_power > 0.0 {
                let distance = math_abs(lying.position_horizontal - horizontal)
                    + math_abs(lying.position_vertical - vertical);
                if distance < GUN_DISTANCE * GUN_DISTANCE {
                    state.ok2 = false;
                }
            }
        }
        state.i5 += 1.0;
    }
    Some(state.ok2)
}

/// The new `ok`: set near water or a pusher, else when a living enemy
/// near the point sees it from its chest or its aim.
///
/// Original: block in `$АрH0рс`, game/scripts/frame2.js:42783–42808
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
fn accept_fallbacks(
    state: &mut State,
    world: &World,
    (horizontal, vertical): (f64, f64),
    found: bool,
) -> Option<bool> {
    let mut ok = found;
    state.i2 = 0.0;
    while state.i2 < state.watertotal {
        let water = &world.water;
        if horizontal > element(&water.wax, state.i2)? - AREA_MARGIN {
            if horizontal
                < element(&water.wax, state.i2)? + element(&water.waw, state.i2)? + AREA_MARGIN
            {
                if vertical > element(&water.way, state.i2)? - AREA_MARGIN {
                    if vertical
                        < element(&water.way, state.i2)?
                            + element(&water.wah, state.i2)?
                            + AREA_MARGIN
                    {
                        ok = true;
                    }
                }
            }
        }
        state.i2 += 1.0;
    }
    state.i2 = 0.0;
    while state.i2 < state.pushstotal {
        let pushers = &world.pushers;
        if horizontal > element(&pushers.pushx, state.i2)? - AREA_MARGIN {
            if horizontal < element(&pushers.pushw, state.i2)? + AREA_MARGIN {
                if vertical > element(&pushers.pushy, state.i2)? - AREA_MARGIN {
                    if vertical < element(&pushers.pushh, state.i2)? + AREA_MARGIN {
                        ok = true;
                    }
                }
            }
        }
        state.i2 += 1.0;
    }
    if !ok {
        state.i5 = 0.0;
        while state.i5 < state.playerstotal {
            if is_seen_by(state, world, state.i5, (horizontal, vertical))? {
                ok = true;
            }
            state.i5 += 1.0;
        }
    }
    Some(ok)
}

/// Whether character `index`, a living enemy near the point, sees the
/// point's chest from its chest or from its aim.
///
/// Original: block in `$АрH0рс`, game/scripts/frame2.js:42801–42806
#[expect(
    clippy::float_cmp,
    reason = "The original compares the teams with `!=`"
)]
fn is_seen_by(
    state: &mut State,
    world: &World,
    index: f64,
    (horizontal, vertical): (f64, f64),
) -> Option<bool> {
    let enemy = world.mens.get(slot(index)?)?;
    let my_team = world.mens.get(slot(state.mp_myid)?)?.team;
    if enemy.team == my_team || enemy.dead {
        return Some(false);
    }
    let distance = math_abs(enemy.position_horizontal - horizontal)
        + math_abs(enemy.position_vertical - vertical);
    if distance >= SEEN_DISTANCE * SEEN_DISTANCE {
        return Some(false);
    }
    let height = CLEARANCE.0;
    let (from_horizontal, from_vertical, aim_horizontal, aim_vertical) = (
        enemy.position_horizontal,
        enemy.position_vertical,
        enemy.tarx,
        enemy.tary,
    );
    if trace_line(
        state,
        world,
        from_horizontal,
        from_vertical - height,
        horizontal,
        vertical - height,
    )? {
        return Some(true);
    }
    trace_line(
        state,
        world,
        aim_horizontal,
        aim_vertical,
        horizontal,
        vertical - height,
    )
}
