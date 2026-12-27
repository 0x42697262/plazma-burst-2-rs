//! The answer of the server's respawn queue (the respawn model `"v2"`):
//! the search of a respawn point it starts. Each run of the search, a
//! timer of the game's list, scores up to 100 new random points of the
//! level (a point clear above and standing on a floor scores 0 unless
//! water, a pusher, a recent respawn point, a projectile or an enemy that
//! could see it is near) and keeps those at or below the mean; a point of
//! score 0 is taken at once. Once the answer's time budget is spent the
//! kept point with the lowest score is taken, else the search runs again
//! 16 milliseconds later.
use crate::atom::{World, element, slot};
use crate::contact::{Events, State};
use crate::map_load::level::Level;
use crate::physics::{dist2_d, is_closer_than};
use crate::respawn::respawn_at::{respawn_at, set_timeout};
use crate::respawn::{RESPAWN_QUEUE_ACCEPTED, TimeoutCall};
use crate::trace::{ThinRectangles, trace_line_f_nopushers, trace_point_no_ragdolls};
use alloc::vec::Vec;
use pb2_js_number::{js_cos, js_floor, js_sin};

/// The search's time budget at least, and the respawn delay the ping is
/// taken from (the multiplayer class's static, 400).
const BUDGET: (f64, f64) = (100.0, 400.0);

/// The size of the cells a point's hash counts, in level units.
const HASH_CELL: f64 = 30.0;

/// The margin kept from the level's edges, and twice it.
const EDGE_MARGIN: (f64, f64) = (100.0, 200.0);

/// Points drawn per run, and what a point drawn again (`0.9`) or not
/// standing (`0.8`) takes back from the count.
const POINTS_PER_RUN: (f64, f64, f64) = (100.0, 0.9, 0.8);

/// Milliseconds after which the next run starts, and a kept point's age
/// below which the last run does not score it again.
const RUN_DELAY: (f64, f64) = (16.0, 100.0);

/// A local never written: the height of the eyes above a point.
const EYE_HEIGHT: f64 = -60.0;

/// A local never written: how much farther the rays reach downwards.
const DOWNWARD_STRETCH: f64 = 1.5;

/// A local never written: the step of the rays.
const RAY_STEP: f64 = 100.0;

/// A local never written: the reach of the rays.
const RAY_REACH: f64 = 200.0;

/// A local never written: the directions of the rays.
const DIRECTIONS: f64 = 16.0;

/// The standing tests' horizontal offset of the side points.
const SIDE: f64 = 10.0;

/// The heights of the four points above that must be clear (`x∓10,y-25`,
/// `x,y-40`, `x,y-80`).
const ABOVE: (f64, f64, f64) = (25.0, 40.0, 80.0);

/// The depth of the two points below that must hold a floor (`x∓10,y+25`).
const BELOW: f64 = 25.0;

/// The margin around water and pushers.
const AREA_MARGIN: f64 = 100.0;

/// The distance to a recent respawn point that counts.
const RECENT_DISTANCE: f64 = 200.0;

/// Ticks of a projectile's path tested.
const PROJECTILE_STEPS: f64 = 90.0;

/// The distance of a projectile's path to a ray's end that counts.
const PROJECTILE_DISTANCE: f64 = 400.0;

/// The distance within which an enemy's ray sees a point's ray, and the
/// divisor of the enemy's distance in its sight.
const SIGHT_DISTANCE: f64 = 1800.0;

/// The sight an enemy adds before its distance is taken off.
const SIGHT_BASE: f64 = 2.0;

/// `enemy_sight` of a point that does not stand.
const NOT_STANDING_SIGHT: f64 = -0.123;

/// The weights of a point's score: not clear above, no floor, water,
/// harmful water, a pusher, projectiles, enemies and recent points.
const WEIGHTS: [f64; 8] = [32.0, 16.0, 8.0, 4.0, 4.0, 2.0, 1.0, 0.25];

/// A point the search drew, the object `{x, y, score, time, hash}` with
/// the parts of its score the search stores on it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RespawnOption {
    /// `x`.
    pub position_horizontal: f64,
    /// `y`.
    pub position_vertical: f64,
    /// The score, `undefined` until it is scored (no read comes before).
    pub score: f64,
    /// `time`: `Date.now()` of the run that scored it last, `undefined`
    /// until then.
    pub time: f64,
    /// `hash`: its cell.
    pub hash: f64,
    /// 1 unless the four points above are clear.
    pub blocked_above: f64,
    /// 1 unless the two points below hold a floor (or when blocked).
    pub unsupported: f64,
    /// 1 near water.
    pub near_water: f64,
    /// 1 near water that hurts.
    pub near_harmful_water: f64,
    /// 1 near a pusher.
    pub near_pusher: f64,
    /// The share of its rays that projectiles reach.
    pub projectile_exposure: f64,
    /// The mean of the enemies' sight of its rays.
    pub enemy_exposure: f64,
    /// 1 near a respawn point of the last seconds.
    pub near_recent: f64,
}

/// The closure of one answer: its locals, which each run of the search
/// reads and writes.
#[derive(Debug, Clone, PartialEq)]
pub struct RespawnSearch {
    /// The timer runs ([`TimeoutCall::RespawnSearch`]) name the search by
    /// this.
    pub handle: u32,
    /// `load_count` when the request was sent: a search of a level that
    /// was left does nothing.
    pub load_count: f64,
    /// `Date.now()` when the answer came.
    pub started: f64,
    /// The `Date.now()` past which the search ends.
    pub deadline: f64,
    /// The level's width in hash cells.
    pub columns: f64,
    /// The points kept from the runs.
    pub kept: Vec<RespawnOption>,
    /// The `Set` of the hashes drawn and not dropped, in insertion order.
    pub hashes: Vec<f64>,
    /// Points scored when drawn.
    pub scored: f64,
    /// Kept points scored again.
    pub rescored: f64,
    /// Points dropped.
    pub dropped: f64,
}

/// The answer's handler: unless the request was of a level that was
/// left, an answer other than `"k"` lets a later frame ask again; with no
/// connection nothing more happens. Else the search starts: its budget is
/// the respawn delay less the connection's ping, at least 100 ms, the
/// recent respawn points whose `time` has passed are dropped, and its
/// first run is a timer of no delay. `load_count` is the one the request
/// carried ([`crate::contact::Event::EnterRespawnQueue`]), `answer` the
/// answer's first element; `clock` is `Date.now()`, and `getTimer()` for
/// the timer.
///
/// # Quirk
/// A recent respawn point has no property `time` (its expiry is stored
/// under another key): `undefined`, which no time passes, so the first
/// point stops the loop that drops them and none is dropped.
#[expect(
    clippy::float_cmp,
    reason = "The original compares the counts of maps loaded exactly"
)]
pub fn answer_respawn_queue(
    state: &mut State,
    level: &mut Level,
    load_count: f64,
    answer: Option<&str>,
    clock: &mut impl FnMut() -> f64,
) {
    if load_count != level.load_count {
        return;
    }
    if answer != Some(RESPAWN_QUEUE_ACCEPTED) {
        level.frame_guard = false;
        return;
    }
    let Some(ping) = state.multiplayer.connection_ping() else {
        return;
    };
    let started = clock();
    let (least, delay) = BUDGET;
    let deadline = clock() + crate::contact::js_max(least, delay - ping);
    let columns = js_floor((state.g_maxx - state.g_minx) / HASH_CELL);
    let index = 0;
    while index < level.timed_entries.len() {
        if started > recent_point_time() {
            level.timed_entries.remove(index);
            continue;
        }
        break;
    }
    let handle = state.respawn.next_search;
    state.respawn.next_search = handle.wrapping_add(1);
    state.respawn.searches.push(RespawnSearch {
        handle,
        load_count,
        started,
        deadline,
        columns,
        kept: Vec::new(),
        hashes: Vec::new(),
        scored: 0.0,
        rescored: 0.0,
        dropped: 0.0,
    });
    set_timeout(state, TimeoutCall::RespawnSearch(handle), 0.0, clock);
}

/// `entry.time` of a recent respawn point, which none has: `undefined`,
/// NaN in the comparison.
const fn recent_point_time() -> f64 {
    f64::NAN
}

/// One run of the search `handle`. `clock` is `Date.now()` and
/// `getTimer()`.
///
/// # Errors
/// `None` where a callee stops or the search is unknown.
#[expect(
    clippy::float_cmp,
    reason = "The original compares the score with 0 exactly"
)]
pub fn run_search(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    handle: u32,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    let at = state
        .respawn
        .searches
        .iter()
        .position(|search| search.handle == handle)?;
    let mut search = state.respawn.searches.remove(at);
    if search.load_count != level.load_count {
        return Some(());
    }
    let mut options: Vec<RespawnOption> = Vec::new();
    let time = clock();
    let mut total = 0.0;
    let (count, drawn_again, not_standing) = POINTS_PER_RUN;
    let mut point_index = 0.0;
    while point_index < count {
        let (margin, both_margins) = EDGE_MARGIN;
        let horizontal = state.g_minx
            + margin
            + (state.g_maxx - state.g_minx - both_margins) * state.random()?;
        let vertical = state.g_miny
            + margin
            + (state.g_maxy - state.g_miny - both_margins) * state.random()?;
        let hash =
            js_floor(horizontal / HASH_CELL) + js_floor(vertical / HASH_CELL) * search.columns;
        if has_hash(&search.hashes, hash) {
            point_index -= drawn_again;
            point_index += 1.0;
            continue;
        }
        search.hashes.push(hash);
        let mut option = RespawnOption {
            position_horizontal: horizontal,
            position_vertical: vertical,
            score: f64::NAN,
            time: f64::NAN,
            hash,
            blocked_above: f64::NAN,
            unsupported: f64::NAN,
            near_water: f64::NAN,
            near_harmful_water: f64::NAN,
            near_pusher: f64::NAN,
            projectile_exposure: f64::NAN,
            enemy_exposure: f64::NAN,
            near_recent: f64::NAN,
        };
        score_point(state, world, level, &mut option, time)?;
        search.scored += 1.0;
        let is_standing = option.blocked_above == 0.0 && option.unsupported == 0.0;
        if !is_standing {
            point_index -= not_standing;
        }
        if option.score == 0.0 {
            return respawn_at_option(state, world, level, events, Some(option), clock);
        }
        total += option.score;
        options.push(option);
        if clock() > search.deadline {
            break;
        }
        point_index += 1.0;
    }
    {
        let mean = total / count_number(options.len());
        let mut kept = Vec::new();
        for option in &search.kept {
            if option.score <= mean {
                kept.push(*option);
            } else {
                delete_hash(&mut search.hashes, option.hash);
            }
        }
        for option in &options {
            if option.score <= mean {
                kept.push(*option);
            } else {
                delete_hash(&mut search.hashes, option.hash);
            }
        }
        search.dropped += count_number(search.kept.len()) + count_number(options.len())
            - count_number(kept.len());
        search.kept = kept;
    }
    if clock() > search.deadline {
        let mut best = f64::INFINITY;
        let mut best_index: Option<usize> = None;
        let (_, age) = RUN_DELAY;
        let mut index = 0;
        while index < search.kept.len() {
            let mut option = *search.kept.get(index)?;
            let is_fresh = option.time > time - age;
            if !is_fresh {
                score_point(state, world, level, &mut option, time)?;
                *search.kept.get_mut(index)? = option;
                search.rescored += 1.0;
                if option.score == 0.0 {
                    return respawn_at_option(state, world, level, events, Some(option), clock);
                }
            }
            if option.score < best {
                best_index = Some(index);
                best = option.score;
            }
            index += 1;
        }
        let chosen = best_index.and_then(|found| search.kept.get(found).copied());
        return respawn_at_option(state, world, level, events, chosen, clock);
    }
    let (delay, _) = RUN_DELAY;
    state.respawn.searches.push(search);
    set_timeout(state, TimeoutCall::RespawnSearch(handle), delay, clock);
    Some(())
}

/// `respawn_at` of the point (or of none: `undefined`), with one clock
/// for `getTimer()` and `Date.now()`.
fn respawn_at_option(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    option: Option<RespawnOption>,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    let point = option.map(|found| (found.position_horizontal, found.position_vertical));
    let shared = core::cell::RefCell::new(clock);
    let mut timer = || (shared.borrow_mut())();
    let mut date_now = || (shared.borrow_mut())();
    respawn_at(
        state,
        world,
        level,
        events,
        point,
        &mut timer,
        &mut date_now,
    )
}

/// `Set.prototype.has`: `SameValueZero`.
fn has_hash(hashes: &[f64], hash: f64) -> bool {
    hashes.iter().any(|kept| same_value_zero(*kept, hash))
}

/// `Set.prototype.delete`.
fn delete_hash(hashes: &mut Vec<f64>, hash: f64) {
    if let Some(at) = hashes.iter().position(|kept| same_value_zero(*kept, hash)) {
        hashes.remove(at);
    }
}

/// `SameValueZero`: NaN is NaN, and 0 is -0.
#[expect(clippy::float_cmp, reason = "SameValueZero compares exactly")]
fn same_value_zero(first: f64, second: f64) -> bool {
    first == second || (first.is_nan() && second.is_nan())
}

/// A count as a JavaScript number.
fn count_number(count: usize) -> f64 {
    u32::try_from(count).map_or(f64::MAX, f64::from)
}

/// The score of a point: whether it stands, then, if it
/// does, the water, pushers and recent points near it, and its rays (16
/// directions, up to 200 units, longer downwards, from its eyes, each to
/// its first wall): the share of them a projectile's path reaches, and
/// how well enemies' rays see them. `time` is the run's `Date.now()`.
#[expect(
    clippy::collapsible_if,
    clippy::float_cmp,
    reason = "Keep the original nested tests and comparisons"
)]
fn score_point(
    state: &mut State,
    world: &World,
    level: &Level,
    option: &mut RespawnOption,
    time: f64,
) -> Option<()> {
    let horizontal = option.position_horizontal;
    let vertical = option.position_vertical;
    let point_horizontal = horizontal;
    let point_vertical = vertical;
    let mut blocked_above = 1.0;
    let mut unsupported = 1.0;
    let mut near_water = 0.0;
    let mut near_harmful_water = 0.0;
    let mut near_pusher = 0.0;
    let mut projectile_exposure = 0.0;
    let mut enemy_exposure = 0.0;
    let mut near_recent = 0.0;
    let (low, middle, high) = ABOVE;
    if trace_point_no_ragdolls(state, point_horizontal - SIDE, point_vertical - low)? {
        if trace_point_no_ragdolls(state, point_horizontal + SIDE, point_vertical - low)? {
            if trace_point_no_ragdolls(state, point_horizontal, point_vertical - middle)? {
                if trace_point_no_ragdolls(state, point_horizontal, point_vertical - high)? {
                    blocked_above = 0.0;
                    if !trace_point_no_ragdolls(
                        state,
                        point_horizontal - SIDE,
                        point_vertical + BELOW,
                    )? {
                        if !trace_point_no_ragdolls(
                            state,
                            point_horizontal + SIDE,
                            point_vertical + BELOW,
                        )? {
                            unsupported = 0.0;
                        }
                    }
                }
            }
        }
    }
    let mut rays = 0.0;
    let mut projectile_hits = 0.0;
    let mut enemy_sight = 0.0;
    if blocked_above == 0.0 && unsupported == 0.0 {
        let water = &world.water;
        let mut water_index = 0.0;
        while water_index < state.watertotal {
            if point_horizontal > element(&water.wax, water_index)? - AREA_MARGIN {
                if point_horizontal
                    < element(&water.wax, water_index)?
                        + element(&water.waw, water_index)?
                        + AREA_MARGIN
                {
                    if point_vertical > element(&water.way, water_index)? - AREA_MARGIN {
                        if point_vertical
                            < element(&water.way, water_index)?
                                + element(&water.wah, water_index)?
                                + AREA_MARGIN
                        {
                            near_water = 1.0;
                            if element(&water.wadamage, water_index)? != 0.0 {
                                near_harmful_water = 1.0;
                            }
                            if near_water == 1.0 && near_harmful_water == 1.0 {
                                break;
                            }
                        }
                    }
                }
            }
            water_index += 1.0;
        }
        let pushers = &world.pushers;
        let mut pusher_index = 0.0;
        while pusher_index < state.pushstotal {
            if point_horizontal > element(&pushers.pushx, pusher_index)? - AREA_MARGIN {
                if point_horizontal < element(&pushers.pushw, pusher_index)? + AREA_MARGIN {
                    if point_vertical > element(&pushers.pushy, pusher_index)? - AREA_MARGIN {
                        if point_vertical < element(&pushers.pushh, pusher_index)? + AREA_MARGIN {
                            near_pusher = 1.0;
                            break;
                        }
                    }
                }
            }
            pusher_index += 1.0;
        }
        for entry in &level.timed_entries {
            if is_closer_than(
                horizontal,
                vertical,
                entry.position_horizontal,
                entry.position_vertical,
                RECENT_DISTANCE,
            ) {
                near_recent += 1.0;
                break;
            }
        }
        let my_team = world.mens.get(slot(state.mp_myid)?)?.team;
        let mut direction = 0.0;
        while direction < DIRECTIONS {
            let across = js_sin(direction / DIRECTIONS * core::f64::consts::PI * 2.0);
            let mut down = js_cos(direction / DIRECTIONS * core::f64::consts::PI * 2.0);
            if down < 0.0 {
                down *= DOWNWARD_STRETCH;
            }
            let mut reach = 0.0;
            while reach <= RAY_REACH {
                if reach > 0.0 || direction == 0.0 {
                    let end_horizontal = horizontal + across * reach;
                    let end_vertical = vertical + EYE_HEIGHT + down * reach;
                    let is_open = reach == 0.0
                        || trace_line_f_nopushers(
                            state,
                            horizontal,
                            vertical + EYE_HEIGHT,
                            end_horizontal,
                            end_vertical,
                            ThinRectangles::Test,
                        )?;
                    if is_open {
                        rays += 1.0;
                        projectile_hits +=
                            projectiles_reaching(state, world, end_horizontal, end_vertical)?;
                        enemy_sight += enemies_seeing(
                            state,
                            world,
                            my_team,
                            (horizontal, vertical),
                            (end_horizontal, end_vertical),
                        )?;
                    } else {
                        break;
                    }
                }
                reach += RAY_STEP;
            }
            direction += 1.0;
        }
        if rays > 0.0 {
            projectile_exposure = projectile_hits / rays;
            enemy_exposure = enemy_sight / rays;
        }
    } else {
        enemy_sight = NOT_STANDING_SIGHT;
    }
    let _ = enemy_sight;
    let [
        above_weight,
        floor_weight,
        water_weight,
        harmful_weight,
        pusher_weight,
        projectile_weight,
        enemy_weight,
        recent_weight,
    ] = WEIGHTS;
    let mut score = 0.0;
    score += blocked_above * above_weight;
    score += unsupported * floor_weight;
    score += near_water * water_weight;
    score += near_harmful_water * harmful_weight;
    score += near_pusher * pusher_weight;
    score += projectile_exposure * projectile_weight;
    score += enemy_exposure * enemy_weight;
    score += near_recent * recent_weight;
    option.score = score;
    option.time = time;
    option.blocked_above = blocked_above;
    option.unsupported = unsupported;
    option.near_water = near_water;
    option.near_harmful_water = near_harmful_water;
    option.near_pusher = near_pusher;
    option.projectile_exposure = projectile_exposure;
    option.enemy_exposure = enemy_exposure;
    option.near_recent = near_recent;
    Some(())
}

/// The projectiles whose path within 90 ticks comes near a ray's end
/// and sees it (each counts once): a path that a wall cuts before it
/// comes near ends that projectile's test.
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
fn projectiles_reaching(
    state: &mut State,
    world: &World,
    end_horizontal: f64,
    end_vertical: f64,
) -> Option<f64> {
    let mut hits = 0.0;
    let mut index = 0.0;
    while index <= state.pulsmax {
        let projectile = world.puls.get(slot(index)?).and_then(Option::as_ref);
        if let Some(projectile) = projectile {
            if projectile.visible {
                let mut step = 0.0;
                while step < PROJECTILE_STEPS {
                    let path_horizontal = projectile.position_horizontal + projectile.spx * step;
                    let path_vertical = projectile.position_vertical + projectile.spy * step;
                    if is_closer_than(
                        path_horizontal,
                        path_vertical,
                        end_horizontal,
                        end_vertical,
                        PROJECTILE_DISTANCE,
                    ) {
                        if step > 0.0 {
                            if !trace_line_f_nopushers(
                                state,
                                projectile.position_horizontal,
                                projectile.position_vertical,
                                path_horizontal,
                                path_vertical,
                                ThinRectangles::Skip,
                            )? {
                                break;
                            }
                        }
                        if trace_line_f_nopushers(
                            state,
                            path_horizontal,
                            path_vertical,
                            end_horizontal,
                            end_vertical,
                            ThinRectangles::Skip,
                        )? {
                            hits += 1.0;
                            break;
                        }
                    }
                    step += 1.0;
                }
            }
        }
        index += 1.0;
    }
    Some(hits)
}

/// The sight of a ray's end by living enemy players: for each, its rays
/// (as the point's, from its eyes) are tried in turn, and the first one
/// within 1800 units of the end that sees it adds `2` less the distance
/// between the enemy and the point over 1800. A ray that a wall cuts ends
/// that direction's rays.
#[expect(
    clippy::collapsible_if,
    clippy::float_cmp,
    reason = "Keep the original nested tests and comparisons"
)]
fn enemies_seeing(
    state: &mut State,
    world: &World,
    my_team: f64,
    point: (f64, f64),
    end: (f64, f64),
) -> Option<f64> {
    let mut sight = 0.0;
    let mut character = 0.0;
    while character < state.playerstotal {
        let enemy = world.mens.get(slot(character)?)?;
        if my_team != enemy.team {
            if !enemy.dead {
                if enemy.io {
                    if enemy.isplayer {
                        sight += enemy_sight(state, enemy, point, end)?;
                    }
                }
            }
        }
        character += 1.0;
    }
    Some(sight)
}

/// The labeled loop `both` of one enemy: the sight its first ray that
/// sees the ray's end adds, 0 when none does (the `break both` is the
/// return).
fn enemy_sight(
    state: &mut State,
    enemy: &crate::contact::Player,
    (horizontal, vertical): (f64, f64),
    (end_horizontal, end_vertical): (f64, f64),
) -> Option<f64> {
    let mut direction = 0.0;
    while direction < DIRECTIONS {
        let across = js_sin(direction / DIRECTIONS * core::f64::consts::PI * 2.0);
        let mut down = js_cos(direction / DIRECTIONS * core::f64::consts::PI * 2.0);
        if down < 0.0 {
            down *= DOWNWARD_STRETCH;
        }
        let mut reach = 0.0;
        while reach <= RAY_REACH {
            if reach > 0.0 || direction == 0.0 {
                let enemy_horizontal = enemy.position_horizontal + across * reach;
                let enemy_vertical = enemy.position_vertical + EYE_HEIGHT + down * reach;
                let is_near = is_closer_than(
                    end_horizontal,
                    end_vertical,
                    enemy_horizontal,
                    enemy_vertical,
                    SIGHT_DISTANCE,
                );
                if is_near {
                    let is_open = reach == 0.0
                        || trace_line_f_nopushers(
                            state,
                            enemy.position_horizontal,
                            enemy.position_vertical + EYE_HEIGHT,
                            enemy_horizontal,
                            enemy_vertical,
                            ThinRectangles::Test,
                        )?;
                    if !is_open {
                        break;
                    }
                    let sees = trace_line_f_nopushers(
                        state,
                        end_horizontal,
                        end_vertical,
                        enemy_horizontal,
                        enemy_vertical,
                        ThinRectangles::Skip,
                    )?;
                    if sees {
                        return Some(
                            SIGHT_BASE
                                - dist2_d(
                                    horizontal,
                                    vertical,
                                    enemy.position_horizontal,
                                    enemy.position_vertical,
                                ) / SIGHT_DISTANCE,
                        );
                    }
                }
            }
            reach += RAY_STEP;
        }
        direction += 1.0;
    }
    Some(0.0)
}
