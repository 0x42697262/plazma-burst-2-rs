//! An explosion's wave on one atom of a character:
//! `apply_wave_damage_to_player_atom` (`$МсTОlT`, frame2.js:31080–31431)
//! with the atom lookups it uses (31028–31079) and the multiplayer check
//! `is_bullet_here_possible` (32184–32349).
use crate::atom::{ElementKey, World, slot};
use crate::atom_life::{SleepTimer, wake_up_atom};
use crate::barrel::number_at;
use crate::contact::{Event, Events, Player, State, js_max};
use crate::explosion::HURT_SHARE;
use crate::flow::{FlowSync, flow_at};
use crate::hurt::hurt;
use crate::last_shot_by_gun::LastShotByGun;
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

/// The white flash's extra opacity when the victim died.
///
/// Original: literal in `$МсTОlT`, game/scripts/frame2.js:31359–31359
const KILL_MARKER_ALPHA: f64 = 0.5;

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
    pub source: crate::last_shot_by_gun::LastShotByGun,
    /// When the hit was first tried, the parameter `$рссHТM`: -1 for a
    /// first try, which takes `getTimer()` (frame2.js:31114–31115).
    pub time: f64,
}

/// The number of an atom on character `character`: 0 toe, 1 and 2 legs,
/// 3 and 4 arms, 5 body, 6 and 7 head, 8 and 9 broken parts, else -1.
///
/// Original: `$сMIeАН`, game/scripts/frame2.js:31028–31052
/// Flash: `GlobalAtomIDToPlayerLocalAtomID`, `flash/pb2_re34_fla/MainTimeline.as:28274`
#[must_use]
pub fn global_atom_id_toplayer_local_atom_id(
    world: &World,
    atom: f64,
    character: usize,
) -> Option<f64> {
    let found = world.mens.get(character)?;
    let local = atoms_of(found)
        .iter()
        .position(|candidate| candidate.equals_number(atom));
    Some(match local {
        Some(position) => crate::atom::index_value(position)?,
        None => -1.0,
    })
}

/// The atom with number `local` on character `character`, or -1: the
/// inner `None` is the `undefined` of a removed corpse's atom
/// (frame2.js:37805–37814).
///
/// Original: `$M0eIТО`, game/scripts/frame2.js:31053–31078
#[must_use]
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
pub fn player_local_atom_id_toglobal_atom_id(
    world: &World,
    local: f64,
    character: usize,
) -> Option<Option<f64>> {
    let found = world.mens.get(character)?;
    for (position, atom) in atoms_of(found).into_iter().enumerate() {
        if crate::atom::index_value(position)? == local {
            return Some(atom);
        }
    }
    Some(Some(-1.0))
}

/// A character's atoms in the order of their numbers.
fn atoms_of(character: &Player) -> [Option<f64>; 10] {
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

/// The `netcode` from which the server checks hits itself.
///
/// Original: literal in `$рТeерО`, game/scripts/frame2.js:32189–32189
const SERVER_CHECKED_NETCODE: f64 = 3.0;

/// `$p1ceМ`, a cause of `lastshotbygun` that no gun fires.
///
/// Original: `$p1ceМ`, game/scripts/frame2.js:4795–4795
const NO_GUN_CAUSE: f64 = -1.0;

/// A hit this far from the shooter's view needs a free line, and no more
/// than the reach the pings allow.
///
/// Original: literals in `$рТeерО`, game/scripts/frame2.js:32243–32245
const FAR_HIT: f64 = 200.0;

/// The pings' reach: their sum times the first, at most the second.
///
/// Original: literals in `$рТeерО`, game/scripts/frame2.js:32245–32245
const PING_REACH: (f64, f64) = (1.75, 700.0);

/// A projectile of the shooter registered this near counts, and this
/// near needs no free line.
///
/// Original: literals in `$рТeерО`, game/scripts/frame2.js:32287, 32290
const NEAR_BULLET: (f64, f64) = (300.0, 50.0);

/// A hit this near the shooter's body counts if its gun is ready.
///
/// Original: literal in `$рТeерО`, game/scripts/frame2.js:32324–32324
const NEAR_SHOOTER: f64 = 200.0;

/// The arguments of `is_bullet_here_possible`, in order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BulletCheck {
    /// `$рlО0Т0`, `$орТTрe`: where the hit is.
    pub position: (f64, f64),
    /// `$e1рp0о`: the shooter's slot in `mens`, -1 for none.
    pub owner: f64,
    /// `$l0ТIp0`: the victim's slot; the original does not read it.
    pub victim: f64,
    /// `$pНAp1c`, `$ТTAHMo`: the position of the atom hit.
    pub target: (f64, f64),
    /// `currentFrame=-1`: the projectile's frame, -1 for any.
    pub current_frame: f64,
    /// `$МecHM=-1`: the power; the original does not read it.
    pub power: f64,
    /// `$pOHAcM=true`: look for the shooter's recent projectiles.
    pub is_recent_checked: bool,
    /// `$с0IеlH`: what hit, a gun's `thisis` or an explosion's `source`.
    pub source: LastShotByGun,
}

/// Whether the server would accept a hit here: always in single player,
/// from netcode 3, without favoring the shooter, with naive hit
/// confirmation, and for the local player's or nobody's hits. Else the
/// hit must come from a gun in play, be near enough the atom by the
/// pings with a free line, and be near a recent projectile of the
/// shooter or near the shooter with its gun ready. `None` where the
/// original reads a property of a missing object.
///
/// Original: `$рТeерО`, game/scripts/frame2.js:32184–32349
/// Flash: `IsBulletHerePossible`
///
/// # Quirk
/// A projectile's `thisis` is a number and a gun's `model` a text, so
/// `model===thisis` (32225) never holds: a hit by a gun is refused at
/// 32234 unless it is a sword's or the cause -1.
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    clippy::if_same_then_else,
    reason = "Keep the original exact comparisons, nested tests and empty branches"
)]
pub fn is_bullet_here_possible(
    state: &mut State,
    world: &World,
    check: BulletCheck,
) -> Option<bool> {
    if !state.mp_mode {
        return Some(true);
    }
    if state.netcode >= SERVER_CHECKED_NETCODE {
        return Some(true);
    }
    if !state.mp_favor_the_shooter {
        return Some(true);
    }
    if state.naive_hit_confirmation {
        return Some(true);
    }
    if check.owner == -1.0 {
        return Some(true);
    }
    if check.owner == state.mp_myid {
        return Some(true);
    }
    let is_swords = check.source == LastShotByGun::Number(crate::death::SWORDS);
    let is_no_gun = check.source == LastShotByGun::Number(NO_GUN_CAUSE);
    if is_swords {
    } else if is_no_gun {
    } else {
        let mut found = false;
        let mut gun = 0.0;
        while gun < state.gunstotal {
            let candidate = world.guns.get(slot(gun)?)?;
            if candidate.io {
                let is_model = match check.source {
                    LastShotByGun::Number(_) => false,
                    LastShotByGun::Text(text) => candidate.model == text,
                };
                if is_model {
                    found = true;
                    break;
                }
            }
            gun += 1.0;
        }
        if !found {
            return Some(false);
        }
    }
    let (horizontal, vertical) = check.position;
    let (target_horizontal, target_vertical) = check.target;
    let distance =
        crate::physics::dist2_d(horizontal, vertical, target_horizontal, target_vertical);
    if distance > FAR_HIT {
        let (ping_factor, most_reach) = PING_REACH;
        let ping = subject_ping(state, world)?;
        let reach = js_max(
            FAR_HIT,
            crate::contact::js_min((state.mp_ping2 + ping) * ping_factor, most_reach),
        );
        if distance > reach {
            return Some(false);
        }
        let is_free = crate::trace::trace_line_f_nopushers(
            state,
            horizontal,
            vertical,
            target_horizontal,
            target_vertical,
            crate::trace::ThinRectangles::Test,
        )?;
        if !is_free {
            return Some(false);
        }
    }
    if check.is_recent_checked {
        let (near, very_near) = NEAR_BULLET;
        let mut index = 0;
        while index < state.possible_bullet_data.len() {
            let bullet = *state.possible_bullet_data.get(index)?;
            if check.current_frame == -1.0 || bullet.current_frame == check.current_frame {
                if bullet.master == check.owner {
                    let distance = crate::physics::dist2_d(
                        horizontal,
                        vertical,
                        bullet.position_horizontal,
                        bullet.position_vertical,
                    );
                    if distance < near {
                        if distance < very_near
                            || crate::trace::trace_line_f_nopushers(
                                state,
                                horizontal,
                                vertical,
                                bullet.position_horizontal,
                                bullet.position_vertical,
                                crate::trace::ThinRectangles::Test,
                            )?
                        {
                            return Some(true);
                        }
                    }
                }
            }
            index += 1;
        }
        let shooter = world.mens.get(slot(check.owner)?)?;
        let body = shooter.b_body;
        let near_shooter = crate::physics::dist2_d(
            horizontal,
            vertical,
            number_at(&world.atoms.ax, body),
            number_at(&world.atoms.ay, body),
        ) < NEAR_SHOOTER;
        if near_shooter {
            if shooter.curwea == -1.0 || world.guns.get(slot(shooter.curwea)?)?.ready {
                return Some(true);
            }
        }
    } else {
        return Some(true);
    }
    Some(false)
}

/// `mc2.ping`: a character's ping, NaN for a gun, barrel or vehicle,
/// which have none; `None` where `mc2` holds no object.
fn subject_ping(state: &State, world: &World) -> Option<f64> {
    Some(match state.mc2? {
        crate::contact::Subject::Character(index) => world.mens.get(index)?.ping,
        crate::contact::Subject::Gun(_)
        | crate::contact::Subject::Barrel(_)
        | crate::contact::Subject::Vehicle(_)
        | crate::contact::Subject::Decor(_) => f64::NAN,
    })
}

/// The wave pushes the character and its atom, and close enough hurts
/// it, bleeds it, credits the explosion's author and calls [`hurt`].
/// The global `i6` holds the atom. `clock` is `getTimer()`, read where
/// the original reads it. `None` where the original throws, a draw is
/// missing, or it reaches code not translated.
///
/// Original: `$МсTОlT`, game/scripts/frame2.js:31080–31431
/// Flash: `ApplyWaveDamageToPlayerAtom`, `flash/pb2_re34_fla/MainTimeline.as:28364`
///
/// # Incomplete
/// The hit list `$АсM10` of multiplayer, which the only caller passes as
/// `null` (frame2.js:31169–31209, 31211–31215, 31317–31324, 31381–31394),
/// the retry of a hit the server would refuse (31120–31144) and the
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
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let mut hit = hit;
    let character = hit.character;
    let atom = player_local_atom_id_toglobal_atom_id(world, hit.local, character)?;
    state.i6 = atom?;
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
    if hit.time == -1.0 {
        hit.time = clock();
    }
    let check = BulletCheck {
        position: hit.origin,
        owner: hit.by,
        victim: number_at(&world.atoms.aof, state.i6),
        target: (
            number_at(&world.atoms.ax, state.i6),
            number_at(&world.atoms.ay, state.i6),
        ),
        current_frame: -1.0,
        power: -1.0,
        is_recent_checked: true,
        source: hit.source,
    };
    if !is_bullet_here_possible(state, world, check)? {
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
                        hurt_character(state, world, events, hit, bleeds, clock)?;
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
            hurt(state, world, events, owner, power, clock)?;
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
    clock: &dyn Fn() -> f64,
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
            damage = take_damage(state, world, hit, damage, clock)?;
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
                        state.whitness_alpha += math_abs(damage) / divisor / found.hmax;
                        if found.hea <= 0.0 {
                            state.whitness_alpha += KILL_MARKER_ALPHA;
                        }
                        state.whitness_visible = true;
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
    clock: &dyn Fn() -> f64,
) -> Option<f64> {
    let mut damage = damage;
    let by = hit.by;
    let owner = number_at(&world.atoms.aof, state.i6);
    let found = world.mens.get_mut(hit.character)?;
    if by == owner {
        if found.whenlastshot < clock() - CREDIT_TIME {
            found.lastshotby = by;
        }
    } else {
        found.lastshotby = by;
    }
    found.lastshotbygun = hit.source;
    found.whenlastshot = clock();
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
    if found.b_leg1.equals_number(atom) || found.b_leg2.equals_number(atom) {
        found.hp_legs -= loss;
    } else if found.b_body.equals_number(atom) || found.b_toe.equals_number(atom) {
        found.hp_body -= loss;
    } else if found.b_head_end.equals_number(atom) || found.b_head_start.equals_number(atom) {
        found.hp_head -= loss;
    } else if found.b_arm1.equals_number(atom) || found.b_arm2.equals_number(atom) {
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
