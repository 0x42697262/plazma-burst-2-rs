//! The share of a limb's health a hit takes, the health it takes from
//! the part it hits, its blood and lost stability, and the local
//! player's damage counters.
use crate::atom::{ElementKey, World, slot};
use crate::bullet_logic::limb_damage::{ARMS, BODY, HEAD, LEAST_TARGET_HEALTH, LEGS, LimbHit};
use crate::contact::State;

/// What a hit on one part does, per unit of damage.
#[derive(Debug, Clone, Copy)]
struct PartHit {
    /// Limb health lost times the limb share, when `PLAZMA_GAME`.
    limb_health: f64,
    /// Health `hea` lost.
    health: f64,
    /// `$HMHОТl` (Flash `dmg_scaler`): the damage report's factor.
    damage_scale: f64,
    /// Blood added to the part's atom.
    blood: f64,
    /// Stability lost times the mobility.
    stability: f64,
    /// Added to `FUN_DAMAGE_MADE` for the local player's hit.
    damage_made: f64,
    /// Added to `FUN_DAMAGE_TAKEN` when the local player is hit.
    damage_taken: f64,
}

/// A hit on the body.
///
/// Original: literals in `$eМcМlТ`, game/scripts/frame2.js:32536–32551
const BODY_HIT: PartHit = PartHit {
    limb_health: 25.0,
    health: 25.0,
    damage_scale: 25.0,
    blood: 2.0,
    stability: 0.1,
    damage_made: 25.0,
    damage_taken: 25.0,
};

/// A hit on the head.
///
/// Original: literals in `$eМcМlТ`, game/scripts/frame2.js:32562–32580
const HEAD_HIT: PartHit = PartHit {
    limb_health: 25.0,
    health: 55.0,
    damage_scale: 55.0,
    blood: 4.0,
    stability: 0.19,
    damage_made: 55.0,
    damage_taken: 55.0,
};

/// A hit on the legs.
///
/// Original: literals in `$eМcМlТ`, game/scripts/frame2.js:32591–32609
const LEGS_HIT: PartHit = PartHit {
    limb_health: 25.0,
    health: 30.0,
    damage_scale: 30.0,
    blood: 2.0,
    stability: 0.15,
    damage_made: 35.0,
    damage_taken: 35.0,
};

/// A hit on the arms.
///
/// Original: literals in `$eМcМlТ`, game/scripts/frame2.js:32620–32638
const ARMS_HIT: PartHit = PartHit {
    limb_health: 25.0,
    health: 20.0,
    damage_scale: 20.0,
    blood: 2.0,
    stability: 0.05,
    damage_made: 20.0,
    damage_taken: 20.0,
};

/// Share of a limb's health loss on an ally of the local player with low
/// health on: alive, and dying.
///
/// Original: literals in `$eМcМlТ`, game/scripts/frame2.js:32514, 32516
const ALLY_LIMB_SHARE: (f64, f64) = (0.2, 0.4);

/// A draw above this bleeds the first leg or arm, else the second.
///
/// Original: literals in `$eМcМlТ`, game/scripts/frame2.js:32597, 32626
const FIRST_LIMB_CHANCE: f64 = 0.5;

/// The part's health, blood and stability, as the part `hit.part`
/// decides; returns `$HMHОТl`, 0 for no part. `damage` is `v`,
/// `limb_share` `$lOМlTp`. `None` where the original throws on a
/// negative damage, writes outside the atom arrays, or a draw is missing.
///
/// Original: block in `$eМcМlТ`, game/scripts/frame2.js:32526–32646
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
pub(crate) fn take_part_health(
    state: &mut State,
    world: &mut World,
    hit: &LimbHit,
    damage: f64,
    limb_share: f64,
) -> Option<f64> {
    let character = slot(hit.character)?;
    let mut damage_scale = 0.0;
    if damage < 0.0 {
        return None;
    }
    if hit.part == BODY {
        {
            let found = world.mens.get_mut(character)?;
            if hit.flag {
                if state.plazma_game {
                    found.hp_body -= damage * BODY_HIT.limb_health * limb_share;
                }
                found.hea -= damage * BODY_HIT.health;
            }
            damage_scale = BODY_HIT.damage_scale;
            let atom = found.b_body;
            add_blood(world, atom, damage * BODY_HIT.blood)?;
            let found = world.mens.get_mut(character)?;
            found.stability -= damage * BODY_HIT.stability * found.mobility;
            if hit.owner == state.mp_myid {
                if !world.mens.get(character)?.dead {
                    state.fun_damage_made += damage * BODY_HIT.damage_made;
                }
            }
            if state.mp_myid == hit.character {
                state.fun_damage_taken += damage * BODY_HIT.damage_taken;
            }
        }
    } else if hit.part == HEAD {
        {
            let found = world.mens.get_mut(character)?;
            if hit.flag {
                if state.plazma_game {
                    found.hp_head -= damage * HEAD_HIT.limb_health * limb_share;
                }
                found.hea -= damage * HEAD_HIT.health;
            }
            damage_scale = HEAD_HIT.damage_scale;
            let atom = found.b_head_start;
            add_blood(world, atom, damage * HEAD_HIT.blood)?;
            let found = world.mens.get_mut(character)?;
            found.stability -= damage * HEAD_HIT.stability * found.mobility;
            if hit.owner == state.mp_myid {
                if !world.mens.get(character)?.dead {
                    state.fun_headshots_made += 1.0;
                    state.fun_damage_made += damage * HEAD_HIT.damage_made;
                }
            }
            if state.mp_myid == hit.character {
                state.fun_damage_taken += damage * HEAD_HIT.damage_taken;
            }
        }
    } else if hit.part == LEGS {
        {
            let found = world.mens.get_mut(character)?;
            if hit.flag {
                if state.plazma_game {
                    found.hp_legs -= damage * LEGS_HIT.limb_health * limb_share;
                }
                found.hea -= damage * LEGS_HIT.health;
            }
            damage_scale = LEGS_HIT.damage_scale;
            let atom = if state.random()? > FIRST_LIMB_CHANCE {
                world.mens.get(character)?.b_leg1
            } else {
                world.mens.get(character)?.b_leg2
            };
            add_blood(world, atom, damage * LEGS_HIT.blood)?;
            let found = world.mens.get_mut(character)?;
            found.stability -= damage * LEGS_HIT.stability * found.mobility;
            if hit.owner == state.mp_myid {
                if !world.mens.get(character)?.dead {
                    state.fun_damage_made += damage * LEGS_HIT.damage_made;
                }
            }
            if state.mp_myid == hit.character {
                state.fun_damage_taken += damage * LEGS_HIT.damage_taken;
            }
        }
    } else if hit.part == ARMS {
        {
            let found = world.mens.get_mut(character)?;
            if hit.flag {
                if state.plazma_game {
                    found.hp_arms -= damage * ARMS_HIT.limb_health * limb_share;
                }
                found.hea -= damage * ARMS_HIT.health;
            }
            damage_scale = ARMS_HIT.damage_scale;
            let atom = if state.random()? > FIRST_LIMB_CHANCE {
                world.mens.get(character)?.b_arm1
            } else {
                world.mens.get(character)?.b_arm2
            };
            add_blood(world, atom, damage * ARMS_HIT.blood)?;
            let found = world.mens.get_mut(character)?;
            found.stability -= damage * ARMS_HIT.stability * found.mobility;
            if hit.owner == state.mp_myid {
                if !world.mens.get(character)?.dead {
                    state.fun_damage_made += damage * ARMS_HIT.damage_made;
                }
            }
            if state.mp_myid == hit.character {
                state.fun_damage_taken += damage * ARMS_HIT.damage_taken;
            }
        }
    }
    Some(damage_scale)
}

/// `ablood[atom]+=amount`; `None` where the atom is not an element.
fn add_blood(world: &mut World, atom: impl ElementKey, amount: f64) -> Option<()> {
    *world.atoms.ablood.get_mut(slot(atom)?)? += amount;
    Some(())
}

/// `$lOМlTp` (Flash `physhit`): the share of a limb's health a hit takes,
/// less on an ally of the local player in single player with low health
/// and strict mode on.
///
/// Original: block in `$eМcМlТ`, game/scripts/frame2.js:32505–32517
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
pub(crate) fn limb_share(state: &State, world: &World, character: usize) -> Option<f64> {
    let mut share = 1.0;
    if !state.mp_mode {
        if state.low_hps {
            if state.strict_mode {
                let found = world.mens.get(character)?;
                if found.team == world.mens.get(slot(state.mp_myid)?)?.team {
                    if found.hea > LEAST_TARGET_HEALTH {
                        let (alive, dying) = ALLY_LIMB_SHARE;
                        if found.hea > 0.0 {
                            share *= alive;
                        } else {
                            share *= dying;
                        }
                    }
                }
            }
        }
    }
    Some(share)
}
