//! The in-level HUD on the stage:
//!
//! Added at `stage.children.indexOf(whitness) + 1`, so later additions
//! lie below earlier ones; from bottom to top on the stage:
//! - `darkness` and `whitness` ([`HudLook::darkness`], [`HudLook::whitness`]);
//! - screen damage edges `pb4`..`pb0` (`psycho blood`, `psycho blood side`,
//!   and the full-stage red flash);
//! - pause overlay (`Game Paused`), chat input box (`Say:` / `Team:`),
//!   connection problem panel, chat lines and kill feed (11 lines with
//!   horizontal fade gradients, clipped bold Tahoma `htmlText` and
//!   stickers), hint/message bar;
//! - top-right buttons (`Menu`, multiplayer `View logs`, and
//!   `Play Coolbuddy Games` / `Spectate` / `Join Game`);
//! - weapon/ammo bar (`0`..`9` chamfered slot buttons and 3×6 grenade
//!   icons `gr0`, `te0`, `sh0`);
//! - energy, vehicle and health bars (`HUD.make_bar`), each with its
//!   box, frame, filled bar (plus trailing bar on health) and two
//!   `EuropeExt` text fields;
//! - crosshair `myCursor._sprite` and its tooltip `myCursor.txt` at the
//!   top of the stage.
//!
//! # Incomplete
//! A bar value field shows the state's number (0) before the loop first
//! writes it; multiplayer scoreboard, logs and sticker picker panels are
//! not drawn.
use crate::desktop::game::display::sheets::SpriteSheets;
use crate::desktop::game::display::text::field::PlacedSticker;
use crate::desktop::game::display::{
    Blending, Clip, DrawImage, Operation, RectangleFill, ShapeGradient, ShapePolygon,
    ShapeRectangle,
};
use pb2_game::chat::CHAT_LINES;
use pb2_game::contact::{Event, Events};
use pb2_game::main_timeline::events::ScreenEvent;
use pb2_game::page::Game;
use pb2_game::trigger::events::TriggerEvent;
use std::collections::BTreeMap;

/// The box of a bar, `(0, 0, w, h)` with `w` 296 and `h` 20.
const BOX: (f64, f64, f64, f64) = (0.0, 0.0, 296.0, 20.0);

/// The box's fill, `#000000d9`.
const BOX_COLOR: [u8; 4] = [0, 0, 0, 0xD9];

/// The death screen's rectangle, `(x, y, w, h)` with the defaults 0, 0,
/// 800 and 400.
const DARKNESS: (f64, f64, f64, f64) = (0.0, 0.0, 800.0, 400.0);

/// Black, `#000000`.
const BLACK: [u8; 4] = [0, 0, 0, 0xFF];

/// White, `#ffffff`, for the hit marker flash `whitness`.
const WHITE: [u8; 4] = [0xFF, 0xFF, 0xFF, 0xFF];

/// The bar's place `(x, y)` in its box and its height.
const BAR_PLACE: (f64, f64, f64) = (58.0, 8.0, 4.0);

/// The width of a full bar.
const BAR_WIDTH: f64 = 200.0;

/// The widest a bar is drawn.
const BAR_LIMIT: f64 = 800.0;

/// The stroke's width, `outline`.
const OUTLINE: f64 = 1.0;

/// The health box's place, then the vehicle's bar's and the energy bar's.
const PLACES: [(f64, f64); 3] = [(0.0, 0.0), (0.0, 20.0), (297.0, 0.0)];

/// The health bar's fill and stroke, `#FF0000` and `#990000`.
const HEALTH_COLORS: [[u8; 4]; 2] = [[0xFF, 0, 0, 0xFF], [0x99, 0, 0, 0xFF]];

/// The trailing bar's, `#3F0000` and `#260000`.
const TRAIL_COLORS: [[u8; 4]; 2] = [[0x3F, 0, 0, 0xFF], [0x26, 0, 0, 0xFF]];

/// The health bar's at frame 2, `#00FF00` and `#009900`.
const DAMAGE_COLORS: [[u8; 4]; 2] = [[0, 0xFF, 0, 0xFF], [0, 0x99, 0, 0xFF]];

/// The trailing bar's at frame 2, `#003F00` and `#002600`.
const DAMAGE_TRAIL_COLORS: [[u8; 4]; 2] = [[0, 0x3F, 0, 0xFF], [0, 0x26, 0, 0xFF]];

/// The vehicle bar's, `#6393FF` and `#3B5899`.
const VEHICLE_COLORS: [[u8; 4]; 2] = [[0x63, 0x93, 0xFF, 0xFF], [0x3B, 0x58, 0x99, 0xFF]];

/// The energy bar's, `#F7FFFF` and `#949999`.
const ENERGY_COLORS: [[u8; 4]; 2] = [[0xF7, 0xFF, 0xFF, 0xFF], [0x94, 0x99, 0x99, 0xFF]];

/// The text colors of the health box, the vehicle's bar and the energy
/// bar (`#FF0000`, `#FFFFFF`, `#99CAFF`), and of the health box at frame
/// 2 (`#00FF00`).
const TEXT_COLORS: [[u8; 4]; 4] = [
    [0xFF, 0, 0, 0xFF],
    [0xFF, 0xFF, 0xFF, 0xFF],
    [0x99, 0xCA, 0xFF, 0xFF],
    [0, 0xFF, 0, 0xFF],
];

/// The captions, `Health`, `Vehicle` and `Energy`.
const CAPTIONS: [&str; 3] = ["Health", "Vehicle", "Energy"];

/// The caption's place, `(4 + 3, 3 + 10)`.
const CAPTION_PLACE: (f64, f64) = (7.0, 13.0);

/// The value's place, `(257.5 + 37.5 / 2, 3 + 10)`.
const VALUE_PLACE: (f64, f64) = (276.25, 13.0);

/// The text fields' scale, a third (`1 / text_quality_scale`).
const TEXT_SCALE: f64 = 1.0 / 3.0;

/// A HUD text field, what the stage precaches it by.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct HudText {
    /// The text.
    pub(crate) text: String,
    /// Whether it is a value (24 pixels, centered), not a caption (27
    /// pixels, left aligned).
    pub(crate) kind: HudTextKind,
    /// Its color, red, green, blue and alpha.
    pub(crate) color: [u8; 4],
}

/// The two text fields of a box, plus HUD buttons, weapon slots and lag
/// panel labels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum HudTextKind {
    /// The caption, `9 * 3` pixels, left aligned, 3px letter spacing.
    Caption,
    /// The value, `8 * 3` pixels, centered, 3px letter spacing.
    Value,
    /// A top-right HUD button caption, `9 * 3` pixels, centered, 0px
    /// letter spacing.
    ButtonTight,
    /// A top-right HUD button caption, `9 * 3` pixels, centered, 3px
    /// letter spacing.
    ButtonSpaced,
    /// A weapon bar slot number, `8 * 3` pixels, centered, 0px letter
    /// spacing.
    WeaponSlot,
    /// A connection problem panel text, `9 * 3` pixels, left aligned,
    /// 0px letter spacing.
    LagLabel,
}

impl HudTextKind {
    /// The font's size in pixels.
    pub(crate) fn size(self) -> f64 {
        match self {
            Self::Caption | Self::ButtonTight | Self::ButtonSpaced | Self::LagLabel => 27.0,
            Self::Value | Self::WeaponSlot => 24.0,
        }
    }

    /// Letter spacing in pixels (`letterSpacing * text_quality_scale`).
    pub(crate) fn letter_spacing(self) -> f64 {
        match self {
            Self::Caption | Self::Value | Self::ButtonSpaced => TEXT_LETTER_SPACING,
            Self::ButtonTight | Self::WeaponSlot | Self::LagLabel => 0.0,
        }
    }
}

/// Which rich `htmlText` style a HUD field uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum HudRichKind {
    /// Chat line or chat input typed text: bold 30px Tahoma, left
    /// aligned, custom antialias on.
    ChatLine,
    /// Chat input prompt (`Say:` / `Team:`): bold 30px Tahoma, left
    /// aligned, no custom antialias.
    ChatPrompt,
    /// Hint bar or pause panel text: 36px `DejaVuSansMono`, centered.
    MonoCentered,
    /// Cursor tooltip (`myCursor.txt`): 24px `EuropeExt`, centered, with
    /// drop shadow `(3, 3, 5, #000000)`.
    CursorTooltip,
}

/// A rich `htmlText` HUD field cached by [`crate::desktop::game::display::stage::Stage`].
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct HudRichText {
    /// Raw `htmlText` (or plain text) string.
    pub(crate) html: String,
    /// Font, alignment, antialias and shadow style.
    pub(crate) kind: HudRichKind,
    /// Default color, red, green, blue and alpha.
    pub(crate) color: [u8; 4],
}

/// Precached bitmap and inline stickers for one [`HudRichText`].
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct HudRichImage {
    /// Precached bitmap (`None` when the text is empty).
    pub(crate) image: Option<DrawImage>,
    /// Inline stickers placed in left-aligned chat lines.
    pub(crate) stickers: Vec<PlacedSticker>,
}

/// Assets [`HudLook::clips`] reads when building the HUD display list.
#[derive(Debug, Clone, Copy)]
pub(crate) struct HudParts<'parts> {
    /// Plain `EuropeExt` HUD text fields.
    pub(crate) plain_texts: &'parts BTreeMap<HudText, DrawImage>,
    /// Rich `htmlText` HUD fields (chat, hints, pause, tooltip).
    pub(crate) rich_texts: &'parts BTreeMap<HudRichText, HudRichImage>,
    /// Shared UI text fields (scoreboard, logs, menus).
    pub(crate) ui_texts:
        &'parts BTreeMap<crate::desktop::game::display::ui_widgets::UiText, DrawImage>,
    /// Loaded sprite sheet parts (grenades, cursor, screen edges,
    /// stickers, scoreboard icons).
    pub(crate) sheets: &'parts SpriteSheets,
    /// Current clock in milliseconds (`Date.now()` / `getTimer()`).
    pub(crate) time: f64,
}

/// Sprite sheet parts the in-level HUD uses.
pub(crate) const HUD_PARTS: [&str; 6] = [
    "gr0",
    "te0",
    "sh0",
    "myCursor",
    "psycho blood",
    "psycho blood side",
];

/// Sprite sheet part of inline chat stickers.
pub(crate) const STICKERS_PART: &str = "stickers";

/// Weapon bar horizontal origin (`weapon_bar.x`).
const WEAPON_BAR_HORIZONTAL: f64 = 3.0;

/// Weapon bar vertical origins: with and without the vehicle bar shown.
const WEAPON_BAR_VERTICALS: (f64, f64) = (41.0, 21.0);

/// Horizontal spacing between weapon slot boxes.
const WEAPON_SLOT_STEP: f64 = 29.0;

/// Six-vertex chamfered box of one weapon slot (`w=28, h=15, cut=7`).
const WEAPON_SLOT_POLYGON: [(f64, f64); 6] = [
    (0.0, 0.0),
    (28.0, 0.0),
    (28.0, 8.0),
    (21.0, 15.0),
    (7.0, 15.0),
    (0.0, 8.0),
];

/// Fill of a weapon slot box (`#000000cc`).
const WEAPON_SLOT_FILL: [u8; 4] = [0, 0, 0, 0xCC];

/// Weapon slot label center `(round(28 / 2), 9)`.
const WEAPON_SLOT_TEXT_PLACE: (f64, f64) = (14.0, 9.0);

/// Weapon slot text colors: frame 1 (`#FFFFFF`) and frame 2 (`#F4FF20`).
const WEAPON_SLOT_COLORS: [[u8; 4]; 2] = [[0xFF, 0xFF, 0xFF, 0xFF], [0xF4, 0xFF, 0x20, 0xFF]];

/// Weapon slot opacities: equipped, held, and highlighted (frame 2).
const WEAPON_SLOT_ALPHAS: (f64, f64, f64) = (1.0, 0.4, 0.7);

/// Number of weapon bar slots (`0`..=`9`).
const WEAPON_SLOTS: usize = 10;

/// Grenade icons per type (`gr0`, `te0`, `sh0`).
const GRENADE_ICONS: usize = 6;

/// Grenade icon parts and starting horizontal offsets (`y = 23`, step 9).
const GRENADE_ROWS: [(&str, f64); 3] = [("gr0", 4.0), ("te0", 65.0), ("sh0", 126.0)];

/// Horizontal step and vertical offset of grenade icons.
const GRENADE_LAYOUT: (f64, f64) = (9.0, 23.0);

/// Top-right button text color (`#FFFFFF99`).
const BUTTON_TEXT_COLOR: [u8; 4] = [0xFF, 0xFF, 0xFF, 0x99];

/// Top-right Menu button geometry `(x, y, w, h)` and caption place.
const MENU_BUTTON: ((f64, f64, f64, f64), (f64, f64)) = ((738.0, 0.0, 62.0, 20.0), (31.0, 13.0));

/// Top-right action button base right edge (`594 + 143`) and widths (SP, MP).
const ACTION_BUTTON_WIDTHS: (f64, f64, f64, f64) = (737.0, 143.0, 90.0, 20.0);

/// Top-right button text vertical baseline (`round(20 / 2 + 3)`).
const BUTTON_TEXT_VERTICAL: f64 = 13.0;

/// Hint bar origin `(x, y)`.
const HINT_BAR_ORIGIN: (f64, f64) = (12.0, 339.0);

/// Hint bar box `(x, y, w, h)`.
const HINT_BAR_RECT: (f64, f64, f64, f64) = (0.0, 0.0, 778.0, 28.0);

/// Hint bar text position `(x, y)`.
const HINT_BAR_TEXT_PLACE: (f64, f64) = (389.0, 18.0);

/// Default hint bar text before any hint is set.
const DEFAULT_HINT_TEXT: &str = "Have a fun! .D";

/// Chat container position `(12, 338)`.
const CHAT_ORIGIN: (f64, f64) = (12.0, 338.0);

/// Chat line gradient rectangle `(0, -19, 500, 19)` and gradient colors.
const CHAT_GRADIENT_RECT: (f64, f64, f64, f64) = (0.0, -19.0, 500.0, 19.0);

/// Chat line gradient endpoints `(0, 0)` to `(500, 0)`.
const CHAT_GRADIENT_LINE: ((f64, f64), (f64, f64)) = ((0.0, 0.0), (500.0, 0.0));

/// Chat line gradient colors (`#000000b3` to `#00000000`).
const CHAT_GRADIENT_COLORS: [[u8; 4]; 2] = [[0, 0, 0, 0xB3], [0, 0, 0, 0]];

/// Chat line mask clip rectangle `(0, -19 - 25, 800, 19 + 25 + 10)`.
const CHAT_MASK_RECT: (f64, f64, f64, f64) = (0.0, -44.0, 800.0, 54.0);

/// Chat line text position `(11, -18 + 12)`.
const CHAT_TEXT_PLACE: (f64, f64) = (11.0, -6.0);

/// Default placeholder text of each chat line on HUD creation.
const DEFAULT_CHAT_LINE: &str = "Text message";

/// Chat input box origin, size, text offset and prompt alpha.
const CHAT_INPUT_BOX: ((f64, f64), (f64, f64, f64, f64)) = ((12.0, 368.0), (0.0, 0.0, 508.0, 25.0));

/// Chat input text baseline (`5 + 10`), typed text x (`30 + 7`), Say x,
/// Team x, and prompt alpha.
const CHAT_INPUT_LAYOUT: (f64, f64, f64, f64, f64) = (15.0, 37.0, 7.0, 5.0, 0.5);

/// Team chat prompt color (`#FEFE67`).
const TEAM_PROMPT_COLOR: [u8; 4] = [0xFE, 0xFE, 0x67, 0xFF];

/// Connection problem box geometry, fill (`#000000b3`) and label places.
const LAG_BOX: (f64, f64, f64, f64) = (297.0, 0.0, 296.0, 20.0);

/// Connection problem box fill color (`#000000b3`).
const LAG_BOX_COLOR: [u8; 4] = [0, 0, 0, 0xB3];

/// Connection problem caption and value places (`y = 3 + 5 + round(9/2*0.8) = 12`).
const LAG_TEXT_PLACES: ((f64, f64), (f64, f64)) = ((306.0, 12.0), (423.0, 12.0));

/// Connection problem caption and value colors (`#ff0000`, `#C69B9B`).
const LAG_TEXT_COLORS: [[u8; 4]; 2] = [[0xFF, 0, 0, 0xFF], [0xC6, 0x9B, 0x9B, 0xFF]];

/// Pause overlay background (`#00000080`), inner box and text place.
const PAUSE_COLOR: [u8; 4] = [0, 0, 0, 0x80];

/// Pause inner box `(302, 185, 198, 31)`.
const PAUSE_INNER_BOX: (f64, f64, f64, f64) = (302.0, 185.0, 198.0, 31.0);

/// Pause text center `(400, 200 + round(12/2*0.8) = 205)`.
const PAUSE_TEXT_PLACE: (f64, f64) = (400.0, 205.0);

/// Full-stage red damage flash color (`#ff0000`).
const RED_FLASH: [u8; 4] = [0xFF, 0, 0, 0xFF];

/// `psychoblood_mode` values that select frame 2 of `pb0`..`pb3`
/// (modes 2 and 3; mode 1 selects frame 1).
const SCREEN_EDGE_SECOND_MODES: (f64, f64) = (2.0, 3.0);

/// Frame numbers of `pb0`..`pb3`: normal (1) and alternate/strong (2).
const SCREEN_EDGE_FRAMES: (f64, f64) = (1.0, 2.0);

/// Screen edge placements for `pb0`..`pb3`: `(x, y, rotation, part)`.
const SCREEN_EDGE_LAYOUTS: [(f64, f64, f64, &str); 4] = [
    (0.0, 0.0, 0.0, "psycho blood side"),
    (800.0, 400.0, 180.0, "psycho blood side"),
    (200.0, 420.0, -90.0, "psycho blood"),
    (600.0, -20.0, 90.0, "psycho blood"),
];

/// Cursor tooltip offset from `myCursor`: `((-93.95 + 347.95/2)/2, (26.75 + 9)/2)`.
const CURSOR_TOOLTIP_OFFSET: (f64, f64) = (40.0125, 17.875);

/// Minimum cursor frame where the tooltip is visible (`f >= 7`).
const CURSOR_AIM_FRAME: f64 = 7.0;

/// Highlighted weapon slot frame (`gotoAndStop(2)`).
const HIGHLIGHT_FRAME: f64 = 2.0;

/// Chat input `Team:` label frame.
const TEAM_LABEL_FRAME: f64 = 2.0;

/// Sticker part scale inside a `1/3`-scaled `TextField` (`1 / scaleX`).
const STICKER_IN_FIELD_SCALE: f64 = 3.0;

/// The letter spacing of the fields, `1 * text_quality_scale`.
pub(crate) const TEXT_LETTER_SPACING: f64 = 3.0;

/// The health box's frame while a damage over time runs.
const DAMAGE_FRAME: f64 = 2.0;

/// What the page's events set of the in-level HUD.
#[derive(Debug, Clone, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Independent HUD display flags tracked from page events"
)]
pub(crate) struct HudLook {
    /// The game scene made the HUD.
    created: bool,
    /// `vehhp.visible`.
    vehicle_shown: bool,
    /// The opacity `set_hud_alpha` gave the bars, weapon bar and
    /// top-right buttons.
    alpha: f64,
    /// The death screen's `scaleX` and `scaleY`, 1 as it is made.
    darkness_scale: f64,
    /// `weapon_bar.y`, updated by `update_weps`.
    weapon_bar_vertical: f64,
    /// Each weapon slot's `currentFrame` (1 normal, 2 highlighted).
    weapon_slot_frames: [f64; WEAPON_SLOTS],
    /// Whether `update_weps` ran since the last weapon slot sync.
    weps_updated: bool,
    /// `htmlText` of each of the 11 chat lines `item0`..`item10`.
    chat_texts: [String; CHAT_LINES],
    /// `lag_panel.val.text`.
    lag_text: String,
    /// `myCursor.txt.visible`.
    cursor_text_visible: bool,
    /// `myCursor.txt.htmlText` was cleared by `ClearCursorText`.
    cursor_text_cleared: bool,
    /// Last `state.tooltip.text` seen, to detect new tooltip writes.
    last_tooltip_text: Option<String>,
    /// Display-side state for the multiplayer scoreboard and logs panels.
    pub(crate) mp_panels: crate::desktop::game::display::mp_panels::MpPanelState,
}

impl Default for HudLook {
    fn default() -> Self {
        Self {
            created: false,
            vehicle_shown: true,
            alpha: 1.0,
            darkness_scale: 1.0,
            weapon_bar_vertical: WEAPON_BAR_VERTICALS.0,
            weapon_slot_frames: [1.0; WEAPON_SLOTS],
            weps_updated: false,
            chat_texts: std::array::from_fn(|_| String::from(DEFAULT_CHAT_LINE)),
            lag_text: String::new(),
            cursor_text_visible: false,
            cursor_text_cleared: false,
            last_tooltip_text: None,
            mp_panels: crate::desktop::game::display::mp_panels::MpPanelState::default(),
        }
    }
}

impl HudLook {
    /// Override `lag_panel.val.text` for oracle screenshot comparison tests.
    #[cfg(test)]
    pub(crate) fn set_lag_text(&mut self, text: String) {
        self.lag_text = text;
    }

    /// Follow the events of the page in order: the game scene makes the
    /// HUD anew, shown and opaque.
    pub(crate) fn follow(&mut self, events: &Events) {
        for event in &events.0 {
            self.follow_event(event);
        }
    }

    /// Follow one event of the page; a level's load, the events its steps
    /// made, in order (the loader seats the local player in its vehicle,
    /// which shows the vehicle's bar).
    fn follow_event(&mut self, event: &Event) {
        match event {
            Event::LoadMap(steps) => {
                for step in steps {
                    if let pb2_game::map_load::events::MapEvent::Simulation(inner) = step {
                        self.follow_event(inner);
                    }
                }
            }
            Event::Screen(ScreenEvent::CreateGameHud) => {
                *self = Self {
                    created: true,
                    darkness_scale: self.darkness_scale,
                    cursor_text_visible: self.cursor_text_visible,
                    cursor_text_cleared: self.cursor_text_cleared,
                    last_tooltip_text: self.last_tooltip_text.clone(),
                    ..Self::default()
                };
            }
            Event::Screen(ScreenEvent::RemoveGameHud) => self.created = false,
            Event::Screen(ScreenEvent::DarknessFullSize) => self.darkness_scale = 1.0,
            Event::Screen(ScreenEvent::DarknessShrunk) => self.darkness_scale = 0.0,
            Event::Screen(ScreenEvent::HideVehicleBar) => self.vehicle_shown = false,
            Event::Screen(ScreenEvent::CursorTextVisible(shown)) => {
                self.cursor_text_visible = *shown;
            }
            Event::Screen(ScreenEvent::ClearCursorText) => {
                self.cursor_text_cleared = true;
            }
            Event::VehicleHealthShown(shown) => self.vehicle_shown = *shown,
            Event::Trigger(TriggerEvent::HudAlpha(alpha)) => self.alpha = *alpha,
            Event::UpdateWeps => {
                let (with_vehicle, without_vehicle) = WEAPON_BAR_VERTICALS;
                let vertical = if self.vehicle_shown {
                    with_vehicle
                } else {
                    without_vehicle
                };
                self.weapon_bar_vertical = vertical;
                self.weps_updated = true;
            }
            Event::WeaponSlotFrame(slot_number, frame) => {
                if let Some(index) = pb2_game::atom::slot(*slot_number)
                    && let Some(entry) = self.weapon_slot_frames.get_mut(index)
                {
                    *entry = *frame;
                }
            }
            Event::ChatLineText(slot_number, text) => {
                if let Some(index) = pb2_game::atom::slot(*slot_number)
                    && let Some(entry) = self.chat_texts.get_mut(index)
                {
                    entry.clone_from(text);
                }
            }
            Event::LagPanelText(text) => self.lag_text.clone_from(text),
            _ => {}
        }
    }

    /// Synchronize weapon slot highlights after `update_weps` and
    /// tooltip text changes from `game`.
    #[expect(clippy::float_cmp, reason = "The page compares indices and frames")]
    pub(crate) fn sync_game(&mut self, game: &Game) {
        if self.last_tooltip_text != game.state.tooltip.text {
            self.last_tooltip_text.clone_from(&game.state.tooltip.text);
            self.cursor_text_cleared = false;
        }
        if !self.weps_updated {
            return;
        }
        self.weps_updated = false;
        let my_id = game.state.mp_myid;
        let held = pb2_game::atom::slot(my_id)
            .and_then(|at| game.world.mens.get(at))
            .map_or(-1.0, |player| player.curwea);
        for slot_index in 0..WEAPON_SLOTS {
            let slot_number = f64::from(u32::try_from(slot_index).unwrap_or(0));
            let mut equipped = false;
            for (gun_index, gun) in game.world.guns.iter().enumerate() {
                if gun.io && gun.picken_by == my_id && !gun.forcars && gun.wep == slot_number {
                    if f64::from(u32::try_from(gun_index).unwrap_or(0)) == held {
                        equipped = true;
                    }
                    break;
                }
            }
            if slot_index == 0 && held == -1.0 {
                equipped = true;
            }
            if equipped
                && let Some(frame) = self.weapon_slot_frames.get_mut(slot_index)
                && *frame != 1.0
            {
                *frame = 1.0;
            }
        }
    }

    /// The death screen `darkness`, the stage's child after
    /// `graphics_3d_front`: a black rectangle over the stage
    /// (`HUD.make_rect`, a graphics that does not precache), shown and
    /// faded as the state holds it, scaled as the events set it.
    pub(crate) fn darkness(&self, game: &Game) -> Clip {
        Clip {
            scale_x: self.darkness_scale,
            scale_y: self.darkness_scale,
            alpha: game.state.darkness_alpha,
            visible: game.state.darkness_visible,
            graphics: Some(vec![Operation::Shape(ShapeRectangle {
                rectangle: DARKNESS,
                fill: BLACK,
                stroke: None,
            })]),
            ..Clip::default()
        }
    }

    /// The hit marker screen flash `whitness`, right after `darkness`: a
    /// white rectangle over the stage blended with `Blending::Overlay`,
    /// shown and faded as the state holds it.
    pub(crate) fn whitness(game: &Game) -> Clip {
        Clip {
            alpha: game.state.whitness_alpha,
            visible: game.state.whitness_visible,
            blending: Blending::Overlay,
            graphics: Some(vec![Operation::Fill(RectangleFill {
                rectangle: DARKNESS,
                color: WHITE,
            })]),
            ..Clip::default()
        }
    }

    /// The text fields of each box, the health box's, the vehicle's
    /// bar's and the energy bar's: its caption, then its value.
    fn box_texts(game: &Game) -> [[HudText; 2]; 3] {
        let hud = &game.state.hud;
        let [health_color, vehicle_color, energy_color, damage_color] = TEXT_COLORS;
        let health_color = if hud.health_frame == DAMAGE_FRAME {
            damage_color
        } else {
            health_color
        };
        let [health, vehicle, energy] = CAPTIONS;
        let field = |caption: &str, value: f64, color: [u8; 4]| {
            [
                HudText {
                    text: caption.to_owned(),
                    kind: HudTextKind::Caption,
                    color,
                },
                HudText {
                    text: pb2_game::number_text::number_to_string(value),
                    kind: HudTextKind::Value,
                    color,
                },
            ]
        };
        [
            field(health, hud.health_text, health_color),
            field(vehicle, hud.vehicle_text, vehicle_color),
            field(energy, hud.energy_text, energy_color),
        ]
    }

    /// The plain `EuropeExt` text fields of the HUD (bars, weapon slots,
    /// top-right buttons and lag panel), which the stage precaches.
    pub(crate) fn texts(&self, game: &Game) -> Vec<HudText> {
        if !self.created {
            return Vec::new();
        }
        let mut list: Vec<HudText> = Self::box_texts(game).into_iter().flatten().collect();
        let (action_caption, action_kind) = action_button_text(game);
        list.push(HudText {
            text: String::from(action_caption),
            kind: action_kind,
            color: BUTTON_TEXT_COLOR,
        });
        list.push(HudText {
            text: String::from("Menu"),
            kind: HudTextKind::ButtonSpaced,
            color: BUTTON_TEXT_COLOR,
        });
        if game.state.mp_mode
            && game.state.track_mp_logs != 0.0
            && !game.state.track_mp_logs.is_nan()
        {
            list.push(HudText {
                text: String::from("View logs"),
                kind: HudTextKind::ButtonSpaced,
                color: BUTTON_TEXT_COLOR,
            });
        }
        for slot_index in 0..WEAPON_SLOTS {
            let color = slot_text_color(
                self.weapon_slot_frames
                    .get(slot_index)
                    .copied()
                    .unwrap_or(1.0),
            );
            list.push(HudText {
                text: slot_index.to_string(),
                kind: HudTextKind::WeaponSlot,
                color,
            });
        }
        if game.state.lag_panel_shown {
            let [caption_color, value_color] = LAG_TEXT_COLORS;
            list.push(HudText {
                text: String::from("Connection Problem:"),
                kind: HudTextKind::LagLabel,
                color: caption_color,
            });
            list.push(HudText {
                text: self.lag_text.clone(),
                kind: HudTextKind::LagLabel,
                color: value_color,
            });
        }
        list
    }

    /// The rich `htmlText` fields of the HUD (chat lines, hint bar,
    /// chat input, pause panel and cursor tooltip), which the stage
    /// precaches.
    pub(crate) fn rich_texts(&self, game: &Game) -> Vec<HudRichText> {
        let mut list = Vec::new();
        if self.created {
            for (index, line) in game.state.chat.lines.iter().enumerate() {
                if line.visible
                    && line.alpha > 0.0
                    && let Some(text) = self.chat_texts.get(index)
                {
                    list.push(HudRichText {
                        html: text.clone(),
                        kind: HudRichKind::ChatLine,
                        color: WHITE,
                    });
                }
            }
            if game.state.hint.visible {
                let text = game.state.hint.text.as_deref().unwrap_or(DEFAULT_HINT_TEXT);
                list.push(HudRichText {
                    html: String::from(text),
                    kind: HudRichKind::MonoCentered,
                    color: WHITE,
                });
            }
            if game.state.chat_input.box_shown {
                let (prompt, color) = chat_prompt(game.state.chat_input.box_mode_frame);
                list.push(HudRichText {
                    html: String::from(prompt),
                    kind: HudRichKind::ChatPrompt,
                    color,
                });
                list.push(HudRichText {
                    html: game
                        .state
                        .main_timeline
                        .level_start
                        .gamechat_input_text
                        .clone(),
                    kind: HudRichKind::ChatLine,
                    color: WHITE,
                });
            }
            if game.state.esc_menu.pause_panel_shown {
                list.push(HudRichText {
                    html: String::from("Game Paused"),
                    kind: HudRichKind::MonoCentered,
                    color: WHITE,
                });
            }
        }
        if let Some(tooltip) = self.active_tooltip(game) {
            list.push(HudRichText {
                html: String::from(tooltip),
                kind: HudRichKind::CursorTooltip,
                color: WHITE,
            });
        }
        list
    }

    /// Whether the stage needs the `stickers` sheet loaded.
    pub(crate) fn has_visible_chat(&self, game: &Game) -> bool {
        self.created
            && (game.state.main_timeline.sticker_panel == Some(true)
                || game
                    .state
                    .chat
                    .lines
                    .iter()
                    .any(|line| line.visible && line.alpha > 0.0))
    }

    /// UI texts needed by the multiplayer scoreboard and logs panels.
    pub(crate) fn ui_texts(
        &self,
        game: &Game,
        time: f64,
    ) -> Vec<crate::desktop::game::display::ui_widgets::UiText> {
        if !self.created {
            return Vec::new();
        }
        let mut keys =
            crate::desktop::game::display::mp_panels::scoreboard_texts(game, &self.mp_panels, time);
        keys.extend(crate::desktop::game::display::mp_panels::mp_logs_texts(
            game,
            &self.mp_panels,
        ));
        keys
    }

    /// Active cursor tooltip text when visible and non-empty.
    fn active_tooltip<'game>(&self, game: &'game Game) -> Option<&'game str> {
        let is_aim = game.state.crosshair.current_frame >= CURSOR_AIM_FRAME;
        if !(self.cursor_text_visible || is_aim) || self.cursor_text_cleared {
            return None;
        }
        game.state
            .tooltip
            .text
            .as_deref()
            .filter(|text| !text.is_empty())
    }

    /// All in-level HUD clips in the stage's layer order (bottom to top,
    /// from right above `whitness` up through the crosshair and cursor
    /// tooltip).
    pub(crate) fn clips(&self, game: &Game, parts: &HudParts<'_>) -> Vec<Clip> {
        let mut children = Vec::new();
        if self.created {
            children.extend(screen_edge_clips(game, parts.sheets));
            if game.state.esc_menu.pause_panel_shown {
                children.push(pause_clip(parts.rich_texts));
            }
            if game.state.chat_input.box_shown {
                children.push(chat_input_clip(game, parts.rich_texts));
            }
            if game.state.lag_panel_shown {
                children.push(self.lag_clip(parts.plain_texts));
            }
            children.push(self.chat_clip(game, parts));
            if let Some(logs) = crate::desktop::game::display::mp_panels::mp_logs_clip(
                game,
                &self.mp_panels,
                parts.ui_texts,
            ) {
                children.push(logs);
            }
            if let Some(scoreboard) = crate::desktop::game::display::mp_panels::scoreboard_clip(
                game,
                &self.mp_panels,
                parts.time,
                parts.ui_texts,
                parts.sheets,
            ) {
                children.push(scoreboard);
            }
            children.push(hint_clip(game, parts.rich_texts));
            if let Some(stickers) =
                crate::desktop::game::display::mp_panels::sticker_picker_clip(game, parts.sheets)
            {
                children.push(stickers);
            }
            children.push(self.menu_button_clip(parts.plain_texts));
            if let Some(logs_button) = self.view_logs_button_clip(game, parts.plain_texts) {
                children.push(logs_button);
            }
            children.push(self.action_button_clip(game, parts.plain_texts));
            children.push(self.weapon_bar_clip(game, parts));
            children.extend(self.bar_clips(game, parts.plain_texts));
        }
        children.push(cursor_sprite_clip(game, parts.sheets));
        if let Some(tooltip) = self.cursor_tooltip_clip(game, parts.rich_texts) {
            children.push(tooltip);
        }
        children
    }

    /// The three HUD bars: energy, vehicle, health.
    fn bar_clips(&self, game: &Game, images: &BTreeMap<HudText, DrawImage>) -> [Clip; 3] {
        let hud = &game.state.hud;
        let is_damage = hud.health_frame == DAMAGE_FRAME;
        let (health_colors, trail_colors) = if is_damage {
            (DAMAGE_COLORS, DAMAGE_TRAIL_COLORS)
        } else {
            (HEALTH_COLORS, TRAIL_COLORS)
        };
        let [health_texts, vehicle_texts, energy_texts] = Self::box_texts(game);
        let fields_of = |texts: &[HudText; 2]| -> Vec<Clip> {
            texts.iter().map(|text| field_clip(text, images)).collect()
        };
        let [health_place, vehicle_place, energy_place] = PLACES;
        let mut health_children = fields_of(&health_texts);
        health_children.extend([
            bar_clip(trail_colors, hud.health_trail_scale),
            bar_clip(health_colors, hud.health_scale),
        ]);
        let health = self.bar_clip(health_place, true, health_children);
        let mut vehicle_children = fields_of(&vehicle_texts);
        vehicle_children.push(bar_clip(VEHICLE_COLORS, hud.vehicle_scale));
        let vehicle = self.bar_clip(vehicle_place, self.vehicle_shown, vehicle_children);
        let mut energy_children = fields_of(&energy_texts);
        energy_children.push(bar_clip(ENERGY_COLORS, hud.energy_scale));
        let energy = self.bar_clip(energy_place, hud.energy_visible, energy_children);
        [energy, vehicle, health]
    }

    /// Weapon and grenade bar: 10 weapon slot hexagons and 6×3 grenade
    /// icons.
    #[expect(clippy::float_cmp, reason = "The page compares indices and frames")]
    fn weapon_bar_clip(&self, game: &Game, parts: &HudParts<'_>) -> Clip {
        let state = &game.state;
        let my_id = state.mp_myid;
        let held = pb2_game::atom::slot(my_id)
            .and_then(|at| game.world.mens.get(at))
            .map_or(-1.0, |player| player.curwea);
        let (equipped_alpha, held_alpha, highlight_alpha) = WEAPON_SLOT_ALPHAS;
        let mut children = Vec::with_capacity(WEAPON_SLOTS + GRENADE_ICONS * 3);
        for slot_index in 0..WEAPON_SLOTS {
            let slot_number = f64::from(u32::try_from(slot_index).unwrap_or(0));
            let mut visible = false;
            let mut alpha = held_alpha;
            let mut frame = self
                .weapon_slot_frames
                .get(slot_index)
                .copied()
                .unwrap_or(1.0);
            for (gun_index, gun) in game.world.guns.iter().enumerate() {
                if gun.io && gun.picken_by == my_id && !gun.forcars && gun.wep == slot_number {
                    visible = true;
                    if f64::from(u32::try_from(gun_index).unwrap_or(0)) == held {
                        alpha = equipped_alpha;
                        frame = 1.0;
                    } else {
                        alpha = held_alpha;
                    }
                    break;
                }
            }
            if slot_index == 0 {
                visible = true;
                if held == -1.0 {
                    alpha = equipped_alpha;
                    frame = 1.0;
                } else {
                    alpha = held_alpha;
                }
            }
            if frame == HIGHLIGHT_FRAME {
                alpha = highlight_alpha;
            }
            let column = f64::from(
                u32::try_from((WEAPON_SLOTS + slot_index - 1) % WEAPON_SLOTS).unwrap_or(0),
            );
            let key = HudText {
                text: slot_index.to_string(),
                kind: HudTextKind::WeaponSlot,
                color: slot_text_color(frame),
            };
            let label = Clip {
                horizontal: WEAPON_SLOT_TEXT_PLACE.0,
                vertical: WEAPON_SLOT_TEXT_PLACE.1,
                scale_x: TEXT_SCALE,
                scale_y: TEXT_SCALE,
                graphics: Some(
                    parts
                        .plain_texts
                        .get(&key)
                        .map(|image| Operation::Image(*image))
                        .into_iter()
                        .collect(),
                ),
                ..Clip::default()
            };
            children.push(Clip {
                horizontal: WEAPON_SLOT_STEP * column,
                alpha,
                visible,
                graphics: Some(vec![Operation::Polygon(ShapePolygon {
                    points: &WEAPON_SLOT_POLYGON,
                    fill: WEAPON_SLOT_FILL,
                })]),
                children: vec![label],
                ..Clip::default()
            });
        }
        let totals = [
            state.grenades_total,
            state.grenades_port_total,
            state.grenades_sh_total,
        ];
        let (step, vertical) = GRENADE_LAYOUT;
        for index in 0..GRENADE_ICONS {
            let icon_number = f64::from(u32::try_from(index).unwrap_or(0));
            for (kind_index, (part_name, start)) in GRENADE_ROWS.iter().enumerate() {
                let visible = state.plazma_game && (kind_index == 0 || state.mp_mode);
                let total = totals.get(kind_index).copied().unwrap_or(0.0);
                let frame = if icon_number < total {
                    1.0
                } else {
                    2.0
                };
                let graphics = parts
                    .sheets
                    .loaded(part_name)
                    .and_then(|part| part.frame_graphics(frame, 1.0));
                children.push(Clip {
                    horizontal: *start + icon_number * step,
                    vertical,
                    visible,
                    graphics,
                    ..Clip::default()
                });
            }
        }
        Clip {
            horizontal: WEAPON_BAR_HORIZONTAL,
            vertical: self.weapon_bar_vertical,
            alpha: self.alpha,
            children,
            ..Clip::default()
        }
    }

    /// Top-right `Menu` button.
    fn menu_button_clip(&self, images: &BTreeMap<HudText, DrawImage>) -> Clip {
        let ((horizontal, vertical, width, height), text_place) = MENU_BUTTON;
        let key = HudText {
            text: String::from("Menu"),
            kind: HudTextKind::ButtonSpaced,
            color: BUTTON_TEXT_COLOR,
        };
        top_button_clip(
            (horizontal, vertical, width, height),
            text_place,
            self.alpha,
            images.get(&key).copied(),
        )
    }

    /// Top-right `View logs` button, shown in multiplayer when
    /// `track_mp_logs` is truthy.
    fn view_logs_button_clip(
        &self,
        game: &Game,
        images: &BTreeMap<HudText, DrawImage>,
    ) -> Option<Clip> {
        if !game.state.mp_mode
            || game.state.track_mp_logs == 0.0
            || game.state.track_mp_logs.is_nan()
        {
            return None;
        }
        let (right_edge, _, multi_width, height) = ACTION_BUTTON_WIDTHS;
        let key = HudText {
            text: String::from("View logs"),
            kind: HudTextKind::ButtonSpaced,
            color: BUTTON_TEXT_COLOR,
        };
        Some(top_button_clip(
            (
                right_edge - multi_width - 1.0 - multi_width,
                0.0,
                multi_width,
                height,
            ),
            ((multi_width / 2.0).round(), BUTTON_TEXT_VERTICAL),
            self.alpha,
            images.get(&key).copied(),
        ))
    }

    /// Top-right `Play Coolbuddy Games` / `Spectate` / `Join Game` button.
    fn action_button_clip(&self, game: &Game, images: &BTreeMap<HudText, DrawImage>) -> Clip {
        let (right_edge, single_width, multi_width, height) = ACTION_BUTTON_WIDTHS;
        let width = if game.state.mp_mode {
            multi_width
        } else {
            single_width
        };
        let (caption, kind) = action_button_text(game);
        let key = HudText {
            text: String::from(caption),
            kind,
            color: BUTTON_TEXT_COLOR,
        };
        top_button_clip(
            (right_edge - width, 0.0, width, height),
            ((width / 2.0).round(), BUTTON_TEXT_VERTICAL),
            self.alpha,
            images.get(&key).copied(),
        )
    }

    /// Chat lines and kill feed container (`chat_clip` at `(12, 338)`).
    fn chat_clip(&self, game: &Game, parts: &HudParts<'_>) -> Clip {
        let mut children = Vec::with_capacity(CHAT_LINES);
        for (index, line) in game.state.chat.lines.iter().enumerate() {
            let text = self
                .chat_texts
                .get(index)
                .map_or(DEFAULT_CHAT_LINE, String::as_str);
            let key = HudRichText {
                html: String::from(text),
                kind: HudRichKind::ChatLine,
                color: WHITE,
            };
            let rich = parts.rich_texts.get(&key);
            let mut text_children = Vec::new();
            if let Some(found) = rich
                && let Some(sticker_part) = parts.sheets.loaded(STICKERS_PART)
            {
                for sticker in &found.stickers {
                    let frame = f64::from(u32::try_from(sticker.frame).unwrap_or(1));
                    if let Some(graphics) = sticker_part.frame_graphics(frame, 1.0) {
                        let (_, top, _, bottom) = crate::desktop::game::display::bounds(&graphics);
                        text_children.push(Clip {
                            horizontal: sticker.horizontal,
                            vertical: sticker.vertical_center - (bottom - top) / 2.0,
                            scale_x: STICKER_IN_FIELD_SCALE,
                            scale_y: STICKER_IN_FIELD_SCALE,
                            graphics: Some(graphics),
                            ..Clip::default()
                        });
                    }
                }
            }
            let text_clip = Clip {
                horizontal: CHAT_TEXT_PLACE.0,
                vertical: CHAT_TEXT_PLACE.1,
                scale_x: TEXT_SCALE,
                scale_y: TEXT_SCALE,
                graphics: Some(
                    rich.and_then(|found| found.image)
                        .map(Operation::Image)
                        .into_iter()
                        .collect(),
                ),
                children: text_children,
                ..Clip::default()
            };
            let mask_clip = Clip {
                mask_rect: Some(CHAT_MASK_RECT),
                children: vec![text_clip],
                ..Clip::default()
            };
            let gradient_clip = Clip {
                graphics: Some(vec![Operation::Gradient(ShapeGradient {
                    rectangle: CHAT_GRADIENT_RECT,
                    start: CHAT_GRADIENT_LINE.0,
                    end: CHAT_GRADIENT_LINE.1,
                    colors: CHAT_GRADIENT_COLORS,
                })]),
                ..Clip::default()
            };
            children.push(Clip {
                vertical: line.position_vertical,
                alpha: line.alpha,
                visible: line.visible,
                children: vec![gradient_clip, mask_clip],
                ..Clip::default()
            });
        }
        Clip {
            horizontal: CHAT_ORIGIN.0,
            vertical: CHAT_ORIGIN.1,
            children,
            ..Clip::default()
        }
    }

    /// Connection Problem box (`lag_panel`).
    fn lag_clip(&self, images: &BTreeMap<HudText, DrawImage>) -> Clip {
        let [caption_color, value_color] = LAG_TEXT_COLORS;
        let caption_key = HudText {
            text: String::from("Connection Problem:"),
            kind: HudTextKind::LagLabel,
            color: caption_color,
        };
        let value_key = HudText {
            text: self.lag_text.clone(),
            kind: HudTextKind::LagLabel,
            color: value_color,
        };
        let label = |(horizontal, vertical): (f64, f64), key: &HudText| Clip {
            horizontal,
            vertical,
            scale_x: TEXT_SCALE,
            scale_y: TEXT_SCALE,
            graphics: Some(
                images
                    .get(key)
                    .map(|image| Operation::Image(*image))
                    .into_iter()
                    .collect(),
            ),
            ..Clip::default()
        };
        Clip {
            graphics: Some(vec![Operation::Shape(ShapeRectangle {
                rectangle: LAG_BOX,
                fill: LAG_BOX_COLOR,
                stroke: None,
            })]),
            children: vec![
                label(LAG_TEXT_PLACES.0, &caption_key),
                label(LAG_TEXT_PLACES.1, &value_key),
            ],
            ..Clip::default()
        }
    }

    /// Cursor tooltip (`myCursor.txt`) when active.
    fn cursor_tooltip_clip(
        &self,
        game: &Game,
        rich_texts: &BTreeMap<HudRichText, HudRichImage>,
    ) -> Option<Clip> {
        let text = self.active_tooltip(game)?;
        let key = HudRichText {
            html: String::from(text),
            kind: HudRichKind::CursorTooltip,
            color: WHITE,
        };
        let image = rich_texts.get(&key)?.image?;
        let (cursor_x, cursor_y) = game.state.cursor_position;
        Some(Clip {
            horizontal: cursor_x + CURSOR_TOOLTIP_OFFSET.0,
            vertical: cursor_y + CURSOR_TOOLTIP_OFFSET.1,
            scale_x: TEXT_SCALE,
            scale_y: TEXT_SCALE,
            graphics: Some(vec![Operation::Image(image)]),
            ..Clip::default()
        })
    }

    /// A bar's clip at `(x, y)`: its box and its frame, then `children`.
    fn bar_clip(
        &self,
        (horizontal, vertical): (f64, f64),
        visible: bool,
        children: Vec<Clip>,
    ) -> Clip {
        let (left, top, height) = BAR_PLACE;
        Clip {
            horizontal,
            vertical,
            alpha: self.alpha,
            visible,
            graphics: Some(vec![
                Operation::Shape(ShapeRectangle {
                    rectangle: BOX,
                    fill: BOX_COLOR,
                    stroke: None,
                }),
                Operation::Shape(ShapeRectangle {
                    rectangle: (left, top, BAR_WIDTH, height),
                    fill: BLACK,
                    stroke: Some((OUTLINE, BLACK)),
                }),
            ]),
            children,
            ..Clip::default()
        }
    }
}

/// The clip of a text field at its place, scaled to a third, drawing its
/// precached image.
fn field_clip(text: &HudText, images: &BTreeMap<HudText, DrawImage>) -> Clip {
    let (horizontal, vertical) = match text.kind {
        HudTextKind::Caption | HudTextKind::LagLabel => CAPTION_PLACE,
        HudTextKind::Value
        | HudTextKind::ButtonTight
        | HudTextKind::ButtonSpaced
        | HudTextKind::WeaponSlot => VALUE_PLACE,
    };
    Clip {
        horizontal,
        vertical,
        scale_x: TEXT_SCALE,
        scale_y: TEXT_SCALE,
        graphics: Some(
            images
                .get(text)
                .map(|image| Operation::Image(*image))
                .into_iter()
                .collect(),
        ),
        ..Clip::default()
    }
}

/// Text color of a weapon slot at `frame` (2 highlighted, else normal).
fn slot_text_color(frame: f64) -> [u8; 4] {
    if frame == HIGHLIGHT_FRAME {
        WEAPON_SLOT_COLORS[1]
    } else {
        WEAPON_SLOT_COLORS[0]
    }
}

/// Caption and kind of the top-right action button.
fn action_button_text(game: &Game) -> (&'static str, HudTextKind) {
    match (game.state.mp_mode, game.state.mp_spectator) {
        (false, _) => ("Play Coolbuddy Games", HudTextKind::ButtonTight),
        (true, true) => ("Join Game", HudTextKind::ButtonSpaced),
        (true, false) => ("Spectate", HudTextKind::ButtonSpaced),
    }
}

/// Chat input prompt text and color for `box_mode_frame`.
fn chat_prompt(frame: f64) -> (&'static str, [u8; 4]) {
    if frame == TEAM_LABEL_FRAME {
        ("Team:", TEAM_PROMPT_COLOR)
    } else {
        ("Say:", WHITE)
    }
}

/// A top-right translucent HUD button clip with its centered caption.
fn top_button_clip(
    (horizontal, vertical, width, height): (f64, f64, f64, f64),
    (text_x, text_y): (f64, f64),
    alpha: f64,
    image: Option<DrawImage>,
) -> Clip {
    let label = Clip {
        horizontal: text_x,
        vertical: text_y,
        scale_x: TEXT_SCALE,
        scale_y: TEXT_SCALE,
        graphics: Some(image.map(Operation::Image).into_iter().collect()),
        ..Clip::default()
    };
    Clip {
        horizontal,
        vertical,
        alpha,
        graphics: Some(vec![Operation::Shape(ShapeRectangle {
            rectangle: (0.0, 0.0, width, height),
            fill: BOX_COLOR,
            stroke: None,
        })]),
        children: vec![label],
        ..Clip::default()
    }
}

/// Hint/message bar (`hint_bar`) at `(12, 339)`.
fn hint_clip(game: &Game, rich_texts: &BTreeMap<HudRichText, HudRichImage>) -> Clip {
    let hint = &game.state.hint;
    let text = hint.text.as_deref().unwrap_or(DEFAULT_HINT_TEXT);
    let key = HudRichText {
        html: String::from(text),
        kind: HudRichKind::MonoCentered,
        color: WHITE,
    };
    let (origin_x, origin_y) = HINT_BAR_ORIGIN;
    let rect = HINT_BAR_RECT;
    let (text_x, text_y) = HINT_BAR_TEXT_PLACE;
    let label = Clip {
        horizontal: text_x,
        vertical: text_y,
        scale_x: TEXT_SCALE,
        scale_y: TEXT_SCALE,
        alpha: hint.text_alpha,
        graphics: Some(
            rich_texts
                .get(&key)
                .and_then(|found| found.image)
                .map(Operation::Image)
                .into_iter()
                .collect(),
        ),
        ..Clip::default()
    };
    Clip {
        horizontal: origin_x,
        vertical: origin_y,
        alpha: hint.alpha.to_number(),
        visible: hint.visible,
        graphics: Some(vec![Operation::Shape(ShapeRectangle {
            rectangle: rect,
            fill: BOX_COLOR,
            stroke: None,
        })]),
        children: vec![label],
        ..Clip::default()
    }
}

/// Chat input box (`chat_input_box`) at `(12, 368)`.
fn chat_input_clip(game: &Game, rich_texts: &BTreeMap<HudRichText, HudRichImage>) -> Clip {
    let ((origin_x, origin_y), rect) = CHAT_INPUT_BOX;
    let (baseline, typed_x, say_x, team_x, prompt_alpha) = CHAT_INPUT_LAYOUT;
    let frame = game.state.chat_input.box_mode_frame;
    let (prompt_text, prompt_color) = chat_prompt(frame);
    let prompt_x = if frame == TEAM_LABEL_FRAME {
        team_x
    } else {
        say_x
    };
    let prompt_key = HudRichText {
        html: String::from(prompt_text),
        kind: HudRichKind::ChatPrompt,
        color: prompt_color,
    };
    let typed_key = HudRichText {
        html: game
            .state
            .main_timeline
            .level_start
            .gamechat_input_text
            .clone(),
        kind: HudRichKind::ChatLine,
        color: WHITE,
    };
    let text_clip = |(horizontal, vertical): (f64, f64), alpha: f64, key: &HudRichText| Clip {
        horizontal,
        vertical,
        scale_x: TEXT_SCALE,
        scale_y: TEXT_SCALE,
        alpha,
        graphics: Some(
            rich_texts
                .get(key)
                .and_then(|found| found.image)
                .map(Operation::Image)
                .into_iter()
                .collect(),
        ),
        ..Clip::default()
    };
    Clip {
        horizontal: origin_x,
        vertical: origin_y,
        graphics: Some(vec![Operation::Shape(ShapeRectangle {
            rectangle: rect,
            fill: BOX_COLOR,
            stroke: None,
        })]),
        children: vec![
            text_clip((typed_x, baseline), 1.0, &typed_key),
            text_clip((prompt_x, baseline), prompt_alpha, &prompt_key),
        ],
        ..Clip::default()
    }
}

/// Pause overlay (`Game Paused`).
fn pause_clip(rich_texts: &BTreeMap<HudRichText, HudRichImage>) -> Clip {
    let key = HudRichText {
        html: String::from("Game Paused"),
        kind: HudRichKind::MonoCentered,
        color: WHITE,
    };
    let inner = Clip {
        graphics: Some(vec![Operation::Shape(ShapeRectangle {
            rectangle: PAUSE_INNER_BOX,
            fill: PAUSE_COLOR,
            stroke: None,
        })]),
        ..Clip::default()
    };
    let label = Clip {
        horizontal: PAUSE_TEXT_PLACE.0,
        vertical: PAUSE_TEXT_PLACE.1,
        scale_x: TEXT_SCALE,
        scale_y: TEXT_SCALE,
        graphics: Some(
            rich_texts
                .get(&key)
                .and_then(|found| found.image)
                .map(Operation::Image)
                .into_iter()
                .collect(),
        ),
        ..Clip::default()
    };
    Clip {
        graphics: Some(vec![Operation::Shape(ShapeRectangle {
            rectangle: DARKNESS,
            fill: PAUSE_COLOR,
            stroke: None,
        })]),
        children: vec![inner, label],
        ..Clip::default()
    }
}

/// Screen damage edges `pb4` down to `pb0`.
#[expect(
    clippy::float_cmp,
    reason = "The page compares exact blood mode values"
)]
fn screen_edge_clips(game: &Game, sheets: &SpriteSheets) -> Vec<Clip> {
    let edges = &game.state.screen_edges.edges;
    let mode = game.state.hurt_feedback.psychoblood_mode;
    let (strong_mode, alt_mode) = SCREEN_EDGE_SECOND_MODES;
    let (normal_frame, alt_frame) = SCREEN_EDGE_FRAMES;
    let frame = if mode == strong_mode || mode == alt_mode {
        alt_frame
    } else {
        normal_frame
    };
    let mut clips = Vec::with_capacity(edges.len());
    if let Some(overlay) = edges.get(4) {
        clips.push(Clip {
            alpha: overlay.alpha,
            visible: overlay.visible,
            graphics: Some(vec![Operation::Shape(ShapeRectangle {
                rectangle: DARKNESS,
                fill: RED_FLASH,
                stroke: None,
            })]),
            ..Clip::default()
        });
    }
    for (index, (horizontal, vertical, rotation, part_name)) in
        SCREEN_EDGE_LAYOUTS.iter().enumerate().rev()
    {
        let Some(edge) = edges.get(index) else {
            continue;
        };
        let graphics = sheets
            .loaded(part_name)
            .and_then(|part| part.frame_graphics(frame, 1.0));
        clips.push(Clip {
            horizontal: *horizontal,
            vertical: *vertical,
            rotation: *rotation,
            alpha: edge.alpha,
            visible: edge.visible,
            graphics,
            ..Clip::default()
        });
    }
    clips
}

/// Crosshair sprite clip (`myCursor._sprite`).
fn cursor_sprite_clip(game: &Game, sheets: &SpriteSheets) -> Clip {
    let (horizontal, vertical) = game.state.cursor_position;
    let sprite = game.state.crosshair.sprite;
    let graphics = sheets
        .loaded("myCursor")
        .and_then(|part| part.frame_graphics(sprite.current_frame, 1.0));
    Clip {
        horizontal,
        vertical,
        scale_x: sprite.scale_x,
        scale_y: sprite.scale_y,
        alpha: sprite.alpha,
        graphics,
        ..Clip::default()
    }
}

/// The clip of a bar of `share` in `colors` (fill, stroke): its rectangle
/// where `200 · share` is above 0, `min(800, 200 · share)` wide.
fn bar_clip(colors: [[u8; 4]; 2], share: f64) -> Clip {
    let width = BAR_WIDTH * share;
    let [fill, stroke] = colors;
    let (left, top, height) = BAR_PLACE;
    let graphics = if width > 0.0 {
        vec![Operation::Shape(ShapeRectangle {
            rectangle: (left, top, BAR_LIMIT.min(width), height),
            fill,
            stroke: Some((OUTLINE, stroke)),
        })]
    } else {
        Vec::new()
    };
    Clip {
        graphics: Some(graphics),
        ..Clip::default()
    }
}
