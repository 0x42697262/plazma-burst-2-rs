//! The level start `StartGame`, which the main timeline's frame change
//! runs on entering `gaming`. It resets the level's rules, counts and
//! lists, makes the HUD, loads the map with `LoadMap`, and adds the
//! level's listeners. Statements that only change what is shown are
//! [`crate::main_timeline::events::ScreenEvent`]s; the globals it writes
//! that no other field holds are
//! [`crate::main_timeline::level_start::LevelStart`].
use crate::atom::World;
use crate::contact::{Event, Events, State};
use crate::main_timeline::events::ScreenEvent;
use crate::main_timeline::{FrameLabel, go_to_and_stop};
use crate::map_load::level::Level;
use crate::map_load::{LoadError, LoadInput, load_map};
use crate::site::Site;
use alloc::vec::Vec;

pub mod finish;
pub mod reset;
pub mod screen;

/// Why [`start_game`] stopped before the level's end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartError {
    /// The original reaches this place, which is not translated yet.
    Untranslated(Site),
    /// The original throws at this place.
    Thrown(Site),
    /// The original writes a value at this place that this crate's types
    /// cannot hold.
    Unrepresentable(Site),
    /// `LoadMap` stopped.
    Load(LoadError),
}

/// Start the level of [`crate::main_timeline::MainTimeline::load_input`]:
/// every statement of `StartGame` in order. `clock` is `getTimer()`;
/// random draws come from [`State`]'s queue. A map that does not load
/// leaves the game stopped and sends the player back
/// ([`leave_failed_level`], set as a page timeout), as the original.
///
/// # Errors
/// [`StartError`] where the original reaches code not translated yet
/// (multiplayer, the chat input left open, a forced custom map, the
/// untranslated parts of `LoadMap`) or throws.
///
/// # Incomplete
/// Translated: every statement a single-player level start runs.
/// Not translated:
/// - `rx=undefined; ry=undefined;`: [`State`] holds `rx` and `ry` as
///   numbers, and every reader of the tick writes them first, so they
///   keep the last level's values;
/// - the multiplayer hero list and the hero panel's texts, where this
///   returns [`StartError::Untranslated`];
/// - the rating of a forced custom map, likewise;
/// - the bodies of the settings screen's mouse handlers, which run on
///   clicks in the menu: 444, 446, 448–449, 451, 453, 455, 457, 459–460,
///   462, 464, 466, 468–469, 471–473, 475–476, 478–479, 482, 486, 489,
///   492, 495, 498, 501, 518, 560, 563, 567, 573, 576, 580–581, 754–755,
///   757–758, 838–839, 842–843, 902–909, 913–921, 925–933, 951–955,
///   959–964, 968–973, 1006, 1008, 1010, 1012, 1014, 1016–1017,
///   1019–1020, 1023, 1025, 1027, 1029, 1031–1032, 1034–1035, 1037,
///   1041–1042 and 1044;
/// - the rating function `rate_map` and the rating stars' handlers:
///   1272, 1274, 1276–1278, 1281, 1283–1284, 1287–1288, 1291–1292,
///   1296–1298, 1301, 1303–1304, 1306, 1308, 1311, 1315, 1319–1320,
///   1323, 1331, 1347–1352, 1355–1360, 1363–1364, 1368–1373, 1376–1381,
///   1384–1385, 1390–1395, 1398–1403, 1406–1407, 1412–1417, 1420–1425,
///   1428–1429, 1434–1439, 1442–1447 and 1450–1451;
/// - the body of the screenshot function `upload_screenshot`, which runs
///   when called: 1496–1497, 1499–1500, 1502, 1504–1505, 1507, 1509,
///   1519, 1534–1537, 1539, 1541–1542, 1544, 1546–1547, 1549, 1551–1552,
///   1555, 1557, 1559–1560, 1562–1563, 1566, 1568, 1570–1571, 1574–1576,
///   1578, 1582–1583, 1585, 1587, 1589, 1591, 1593–1594, 1597, 1599–1600,
///   1602–1603, 1606, 1608–1611, 1613, 1615, 1617, 1619, 1621, 1623,
///   1627, 1629, 1631, 1635–1637, 1639, 1652–1653, 1656, 1658–1659, 1662,
///   1664, 1675–1676, 1678, 1680, 1682, 1686, 1688, 1690, 1692–1693,
///   1695–1696, 1698, 1700–1702, 1704–1705, 1707, 1709, 1711–1712, 1715,
///   1717, 1719 and 1721.
pub fn start_game(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut dyn FnMut() -> f64,
) -> Result<(), StartError> {
    prepare_level(state, world, level, events, clock)?;
    let input: LoadInput = state.main_timeline.load_input.clone();
    let mut map_events = Vec::new();
    let loaded =
        load_map(state, world, level, &input, clock, &mut map_events).map_err(StartError::Load)?;
    events.push(Event::LoadMap(map_events));
    finish::after_map(state, clock)?;
    finish::show_level(state, events, clock)?;
    finish::add_menu_parts(state, events);
    finish::allow_experience(state, events);
    finish::add_listeners(state, level, events, loaded)
}

/// The statements of `StartGame` before its call of `LoadMap`, which
/// the samples of `LoadMap`'s first statement record the result of.
///
/// # Errors
/// As [`start_game`], for these statements.
pub fn prepare_level(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut dyn FnMut() -> f64,
) -> Result<(), StartError> {
    reset::reset_rules(state, world, level, events, clock)?;
    reset::reset_switches(state, level);
    reset::reset_names(state, level, events);
    reset::empty_lists(state, world, level)?;
    reset::reset_counts(state, world, level, events)?;
    screen::show_level_screen(state, events);
    screen::reset_overlays(state, events);
    screen::hide_overlays_and_chat(state, events)?;
    screen::show_settings(state, events);
    screen::reset_statistics(state, world, events);
    Ok(())
}

/// The timeout a level that did not load sets: the stage goes back to the
/// multiplayer lobby or the custom map screen, an alert shows the error,
/// and the error is cleared. `None` where the frame change does: neither
/// screen is translated.
pub fn leave_failed_level(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    let label = if state.mp_mode {
        FrameLabel::MultiplayerLobby
    } else {
        FrameLabel::Custom
    };
    go_to_and_stop(state, world, level, events, label, clock)?;
    events.push(Event::Screen(ScreenEvent::LoadFailedAlert));
    events.push(Event::LastError(""));
    Some(())
}
