//! The HUD's bars on the stage (`HUD.make_bar`, which the game scene's
//! HUD creation calls three times): the health box at `(0, 0)`, the
//! vehicle's bar at `(0, 20)` and the energy bar at `(297, 0)`, each a
//! clip whose graphics, which do not precache, fill its 296 by 20 box in
//! `#000000d9` and then draw the bar's frame, a black bar 200 units wide
//! at `(58, 8)`, 4 high, stroked one unit wide in black; a child clip
//! draws the bar of the share its `scaleX` accessor keeps (its fill and
//! stroke colors, `min(800, 200 · share)` wide where that is above 0),
//! and the health box has a trailing bar under it.
//!
//! The shares, the health box's frame (frame 2, a damage over time,
//! draws both of its bars in greens) and the energy bar's visibility come
//! from the bars `pb2_game` tracks ([`pb2_game::hud::Hud`]); the vehicle
//! bar's visibility and the HUD's opacity from the page's events
//! ([`HudLook::follow`]).
//!
//! Before them the stage holds the death screen `darkness`
//! ([`HudLook::darkness`]).
//!
//! Under the bars, each box holds two text fields of `EuropeExt` scaled
//! to a third, with three pixels of letter spacing: its caption at
//! `(7, 13)`, left aligned, 27 pixels, and its value at `(276.25, 13)`,
//! centered, 24 pixels, which the loop writes each tick, both in the bar's text color (green at the health box's frame 2), each
//! precached once by the stage ([`HudText`]).
//!
//! # Incomplete
//! A value field shows no text until the loop first writes it; here it
//! shows the state's number (0) before.
use crate::desktop::game::display::{
    Blending, Clip, DrawImage, Operation, RectangleFill, ShapeRectangle,
};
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

/// The two text fields of a box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum HudTextKind {
    /// The caption, `9 * 3` pixels, left aligned.
    Caption,
    /// The value, `8 * 3` pixels, centered.
    Value,
}

impl HudTextKind {
    /// The font's size in pixels.
    pub(crate) fn size(self) -> f64 {
        match self {
            Self::Caption => 27.0,
            Self::Value => 24.0,
        }
    }
}

/// The letter spacing of the fields, `1 * text_quality_scale`.
pub(crate) const TEXT_LETTER_SPACING: f64 = 3.0;

/// The health box's frame while a damage over time runs.
const DAMAGE_FRAME: f64 = 2.0;

/// What the page's events set of the HUD's bars.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct HudLook {
    /// The game scene made the bars.
    created: bool,
    /// `vehhp.visible`.
    vehicle_shown: bool,
    /// The opacity `set_hud_alpha` gave the bars.
    alpha: f64,
    /// The death screen's `scaleX` and `scaleY`, 1 as it is made.
    darkness_scale: f64,
}

impl Default for HudLook {
    fn default() -> Self {
        Self {
            created: false,
            vehicle_shown: true,
            alpha: 1.0,
            darkness_scale: 1.0,
        }
    }
}

impl HudLook {
    /// Follow the events of the page in order: the game scene makes the
    /// bars anew, shown and opaque.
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
                    ..Self::default()
                };
            }
            Event::Screen(ScreenEvent::DarknessFullSize) => self.darkness_scale = 1.0,
            Event::Screen(ScreenEvent::DarknessShrunk) => self.darkness_scale = 0.0,
            Event::Screen(ScreenEvent::HideVehicleBar) => self.vehicle_shown = false,
            Event::VehicleHealthShown(shown) => self.vehicle_shown = *shown,
            Event::Trigger(TriggerEvent::HudAlpha(alpha)) => self.alpha = *alpha,
            _ => {}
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

    /// The text fields of the boxes, each caption and value, which the
    /// stage precaches; none before the game scene makes them.
    pub(crate) fn texts(&self, game: &Game) -> Vec<HudText> {
        if !self.created {
            return Vec::new();
        }
        Self::box_texts(game).into_iter().flatten().collect()
    }

    /// The stage's clips of the bars, in the stage's order (each made at
    /// the same index, so the last made first): the energy bar, the
    /// vehicle's, the health box; each box's text fields drawn from the
    /// precached `images`. None before the game scene makes them.
    pub(crate) fn clips(&self, game: &Game, images: &BTreeMap<HudText, DrawImage>) -> Vec<Clip> {
        if !self.created {
            return Vec::new();
        }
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
        vec![energy, vehicle, health]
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
        HudTextKind::Caption => CAPTION_PLACE,
        HudTextKind::Value => VALUE_PLACE,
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
