//! The campaign's globals that a level's end changes: the levels passed,
//! the level played, its money and the guns each hero keeps.
use crate::atom::World;
use crate::contact::State;
use alloc::string::String;
use alloc::vec::Vec;

/// A gun a hero keeps for the next level: `{mdl, upg}`.
#[derive(Debug, Clone, PartialEq)]
pub struct InventoryItem {
    /// `mdl`, the gun's model.
    pub model: String,
    /// `upg`, its upgrade level: the gun's, `undefined` where its
    /// constructor was given none.
    pub upg: crate::script_value::ScriptValue,
}

/// The level played where it is declared.
const NO_LEVEL: f64 = -1.0;

/// The campaign globals.
#[derive(Debug, Clone, PartialEq)]
pub struct Campaign {
    /// `levels_passed` (Flash `LEVELS_PASSED`): 0 where it is declared.
    pub levels_passed: f64,
    /// `cmpg_this_level` (Flash `CMPG_THIS_LEVEL`): the campaign level
    /// played; -1 where it is declared.
    pub cmpg_this_level: f64,
    /// `award` (Flash `AWARD`): a campaign level gives money; `false`
    /// where it is declared, set by the campaign screen.
    pub award: bool,
    /// `LEVEL_POINTER`: 0 where it is declared.
    pub level_pointer: f64,
    /// `cmpg_money` (Flash `CMPG_money`): 0 where it is declared.
    pub cmpg_money: f64,
    /// `game_beaten`: the last level was beaten, which the credits
    /// read; `false` where it is declared.
    pub game_beaten: bool,
    /// `inventory_a`: the marine's guns.
    pub inventory_a: Vec<InventoryItem>,
    /// `inventory_b`: Noir Lime's guns.
    pub inventory_b: Vec<InventoryItem>,
    /// `inventory_c`: the marine's shop stock.
    pub inventory_c: Vec<InventoryItem>,
    /// `inventory_d`: Noir Lime's shop stock.
    pub inventory_d: Vec<InventoryItem>,
}

/// The marine's shop stock, in the order the page adds it.
const MARINE_SHOP: [&str; 15] = [
    "gun_pistol",
    "gun_pistol2",
    "gun_apistol",
    "gun_rifle",
    "gun_real_rifle",
    "gun_arifle",
    "gun_shotgun",
    "gun_arifle2",
    "gun_rl",
    "gun_raygun",
    "gun_plasmagun",
    "gun_railgun",
    "gun_bfg",
    "gun_defibrillator",
    "item_grenade",
];

/// Noir Lime's shop stock, in the order the page adds it.
const NOIR_SHOP: [&str; 12] = [
    "gun_pistol2",
    "gun_apistol",
    "gun_real_rifle",
    "gun_arifle",
    "gun_real_shotgun",
    "gun_arifle2",
    "gun_rl",
    "gun_plasmagun",
    "gun_railgun",
    "gun_railgun2",
    "gun_defibrillator",
    "item_grenade",
];

/// The upgrade level every shop entry is added with.
const SHOP_UPGRADE: f64 = 3.0;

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
            inventory_c: shop_stock(&MARINE_SHOP),
            inventory_d: shop_stock(&NOIR_SHOP),
        }
    }
}

/// The shop stock as the page's `add_shop_item` calls leave it.
fn shop_stock(models: &[&str]) -> Vec<InventoryItem> {
    models
        .iter()
        .map(|model| InventoryItem {
            model: String::from(*model),
            upg: crate::script_value::ScriptValue::Number(SHOP_UPGRADE),
        })
        .collect()
}

/// Keep a gun for the marine: a new item at the end of `inventory_a`.
pub(crate) fn add_item_to_hero1(
    campaign: &mut Campaign,
    model: &str,
    level: crate::script_value::ScriptValue,
) {
    campaign.inventory_a.push(InventoryItem {
        model: String::from(model),
        upg: level,
    });
}

/// Keep a gun for Noir Lime: a new item at the end of `inventory_b`.
pub(crate) fn add_item_to_hero2(
    campaign: &mut Campaign,
    model: &str,
    level: crate::script_value::ScriptValue,
) {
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
const MARINE: f64 = 1.0;

/// Noir Lime.
const NOIR_LIME: f64 = 3.0;

/// The characters 40 to 49, which play as the marine.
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
