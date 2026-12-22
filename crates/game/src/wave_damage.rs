//! An explosion's wave on one atom of a character:
//! `apply_wave_damage_to_player_atom` (`$МсTОlT`, frame2.js:31080–31431)
//! with the atom lookups it uses (31028–31079) and the multiplayer check
//! `is_bullet_here_possible` (32184).
use crate::atom::{World, slot};
use crate::atom_life::{SleepTimer, wake_up_atom};
use crate::barrel::number_at;
use crate::contact::{Event, Events, Player, State, js_max};
use crate::explosion::HURT_SHARE;
use crate::flow::{FlowSync, flow_at};
use crate::hurt::hurt;
use crate::physics::math_abs;
use pb2_js_number::js_sqrt;

/// Least root of an atom's radius the push divides by.
///
/// Original: literal in `$МсTОlT`, game/scripts/frame2.js:31147–31148
const LEAST_ROOT: f64 = 5.0;

/// Stability lost per unit of power: `0.1/4`.
///
/// Original: literals in `$МсTОlT`, game/scripts/frame2.js:31152–31152
const STABILITY_LOSS: (f64, f64) = (0.1, 4.0);

/// Push of the atom, and of the blood flow, per unit of strength.
///
/// Original: literals in `$МсTОlT`, game/scripts/frame2.js:31159, 31233
const ATOM_PUSH: f64 = 7.0;

/// A draw times this below the damage makes the hit bleed.
///
/// Original: literal in `$МсTОlT`, game/scripts/frame2.js:31227–31227
const BLEED_CHANCE: f64 = 50.0;

/// Milliseconds after a hit by another during which a hit by oneself
/// does not take the credit.
///
/// Original: literal in `$МсTОlT`, game/scripts/frame2.js:31240–31240
const CREDIT_TIME: f64 = 7000.0;

/// Share of the damage one's own explosion does, in multiplayer and in
/// single player.
///
/// Original: literals in `$МсTОlT`, game/scripts/frame2.js:31258, 31263
const OWN_SHARE: (f64, f64) = (0.5, 0.3);

/// Damage is health over this divisor, and at least the least loss.
///
/// Original: literals in `$МсTОlT`, game/scripts/frame2.js:31270–31270
const HEALTH_LOSS: (f64, f64) = (6.0, 0.1);

/// Effect kind and drop count of the blood flow.
///
/// Original: literals in `$МсTОlT`, game/scripts/frame2.js:31315–31315
const FLOW: (f64, f64) = (0.0, 2.0);

/// Atom materials of a character.
///
/// Original: literals in `$МсTОlT`, game/scripts/frame2.js:31221–31221
const ATOM_MATERIALS: [f64; 2] = [1.0, 0.0];

/// The wave of an explosion on one atom of a character.
#[derive(Debug, Clone, Copy)]
pub struct ExplosionHit {
    /// Player who made the explosion, or -1.
    pub by: f64,
    /// Slot in `mens` of the character, the parameter `$olНо0`.
    pub character: usize,
    /// The atom's number on the character, from
    /// [`global_atom_id_toplayer_local_atom_id`].
    pub local: f64,
    /// The atom's offset from the explosion.
    pub offset: (f64, f64),
    /// Strength of the wave at the atom, the parameter `$HОpcl`.
    pub strength: f64,
    /// Damage of the explosion.
    pub damage: f64,
    /// The explosion hurts its own team, the parameter `$оT1Te`.
    pub hurt_full: bool,
    /// Size of the explosion.
    pub size: f64,
    /// Power of the explosion.
    pub power: f64,
    /// Center of the explosion.
    pub origin: (f64, f64),
    /// What made the explosion, kept as `lastshotbygun`.
    pub source: &'static str,
}

/// The number of an atom on character `character`: 0 toe, 1 and 2 legs,
/// 3 and 4 arms, 5 body, 6 and 7 head, 8 and 9 broken parts, else -1.
///
/// Original: `$сMIeАН`, game/scripts/frame2.js:31028–31052
/// Flash: `GlobalAtomIDToPlayerLocalAtomID`, `flash/pb2_re34_fla/MainTimeline.as:28274`
#[must_use]
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
pub fn global_atom_id_toplayer_local_atom_id(
    world: &World,
    atom: f64,
    character: usize,
) -> Option<f64> {
    let found = world.mens.get(character)?;
    let local = atoms_of(found)
        .iter()
        .position(|candidate| *candidate == atom);
    Some(match local {
        Some(position) => crate::atom::index_value(position)?,
        None => -1.0,
    })
}

/// The atom with number `local` on character `character`, or -1.
///
/// Original: `$M0eIТО`, game/scripts/frame2.js:31053–31078
#[must_use]
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
pub fn player_local_atom_id_toglobal_atom_id(
    world: &World,
    local: f64,
    character: usize,
) -> Option<f64> {
    let found = world.mens.get(character)?;
    for (position, atom) in atoms_of(found).into_iter().enumerate() {
        if crate::atom::index_value(position)? == local {
            return Some(atom);
        }
    }
    Some(-1.0)
}

/// A character's atoms in the order of their numbers.
fn atoms_of(character: &Player) -> [f64; 10] {
    [
        character.b_toe,
        character.b_leg1,
        character.b_leg2,
        character.b_arm1,
        character.b_arm2,
        character.b_body,
        character.b_head_start,
        character.b_head_end,
        character.b_brk1,
        character.b_brk2,
    ]
}

/// Whether the server would accept a hit here: always in single player.
///
/// Original: `$рТeерО`, game/scripts/frame2.js:32184–32187
///
/// # Incomplete
/// The multiplayer checks, frame2.js:32189–32349, are not translated:
/// in multiplayer this returns `None`.
#[must_use]
pub fn is_bullet_here_possible(state: &State) -> Option<bool> {
    if !state.mp_mode {
        return Some(true);
    }
    None
}

/// The wave pushes the character and its atom, and close enough hurts
/// it, bleeds it, credits the explosion's author and calls [`hurt`].
/// The global `i6` holds the atom. `date_now` is what `getTimer()`
/// returns during the call. `None` where the original throws, a draw is
/// missing, or it reaches code not translated.
///
/// Original: `$МсTОlT`, game/scripts/frame2.js:31080–31431
/// Flash: `ApplyWaveDamageToPlayerAtom`, `flash/pb2_re34_fla/MainTimeline.as:28364`
///
/// # Incomplete
/// The hit list `$АсM10` of multiplayer, which the only caller passes as
/// `null` (frame2.js:31169–31209, 31211–31215, 31317–31324, 31381–31394),
/// the retry of a hit the server would refuse (31119–31144) and the
/// multiplayer branches that read the server's state (31275) or apply a
/// favored shooter's hit (31399–31414) are not translated: there this
/// returns `None`.
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    clippy::nonminimal_bool,
    reason = "Keep the original exact comparisons, nested tests and conditions"
)]
pub fn apply_wave_damage_to_player_atom(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    hit: ExplosionHit,
    date_now: f64,
) -> Option<()> {
    let character = hit.character;
    state.i6 = player_local_atom_id_toglobal_atom_id(world, hit.local, character)?;
    let character_id = world.mens.get(character)?.idd;
    if state.i6 == -1.0 {
        events.push(Event::WaveWithoutAtom(state.i6));
        return Some(());
    }
    if state.mp_mode {
        if hit.damage <= 0.0 {
            return Some(());
        }
    }
    if !is_bullet_here_possible(state)? {
        return None;
    }
    let atom = state.i6;
    state.yy = js_sqrt(number_at(&world.atoms.arad, atom));
    if state.yy < LEAST_ROOT {
        state.yy = LEAST_ROOT;
    }
    wake_up_atom(world, atom, SleepTimer::Reset)?;
    let (offset_horizontal, offset_vertical) = hit.offset;
    let found = world.mens.get(character)?;
    let (loss_factor, loss_divisor) = STABILITY_LOSS;
    let stability_loss =
        math_abs(hit.power) * loss_factor / loss_divisor * found.mobility / found.scale;
    let push_horizontal =
        offset_horizontal * hit.strength / state.yy * found.mobility * found.mobility / found.scale;
    let push_vertical =
        offset_vertical * hit.strength / state.yy * found.mobility * found.mobility / found.scale;
    let found = world.mens.get_mut(character)?;
    found.tox += push_horizontal;
    found.toy += push_vertical;
    let atom_push_horizontal =
        offset_horizontal * hit.strength / state.yy * ATOM_PUSH * found.mobility * found.mobility
            / found.scale;
    let atom_push_vertical =
        offset_vertical * hit.strength / state.yy * ATOM_PUSH * found.mobility * found.mobility
            / found.scale;
    if !state.mp_mode
        || state.apply_remote_impulses
        || character_id == state.mp_myid
        || !found.isplayer
    {
        found.stability -= stability_loss;
        let index = slot(atom)?;
        *world.atoms.atox.get_mut(index)? += atom_push_horizontal;
        *world.atoms.atoy.get_mut(index)? += atom_push_vertical;
    }
    let mut hurt_now = false;
    let mut bleeds = false;
    if hit.strength < hit.size * HURT_SHARE {
        if ATOM_MATERIALS.contains(&number_at(&world.atoms.amat, state.i6)) {
            let found = world.mens.get(character)?;
            if found.io {
                if found.incar == -1.0 {
                    if hit.damage > 0.0 {
                        bleeds = state.random()? * BLEED_CHANCE < hit.damage;
                        hurt_character(state, world, events, hit, bleeds, date_now)?;
                        hurt_now = true;
                        let owner = number_at(&world.atoms.aof, state.i6);
                        if owner == state.mp_myid {
                            let (origin_horizontal, origin_vertical) = hit.origin;
                            let (divisor, _) = HEALTH_LOSS;
                            let direction = (
                                origin_horizontal - number_at(&world.atoms.ax, state.i6),
                                origin_vertical - number_at(&world.atoms.ay, state.i6),
                            );
                            let power = math_abs(hit.damage) / divisor;
                            crate::hurt_feedback::hurt_my_player(
                                state, world, events, direction, power,
                            )?;
                        }
                    }
                }
            }
        }
    }
    if hurt_now {
        if state.mp_favor_the_shooter && state.mp_mode {
            return None;
        }
        let owner = number_at(&world.atoms.aof, state.i6);
        if !state.mp_mode
            || !world.mens.get(character)?.isplayer
            || (state.mp_mode && owner == state.mp_myid)
        {
            let power = if bleeds {
                1.0
            } else {
                0.0
            };
            hurt(state, world, events, owner, power, date_now)?;
        }
    }
    Some(())
}

/// The damage of a wave that hurts: credit, health, the blood flow, and
/// the hit marker of the local player's explosion. The damage may be
/// lessened for one's own explosion.
///
/// Original: block in `$МсTОlT`, game/scripts/frame2.js:31226–31366
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
fn hurt_character(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    hit: ExplosionHit,
    bleeds: bool,
    date_now: f64,
) -> Option<()> {
    let character = hit.character;
    let by = hit.by;
    let mut damage = hit.damage;
    let (offset_horizontal, offset_vertical) = hit.offset;
    let owner = number_at(&world.atoms.aof, state.i6);
    let team = world.mens.get(character)?.team;
    if by == -1.0 || team != world.mens.get(slot(by)?)?.team || by == owner || hit.hurt_full {
        let flow_horizontal = offset_horizontal * hit.strength * ATOM_PUSH;
        let flow_vertical = offset_vertical * hit.strength * ATOM_PUSH;
        let isplayer = world.mens.get(character)?.isplayer;
        if !state.mp_mode
            || (state.mp_myid == owner && !state.mp_spectator)
            || !isplayer
            || state.mp_favor_the_shooter
        {
            damage = take_damage(state, world, hit, damage, date_now)?;
            if !state.mp_mode || !isplayer || state.mp_favor_the_shooter {
                if bleeds {
                    bleed(state, world, events, (flow_horizontal, flow_vertical))?;
                }
            }
        }
        if !state.mp_favor_the_shooter {
            if state.mp_mode {
                if state.mp_myid == owner && !state.mp_spectator {
                    if bleeds {
                        bleed(state, world, events, (flow_horizontal, flow_vertical))?;
                        events.push(Event::SendHurtFlow(
                            owner,
                            number_at(&world.atoms.ax, state.i6),
                            number_at(&world.atoms.ay, state.i6),
                            flow_horizontal,
                            flow_vertical,
                            by,
                            damage,
                        ));
                    }
                }
            }
        }
    }
    if by == state.mp_myid {
        let found = world.mens.get(character)?;
        if !found.dead {
            if !state.mp_mode || !found.isplayer || state.mp_favor_the_shooter {
                if found.team != world.mens.get(slot(by)?)?.team {
                    let (divisor, _) = HEALTH_LOSS;
                    if state.hq && state.screen_effects {
                        events.push(Event::HitMarker(
                            math_abs(damage) / divisor / found.hmax,
                            found.hea <= 0.0,
                        ));
                    }
                    events.push(Event::DamageReport(damage / divisor));
                    crate::hit_sound::damage_report(state, damage / divisor);
                    let found = world.mens.get(character)?;
                    if found.hea <= 0.0 && !found.isplayer {
                        let same_team = found.team == world.mens.get(slot(state.mp_myid)?)?.team;
                        events.push(Event::FragReport(
                            same_team,
                            crate::atom::index_value(character)?,
                        ));
                        crate::hit_sound::queue_frag(state, crate::atom::index_value(character)?);
                    }
                }
            }
        }
    }
    Some(())
}

/// Credit the author, lessen one's own explosion and take the health
/// and the limb's health. Returns the damage after the lessening.
///
/// Original: block in `$МсTОlT`, game/scripts/frame2.js:31238–31305
#[expect(
    clippy::float_cmp,
    reason = "Keep the original exact comparisons and nested tests"
)]
fn take_damage(
    state: &mut State,
    world: &mut World,
    hit: ExplosionHit,
    damage: f64,
    date_now: f64,
) -> Option<f64> {
    let mut damage = damage;
    let by = hit.by;
    let owner = number_at(&world.atoms.aof, state.i6);
    let found = world.mens.get_mut(hit.character)?;
    if by == owner {
        if found.whenlastshot < date_now - CREDIT_TIME {
            found.lastshotby = by;
        }
    } else {
        found.lastshotby = by;
    }
    found.lastshotbygun = crate::last_shot_by_gun::LastShotByGun::Text(hit.source);
    found.whenlastshot = date_now;
    let (multiplayer_share, single_share) = OWN_SHARE;
    if !hit.hurt_full {
        if state.mp_mode {
            if owner == by {
                damage *= multiplayer_share;
            }
        } else if owner == by {
            damage *= single_share;
        }
    }
    let (divisor, least) = HEALTH_LOSS;
    found.hea -= js_max(least, math_abs(damage) / divisor);
    if state.mp_mode && found.isplayer && state.mp_myid != owner {
        return None;
    }
    let atom = state.i6;
    let loss = math_abs(damage) / divisor;
    if atom == found.b_leg1 || atom == found.b_leg2 {
        found.hp_legs -= loss;
    } else if atom == found.b_body || atom == found.b_toe {
        found.hp_body -= loss;
    } else if atom == found.b_head_end || atom == found.b_head_start {
        found.hp_head -= loss;
    } else if atom == found.b_arm1 || atom == found.b_arm2 {
        found.hp_arms -= loss;
    }
    Some(damage)
}

/// The blood flow at the atom, colored as its character.
///
/// Original: block in `$МсTОlT`, game/scripts/frame2.js:31314–31315
fn bleed(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    speed: (f64, f64),
) -> Option<()> {
    let owner = number_at(&world.atoms.aof, state.i6);
    state.effcolor = Some(owner);
    let (kind, drops) = FLOW;
    let origin = (
        number_at(&world.atoms.ax, state.i6),
        number_at(&world.atoms.ay, state.i6),
    );
    flow_at(
        state,
        world,
        events,
        origin,
        kind,
        speed,
        drops,
        FlowSync::Quiet,
    )
}
