//! The equipment screen: its hero preview, shop rows, credit count and
//! controls. The clips are display events; the inventories, money, hero
//! model, campaign ability and saves are translated.
#![expect(
    clippy::float_cmp,
    reason = "The original compares hero and item numbers exactly"
)]
#![expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
use crate::atom::{World, slot};
use crate::campaign::InventoryItem;
use crate::contact::{Event, Events, State};
use crate::main_timeline::events::ScreenEvent;
use crate::map_load::character::CharacterValue;
use crate::map_load::level::Level;
use crate::number_text::number_to_string;
use crate::script_value::ScriptValue;
use alloc::string::String;
use alloc::vec::Vec;

/// The marine and Noir Lime.
const HEROES: (f64, f64) = (0.0, 1.0);

/// Noir Lime's shown name.
const PROXY_NAME: &str = "PROXY";

/// The suffix of the equipment title.
const HERO_SUFFIX: &str = "'s equipment";

/// The title's initial placeholder.
const PLACEHOLDER_NAME: &str = "%HERO_NAME%'s equipment";

/// The first row's position and the distance between rows.
const ROW_LAYOUT: (f64, f64, f64) = (186.0, 33.0, 17.0);

/// The colors of a price the player can and cannot afford.
const PRICE_COLORS: (&str, &str) = ("#83EC7D", "#E63D40");

/// The parts of a colored price line.
const PRICE_HTML: (&str, &str, &str) = ("<font color='", "'>", "</font>");

/// The upgrade-level text's parts.
const UPGRADE_LEVEL: (&str, &str) = ("Upgrade Level: ", "/3");

/// The item and upgrade price labels.
const PRICE_LABELS: (&str, &str) = ("Item price: $ ", "Upgrade price: $ ");

/// The title opacity of an owned and an unowned row.
const TITLE_ALPHA: (f64, f64) = (1.0, 0.6);

/// The grenade model and the model that has no upgrade line.
const GRENADE_MODEL: &str = "item_grenade";

/// The model the equipment screen treats as a defecator.
const DEFECATOR_MODEL: &str = "gun_defecator";

/// The most grenades the marine may carry and the highest upgrade.
const MAXIMUMS: (f64, f64) = (6.0, 3.0);

/// The heavy and light battlesuit models.
const BATTLESUIT_MODELS: (f64, f64) = (49.0, 40.0);

/// One equipment row as the screen leaves it after a redraw.
#[derive(Debug, Clone, PartialEq)]
pub struct EquipmentRow {
    /// The row's index in the shop.
    pub index: f64,
    /// The gun model.
    pub model: String,
    /// The shown gun name, with the grenade count where applicable.
    pub name: String,
    /// The row's vertical position.
    pub vertical: f64,
    /// Whether the hero owns the model.
    pub owned: bool,
    /// The owned item's index, where there is one.
    pub owned_index: Option<f64>,
    /// The owned upgrade, or zero for an unowned model.
    pub upgrade: ScriptValue,
    /// The gun's weapon slot.
    pub wep: f64,
    /// The item's price.
    pub cost: f64,
    /// The upgrade's price.
    pub costupg: f64,
    /// The number of owned grenades.
    pub grenade_count: f64,
    /// The title's opacity.
    pub title_alpha: f64,
    /// The row's action text.
    pub action_text: String,
    /// The colored buy or upgrade line.
    pub price_text: String,
    /// The item-price label.
    pub item_price_text: String,
    /// The upgrade-price label.
    pub upgrade_price_text: String,
    /// The separator's opacity.
    pub separator_alpha: f64,
    /// Whether this redraw attaches the row's listeners.
    pub listeners: bool,
}

/// `HUD.CreateEquipmentScreen(hero)`: the screen is built, then its rows,
/// score and controls show. `None` where the original throws.
pub fn create_equipment_screen(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
    hero: f64,
) -> Option<()> {
    state.main_timeline.equipment_hero = hero;
    let (marine, _) = HEROES;
    let controls = hero == marine;
    let battlesuit = if controls {
        Some(
            state
                .main_timeline
                .load_input
                .skin_model
                .first()
                .is_some_and(|model| model.to_number() == BATTLESUIT_MODELS.0),
        )
    } else {
        None
    };
    let campaign_ability = if controls {
        Some(state.frame_rate.campaign_ability)
    } else {
        None
    };
    events.push(Event::Screen(ScreenEvent::CreateEquipmentScreen {
        hero,
        name: String::from(PLACEHOLDER_NAME),
        battlesuit,
        campaign_ability,
    }));
    show_equipment(state, world, level, events, clock)
}

/// `HUD.DisposeEquipmentScreen()`: the equipment clip leaves the stage.
pub fn dispose_equipment_screen(events: &mut Events) {
    events.push(Event::Screen(ScreenEvent::DisposeEquipmentScreen));
}

/// The equipment screen's start: the death screen hides, the volumes
/// reset, the stage takes high quality, the play time starts over, the Done
/// button takes its listeners, the hero's name shows and the rows redraw
/// twice, the first time with their listeners. `None` where the original
/// throws.
fn show_equipment(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    state.darkness_visible = false;
    state.darkness_alpha = 0.0;
    events.push(Event::Screen(ScreenEvent::HideLevelTitle));
    events.push(Event::Screen(ScreenEvent::RewindLevelTitle));
    crate::main_timeline::screens::reset_vol(state);
    crate::gravitator_sound::update_gravitator_vol(state, world, level, events, clock)?;
    events.push(Event::Screen(ScreenEvent::StageQualityHigh));
    state.fun_time_spend = 0.0;
    events.push(Event::Screen(ScreenEvent::EquipmentButtons));
    let (marine, _) = HEROES;
    let hero = state.main_timeline.equipment_hero;
    let hero_name = if hero == marine {
        state.main_timeline.load_input.nickname.clone()
    } else {
        String::from(PROXY_NAME)
    };
    let name = hero_name + HERO_SUFFIX;
    events.push(Event::Screen(ScreenEvent::EquipmentHeroName(name)));
    state.firstframe = true;
    redraw_equipment(state, events)?;
    state.firstframe = false;
    redraw_equipment(state, events)
}

/// The hero's owned inventory.
fn inventory(state: &State, hero: f64) -> &[InventoryItem] {
    let (marine, _) = HEROES;
    if hero == marine {
        &state.campaign.inventory_a
    } else {
        &state.campaign.inventory_b
    }
}

/// The hero's owned inventory, mutable.
fn inventory_mut(state: &mut State, hero: f64) -> &mut Vec<InventoryItem> {
    let (marine, _) = HEROES;
    if hero == marine {
        &mut state.campaign.inventory_a
    } else {
        &mut state.campaign.inventory_b
    }
}

/// The hero's shop stock.
fn shop(state: &State, hero: f64) -> &[InventoryItem] {
    let (marine, _) = HEROES;
    if hero == marine {
        &state.campaign.inventory_c
    } else {
        &state.campaign.inventory_d
    }
}

/// Add an owned item at the end of the hero's inventory.
fn add_owned_item(state: &mut State, hero: f64, model: String) {
    let (marine, _) = HEROES;
    let item = InventoryItem {
        model,
        upg: ScriptValue::Number(0.0),
    };
    if hero == marine {
        crate::campaign::add_item_to_hero1(&mut state.campaign, &item.model, item.upg);
    } else {
        crate::campaign::add_item_to_hero2(&mut state.campaign, &item.model, item.upg);
    }
}

/// The color of a price line at the current credit count.
fn price_color(state: &State, price: f64) -> &'static str {
    if state.campaign.cmpg_money >= price {
        PRICE_COLORS.0
    } else {
        PRICE_COLORS.1
    }
}

/// A colored buy or upgrade line.
fn price_line(color: &str, verb: &str, price: f64) -> String {
    let (open, close, end) = PRICE_HTML;
    alloc::format!(
        "{open}{color}{close}{verb} $ {}{end}",
        number_to_string(price)
    )
}

/// The equipment screen's redraw: the score and every shop row, with the
/// ownership, upgrade, prices and texts the original writes.
fn redraw_equipment(state: &mut State, events: &mut Events) -> Option<()> {
    events.push(Event::Screen(ScreenEvent::EquipmentScore(
        state.campaign.cmpg_money,
    )));
    let (horizontal, vertical, step) = ROW_LAYOUT;
    state.xx = horizontal;
    state.yy = vertical;
    let hero = state.main_timeline.equipment_hero;
    let shop_length = shop(state, hero).len();
    let owned_length = inventory(state, hero).len();
    state.loop_index = 0.0;
    while state.loop_index < crate::atom::index_value(shop_length)? {
        let index = slot(state.loop_index)?;
        let model = shop(state, hero).get(index)?.model.clone();
        let (wep, cost, costupg) = crate::map_load::gun_onmade::shop_metadata(state, &model)?;
        state.ok = false;
        state.i3 = 0.0;
        let mut owned_index = None;
        state.i2 = 0.0;
        while state.i2 < crate::atom::index_value(owned_length)? && !state.ok {
            let owned_slot = slot(state.i2)?;
            if inventory(state, hero).get(owned_slot)?.model == model {
                state.ok = true;
                state.i3 = state.i2;
                owned_index = Some(state.i2);
            }
            state.i2 += 1.0;
        }
        let mut grenade_count = 0.0;
        if model == GRENADE_MODEL {
            state.i2 = 0.0;
            while state.i2 < crate::atom::index_value(owned_length)? {
                let owned_slot = slot(state.i2)?;
                if inventory(state, hero).get(owned_slot)?.model == GRENADE_MODEL {
                    grenade_count += 1.0;
                }
                state.i2 += 1.0;
            }
        }
        let upgrade = owned_index
            .and_then(slot)
            .and_then(|owned| inventory(state, hero).get(owned))
            .map_or(ScriptValue::Number(0.0), |item| item.upg);
        let upgrade_number = upgrade.to_number();
        let mut name = String::from(crate::gun_name::gun_model_to_gun_name(&model));
        let mut action_text = String::new();
        let mut price_text = String::new();
        if state.ok && model != GRENADE_MODEL && model != DEFECATOR_MODEL {
            if costupg > 0.0 {
                action_text = alloc::format!(
                    "{}{}{}",
                    UPGRADE_LEVEL.0,
                    upgrade.to_text(),
                    UPGRADE_LEVEL.1
                );
            }
            if upgrade_number < MAXIMUMS.1 && costupg > 0.0 {
                price_text = price_line(price_color(state, costupg), "Upgrade for", costupg);
            }
        } else {
            price_text = price_line(price_color(state, cost), "Buy for", cost);
            if model == GRENADE_MODEL {
                if grenade_count > 0.0 {
                    name = alloc::format!("{}{}{}", number_to_string(grenade_count), "x ", name);
                    if grenade_count > 1.0 {
                        name.push('s');
                    }
                    action_text.clone_from(&name);
                }
            }
        }
        let title_alpha = if state.ok {
            TITLE_ALPHA.0
        } else {
            TITLE_ALPHA.1
        };
        let item_price_text = if cost > 0.0 {
            alloc::format!("{}{}", PRICE_LABELS.0, number_to_string(cost))
        } else {
            String::new()
        };
        let upgrade_price_text = if costupg > 0.0 {
            alloc::format!("{}{}", PRICE_LABELS.1, number_to_string(costupg))
        } else {
            String::new()
        };
        let separator_alpha =
            if (state.ok && upgrade_number >= MAXIMUMS.1) || grenade_count >= MAXIMUMS.0 {
                0.0
            } else {
                1.0
            };
        events.push(Event::Screen(ScreenEvent::EquipmentRow(EquipmentRow {
            index: state.loop_index,
            model,
            name,
            vertical: state.yy,
            owned: state.ok,
            owned_index,
            upgrade,
            wep,
            cost,
            costupg,
            grenade_count,
            title_alpha,
            action_text,
            price_text,
            item_price_text,
            upgrade_price_text,
            separator_alpha,
            listeners: state.firstframe,
        })));
        state.yy += step;
        state.loop_index += 1.0;
    }
    Some(())
}

/// The Done button: play its click sound and return to the campaign screen.
pub fn equipment_done(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    events.push(Event::Screen(ScreenEvent::InfoActSound));
    crate::main_timeline::go_to_and_stop(
        state,
        world,
        level,
        events,
        crate::main_timeline::FrameLabel::Campaign,
        clock,
    )
}

/// The battlesuit control: only a change opens the protected arrays,
/// changes the marine's model and saves.
pub fn set_equipment_battlesuit(
    state: &mut State,
    level: &mut Level,
    events: &mut Events,
    heavy: bool,
) -> Option<()> {
    let current = state.main_timeline.load_input.skin_model.first().map_or(
        crate::script_value::UNDEFINED_NUMBER,
        CharacterValue::to_number,
    );
    let (heavy_model, light_model) = BATTLESUIT_MODELS;
    let next = if heavy {
        if current == heavy_model {
            return Some(());
        }
        heavy_model
    } else {
        if current != heavy_model {
            return Some(());
        }
        light_model
    };
    crate::map_load::prologue::open_protected_arrays(level);
    let models = &mut state.main_timeline.load_input.skin_model;
    if models.is_empty() {
        models.push(CharacterValue::number(next));
    } else {
        *models.get_mut(0)? = CharacterValue::number(next);
    }
    events.push(Event::SaveGame);
    Some(())
}

/// The campaign-ability control: set its value and save.
pub fn set_equipment_campaign_ability(state: &mut State, events: &mut Events, value: f64) {
    state.frame_rate.campaign_ability = value;
    events.push(Event::SaveGame);
}

/// A row's mouse-over sound.
pub fn equipment_row_hover(events: &mut Events) {
    events.push(Event::Screen(ScreenEvent::InfoOverSound));
}

/// A row's mouse-down sound.
pub fn equipment_row_down(events: &mut Events) {
    events.push(Event::Screen(ScreenEvent::InfoDownSound));
}

/// The row click callback: buy an unowned model, trade in an owned model
/// of the same weapon slot, or upgrade an owned model, then redraw.
pub fn equipment_row_clicked(state: &mut State, events: &mut Events, row_index: f64) -> Option<()> {
    let row = equipment_row(state, row_index)?;
    events.push(Event::Trace(alloc::format!(
        "hit {}",
        number_to_string(row.index)
    )));
    let hero = state.main_timeline.equipment_hero;
    if !row.owned || row.model == GRENADE_MODEL {
        let may_buy_grenade = row.model != GRENADE_MODEL || row.grenade_count < MAXIMUMS.0;
        if may_buy_grenade {
            let mut trade_in = 0.0;
            let mut trade_in_row = None;
            let shop_length = shop(state, hero).len();
            let mut other_index = 0.0;
            while other_index < crate::atom::index_value(shop_length)? {
                if other_index != row.index {
                    let other = equipment_row(state, other_index)?;
                    if other.owned && other.wep == row.wep {
                        trade_in_row = Some(other.clone());
                        trade_in = other.cost + other.costupg * other.upgrade.to_number();
                    }
                }
                other_index += 1.0;
            }
            if state.campaign.cmpg_money >= row.cost - trade_in && row.cost > 0.0 {
                state.campaign.cmpg_money -= row.cost - trade_in;
                add_owned_item(state, hero, row.model.clone());
                if trade_in > 0.0 {
                    events.push(Event::Trace(String::from("Collision")));
                    let owned_length = inventory(state, hero).len();
                    let mut objects = String::new();
                    for index in 0..owned_length {
                        if index > 0 {
                            objects.push(',');
                        }
                        objects.push_str("[object Object]");
                    }
                    events.push(Event::Trace(objects));
                    if let Some(other) = trade_in_row {
                        events.push(Event::Trace(number_to_string(other.index)));
                        events.push(Event::Trace(String::from("[object Object]")));
                        if let Some(owned_index) = other.owned_index {
                            events.push(Event::Trace(number_to_string(owned_index)));
                            if let Some(index) = slot(owned_index) {
                                inventory_mut(state, hero).remove(index);
                            }
                        }
                    }
                }
            }
        }
    } else if row.upgrade.to_number() < MAXIMUMS.1
        && state.campaign.cmpg_money >= row.costupg
        && row.costupg > 0.0
    {
        state.campaign.cmpg_money -= row.costupg;
        for item in inventory_mut(state, hero) {
            if item.model == row.model {
                item.upg = ScriptValue::Number(item.upg.to_number() + 1.0);
            }
        }
        events.push(Event::Trace(String::from("OK!")));
    }
    redraw_equipment(state, events)
}

/// One row's current display and purchase data.
fn equipment_row(state: &State, row_index: f64) -> Option<EquipmentRow> {
    let hero = state.main_timeline.equipment_hero;
    let index = slot(row_index)?;
    let model = shop(state, hero).get(index)?.model.clone();
    let (wep, cost, costupg) = crate::map_load::gun_onmade::shop_metadata(state, &model)?;
    let owned = inventory(state, hero)
        .iter()
        .enumerate()
        .find(|(_, item)| item.model == model);
    let (owned_index, upgrade) = owned.map_or((None, ScriptValue::Number(0.0)), |(index, item)| {
        (crate::atom::index_value(index), item.upg)
    });
    let grenade_count = if model == GRENADE_MODEL {
        crate::atom::index_value(
            inventory(state, hero)
                .iter()
                .filter(|item| item.model == GRENADE_MODEL)
                .count(),
        )?
    } else {
        0.0
    };
    let mut name = String::from(crate::gun_name::gun_model_to_gun_name(&model));
    let mut action_text = String::new();
    let mut price_text = String::new();
    let owned = owned.is_some();
    let upgrade_number = upgrade.to_number();
    if owned && model != GRENADE_MODEL && model != DEFECATOR_MODEL {
        if costupg > 0.0 {
            action_text = alloc::format!(
                "{}{}{}",
                UPGRADE_LEVEL.0,
                upgrade.to_text(),
                UPGRADE_LEVEL.1
            );
        }
        if upgrade_number < MAXIMUMS.1 && costupg > 0.0 {
            price_text = price_line(price_color(state, costupg), "Upgrade for", costupg);
        }
    } else {
        price_text = price_line(price_color(state, cost), "Buy for", cost);
        if model == GRENADE_MODEL && grenade_count > 0.0 {
            name = alloc::format!("{}{}{}", number_to_string(grenade_count), "x ", name);
            if grenade_count > 1.0 {
                name.push('s');
            }
            action_text.clone_from(&name);
        }
    }
    let title_alpha = if owned {
        TITLE_ALPHA.0
    } else {
        TITLE_ALPHA.1
    };
    let item_price_text = if cost > 0.0 {
        alloc::format!("{}{}", PRICE_LABELS.0, number_to_string(cost))
    } else {
        String::new()
    };
    let upgrade_price_text = if costupg > 0.0 {
        alloc::format!("{}{}", PRICE_LABELS.1, number_to_string(costupg))
    } else {
        String::new()
    };
    let separator_alpha = if (owned && upgrade_number >= MAXIMUMS.1) || grenade_count >= MAXIMUMS.0
    {
        0.0
    } else {
        1.0
    };
    Some(EquipmentRow {
        index: row_index,
        model,
        name,
        vertical: ROW_LAYOUT.1 + row_index * ROW_LAYOUT.2,
        owned,
        owned_index,
        upgrade,
        wep,
        cost,
        costupg,
        grenade_count,
        title_alpha,
        action_text,
        price_text,
        item_price_text,
        upgrade_price_text,
        separator_alpha,
        listeners: false,
    })
}
