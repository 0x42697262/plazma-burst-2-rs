//! Actions that set level-wide switches and numbers: the projectiles'
//! speed multipliers, the kinetic module, time shifting, what dead
//! players hear, the leaderboard details, kinetic hits through walls,
//! the reflection distance, fall impact stability, the guns a spawn may
//! hold, the level's experience and a restart.
use crate::contact::{Event, LevelEnd};
use crate::site::Site;
use crate::trigger::events::TriggerEvent;
use crate::trigger::target::{Side, TargetValue, parse_number};
use crate::trigger::variables::variable_of;
use crate::trigger::{Action, Game, Stop};
use pb2_js_number::js_floor;

/// The text cases 441 and 477 compare A with.
const TRUE_TEXT: &str = "true";

/// Which projectile cases 240 to 242 speed up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Projectile {
    /// Case 240, `rocket_speed_mult`.
    Rocket,
    /// Case 241, `grenade_speed_mult`.
    Grenade,
    /// Case 242, `plasma_speed_mult`.
    Plasma,
}

/// Cases 240 to 242: a projectile kind's speed multiplier becomes
/// `parseFloat(A)`; A is converted and written back.
pub(crate) fn set_projectile_speed_mult(
    game: &mut Game,
    action: Action,
    projectile: Projectile,
) -> Result<(), Stop> {
    let line = match projectile {
        Projectile::Rocket => Site::SetProjectileSpeedMult1,
        Projectile::Grenade => Site::SetProjectileSpeedMult2,
        Projectile::Plasma => Site::SetProjectileSpeedMult3,
    };
    let speed = parse_number(game.level, action, Side::First, line)?;
    match projectile {
        Projectile::Rocket => game.state.rocket_speed_mult = speed,
        Projectile::Grenade => game.state.grenade_speed_mult = speed,
        Projectile::Plasma => game.state.plasma_speed_mult = speed,
    }
    Ok(())
}

/// A level-wide switch cases 250, 251, 261, 262 and 338 to 341 set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LevelSwitch {
    /// Cases 250 (on) and 251 (off), `kinetic_module_enabled`.
    KineticModule,
    /// Cases 261 (on) and 262 (off), `allow_timeshift`, with the energy
    /// bar `nrg` shown or hidden (`nrg.visible`, which the loop reads to
    /// update the bar and `xx`; the event tells the display).
    Timeshift,
    /// Cases 339 (on) and 338 (off), `mp_let_alive_players_hear_dead`.
    HearDead,
    /// Cases 341 (on) and 340 (off), `mp_allow_leaderboard_details`.
    LeaderboardDetails,
}

/// Cases 250, 251, 261, 262 and 338 to 341: a level-wide switch turns
/// on or off.
pub(crate) fn set_level_switch(game: &mut Game, switch: LevelSwitch, is_on: bool) {
    match switch {
        LevelSwitch::KineticModule => game.state.kinetic_module_enabled = is_on,
        LevelSwitch::Timeshift => {
            game.state.allow_timeshift = is_on;
            game.state.hud.energy_visible = is_on;
            game.events
                .push(Event::Trigger(TriggerEvent::EnergyBarShown(is_on)));
        }
        LevelSwitch::HearDead => game.state.mp_let_alive_players_hear_dead = is_on,
        LevelSwitch::LeaderboardDetails => game.state.mp_allow_leaderboard_details = is_on,
    }
}

/// Case 441: `kinetic_through_walls` becomes whether A, the value the
/// runner read before the `switch`, loosely equals the text `true`.
pub(crate) fn set_kinetic_through_walls(game: &mut Game, targets: &(TargetValue, TargetValue)) {
    game.state.kinetic_through_walls = targets.0.loosely_equals_text(TRUE_TEXT);
}

/// Case 477: `fall_impact_stability` becomes whether A, the value the
/// runner read before the `switch`, is loosely unequal to the text
/// `true`.
pub(crate) fn set_fall_impact_stability(game: &mut Game, targets: &(TargetValue, TargetValue)) {
    game.state.fall_impact_stability = !targets.0.loosely_equals_text(TRUE_TEXT);
}

/// Case 450: `reflect_distance` becomes `Number(A)`, the runner's
/// `parseFloat`, of the value the runner read before the `switch`.
pub(crate) fn set_reflect_distance(game: &mut Game, targets: &(TargetValue, TargetValue)) {
    game.level.reflect_distance = targets.0.parse_float();
}

/// Case 381: `dm_max_guns_on_spawn` becomes `Math.floor` of variable A,
/// the value the runner read before the `switch`.
pub(crate) fn set_max_guns_on_spawn(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let value = variable_of(game, &targets.0, Site::SetMaxGunsOnSpawn)?;
    game.level.dm_max_guns_on_spawn = js_floor(value.to_number(&game.state.level_variables.arrays));
    Ok(())
}

/// Case 285: the level is done for experience
/// ([`crate::limb_break::exp_level_done`]), whoever started the trigger.
pub(crate) fn level_done(game: &mut Game) {
    crate::limb_break::exp_level_done(game.state, game.events);
}

/// Case 307: the death screen shows at full opacity and the level
/// restarts (`level_end_force` `"restart"`).
pub(crate) fn restart_level(game: &mut Game) {
    game.state.darkness_visible = true;
    game.state.darkness_alpha = 1.0;
    game.state.level_end_force = LevelEnd::Restart;
}
