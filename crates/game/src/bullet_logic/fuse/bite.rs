//! A crawling grenade's bite (frame2.js:30795–30839, inside the block
//! of [`crate::bullet_logic::fuse::fuse`]).
use crate::atom::{World, slot};
use crate::barrel::number_at;
use crate::bullet_logic::fuse::crawl::CHARACTER_MIDDLE;
use crate::bullet_logic::pass::Pass;
use crate::contact::{Event, Events, Sound, State};
use crate::flow::{FlowSync, flow_at};
use crate::hit_sound::{damage_report, queue_frag};
use crate::hurt::{DEFAULT_HURT_POWER, hurt};
use crate::hurt_feedback::hurt_my_player;
use crate::last_shot_by_gun::LastShotByGun;
use crate::projectile::projectile;
use crate::spawn::spawn_player_immediately;

/// Weight of the body's speed against the grenade's when it clings, and
/// their sum.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:30798–30799
const CLING_WEIGHTS: (f64, f64) = (3.0, 4.0);

/// Chance per unit of `gspeed` that a clinging grenade bites.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30801–30801
const BITE_CHANCE: f64 = 0.2;

/// The white flash's extra opacity when the bitten character died.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30825–30825
const KILL_MARKER_ALPHA: f64 = 0.5;

/// Damage of a bite per unit of power.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:30808–30838
const BITE_DAMAGE: f64 = 15.0;

/// Blood flows of a bite.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30813–30813
const BITE_FLOWS: f64 = 2.0;

/// A touched enemy: spawned first if it was not, the grenade's speed
/// moves toward its body's, and by a draw it is bitten for 15 times the
/// power, with the credit, blood, the local player's hit reports, `hurt`
/// and the local player's own hurt feedback (frame2.js:30795–30839).
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
pub(crate) fn bite(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    pass: &Pass,
    target: f64,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let at = slot(target)?;
    if world.mens.get(at)?.notspawned {
        spawn_player_immediately(state, world, events, target)?;
    }
    let (body_weight, total_weight) = CLING_WEIGHTS;
    let attached = projectile(world, pass.index)?.attached;
    let body = world.mens.get(at)?.b_body;
    let horizontal_speed = (number_at(&world.atoms.atox, attached)
        + number_at(&world.atoms.atox, body) * body_weight)
        / total_weight;
    *world.atoms.atox.get_mut(slot(attached)?)? = horizontal_speed;
    let attached = projectile(world, pass.index)?.attached;
    let body = world.mens.get(at)?.b_body;
    let vertical_speed = (number_at(&world.atoms.atoy, attached)
        + number_at(&world.atoms.atoy, body) * body_weight)
        / total_weight;
    *world.atoms.atoy.get_mut(slot(attached)?)? = vertical_speed;
    if state.random()? < BITE_CHANCE * state.gspeed {
        let grenade = projectile(world, pass.index)?;
        let (master, thisis, power) = (grenade.master, grenade.thisis, grenade.power);
        let (horizontal, vertical) = (grenade.position_horizontal, grenade.position_vertical);
        let (speed_horizontal, speed_vertical) = (grenade.spx, grenade.spy);
        let bitten = world.mens.get_mut(at)?;
        bitten.lastshotby = master;
        bitten.lastshotbygun = LastShotByGun::Number(thisis);
        bitten.whenlastshot = clock();
        bitten.hea -= BITE_DAMAGE * power;
        crate::positioned_sound::play_sound(state, events, Sound::BloodHit, horizontal, vertical)?;
        state.effcolor = Some(target);
        flow_at(
            state,
            world,
            events,
            (horizontal, vertical),
            0.0,
            (-speed_horizontal, -speed_vertical),
            BITE_FLOWS,
            FlowSync::Quiet,
        )?;
        let grenade = projectile(world, pass.index)?;
        let power = grenade.power;
        if grenade.master == state.mp_myid {
            if !world.mens.get(at)?.dead {
                if state.hq && state.screen_effects {
                    let bitten = world.mens.get(at)?;
                    state.whitness_alpha += BITE_DAMAGE * power / bitten.hmax;
                    if world.mens.get(at)?.hea <= 0.0 {
                        state.whitness_alpha += KILL_MARKER_ALPHA;
                    }
                    state.whitness_visible = true;
                }
                events.push(Event::DamageReport(BITE_DAMAGE * power));
                damage_report(state, BITE_DAMAGE * power);
                if world.mens.get(at)?.hea <= 0.0 {
                    let same_team =
                        world.mens.get(at)?.team == world.mens.get(slot(state.mp_myid)?)?.team;
                    events.push(Event::FragReport(same_team, target));
                    queue_frag(state, target);
                }
            }
        }
        hurt(state, world, events, target, DEFAULT_HURT_POWER, clock)?;
        if target == state.mp_myid {
            let grenade = projectile(world, pass.index)?;
            let bitten = world.mens.get(at)?;
            let direction = (
                grenade.position_horizontal - bitten.position_horizontal,
                grenade.position_vertical - bitten.position_vertical + CHARACTER_MIDDLE,
            );
            let power = grenade.power;
            hurt_my_player(state, world, events, direction, BITE_DAMAGE * power)?;
        }
    }
    Some(())
}
