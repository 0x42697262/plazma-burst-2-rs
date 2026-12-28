//! The experience a multiplayer match keeps per character: the potential
//! a character gives as an experience source, which a kill uses up, and
//! the health bar's info text a death makes the page forget after a
//! while.
use crate::atom::{World, slot};
use crate::contact::State;
use crate::map_load::character::CharacterRecord;
use crate::map_load::level::Level;
use crate::script_value::ScriptValue;
use crate::site::Site;
use pb2_js_number::{js_max, js_min};

/// The most potential a character gives as an experience source.
const MOST_POTENTIAL: f64 = 2.0;

/// The potential a kill takes from its victim.
const POTENTIAL_PER_KILL: f64 = 0.333;

/// `SHOW_EXP_BAR` with which the health bar shows no info text.
const NO_EXP_BAR: f64 = 1.0;

/// Milliseconds after which a character's info text is forgotten.
const INFO_FORGET_DELAY: f64 = 3000.0;

/// The experience types the experience tasks are given, by their Flash
/// names, which [`crate::limb_break::exp_task`] does not read.
pub(crate) mod types {
    /// `EXP_TYPE_DEATH_IN_APPROVED`.
    pub(crate) const DEATH_IN_APPROVED: f64 = -1.0;
    /// `EXP_TYPE_KILL_IN_APPROVED`.
    pub(crate) const KILL_IN_APPROVED: f64 = 6.0;
    /// `EXP_TYPE_KILL_ENEMY_NON_PLAYER`, `sticker_count`.
    pub(crate) const KILL_ENEMY_NON_PLAYER: f64 = 7.0;
    /// `EXP_TYPE_KILL_TEAMMATE_MP`.
    pub(crate) const KILL_TEAMMATE: f64 = 9.0;
    /// `EXP_TYPE_KILL_PLAYER_USING_GRENADE_IN_APPROVED`.
    pub(crate) const KILL_USING_GRENADE: f64 = 12.0;
    /// `EXP_TYPE_KILL_PLAYER_WITH_HEADSHOT_IN_APPROVED`.
    pub(crate) const KILL_WITH_HEADSHOT: f64 = 13.0;
    /// `EXP_TYPE_KILL_PLAYER_USING_WALL_OR_ACID_IN_APPROVED`.
    pub(crate) const KILL_USING_WALL_OR_ACID: f64 = 14.0;
    /// `EXP_TYPE_KILL_PLAYER_USING_SWORDS_IN_APPROVED`.
    pub(crate) const KILL_USING_SWORDS: f64 = 15.0;
    /// `EXP_TYPE_KILL_PLAYER_WITHOUT_LEGS_IN_APPROVED`.
    pub(crate) const KILL_WITHOUT_LEGS: f64 = 16.0;
    /// `EXP_TYPE_KILL_PLAYER_WITH_DEFIBRILLATOR_IN_APPROVED`.
    pub(crate) const KILL_WITH_DEFIBRILLATOR: f64 = 17.0;
    /// `EXP_TYPE_KILL_PLAYER_MIDAIR_IN_APPROVED`.
    pub(crate) const KILL_MIDAIR: f64 = 20.0;
    /// `EXP_TYPE_STREAK`.
    pub(crate) const STREAK: f64 = 22.0;
    /// `EXP_TYPE_AFK_KILL`.
    pub(crate) const AFK_KILL: f64 = 24.0;
}

/// `give_potential_exp_source_value`: the character's potential grows by
/// `value`, up to [`MOST_POTENTIAL`] (`Math.min`, so NaN stays NaN).
pub(crate) fn give_potential_exp_source_value(record: &mut CharacterRecord, value: f64) {
    record.exp_potential = js_min(MOST_POTENTIAL, record.exp_potential + value);
}

/// `player_can_give_exp`: a character with potential left gives
/// experience once more, and loses [`POTENTIAL_PER_KILL`] of it (not below
/// 0).
pub(crate) fn player_can_give_exp(record: &mut CharacterRecord) -> bool {
    if record.exp_potential > 0.0 {
        record.exp_potential = js_max(0.0, record.exp_potential - POTENTIAL_PER_KILL);
        return true;
    }
    false
}

/// `maybe_info_update_for(index)`: unless `SHOW_EXP_BAR` is 1, a
/// character at `index` has its info text forgotten 3 seconds later, by
/// the page's `setTimeout`
/// ([`crate::main_timeline::PageTimeoutCall::ForgetPlayerInfo`]).
pub(crate) fn maybe_info_update_for(state: &mut State, world: &World, index: f64) {
    if state.show_exp_bar == NO_EXP_BAR {
        return;
    }
    let found = slot(index).filter(|at| *at < world.mens.len());
    if let Some(at) = found {
        state
            .main_timeline
            .page_timeouts
            .push(crate::main_timeline::PageTimeout {
                call: crate::main_timeline::PageTimeoutCall::ForgetPlayerInfo(at),
                delay: INFO_FORGET_DELAY,
            });
    }
}

/// The function `maybe_info_update_for` gives the page's `setTimeout`:
/// the character now at `index` loses its info text. `None` with the
/// exception recorded where no character is there (the original reads
/// a property of `undefined`).
pub(crate) fn forget_player_info(
    state: &mut State,
    world: &World,
    level: &mut Level,
    index: usize,
) -> Option<()> {
    if index >= world.mens.len() {
        return crate::thrown::throw(state, Site::ForgetPlayerInfo);
    }
    level.characters.get_mut(index)?.info = ScriptValue::Undefined;
    Some(())
}
