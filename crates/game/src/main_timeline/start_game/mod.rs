//! The level start `StartGame` (game/scripts/frame18.js:11–1773), which
//! the main timeline's frame change runs on entering `gaming`
//! (game/scripts/flash.js:3437–3438). It resets the level's rules,
//! counts and lists, makes the HUD, loads the map with `LoadMap`, and adds
//! the level's listeners. Statements that only change what is shown are
//! [`crate::main_timeline::events::ScreenEvent`]s; the globals it writes
//! that no other field holds are
//! [`crate::main_timeline::level_start::LevelStart`].
use crate::atom::World;
use crate::contact::{Event, Events, State};
use crate::main_timeline::events::ScreenEvent;
use crate::main_timeline::{FrameLabel, go_to_and_stop};
use crate::map_load::level::Level;
use crate::map_load::{LoadError, LoadInput, load_map};
use alloc::vec::Vec;

pub mod finish;
pub mod reset;
pub mod screen;

/// Why [`start_game`] stopped before the level's end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartError {
    /// The original reaches this line of this script, which is not
    /// translated yet.
    Untranslated(&'static str, u32),
    /// The original throws at this line of this script.
    Thrown(&'static str, u32),
    /// The original writes a value at this line that this crate's types
    /// cannot hold.
    Unrepresentable(&'static str, u32),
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
/// - `rx=undefined; ry=undefined;` (frame18.js:399–400): [`State`] holds
///   `rx` and `ry` as numbers, and every reader of the tick writes them
///   first, so they keep the last level's values;
/// - the multiplayer hero list (1122–1237) and the hero panel's texts
///   (1245–1253), where this returns [`StartError::Untranslated`];
/// - the rating of a forced custom map (1732–1736), likewise;
/// - the bodies of the settings screen's mouse handlers, which run on
///   clicks in the menu: 444, 446, 448–449, 451, 453, 455, 457, 459–460,
///   462, 464, 466, 468–469, 471–473, 475–476, 478–479, 482, 486, 489,
///   492, 495, 498, 501, 518, 560, 563, 567, 573, 576, 580–581, 754–755,
///   757–758, 838–839, 842–843, 902–909, 913–921, 925–933, 951–955,
///   959–964, 968–973, 1006, 1008, 1010, 1012, 1014, 1016–1017,
///   1019–1020, 1023, 1025, 1027, 1029, 1031–1032, 1034–1035, 1037,
///   1041–1042 and 1044;
/// - the rating function `$TTlAО` and the rating stars' handlers: 1272,
///   1274, 1276–1278, 1281, 1283–1284, 1287–1288, 1291–1292, 1296–1298,
///   1301, 1303–1304, 1306, 1308, 1311, 1315, 1319–1320, 1323, 1331,
///   1347–1352, 1355–1360, 1363–1364, 1368–1373, 1376–1381, 1384–1385,
///   1390–1395, 1398–1403, 1406–1407, 1412–1417, 1420–1425, 1428–1429,
///   1434–1439, 1442–1447 and 1450–1451;
/// - the body of the screenshot function `$1OlHр`, which runs when
///   called: 1496–1497, 1499–1500, 1502, 1504–1505, 1507, 1509, 1519,
///   1534–1537, 1539, 1541–1542, 1544, 1546–1547, 1549, 1551–1552, 1555,
///   1557, 1559–1560, 1562–1563, 1566, 1568, 1570–1571, 1574–1576, 1578,
///   1582–1583, 1585, 1587, 1589, 1591, 1593–1594, 1597, 1599–1600,
///   1602–1603, 1606, 1608–1611, 1613, 1615, 1617, 1619, 1621, 1623,
///   1627, 1629, 1631, 1635–1637, 1639, 1652–1653, 1656, 1658–1659, 1662,
///   1664, 1675–1676, 1678, 1680, 1682, 1686, 1688, 1690, 1692–1693,
///   1695–1696, 1698, 1700–1702, 1704–1705, 1707, 1709, 1711–1712, 1715,
///   1717, 1719 and 1721.
///
/// Original: `StartGame`, game/scripts/frame18.js:11–12
/// Original: statements of `StartGame`, game/scripts/frame18.js:442, 485, 488, 491, 494, 497, 500, 503,
/// 520–521, 529–530, 532–535, 537–538, 541–542, 544–547, 549–550, 559, 562, 565, 572, 575, 578,
/// 585–586, 588–589, 594–599, 614–617, 619–621, 623–625, 632–644, 649–652, 654–657, 666–667,
/// 672–679, 682–683, 685–688, 690–691, 693–698, 700–701, 703–704, 706–707, 709–712, 714–717,
/// 719–722, 724–727, 729–732, 734–737, 739–740, 742–743, 745–746, 748–749, 751–752, 764–765,
/// 779–780, 782–785, 787–788, 796–797, 799–802, 804–805, 813–814, 816–819, 821–822, 829–830,
/// 832–835, 837, 841, 867–868, 870–872, 874–877, 879–885, 887–888, 890–892, 896–898, 900, 911,
/// 923, 935–946, 949, 957, 966 and 1004
/// Original: statements of `StartGame`, game/scripts/frame18.js:1109, 1112–1113, 1122, 1245,
/// 1269–1270, 1337, 1339–1344, 1346, 1354, 1362, 1367, 1375, 1383, 1389, 1397, 1405, 1411, 1419,
/// 1427, 1433, 1441, 1449, 1474–1475, 1480–1494, 1724, 1729–1731, 1753, 1755, 1757 and 1769–1771
/// Flash: `frame18`, `flash/pb2_re34_fla/MainTimeline.as:47981`
pub fn start_game(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut dyn FnMut() -> f64,
) -> Result<(), StartError> {
    prepare_level(state, world, level, events)?;
    let input: LoadInput = state.main_timeline.load_input.clone();
    let mut map_events = Vec::new();
    let loaded =
        load_map(state, world, level, &input, clock, &mut map_events).map_err(StartError::Load)?;
    events.push(Event::LoadMap(map_events));
    finish::after_map(state, clock)?;
    finish::show_level(state, events, clock)?;
    finish::add_menu_parts(state, events);
    finish::allow_experience(state)?;
    finish::add_listeners(state, level, events, loaded)
}

/// The statements of `StartGame` before its call of `LoadMap`
/// (game/scripts/frame18.js:32–1099), which the samples of `LoadMap`'s
/// first statement record the result of.
///
/// # Errors
/// As [`start_game`], for these statements.
pub fn prepare_level(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
) -> Result<(), StartError> {
    reset::reset_rules(state, level, events)?;
    reset::reset_switches(state, level);
    reset::reset_names(state, level, events);
    reset::empty_lists(state, world, level)?;
    reset::reset_counts(state, world, level, events)?;
    screen::show_level_screen(state, events);
    screen::reset_overlays(state, events);
    screen::hide_overlays_and_chat(state, events)?;
    screen::show_settings(events);
    screen::reset_statistics(state, world, events);
    Ok(())
}

/// The timeout a level that did not load sets: the stage goes back to the
/// multiplayer lobby or the custom map screen, an alert shows the error,
/// and the error is cleared. `None` where the frame change does: neither
/// screen is translated.
///
/// Original: anonymous function in `StartGame`, game/scripts/frame18.js:1757–1767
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
