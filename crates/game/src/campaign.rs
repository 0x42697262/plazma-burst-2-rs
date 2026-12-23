//! The campaign's globals that a level's end changes: the levels passed,
//! the level played, its money and the guns each hero keeps.
use crate::atom::World;
use crate::contact::State;
use alloc::string::String;
use alloc::vec::Vec;

/// A gun a hero keeps for the next level: `{mdl, upg}` (frame2.js:2497–2510).
#[derive(Debug, Clone, PartialEq)]
pub struct InventoryItem {
    /// `mdl`, the gun's model.
    pub model: String,
    /// `upg`, its upgrade level.
    pub upg: f64,
}

/// The level played where it is declared.
///
/// Original: `$lсосТ`, game/scripts/frame2.js:2372
const NO_LEVEL: f64 = -1.0;

/// The campaign globals.
#[derive(Debug, Clone, PartialEq)]
pub struct Campaign {
    /// `levels_passed` (`$HHolА`, Flash `LEVELS_PASSED`): 0 where it is
    /// declared (frame2.js:2371).
    pub levels_passed: f64,
    /// `cmpg_this_level` (`$lсосТ`, Flash `CMPG_THIS_LEVEL`): the campaign
    /// level played; -1 where it is declared (frame2.js:2372).
    pub cmpg_this_level: f64,
    /// `award` (`$0eосA`, Flash `AWARD`): a campaign level gives money;
    /// `false` where it is declared (frame2.js:2373), set by the campaign
    /// screen (Campaign.js:30, 275).
    pub award: bool,
    /// `LEVEL_POINTER`: 0 where it is declared (frame2.js:2374).
    pub level_pointer: f64,
    /// `cmpg_money` (`$cррсО`, Flash `CMPG_money`): 0 where it is
    /// declared (frame2.js:2397).
    pub cmpg_money: f64,
    /// `$MоTl0`: the last level was beaten, which the credits read
    /// (Credits.js:392); `false` where it is declared (frame2.js:1289).
    pub game_beaten: bool,
    /// `inventory_a` (`$ll11o`, frame2.js:2485): the marine's guns.
    pub inventory_a: Vec<InventoryItem>,
    /// `inventory_b` (`$AАcco`, frame2.js:2486): Noir Lime's guns.
    pub inventory_b: Vec<InventoryItem>,
}

impl Default for Campaign {
    fn default() -> Self {
        Self {
            levels_passed: 0.0,
            cmpg_this_level: NO_LEVEL,
            award: false,
            level_pointer: 0.0,
            cmpg_money: 0.0,
            game_beaten: false,
            inventory_a: Vec::new(),
            inventory_b: Vec::new(),
        }
    }
}

/// Keep a gun for the marine: a new item at the end of `inventory_a`.
///
/// Original: `$оlleА`, game/scripts/frame2.js:2497–2503
pub(crate) fn add_item_to_hero1(campaign: &mut Campaign, model: &str, level: f64) {
    campaign.inventory_a.push(InventoryItem {
        model: String::from(model),
        upg: level,
    });
}

/// Keep a gun for Noir Lime: a new item at the end of `inventory_b`.
///
/// Original: `$OОМHН`, game/scripts/frame2.js:2504–2510
pub(crate) fn add_item_to_hero2(campaign: &mut Campaign, model: &str, level: f64) {
    campaign.inventory_b.push(InventoryItem {
        model: String::from(model),
        upg: level,
    });
}

/// `mens[mp_myid].char` as `==`, `>=` and `<=` with a number read it.
fn local_character(state: &State, world: &World) -> Option<f64> {
    let local = world.mens.get(crate::atom::slot(state.mp_myid)?)?;
    Some(crate::map_load::character::character_value(local).to_number())
}

/// The marine.
///
/// Original: literal in `$cOToA`, game/scripts/frame2.js:19451
const MARINE: f64 = 1.0;

/// Noir Lime.
///
/// Original: literal in `$cOToA`, game/scripts/frame2.js:19459
const NOIR_LIME: f64 = 3.0;

/// The characters 40 to 49, which play as the marine.
///
/// Original: literals in `$cOToA`, game/scripts/frame2.js:19451
const MARINE_LIKE: (f64, f64) = (40.0, 49.0);

/// The model of the local player's current gun, or `""` without one.
fn current_gun_model(state: &State, world: &World) -> Option<String> {
    let local = world.mens.get(crate::atom::slot(state.mp_myid)?)?;
    if local.curwea > 0.0 {
        let gun = world.guns.get(crate::atom::slot(local.curwea)?)?;
        Some(gun.model.clone())
    } else {
        Some(String::new())
    }
}

/// `curA` or `curB` becomes the model of the local player's current gun,
/// for the marine (or the characters 40 to 49) or for Noir Lime. `None`
/// where the original throws.
///
/// Original: `$cOToA`, game/scripts/frame2.js:19449–19466
pub(crate) fn update_cur_gun(state: &mut State, world: &World) -> Option<()> {
    let character = local_character(state, world)?;
    let (first, last) = MARINE_LIKE;
    if character == MARINE || (character >= first && character <= last) {
        state.cur_a = current_gun_model(state, world)?;
    }
    if local_character(state, world)? == NOIR_LIME {
        state.cur_b = current_gun_model(state, world)?;
    }
    Some(())
}
