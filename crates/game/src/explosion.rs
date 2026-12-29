//! `physics_explosion_no_sprite`: an explosion's push and damage without its sprite. It
//! shakes the screen, pushes the shown flakes, pushes and hurts every character atom and
//! every other atom in its reach that no wall or shield grenade covers, breaks barrels,
//! damages vehicles, wakes the bots near it and breaks lamps.
use crate::alert::alerted;
use crate::atom::{World, slot};
use crate::atom_life::{SleepTimer, wake_up_atom};
use crate::barrel::{BarrelBlow, BarrelSync, hurt_barrel, number_at};
use crate::contact::{Event, Events, State, js_max};
use crate::last_shot_by_gun::LastShotByGun;
use crate::line_trace::trace_line;
use crate::physics::dist2_d;
use crate::script_value::read;
use crate::site::Site;
use crate::wave_damage::{
    ExplosionHit, apply_wave_damage_to_player_atom, global_atom_id_toplayer_local_atom_id,
};
use alloc::string::String;
use alloc::vec::Vec;
use pb2_js_number::js_sqrt;

/// Screen center the shake measures from, horizontal and vertical.
const SHAKE_CENTER: (f64, f64) = (400.0, 200.0);

/// Shake per unit of size over 50, times 3, and the share of the
/// strength that shakes.
const SHAKE_FACTORS: (f64, f64, f64) = (50.0, 3.0, 0.2);

/// Share of the size within which a flake is hit.
const FLAKE_HIT_SHARE: f64 = 0.75;

/// Push of a flake per unit of distance and of push.
const FLAKE_PUSH: f64 = 3.0;

/// Least distance an atom counts at.
const LEAST_DISTANCE: f64 = 0.5;

/// Margin of a shield grenade's box and of its radius.
const SHIELD_MARGIN: f64 = 5.0;

/// Least root of an atom's radius the push divides by.
const LEAST_ROOT: f64 = 5.0;

/// Push of an atom per unit of strength over its radius' root.
const ATOM_PUSH: f64 = 7.0;

/// Share of the size within which an atom is hurt.
pub(crate) const HURT_SHARE: f64 = 0.75;

/// Share of the damage a barrel takes, and a vehicle.
const DAMAGE_DIVISORS: (f64, f64) = (4.0, 3.0);

/// Atom materials of a character.
const CHARACTER_MATERIALS: [f64; 2] = [1.0, 0.0];

/// Atom material of a barrel.
const BARREL_MATERIAL: f64 = 3.0;

/// Atom materials of a vehicle.
const VEHICLE_MATERIALS: [f64; 5] = [5.0, 4.0, 6.0, 7.0, 9.0];

/// Vehicle kinds an explosion damages.
const DAMAGED_KINDS: [f64; 4] = [0.0, 1.0, 3.0, 4.0];

/// Reach beyond the size within which a bot of another team, and of the
/// same team, hears the explosion.
const HEARING: (f64, f64) = (400.0, 20.0);

/// Whether the explosion shakes the screen, the parameter
/// `shakes_screen`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExplosionShake {
    /// `false`.
    Quiet,
    /// `true`.
    Shake,
}

/// `dist3_dm`: the length of a vector in three dimensions.
#[must_use]
pub fn dist3_dm(first: f64, second: f64, third: f64) -> f64 {
    js_sqrt(first * first + second * second + third * third)
}

/// The explosion at `center` with `strength` (size, power, damage), by
/// player `by` (-1 for none), from `source`. `clock` is `getTimer()`,
/// which the callees read, the light map redraw of a lamp it breaks
/// among them. `None` where the original throws, a draw is
/// missing, or it reaches code not translated.
///
/// # Quirk
/// The NaN test reads `isNaN(x)||isNaN(x)`: a NaN vertical position
/// passes.
///
/// In multiplayer with `mp_favor_the_shooter` before netcode 3 the local
/// player's explosion keeps a hit list ([`HitList`]), reported after the
/// atoms ([`report_hit_list`]).
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    clippy::too_many_arguments,
    reason = "Keep the original exact comparisons, nested tests and parameters"
)]
pub fn physics_explosion_no_sprite(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    center: (f64, f64),
    strength: (f64, f64, f64),
    by: f64,
    shake: ExplosionShake,
    source: impl Into<LastShotByGun>,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let source = source.into();
    let (horizontal, vertical) = center;
    let (size, power, damage) = strength;
    if horizontal.is_nan() || horizontal.is_nan() {
        return None;
    }
    if power > 0.0 {
        if shake == ExplosionShake::Shake {
            let (center_horizontal, center_vertical) = SHAKE_CENTER;
            let (per_size, times, shake_share) = SHAKE_FACTORS;
            state.shakeammout += state.dist_to_face
                / dist3_dm(
                    (horizontal + state.game_horizontal - center_horizontal) * state.game_scale,
                    (vertical + state.game_vertical - center_vertical) * state.game_scale,
                    state.dist_to_face,
                )
                * js_max(size / per_size * times, power)
                * shake_share;
        }
    }
    push_flakes(state, (horizontal, vertical, size, power))?;
    let mut hit_list: Option<HitList> = None;
    if state.mp_mode && state.mp_favor_the_shooter {
        if netcode(state)? < HIT_LIST_NETCODE {
            hit_list = Some(Vec::new());
        }
    }
    let mut atom = 0.0;
    while atom < state.atotal {
        push_atom(
            state,
            world,
            events,
            (atom, &mut hit_list),
            (horizontal, vertical, size, power, damage, by),
            source,
            clock,
        )?;
        atom += 1.0;
    }
    if let Some(list) = hit_list {
        report_hit_list(
            state,
            events,
            &list,
            (horizontal, vertical, size, power, damage, by),
            source,
        )?;
    }
    if by != -1.0 {
        wake_bots(
            state,
            world,
            events,
            (horizontal, vertical, size),
            by,
            clock,
        )?;
    }
    state.i6 = 0.0;
    while state.i6 < state.lampstotal {
        if number_at(&state.lamps_power2, state.i6) > 0.0 {
            let lamp = (
                number_at(&state.lamps_x, state.i6),
                number_at(&state.lamps_y, state.i6),
            );
            if dist2_d(horizontal, vertical, lamp.0, lamp.1) < size {
                if trace_line(state, world, horizontal, vertical, lamp.0, lamp.1)? {
                    let lamp = state.i6;
                    crate::bullet_logic::lamps::light::shot_light(
                        state, world, events, lamp, clock,
                    )?;
                }
            }
        }
        state.i6 += 1.0;
    }
    Some(())
}

/// The hit list of an explosion of the local player in multiplayer with
/// `mp_favor_the_shooter` before netcode 3: per character, as a property
/// key, the atom number, offset and strength of each atom it hit.
type HitList = Vec<(String, Vec<f64>)>;

/// The netcode from which explosions keep no hit list.
const HIT_LIST_NETCODE: f64 = 3.0;

/// The start of an entry of the hit list in `MP_custom_events`.
const HIT_LIST_PREFIX: &str = ";w|";

/// The separator of the hit list's fields.
const HIT_LIST_SEPARATOR: &str = "#";

/// `multiplayer.match_details.netcode`; the original throws without
/// details.
fn netcode(state: &mut State) -> Option<f64> {
    match state.multiplayer.netcode() {
        Some(found) => Some(found),
        None => crate::thrown::throw(state, Site::ExplosionMatchDetails),
    }
}

/// `r2(value)`, the text of the value rounded to hundredths.
fn r2(value: f64) -> f64 {
    crate::bullet_logic::characters::sync::r2(value)
}

/// The hit list's entries, per character in the order `for in` gives
/// them: `MP_custom_events+=";w|"+[by, r2(damage), hurt_full, r2(size),
/// r2(power), character, r2(x), r2(y), source].join("#")+"#"+hits`; the
/// global's setter only warns and keeps its value ([`Event::ExplosionHitList`]).
fn report_hit_list(
    state: &mut State,
    events: &mut Events,
    list: &HitList,
    explosion: (f64, f64, f64, f64, f64, f64),
    source: LastShotByGun,
) -> Option<()> {
    if netcode(state)? < HIT_LIST_NETCODE {
        let (horizontal, vertical, size, power, damage, by) = explosion;
        let text = crate::number_text::number_to_string;
        let order = crate::multiplayer::report::key_order(list.iter().map(|(key, _)| key.as_str()));
        for position in order {
            let (key, values) = list.get(position)?;
            let hurt_full = if state.expl_hurt_full {
                1.0
            } else {
                0.0
            };
            let source_text = match source {
                LastShotByGun::Number(found) => text(found),
                LastShotByGun::Text(found) => String::from(found),
            };
            let fields = [
                text(by),
                text(r2(damage)),
                text(hurt_full),
                text(r2(size)),
                text(r2(power)),
                key.clone(),
                text(r2(horizontal)),
                text(r2(vertical)),
                source_text,
            ];
            let hits: Vec<String> = values.iter().map(|value| text(*value)).collect();
            let mut entry = String::from(HIT_LIST_PREFIX);
            entry.push_str(&fields.join(HIT_LIST_SEPARATOR));
            entry.push_str(HIT_LIST_SEPARATOR);
            entry.push_str(&hits.join(HIT_LIST_SEPARATOR));
            events.push(Event::ExplosionHitList(entry));
        }
    }
    Some(())
}

/// Each shown flake within the size marks itself hit within 0.75 of it
/// and is pushed away; the global `xx` keeps the last distance and push.
/// The loop variable is a `let` of the loop. `None` where a flake below
/// `flakes_total` is missing, on which the original throws.
fn push_flakes(state: &mut State, explosion: (f64, f64, f64, f64)) -> Option<()> {
    let (horizontal, vertical, size, power) = explosion;
    let mut flake = 0.0;
    while flake < state.flakes_total {
        let found = state.flakes.flakes.get(slot(flake)?)?;
        if found.alpha > 0.0 {
            state.xx = dist2_d(
                horizontal,
                vertical,
                found.position_horizontal,
                found.position_vertical,
            );
            if state.xx < size * FLAKE_HIT_SHARE {
                state.flakes.flakes.get_mut(slot(flake)?)?.hit = true;
            }
            if state.xx < size {
                state.xx = power * js_sqrt((size - state.xx) / size) / state.xx;
                let push = state.xx;
                let pushed = state.flakes.flakes.get_mut(slot(flake)?)?;
                pushed.tox += (pushed.position_horizontal - horizontal) * push * FLAKE_PUSH;
                pushed.toy += (pushed.position_vertical - vertical) * push * FLAKE_PUSH;
            }
        }
        flake += 1.0;
    }
    Some(())
}

/// One atom of the loop: its distance in the global `xx`, then the push
/// of a character atom or of any other atom. The loop variable is a
/// `let` of the loop.
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
fn push_atom(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    (atom, hit_list): (f64, &mut Option<HitList>),
    explosion: (f64, f64, f64, f64, f64, f64),
    source: LastShotByGun,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let (horizontal, vertical, size, power, _, _) = explosion;
    let atom_state = read(&world.atoms.aio, atom);
    if !(atom_state.loosely_equals_boolean(true) || atom_state.loosely_equals_boolean(false)) {
        return Some(());
    }
    let atom_horizontal = number_at(&world.atoms.ax, atom);
    let atom_vertical = number_at(&world.atoms.ay, atom);
    state.xx = dist2_d(horizontal, vertical, atom_horizontal, atom_vertical);
    if state.xx < size {
        if trace_line(
            state,
            world,
            horizontal,
            vertical,
            atom_horizontal,
            atom_vertical,
        )? {
            if state.xx < LEAST_DISTANCE {
                state.xx = LEAST_DISTANCE;
            }
            if atom_horizontal.is_nan() || atom_vertical.is_nan() {
                return None;
            }
            if (size - state.xx) / size < 0.0
                || state.xx.is_nan()
                || size < 0.0
                || power.is_nan()
                || size.is_nan()
            {
                return None;
            }
            state.xx = power * js_sqrt((size - state.xx) / size) / state.xx;
            state.allow = true;
            check_shields(state, atom_horizontal, atom_vertical, horizontal, vertical)?;
            if state.allow {
                let material = number_at(&world.atoms.amat, atom);
                if CHARACTER_MATERIALS.contains(&material) {
                    push_character_atom(
                        state,
                        world,
                        events,
                        (atom, hit_list),
                        explosion,
                        source,
                        clock,
                    )?;
                } else {
                    push_other_atom(state, world, events, atom, explosion, clock)?;
                }
            }
        }
    }
    Some(())
}

/// A shield grenade covers the atom when the explosion is outside its
/// shield and the atom inside; the loop variable is the global `is2`.
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
fn check_shields(
    state: &mut State,
    atom_horizontal: f64,
    atom_vertical: f64,
    horizontal: f64,
    vertical: f64,
) -> Option<()> {
    state.is2 = 0.0;
    while state.is2 < state.shnades_total {
        let shield = state.shnades.get(slot(state.is2)?)?.clone();
        if shield.io {
            if atom_horizontal > shield.position_horizontal - shield.radius - SHIELD_MARGIN {
                if atom_horizontal < shield.position_horizontal + shield.radius + SHIELD_MARGIN {
                    if atom_vertical > shield.position_vertical - shield.radius - SHIELD_MARGIN {
                        if atom_vertical < shield.position_vertical + shield.radius + SHIELD_MARGIN
                        {
                            if dist2_d(
                                shield.position_horizontal,
                                shield.position_vertical,
                                horizontal,
                                vertical,
                            ) > shield.radius - SHIELD_MARGIN
                                && dist2_d(
                                    shield.position_horizontal,
                                    shield.position_vertical,
                                    atom_horizontal,
                                    atom_vertical,
                                ) < shield.radius
                            {
                                state.allow = false;
                                break;
                            }
                        }
                    }
                }
            }
        }
        state.is2 += 1.0;
    }
    Some(())
}

/// A character's atom: its character takes the wave when it can be hit
/// (the local player's explosion before netcode 3 noting the hit in the
/// hit list); an atom without a character is reported once and skipped.
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "The original compares strictly and nests its tests"
)]
fn push_character_atom(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    (atom, hit_list): (f64, &mut Option<HitList>),
    explosion: (f64, f64, f64, f64, f64, f64),
    source: LastShotByGun,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let (horizontal, vertical, size, power, damage, by) = explosion;
    let owner = number_at(&world.atoms.aof, atom);
    let Some(character) = slot(owner).filter(|index| *index < world.mens.len()) else {
        events.push(Event::ExplosionWithoutCharacter(atom, owner));
        return Some(());
    };
    if world.mens.get(character)?.can_be_hit {
        let hits = may_hurt(state, world, owner, by)?;
        let is_shooter = by == state.mp_myid && !state.mp_spectator;
        if state.mp_mode && state.mp_favor_the_shooter && is_shooter {
            if netcode(state)? < HIT_LIST_NETCODE {
                let Some(list) = hit_list.as_mut() else {
                    return crate::thrown::throw(state, Site::ExplosionHitList);
                };
                let key = crate::number_text::number_to_string(owner);
                if !list.iter().any(|(found, _)| *found == key) {
                    list.push((key.clone(), Vec::new()));
                }
                let local = global_atom_id_toplayer_local_atom_id(world, atom, character)?;
                let place = (
                    number_at(&world.atoms.ax, atom) - horizontal,
                    number_at(&world.atoms.ay, atom) - vertical,
                );
                let values = list.iter_mut().find(|(found, _)| *found == key)?;
                values
                    .1
                    .extend([local, r2(place.0), r2(place.1), r2(state.xx)]);
            }
        }
        if hits {
            let local = global_atom_id_toplayer_local_atom_id(world, atom, character)?;
            let atom_horizontal = number_at(&world.atoms.ax, atom);
            let atom_vertical = number_at(&world.atoms.ay, atom);
            let strength = state.xx;
            let is_reported = state.mp_mode && by == state.mp_myid && !state.mp_spectator;
            apply_wave_damage_to_player_atom(
                state,
                world,
                events,
                ExplosionHit {
                    by,
                    character,
                    local,
                    offset: (atom_horizontal - horizontal, atom_vertical - vertical),
                    strength,
                    damage,
                    hurt_full: state.expl_hurt_full,
                    size,
                    power,
                    origin: (horizontal, vertical),
                    source,
                    time: -1.0,
                    report: is_reported,
                },
                clock,
            )?;
        }
    }
    Some(())
}

/// Whether this client applies the wave to the character `owner`: in
/// multiplayer the shooter's or the victim's client, or any client when
/// neither is a player. The original's `false` at the declaration is
/// overwritten on every path.
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
fn may_hurt(state: &State, world: &World, owner: f64, by: f64) -> Option<bool> {
    let mut hits;
    if state.mp_mode {
        if state.mp_favor_the_shooter {
            hits = by == state.mp_myid && !state.mp_spectator;
        } else {
            hits = owner == state.mp_myid && !state.mp_spectator;
        }
        if (by == state.mp_myid && !state.mp_spectator && !world.mens.get(slot(owner)?)?.isplayer)
            || (owner == state.mp_myid
                && !state.mp_spectator
                && (by == -1.0 || !world.mens.get(slot(by)?)?.isplayer))
        {
            hits = true;
        }
        if !world.mens.get(slot(owner)?)?.isplayer
            && (by == -1.0 || !world.mens.get(slot(by)?)?.isplayer)
        {
            hits = true;
        }
    } else {
        hits = true;
    }
    Some(hits)
}

/// Any other atom: woken and pushed; close enough, a barrel's atom
/// hurts its barrel and a vehicle's atom its vehicle.
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons, nested tests and branch order"
)]
fn push_other_atom(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    atom: f64,
    explosion: (f64, f64, f64, f64, f64, f64),
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let (horizontal, vertical, size, _, damage, by) = explosion;
    if number_at(&world.atoms.arad, atom) < 0.0 {
        return None;
    }
    state.yy = js_sqrt(number_at(&world.atoms.arad, atom));
    if state.yy < LEAST_ROOT {
        state.yy = LEAST_ROOT;
    }
    wake_up_atom(world, atom, SleepTimer::Reset)?;
    let index = slot(atom)?;
    let push_horizontal =
        (number_at(&world.atoms.ax, atom) - horizontal) * state.xx / state.yy * ATOM_PUSH;
    *world.atoms.atox.get_mut(index)? += push_horizontal;
    let push_vertical =
        (number_at(&world.atoms.ay, atom) - vertical) * state.xx / state.yy * ATOM_PUSH;
    *world.atoms.atoy.get_mut(index)? += push_vertical;
    if state.xx < size * HURT_SHARE {
        let material = number_at(&world.atoms.amat, atom);
        let (barrel_share, vehicle_share) = DAMAGE_DIVISORS;
        if material == BARREL_MATERIAL {
            let barrel = number_at(&world.atoms.aof, atom) - state.owner_base_barrels;
            if world.barrels.get(slot(barrel)?)?.hea > 0.0 {
                if by == state.mp_myid
                    || by == -1.0
                    || !world.mens.get(slot(by)?)?.isplayer
                    || !state.mp_mode
                {
                    let found = world.barrels.get_mut(slot(barrel)?)?;
                    found.hea -= damage / barrel_share;
                    found.master = by;
                    hurt_barrel(
                        state,
                        world,
                        events,
                        barrel,
                        BarrelSync::Send,
                        BarrelBlow::Explosion,
                        clock,
                    )?;
                }
            }
        }
        if VEHICLE_MATERIALS.contains(&material) {
            let vehicle = number_at(&world.atoms.aof, atom) - state.owner_base_vehicles;
            let found = slot(vehicle).and_then(|index| world.vehicles.get_mut(index));
            if let Some(found) = found {
                if DAMAGED_KINDS.contains(&found.typ) {
                    found.hea -= damage / vehicle_share;
                }
            }
        }
    }
    Some(())
}

/// The bots in hearing of the explosion and in sight of it hunt its
/// author; the loop variable is the global `i6`.
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
fn wake_bots(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    explosion: (f64, f64, f64),
    by: f64,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let (horizontal, vertical, size) = explosion;
    let (other_team, same_team) = HEARING;
    state.i6 = 0.0;
    while state.i6 < state.playerstotal {
        let index = slot(state.i6)?;
        let bot = world.mens.get(index)?;
        if bot.io {
            if !bot.isplayer {
                let toe = bot.b_toe;
                let head = bot.b_head_start;
                let team = bot.team;
                state.xx = dist2_d(
                    horizontal,
                    vertical,
                    number_at(&world.atoms.ax, toe),
                    number_at(&world.atoms.ay, toe),
                );
                let hears_other =
                    state.xx < size + other_team && team != world.mens.get(slot(by)?)?.team;
                let hears = hears_other
                    || (state.xx < size + same_team && team == world.mens.get(slot(by)?)?.team);
                if hears {
                    if trace_line(
                        state,
                        world,
                        horizontal,
                        vertical,
                        number_at(&world.atoms.ax, head),
                        number_at(&world.atoms.ay, head),
                    )? {
                        if !world.mens.get(index)?.dead {
                            alerted(state, world, events, index, clock)?;
                        }
                        world.mens.get_mut(index)?.hunt = by;
                    }
                }
            }
        }
        state.i6 += 1.0;
    }
    Some(())
}
