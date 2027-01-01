//! The vehicle clips (`AssembleVehicleMovieClip`) in the `game` layer:
//! jeep (`veh_jeep`, kind 0), walker (`veh_walker`, kind 1), life capsule
//! (`veh_capsule`, kind 2), crate (`veh_crate`, kind 3), drone
//! (`veh_drone`, kind 4), rope (`veh_rope`, kind 5), hand holder
//! (`veh_hh`, kind 6) and corvette (`veh_corvette`, kind 7).
//!
//! Every vehicle clip gets a vehicle health bar and name label `gui`
//! (`HUD.CreateGUI(this, true)`) as its first child, followed by the
//! kind's assembled parts. A hand holder's `origin` child draws an
//! additive blue square whose scale and opacity pulse on every stage
//! `ENTER_FRAME` step. With an unlimited refresh rate
//! `SetMCInterpolationDataRecursively` samples the vehicle clip and its
//! moving children at the end of each tick the vehicle runs.
use crate::desktop::game::display::characters::{LabelKey, LabelText};
use crate::desktop::game::display::decors::effects::PartOf;
use crate::desktop::game::display::decors::{InterpolationSample, add_sample, interpolated};
use crate::desktop::game::display::paths::gui::{GuiKind, GuiState};
use crate::desktop::game::display::stage::RENDER_RESOLUTION;
use crate::desktop::game::display::{
    BarFill, Blending, Clip, DrawImage, Operation, ShapeRectangle,
};
use pb2_game::atom::Vehicle;
use pb2_game::level_variables::VariableValue;
use pb2_game::map_load::vehicle::{
    CAPSULE, CORVETTE, CRATE, DRONE, HAND_HOLDER, JEEP, ROPE, WALKER,
};
use pb2_game::page::Game;
use pb2_game::vehicle_kinds::NameColor;
use pb2_game::vehicle_kinds::walker::WalkerLegs;
use std::collections::BTreeMap;

/// The sprite sheet parts vehicle clips draw.
pub(crate) const VEHICLE_PARTS: [&str; 15] = [
    "drone",
    "cap side",
    "cap cap",
    "wood holder",
    "crate",
    "walkerbody",
    "walker leg",
    "walker leg lower",
    "carbody brk",
    "w1 brk",
    "carbody",
    "w1",
    "corvette",
    "rope chain",
    "rope",
];

/// The vehicle label's `y` in the `gui` clip: `-23.75 + 16`.
const LABEL_TOP: f64 = -7.75;

/// The vehicle label's scale, `1 / SpriteSheets.text_quality_scale`.
const LABEL_SCALE: f64 = 1.0 / 3.0;

/// The vehicle `gui` vertical offset set by the vehicle loop (`-150`).
const GUI_VERTICAL: f64 = -150.0;

/// Initial wheel positions of `veh_jeep`.
const INITIAL_WHEELS: [(f64, f64, f64); 2] = [(-51.1, 45.35, 0.0), (90.1, 45.35, 0.0)];

/// Frame of a wrecked jeep, drone or corvette.
const WRECK_FRAME: f64 = 3.0;

/// Frame of a broken crate.
const BROKEN_CRATE_FRAME: f64 = 2.0;

/// Maximum frames of a walker leg clip and `set_mc_frame` tolerance.
const WALKER_LEG_LIMITS: (f64, f64) = (100.0, 5.0);

/// Foot settling rate per tick (`25 * gspeed`).
const FOOT_SETTLE_RATE: f64 = 25.0;

/// Degrees in half a turn.
const HALF_TURN: f64 = 180.0;

/// Maximum frames of a crate wooden piece (`wood holder`).
const WOOD_HOLDER_FRAMES: f64 = 3.0;

/// Hand holder `origin` box geometry: `drawRect(-10, -10, 20, 20)`.
const ORIGIN_RECT: (f64, f64, f64, f64) = (-10.0, -10.0, 20.0, 20.0);

/// Hand holder `origin` fill `#0066FF19` and stroke `(1, #0080FF7f)`.
const ORIGIN_FILL: [u8; 4] = [0x00, 0x66, 0xFF, 0x19];
const ORIGIN_STROKE: (f64, [u8; 4]) = (1.0, [0x00, 0x80, 0xFF, 0x7F]);

/// Hand holder `origin` animation constants: period 20, half 10, scale
/// base 1.885 and drop 0.885.
const ORIGIN_ANIMATION: (f64, f64, f64, f64) = (20.0, 10.0, 1.885, 0.885);

/// Name label colors: player (`#AAFFAA`), friendly (`#FFFF22`), enemy
/// (`#FF8888`) and no driver (`#FFFFFF`).
const COLOR_PLAYER: [u8; 4] = [0xAA, 0xFF, 0xAA, 0xFF];
const COLOR_FRIENDLY: [u8; 4] = [0xFF, 0xFF, 0x22, 0xFF];
const COLOR_ENEMY: [u8; 4] = [0xFF, 0x88, 0x88, 0xFF];
const COLOR_EMPTY: [u8; 4] = [0xFF, 0xFF, 0xFF, 0xFF];

/// Child interpolation sample keys.
const SAMPLE_GUI: usize = 0;
const SAMPLE_CARBODY: usize = 1;
const SAMPLE_WHEEL_BASE: usize = 2;
const SAMPLE_LEG_BASE: usize = 4;
const SAMPLE_FOOT_BASE: usize = 6;
const SAMPLE_CAP_BASE: usize = 8;
const SAMPLE_ROPE_BASE: usize = 12;
const SAMPLE_CRATE_BASE: usize = 21;

/// Loaded assets needed to draw vehicle `gui` clips.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct VehicleGuiAssets<'assets> {
    /// Precached vehicle health bar frame.
    pub(crate) outline: Option<DrawImage>,
    /// Precached vehicle name labels.
    pub(crate) labels: Option<&'assets BTreeMap<LabelKey, DrawImage>>,
}

/// RGBA color for a [`NameColor`].
const fn name_color_rgba(color: NameColor) -> [u8; 4] {
    match color {
        NameColor::Player => COLOR_PLAYER,
        NameColor::Friendly => COLOR_FRIENDLY,
        NameColor::Enemy => COLOR_ENEMY,
        NameColor::Empty => COLOR_EMPTY,
    }
}

/// Per-vehicle display state and recursive interpolation samples.
#[derive(Debug, Clone, PartialEq)]
struct VehicleState {
    /// `visible`, updated by `Event::VehicleVisible`.
    visible: bool,
    /// Shown frame (`Event::VehicleFrame`), `None` before changed.
    frame: Option<f64>,
    /// `rotation`, updated by `Event::VehicleRotation`.
    rotation: f64,
    /// Vehicle health bar `gui`.
    gui: GuiState,
    /// `gui.y`, 0 until `UpdateVehicleHealthBar` puts it at -150.
    gui_vertical: f64,
    /// `gui.txt1` text source.
    label_source: Option<VariableValue>,
    /// `gui.txt1.textColor`.
    label_color: [u8; 4],
    /// `carbody.scaleY`.
    carbody_scale_y: f64,
    /// `carbody.rotation`.
    carbody_rotation: f64,
    /// `carbody.y`.
    carbody_vertical: f64,
    /// `w1` and `w2` `(x, y, rotation)`.
    wheels: [(f64, f64, f64); 2],
    /// Walker `leg1`/`leg2`/`leg1b`/`leg2b` `scaleX`.
    walker_scale_x: f64,
    /// Walker `leg1` and `leg2` rotations.
    walker_leg_rotations: [f64; 2],
    /// Walker `leg1` and `leg2` frames.
    walker_leg_frames: [f64; 2],
    /// Walker `leg1b` and `leg2b` positions.
    walker_feet: [(f64, f64); 2],
    /// Walker `leg1b` and `leg2b` rotations.
    walker_foot_rotations: [f64; 2],
    /// Capsule `cap_b`, `cap_t`, `cap_l`, `cap_r`: `[x, y, rotation]`.
    caps: [[f64; 3]; 4],
    /// Rope `ch0`..`ch8`: `[x, y, rotation, scaleY]`.
    rope_segments: [[f64; 4]; 9],
    /// Hand holder `origin.visible`.
    origin_visible: bool,
    /// Hand holder `origin` animation counter `t`.
    origin_timer: f64,
    /// Hand holder `origin.scaleX` / `scaleY`.
    origin_scale: f64,
    /// Hand holder `origin.alpha`.
    origin_alpha: f64,
    /// Root clip interpolation samples, newest first.
    root_samples: Vec<InterpolationSample>,
    /// Child clip interpolation samples by key.
    child_samples: BTreeMap<usize, Vec<InterpolationSample>>,
}

impl Default for VehicleState {
    fn default() -> Self {
        Self {
            visible: true,
            frame: None,
            rotation: 0.0,
            gui: GuiState::of_kind(GuiKind::Vehicle),
            gui_vertical: 0.0,
            label_source: None,
            label_color: COLOR_EMPTY,
            carbody_scale_y: 1.0,
            carbody_rotation: 0.0,
            carbody_vertical: 0.0,
            wheels: INITIAL_WHEELS,
            walker_scale_x: 1.0,
            walker_leg_rotations: [0.0; 2],
            walker_leg_frames: [1.0; 2],
            walker_feet: [(0.0, 0.0); 2],
            walker_foot_rotations: [0.0; 2],
            caps: [[0.0; 3]; 4],
            rope_segments: [[0.0, 0.0, 0.0, 1.0]; 9],
            origin_visible: true,
            origin_timer: 0.0,
            origin_scale: 1.0,
            origin_alpha: 1.0,
            root_samples: Vec::new(),
            child_samples: BTreeMap::new(),
        }
    }
}

/// All vehicle clips' display state and pending interpolation reads.
#[derive(Debug, Default)]
pub(crate) struct VehicleLooks {
    /// State by vehicle index.
    vehicles: BTreeMap<usize, VehicleState>,
    /// Pending `SampleVehicleClips` calls: `(vehicle_index, time)`.
    pending: Vec<(usize, f64)>,
}

impl VehicleLooks {
    /// Register a new vehicle clip at `slot`.
    pub(crate) fn insert(&mut self, slot: usize) {
        self.vehicles.insert(slot, VehicleState::default());
    }

    /// Hide a hand holder's `origin` child (`MapEvent::VehicleOriginHidden`).
    pub(crate) fn hide_origin(&mut self, slot: usize) {
        self.vehicles.entry(slot).or_default().origin_visible = false;
    }

    /// Hide a vehicle's `gui` child (`MapEvent::VehicleGuiHidden`).
    pub(crate) fn hide_gui(&mut self, slot: usize) {
        self.vehicles.entry(slot).or_default().gui.visible = false;
    }

    /// Set a vehicle's label text (`MapEvent::VehicleLabel` or
    /// `TriggerEvent::VehicleLabel`).
    pub(crate) fn set_label(&mut self, slot: usize, value: VariableValue) {
        self.vehicles.entry(slot).or_default().label_source = Some(value);
    }

    /// Set a vehicle's label color (`Event::VehicleNameColor`).
    pub(crate) fn set_label_color(&mut self, slot: usize, color: NameColor) {
        self.vehicles.entry(slot).or_default().label_color = name_color_rgba(color);
    }

    /// Set a vehicle's frame (`Event::VehicleFrame`).
    pub(crate) fn set_frame(&mut self, slot: usize, frame: f64) {
        self.vehicles.entry(slot).or_default().frame = Some(frame);
    }

    /// Set a vehicle's root rotation (`Event::VehicleRotation`).
    pub(crate) fn set_rotation(&mut self, slot: usize, rotation: f64) {
        self.vehicles.entry(slot).or_default().rotation = rotation;
    }

    /// Set `carbody.scaleY` (`MapEvent::VehicleBodyScaled`,
    /// `Event::VehicleBodyScale`).
    pub(crate) fn set_body_scale(&mut self, slot: usize, scale: f64) {
        self.vehicles.entry(slot).or_default().carbody_scale_y = scale;
    }

    /// Set `carbody.rotation` (`Event::VehicleBodyTurn`).
    pub(crate) fn set_body_turn(&mut self, slot: usize, rotation: f64) {
        self.vehicles.entry(slot).or_default().carbody_rotation = rotation;
    }

    /// Set `carbody.y` (`Event::VehicleBodyLift`).
    pub(crate) fn set_body_lift(&mut self, slot: usize, vertical: f64) {
        self.vehicles.entry(slot).or_default().carbody_vertical = vertical;
    }

    /// Place a car's wheels `w1` and `w2` (`Event::PlaceCarWheels`).
    pub(crate) fn place_wheels(&mut self, slot: usize, values: [f64; 6]) {
        self.vehicles.entry(slot).or_default().wheels = [
            (values[0], values[1], values[2]),
            (values[3], values[4], values[5]),
        ];
    }

    /// Set a walker's legs `scaleX` (`MapEvent::WalkerLegsPlaced`,
    /// `Event::WalkerLegsSide`).
    pub(crate) fn set_walker_side(&mut self, slot: usize, side: f64) {
        self.vehicles.entry(slot).or_default().walker_scale_x = side;
    }

    /// Update a walker's legs and feet (`Event::PlaceWalkerLegs`).
    pub(crate) fn place_walker_legs(&mut self, slot: usize, legs: WalkerLegs) {
        let state = self.vehicles.entry(slot).or_default();
        let (max_frame, tolerance) = WALKER_LEG_LIMITS;
        for index in 0..2 {
            let (
                Some(leg_rotation),
                Some(leg_frame),
                Some(foot_place),
                Some(foot_rotation),
                Some(&target_rotation),
                Some(&target_frame),
                Some(&target_foot),
                Some(&settles),
            ) = (
                state.walker_leg_rotations.get_mut(index),
                state.walker_leg_frames.get_mut(index),
                state.walker_feet.get_mut(index),
                state.walker_foot_rotations.get_mut(index),
                legs.rotations.get(index),
                legs.frames.get(index),
                legs.feet.get(index),
                legs.settles.get(index),
            )
            else {
                continue;
            };
            *leg_rotation = target_rotation;
            if (*leg_frame - target_frame).abs() >= tolerance {
                *leg_frame = target_frame.clamp(1.0, max_frame);
            }
            *foot_place = target_foot;
            if settles {
                let radians = *foot_rotation / HALF_TURN * core::f64::consts::PI;
                *foot_rotation -= radians.sin() * FOOT_SETTLE_RATE * legs.gspeed;
            } else {
                *foot_rotation = target_rotation;
            }
        }
    }

    /// Place a capsule's four cap clips (`Event::PlaceCapsuleCaps`).
    pub(crate) fn place_caps(&mut self, slot: usize, caps: [[f64; 3]; 4]) {
        self.vehicles.entry(slot).or_default().caps = caps;
    }

    /// Place one segment clip of a rope (`Event::PlaceRopeSegment`).
    pub(crate) fn place_rope_segment(&mut self, slot: usize, segment: usize, values: [f64; 4]) {
        if let Some(target) = self
            .vehicles
            .entry(slot)
            .or_default()
            .rope_segments
            .get_mut(segment)
        {
            *target = values;
        }
    }

    /// Update a vehicle's health bar (`Event::UpdateVehicleHealthBar`).
    pub(crate) fn update_health_bar(
        &mut self,
        slot: usize,
        health: (f64, f64),
        gspeed: f64,
        fps_now: f64,
    ) {
        let state = self.vehicles.entry(slot).or_default();
        if state.gui.visible {
            state.gui_vertical = GUI_VERTICAL;
            state
                .gui
                .update_vehicle(health, gspeed, (RENDER_RESOLUTION, fps_now));
        }
    }

    /// Set a vehicle's visibility (`Event::VehicleVisible`).
    pub(crate) fn set_visible(&mut self, slot: usize, visible: bool) {
        self.vehicles.entry(slot).or_default().visible = visible;
    }

    /// Run each hand holder's `origin` `ENTER_FRAME` animation.
    pub(crate) fn animate(&mut self, game: &Game) {
        let gspeed2 = game.state.gspeed2;
        let (period, half, base_scale, drop_scale) = ORIGIN_ANIMATION;
        for (slot, state) in &mut self.vehicles {
            let is_hand_holder = game
                .world
                .vehicles
                .get(*slot)
                .is_some_and(|vehicle| vehicle.typ == HAND_HOLDER);
            if !is_hand_holder {
                continue;
            }
            state.origin_timer = (state.origin_timer + gspeed2) % period;
            let raw = base_scale - (state.origin_timer / half).min(1.0) * drop_scale;
            let shifted = raw - 1.0;
            state.origin_scale = shifted * shifted + 1.0;
            let fade = (state.origin_timer - half).abs() / half;
            state.origin_alpha = 1.0 - fade * fade;
        }
    }

    /// Queue a recursive interpolation sample (`Event::SampleVehicleClips`).
    pub(crate) fn sample(&mut self, slot: usize, time: f64) {
        self.pending.push((slot, time));
    }

    /// Clear all vehicle interpolation samples (`Event::ClearInterpolatedClips`).
    pub(crate) fn clear_samples(&mut self) {
        for state in self.vehicles.values_mut() {
            state.root_samples.clear();
            state.child_samples.clear();
        }
        self.pending.clear();
    }

    /// Read all pending vehicle interpolation samples from `game`.
    pub(crate) fn read_samples(&mut self, game: &Game) {
        let pending = std::mem::take(&mut self.pending);
        if !game.state.unlimited_screen_refresh_rate {
            return;
        }
        for (slot, time) in pending {
            let Some(vehicle) = game.world.vehicles.get(slot) else {
                continue;
            };
            let entry = self.vehicles.entry(slot).or_default();
            add_sample(
                &mut entry.root_samples,
                time,
                (
                    (vehicle.position_horizontal, vehicle.position_vertical),
                    entry.rotation,
                ),
            );
            add_sample(
                entry.child_samples.entry(SAMPLE_GUI).or_default(),
                time,
                ((0.0, entry.gui_vertical), 0.0),
            );
            sample_vehicle_children(entry, vehicle, time);
        }
    }

    /// All vehicle name labels to precache for `game`.
    pub(crate) fn labels(&self, game: &Game) -> Vec<LabelKey> {
        self.vehicles
            .values()
            .filter_map(|state| vehicle_label_key(game, state))
            .collect()
    }

    /// Build the display [`Clip`] for vehicle `slot` at `moment`.
    pub(crate) fn clip(
        &self,
        game: &Game,
        slot: usize,
        (part_of, gui_assets): (&PartOf<'_>, VehicleGuiAssets<'_>),
        (moment, is_interpolated): (f64, bool),
    ) -> Option<Clip> {
        let vehicle = game.world.vehicles.get(slot)?;
        let default_state = VehicleState::default();
        let state = self.vehicles.get(&slot).unwrap_or(&default_state);
        let root_samples = if is_interpolated {
            state.root_samples.as_slice()
        } else {
            &[]
        };
        let ((horizontal, vertical), turned) = interpolated(
            root_samples,
            moment,
            (
                (vehicle.position_horizontal, vehicle.position_vertical),
                &VariableValue::Number(state.rotation),
            ),
        );
        let frame = state.frame.unwrap_or(vehicle.current_frame);
        let mut children = Vec::new();
        children.push(gui_clip(game, state, gui_assets, (moment, is_interpolated)));
        let mut graphics = None;
        let kind = vehicle.typ;
        if kind == JEEP {
            let (body_part, wheel_part) = if frame == WRECK_FRAME {
                ("carbody brk", "w1 brk")
            } else {
                ("carbody", "w1")
            };
            children.push(carbody_clip(
                state,
                (part_of, body_part, 1.0),
                (moment, is_interpolated),
            ));
            let wheel_graphics = part_of(wheel_part).and_then(|part| part.frame_graphics(1.0, 1.0));
            for (index, wheel) in state.wheels.iter().enumerate() {
                let (place, rot) = child_interpolated(
                    state,
                    SAMPLE_WHEEL_BASE + index,
                    ((wheel.0, wheel.1), wheel.2),
                    (moment, is_interpolated),
                );
                children.push(Clip {
                    horizontal: place.0,
                    vertical: place.1,
                    rotation: rot,
                    graphics: wheel_graphics.clone(),
                    ..Clip::default()
                });
            }
        } else if kind == WALKER {
            let leg_part = part_of("walker leg");
            let foot_graphics =
                part_of("walker leg lower").and_then(|part| part.frame_graphics(1.0, 1.0));
            let walker_leg = |index: usize| {
                let leg_rotation = state
                    .walker_leg_rotations
                    .get(index)
                    .copied()
                    .unwrap_or_default();
                let leg_frame = state.walker_leg_frames.get(index).copied().unwrap_or(1.0);
                let (place, rot) = child_interpolated(
                    state,
                    SAMPLE_LEG_BASE + index,
                    ((0.0, 0.0), leg_rotation),
                    (moment, is_interpolated),
                );
                Clip {
                    horizontal: place.0,
                    vertical: place.1,
                    rotation: rot,
                    scale_x: state.walker_scale_x,
                    graphics: leg_part.and_then(|part| part.frame_graphics(leg_frame, 1.0)),
                    ..Clip::default()
                }
            };
            let walker_foot = |index: usize| {
                let foot_place = state.walker_feet.get(index).copied().unwrap_or_default();
                let foot_rotation = state
                    .walker_foot_rotations
                    .get(index)
                    .copied()
                    .unwrap_or_default();
                let (place, rot) = child_interpolated(
                    state,
                    SAMPLE_FOOT_BASE + index,
                    (foot_place, foot_rotation),
                    (moment, is_interpolated),
                );
                Clip {
                    horizontal: place.0,
                    vertical: place.1,
                    rotation: rot,
                    scale_x: state.walker_scale_x,
                    graphics: foot_graphics.clone(),
                    ..Clip::default()
                }
            };
            children.push(walker_leg(1));
            children.push(walker_foot(1));
            children.push(carbody_clip(
                state,
                (part_of, "walkerbody", 1.0),
                (moment, is_interpolated),
            ));
            children.push(walker_leg(0));
            children.push(walker_foot(0));
        } else if kind == CAPSULE {
            let cap_cap = part_of("cap cap").and_then(|part| part.frame_graphics(1.0, 1.0));
            let cap_side = part_of("cap side").and_then(|part| part.frame_graphics(1.0, 1.0));
            let parts_by_cap = [&cap_cap, &cap_cap, &cap_side, &cap_side];
            for (index, (cap, part_graphics)) in state.caps.iter().zip(parts_by_cap).enumerate() {
                let (place, rot) = child_interpolated(
                    state,
                    SAMPLE_CAP_BASE + index,
                    ((cap[0], cap[1]), cap[2]),
                    (moment, is_interpolated),
                );
                children.push(Clip {
                    horizontal: place.0,
                    vertical: place.1,
                    rotation: rot,
                    graphics: part_graphics.clone(),
                    ..Clip::default()
                });
            }
        } else if kind == CRATE {
            if frame != BROKEN_CRATE_FRAME {
                graphics = part_of("crate").and_then(|part| part.frame_graphics(frame, 1.0));
            }
            let wood_part = part_of("wood holder");
            let piece_frames = game
                .level
                .vehicles
                .get(slot)
                .map_or(&[][..], |record| record.crate_piece_frames.as_slice());
            for (index, piece) in vehicle.debris.iter().enumerate() {
                let piece_frame = piece_frames
                    .get(index)
                    .copied()
                    .unwrap_or(1.0)
                    .clamp(1.0, WOOD_HOLDER_FRAMES);
                let (place, rot) = child_interpolated(
                    state,
                    SAMPLE_CRATE_BASE + index,
                    (
                        (piece.position_horizontal, piece.position_vertical),
                        piece.rotation,
                    ),
                    (moment, is_interpolated),
                );
                children.push(Clip {
                    horizontal: place.0,
                    vertical: place.1,
                    rotation: rot,
                    alpha: piece.alpha,
                    visible: piece.visible,
                    graphics: wood_part.and_then(|part| part.frame_graphics(piece_frame, 1.0)),
                    ..Clip::default()
                });
            }
        } else if kind == DRONE {
            children.push(carbody_clip(
                state,
                (part_of, "drone", frame.clamp(1.0, WRECK_FRAME)),
                (moment, is_interpolated),
            ));
        } else if kind == CORVETTE {
            children.push(carbody_clip(
                state,
                (part_of, "corvette", frame.clamp(1.0, WRECK_FRAME)),
                (moment, is_interpolated),
            ));
        } else if kind == ROPE {
            let chain_graphics =
                part_of("rope chain").and_then(|part| part.frame_graphics(1.0, 1.0));
            for (index, segment) in state.rope_segments.iter().enumerate() {
                let (place, rot) = child_interpolated(
                    state,
                    SAMPLE_ROPE_BASE + index,
                    ((segment[0], segment[1]), segment[2]),
                    (moment, is_interpolated),
                );
                children.push(Clip {
                    horizontal: place.0,
                    vertical: place.1,
                    rotation: rot,
                    scale_y: segment[3],
                    graphics: chain_graphics.clone(),
                    ..Clip::default()
                });
            }
            children.push(Clip {
                graphics: part_of("rope").and_then(|part| part.frame_graphics(1.0, 1.0)),
                ..Clip::default()
            });
        } else if kind == HAND_HOLDER {
            children.push(Clip {
                scale_x: state.origin_scale,
                scale_y: state.origin_scale,
                alpha: state.origin_alpha,
                visible: state.origin_visible,
                blending: Blending::Additive,
                graphics: Some(vec![Operation::Shape(ShapeRectangle {
                    rectangle: ORIGIN_RECT,
                    fill: ORIGIN_FILL,
                    stroke: Some(ORIGIN_STROKE),
                })]),
                ..Clip::default()
            });
        }
        Some(Clip {
            horizontal,
            vertical,
            rotation: turned.unwrap_or(state.rotation),
            alpha: vehicle.alpha,
            visible: state.visible,
            graphics,
            children,
            ..Clip::default()
        })
    }
}

/// Record interpolation samples of a vehicle's kind-specific child clips.
fn sample_vehicle_children(entry: &mut VehicleState, vehicle: &Vehicle, time: f64) {
    let kind = vehicle.typ;
    if kind == JEEP {
        add_sample(
            entry.child_samples.entry(SAMPLE_CARBODY).or_default(),
            time,
            ((0.0, entry.carbody_vertical), entry.carbody_rotation),
        );
        for (index, wheel) in entry.wheels.iter().enumerate() {
            add_sample(
                entry
                    .child_samples
                    .entry(SAMPLE_WHEEL_BASE + index)
                    .or_default(),
                time,
                ((wheel.0, wheel.1), wheel.2),
            );
        }
        return;
    }
    if kind == WALKER {
        add_sample(
            entry.child_samples.entry(SAMPLE_CARBODY).or_default(),
            time,
            ((0.0, entry.carbody_vertical), entry.carbody_rotation),
        );
        for (index, &leg_rotation) in entry.walker_leg_rotations.iter().enumerate() {
            add_sample(
                entry
                    .child_samples
                    .entry(SAMPLE_LEG_BASE + index)
                    .or_default(),
                time,
                ((0.0, 0.0), leg_rotation),
            );
        }
        for (index, (&foot_place, &foot_rotation)) in entry
            .walker_feet
            .iter()
            .zip(entry.walker_foot_rotations.iter())
            .enumerate()
        {
            add_sample(
                entry
                    .child_samples
                    .entry(SAMPLE_FOOT_BASE + index)
                    .or_default(),
                time,
                (foot_place, foot_rotation),
            );
        }
        return;
    }
    if kind == CAPSULE {
        for (index, cap) in entry.caps.iter().enumerate() {
            add_sample(
                entry
                    .child_samples
                    .entry(SAMPLE_CAP_BASE + index)
                    .or_default(),
                time,
                ((cap[0], cap[1]), cap[2]),
            );
        }
        return;
    }
    if kind == CRATE {
        for (index, piece) in vehicle.debris.iter().enumerate() {
            add_sample(
                entry
                    .child_samples
                    .entry(SAMPLE_CRATE_BASE + index)
                    .or_default(),
                time,
                (
                    (piece.position_horizontal, piece.position_vertical),
                    piece.rotation,
                ),
            );
        }
        return;
    }
    if kind == DRONE || kind == CORVETTE {
        add_sample(
            entry.child_samples.entry(SAMPLE_CARBODY).or_default(),
            time,
            ((0.0, entry.carbody_vertical), entry.carbody_rotation),
        );
        return;
    }
    if kind == ROPE {
        for (index, segment) in entry.rope_segments.iter().enumerate() {
            add_sample(
                entry
                    .child_samples
                    .entry(SAMPLE_ROPE_BASE + index)
                    .or_default(),
                time,
                ((segment[0], segment[1]), segment[2]),
            );
        }
    }
}

/// Interpolate a child clip's `(horizontal, vertical)` and `rotation`
/// from `state.child_samples`.
fn child_interpolated(
    state: &VehicleState,
    key: usize,
    (place, rotation): ((f64, f64), f64),
    (moment, is_interpolated): (f64, bool),
) -> ((f64, f64), f64) {
    let samples = if is_interpolated {
        state.child_samples.get(&key).map_or(&[][..], Vec::as_slice)
    } else {
        &[]
    };
    let (moved, turned) = interpolated(samples, moment, (place, &VariableValue::Number(rotation)));
    (moved, turned.unwrap_or(rotation))
}

/// Build the `carbody` child clip for jeep, walker, drone or corvette.
fn carbody_clip(
    state: &VehicleState,
    (part_of, part_name, frame): (&PartOf<'_>, &str, f64),
    timing: (f64, bool),
) -> Clip {
    let (place, rotation) = child_interpolated(
        state,
        SAMPLE_CARBODY,
        ((0.0, state.carbody_vertical), state.carbody_rotation),
        timing,
    );
    Clip {
        horizontal: place.0,
        vertical: place.1,
        rotation,
        scale_y: state.carbody_scale_y,
        graphics: part_of(part_name).and_then(|part| part.frame_graphics(frame, 1.0)),
        ..Clip::default()
    }
}

/// Build the vehicle `gui` child clip: outline, gradient fill bar and
/// label `txt1`.
fn gui_clip(
    game: &Game,
    state: &VehicleState,
    assets: VehicleGuiAssets<'_>,
    timing: (f64, bool),
) -> Clip {
    let (place, _) =
        child_interpolated(state, SAMPLE_GUI, ((0.0, state.gui_vertical), 0.0), timing);
    Clip {
        horizontal: place.0,
        vertical: place.1,
        visible: state.gui.visible,
        alpha: state.gui.alpha,
        graphics: assets
            .outline
            .map(|outline| vec![Operation::Image(outline)]),
        children: vec![
            Clip {
                graphics: Some(vec![Operation::Bar(BarFill {
                    kind: GuiKind::Vehicle,
                    share: state.gui.share,
                    colors: state.gui.colors,
                })]),
                ..Clip::default()
            },
            Clip {
                vertical: LABEL_TOP,
                scale_x: LABEL_SCALE,
                scale_y: LABEL_SCALE,
                graphics: vehicle_label_key(game, state).map(|key| {
                    assets
                        .labels
                        .and_then(|labels| labels.get(&key))
                        .map(|image| Operation::Image(*image))
                        .into_iter()
                        .collect()
                }),
                ..Clip::default()
            },
        ],
        ..Clip::default()
    }
}

/// Build the [`LabelKey`] for a vehicle's `gui.txt1`.
fn vehicle_label_key(game: &Game, state: &VehicleState) -> Option<LabelKey> {
    let value = state.label_source.as_ref()?;
    let is_truthy = match value {
        VariableValue::Undefined => false,
        VariableValue::Number(number) => *number != 0.0 && !number.is_nan(),
        VariableValue::Text(found) => !found.is_empty(),
        VariableValue::Array(_) | VariableValue::Object(_) | VariableValue::Inherited(_) => true,
    };
    let text = LabelText {
        text: value.to_text(&game.state.level_variables.arrays),
        is_truthy,
    };
    Some((text, state.label_color))
}

/// Whether `vehicle` is a vehicle kind whose parts should be loaded.
pub(crate) fn has_vehicles(vehicles: &[Vehicle]) -> bool {
    !vehicles.is_empty()
}
