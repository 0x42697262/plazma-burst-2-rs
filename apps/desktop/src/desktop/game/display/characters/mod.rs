//! The characters' clips as the page assembles them
//! (`AssembleCharacterMovieClip`): a `player` clip at the character's
//! place whose children are, bottom first, the health bar `gui`, `arm2`
//! (`upper`, `lower` with its glow `psi`), `leg2` (`upper`, `lower`,
//! `middle`), `toe`, `body`, `head`, `leg1` and `arm1`. Each part clip
//! shows a sprite sheet part (`UpperLeg`, `LowerLeg`, `FootLeg`,
//! `upperarm`, `lowrerarm copy` and its glow `lowrerarm copy 2`, drawn
//! additively, `Toe copy`, `body`, `head`) through the frame logic
//! `InstallFrameChangeLogic` gives it: it draws nothing until its first
//! frame change, then the frame `currentFrame` of its part, nothing where
//! that frame is not a whole number (the logic clears the graphics, then
//! throws).
//!
//! The game sends what the page writes on these clips as events: the
//! frames a spawn shows ([`Event::PartFrame`]), the skin's color filters
//! (`update_player_color_sp`), the places the redraw gives the limb,
//! toe, body and head clips ([`Event::RedrawCharacter`]) and the bones
//! bend into the limbs' parts ([`Event::LimbBones`]), the offset a climb
//! onto a ledge moves them by ([`Event::ShiftCharacterClips`]), and the scales
//! `redraw_psi` sets ([`Event::RedrawClipScales`]: each part's `scaleX`
//! the side times the scale, its `scaleY` the scale, as they were when it
//! ran). A broken limb's blood color is the one the character had when it
//! broke ([`LimbChange`]). The `player` clip
//! takes the character's place, visibility and opacity, and the glows
//! their visibility, from the game when it is drawn.
//!
//! The health bar `gui` ([`crate::desktop::game::display::paths::gui`])
//! follows the events that show, hide, fill and fade it
//! ([`Event::GuiVisible`], [`Event::ShowGui`], [`Event::GuiFrame`],
//! [`Event::UpdateHealthBar`]).
//!
//! The label `txt1` follows the spawn's nick ([`SpawnStep::Nick`]), the
//! name color ([`Event::UpdateTeamColor`]), the triggers' texts
//! ([`TriggerEvent::NickLabel`], [`TriggerEvent::CharacterLabel`]) and
//! visibility ([`TriggerEvent::NickLabelShown`]); its precached canvas
//! ([`crate::desktop::game::display::text::field`]) is drawn at a third
//! of its size, 7.25 units above the bar's origin.
//!
//! The second label `txt2`, the info text, is never given a text, in a
//! level or in a match: its two setters read the clip's `info`, which only
//! the request of a player's info sets, after the `return` that ends that
//! function at its start; every other place sets it `undefined` or hides
//! the label. Its field keeps the empty text, whose bounds are a point,
//! and draws nothing.
//!
//! A broken limb's display ([`Event::LimbDisplay`], `hurt_nopain`)
//! restores the filters of its parts, sends them to their torn frames,
//! hides the lower legs, shows the toe's blood clip (part `Toe copy 2`)
//! and colors them in the character's blood color; a mended one shows the
//! lower legs, hides the toe's blood and resets the colors. A spawn's
//! model frames hide the toe's blood where the body is not broken.
//!
//! # Incomplete
//! Custom skins and the skin animation are not drawn. The blood color of
//! a broken part is read from the character when the clip is drawn, not
//! when the part broke; the toe's blood clip shows its first frame. The skin's palette index and the scales `redraw_psi` sets are
//! read from the game when the clip is drawn, not when the page set them;
//! a palette index outside `clrs` (the filters `[undefined]`) is drawn
//! unfiltered. The spawn's nick is read from the game when the clip is
//! drawn, not when the spawn set it.
use crate::desktop::game::display::color::ColorTransform;
use crate::desktop::game::display::paths::gui::GuiState;
use crate::desktop::game::display::sheet::Part;
use crate::desktop::game::display::stage::RENDER_RESOLUTION;
use crate::desktop::game::display::{BarFill, Blending, Clip, DrawImage, Operation};
use pb2_game::character_redraw::{PartPlace, RedrawnParts};
use pb2_game::contact::{BloodColor, Event, Events, LimbChange, SkinPartColors, SpawnStep};
use pb2_game::limb_bone::{LimbBones, Placement};
use pb2_game::map_load::events::MapEvent;
use pb2_game::page::Game;
use pb2_game::part_clip::PartSlot;
use pb2_game::script_value::ScriptValue;
use pb2_game::trigger::events::TriggerEvent;
use pb2_game::trigger::filters::{ColorFilter, FilterMatrix};
use std::collections::BTreeMap;

/// The label's `y` in the `gui` clip: `-17.25 + 10`.
const LABEL_TOP: f64 = -7.25;

/// The label's scale, `1 / SpriteSheets.text_quality_scale`.
const LABEL_SCALE: f64 = 1.0 / 3.0;

/// The color a new text field draws in, `#ffffff`.
const WHITE: [u8; 4] = [0xFF, 0xFF, 0xFF, 0xFF];

/// The text of a label and its color, which its precached canvas is
/// drawn from.
pub(crate) type LabelKey = (LabelText, [u8; 4]);

/// The text a label holds: as `measureText` reads it, and whether it is
/// truthy.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct LabelText {
    /// The text.
    pub(crate) text: String,
    /// Whether the field's `_text` is truthy.
    pub(crate) is_truthy: bool,
}

/// What a label's `text` was last set to.
#[derive(Debug, Clone, PartialEq, Default)]
enum LabelSource {
    /// Nothing: the field draws nothing.
    #[default]
    Unset,
    /// The character's nick the spawn wrote (`txt1.text=mc.nick`),
    /// `None` until the handler that spawned it ended
    /// ([`CharacterLook::take_nicks`]).
    Nick(Option<String>),
    /// A trigger's value.
    Value(pb2_game::level_variables::VariableValue),
}

/// The label `gui.txt1`.
#[derive(Debug, Clone, PartialEq)]
struct Label {
    /// Its text.
    source: LabelSource,
    /// Its `textColor`.
    color: [u8; 4],
    /// Its `visible`.
    visible: bool,
}

impl Default for Label {
    fn default() -> Self {
        Self {
            source: LabelSource::Unset,
            color: WHITE,
            visible: true,
        }
    }
}

/// The sprite sheet parts a character's clips show, in the order of
/// [`CharacterParts`].
pub(crate) const CHARACTER_PARTS: [&str; 10] = [
    "UpperLeg",
    "LowerLeg",
    "FootLeg",
    "upperarm",
    "lowrerarm copy",
    "lowrerarm copy 2",
    "Toe copy",
    "body",
    "head",
    "Toe copy 2",
];

/// The place in [`CHARACTER_PARTS`] of the toe's blood clip's part.
const TOE_BLOOD_PART: usize = 9;

/// The frame the toe's blood clip shows, its first.
const TOE_BLOOD_FRAME: f64 = 1.0;

/// The frames a broken part goes to: the legs' middle parts, the arms'
/// lower parts, the body and the head.
const BROKEN_FRAMES: (f64, f64, f64, f64) = (30.0, 20.0, 5.0, 10.0);

/// `new ColorTransform(1,1,1,…)`: a mended part's color.
const PLAIN_COLOR: [f64; 3] = [1.0, 1.0, 1.0];

/// The loaded sprite sheet parts of [`CHARACTER_PARTS`], `None` for one
/// not loaded yet, and the health bar's frame.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct CharacterParts<'parts> {
    /// Each part, in the order of [`CHARACTER_PARTS`].
    pub(crate) parts: [Option<&'parts Part>; 10],
    /// The health bar's precached frame as the `gui` clip draws it,
    /// `None` where it could not be made.
    pub(crate) gui_outline: Option<DrawImage>,
    /// The labels' precached canvases as their clips draw them.
    pub(crate) labels: Option<&'parts BTreeMap<LabelKey, DrawImage>>,
}

/// The part clips whose frames a character's clip keeps: the thirteen
/// of [`PartSlot`] and the two glows.
const PART_CLIPS: usize = 15;

/// The place of each glow's frame among the part clips' frames.
const GLOWS: (usize, usize) = (13, 14);

/// The place of a part clip's frame and filter among a character's.
const fn clip_index(slot: PartSlot) -> usize {
    match slot {
        PartSlot::Leg1Upper => 0,
        PartSlot::Leg1Middle => 1,
        PartSlot::Leg1Lower => 2,
        PartSlot::Leg2Upper => 3,
        PartSlot::Leg2Middle => 4,
        PartSlot::Leg2Lower => 5,
        PartSlot::Arm1Upper => 6,
        PartSlot::Arm1Lower => 7,
        PartSlot::Arm2Upper => 8,
        PartSlot::Arm2Lower => 9,
        PartSlot::Toe => 10,
        PartSlot::Body => 11,
        PartSlot::Head => 12,
    }
}

/// The place in [`CHARACTER_PARTS`] of the part a part clip shows.
const fn part_index(slot: PartSlot) -> usize {
    match slot {
        PartSlot::Leg1Upper | PartSlot::Leg2Upper => 0,
        PartSlot::Leg1Middle | PartSlot::Leg2Middle => 1,
        PartSlot::Leg1Lower | PartSlot::Leg2Lower => 2,
        PartSlot::Arm1Upper | PartSlot::Arm2Upper => 3,
        PartSlot::Arm1Lower | PartSlot::Arm2Lower => 4,
        PartSlot::Toe => 6,
        PartSlot::Body => 7,
        PartSlot::Head => 8,
    }
}

/// The place in [`CHARACTER_PARTS`] of the glows' part.
const GLOW_PART: usize = 5;

/// Which skin colors a part clip takes from `update_player_color_sp`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SkinPlace {
    /// `skin_color_head`.
    Head,
    /// `skin_color_body`.
    Body,
    /// `skin_color_arms`.
    Arms,
    /// `skin_color_legs`.
    Legs,
}

/// The palette `clrs`: the nine color matrices skin colors index.
const PALETTE: [[f64; 20]; 9] = [
    [
        1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        1.0, 0.0,
    ],
    [
        0.3, 0.2, 0.2, 0.0, 0.0, 0.2, 0.3, 0.2, 0.0, 0.0, 0.2, 0.2, 0.3, 0.0, 0.0, 0.0, 0.0, 0.0,
        1.0, 0.0,
    ],
    [
        1.1, 0.3, 0.3, 0.0, 0.0, 0.3, 1.1, 0.3, 0.0, 0.0, 0.3, 0.3, 1.1, 0.0, 0.0, 0.0, 0.0, 0.0,
        1.0, 0.0,
    ],
    [
        0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        1.0, 0.0,
    ],
    [
        0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        1.0, 0.0,
    ],
    [
        0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        1.0, 0.0,
    ],
    [
        1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        1.0, 0.0,
    ],
    [
        0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        1.0, 0.0,
    ],
    [
        0.3, 0.3, 0.3, 0.0, 0.0, 0.3, 0.3, 0.3, 0.0, 0.0, 0.3, 0.3, 0.3, 0.0, 0.0, 0.0, 0.0, 0.0,
        1.0, 0.0,
    ],
];

/// The skins `update_player_color_sp` colors: 0 and 1.
const COLORED_SKINS: (f64, f64) = (0.0, 1.0);

/// The color transform a broken or mended part clip is given.
#[derive(Debug, Clone, Copy, PartialEq)]
enum PartColor {
    /// The character's blood color (`blood_red`, `blood_green`,
    /// `blood_blue`) when the limb's change was made.
    Blood(BloodColor),
    /// `ColorTransform(1,1,1)`.
    Plain,
}

/// What the broken and mended limbs changed of a character's part clips
/// (`hurt_nopain`'s display, [`Event::LimbDisplay`]).
#[derive(Debug, Clone, PartialEq, Default)]
struct Gore {
    /// The part clips hidden (`visible=false`), by [`clip_index`].
    hidden: [bool; PART_CLIPS],
    /// The part clips whose filters were set to the palette's first
    /// matrix (`restore_limb_color`), by [`clip_index`].
    restored: [bool; PART_CLIPS],
    /// The part clips' color transforms, by [`clip_index`].
    colors: [Option<PartColor>; PART_CLIPS],
    /// The toe's blood clip `bloddy` is shown.
    toe_blood_shown: bool,
    /// The toe's blood clip's color transform.
    toe_blood_color: Option<PartColor>,
    /// The body is broken, as the display changes said.
    body_broken: bool,
}

/// What a character's clip keeps between the page's events.
#[derive(Debug, Clone, PartialEq, Default)]
struct CharacterClip {
    /// Each part clip's `currentFrame` since its first frame change,
    /// `None` before it (the clip has drawn nothing yet).
    frames: [Option<f64>; PART_CLIPS],
    /// The skin `update_player_color_sp` colored the parts by and the
    /// hero's colors it read then, `None` before it.
    skin: Option<(f64, SkinPartColors)>,
    /// The places the last redraw gave the clips.
    redrawn: RedrawnParts,
    /// The limb bones the last redraw bent.
    bones: LimbBones,
    /// The parts' `scaleX` and `scaleY` `redraw_psi` set last, as it
    /// took them from the character then; `None` before it.
    scales: Option<(f64, f64)>,
    /// `redraw_psi` set the parts' `scaleX` after the last redraw.
    scaled_after_redraw: bool,
    /// The health bar clip `gui`.
    gui: GuiState,
    /// Its label `txt1`.
    label: Label,
    /// What the broken and mended limbs changed.
    gore: Gore,
}

/// The characters' clips, as the page's events make them.
#[derive(Debug, Default)]
pub(crate) struct CharacterLook {
    /// Each character's clip, by its index.
    characters: BTreeMap<usize, CharacterClip>,
    /// `fps_now` while the events being followed were made: a health
    /// bar's redraw takes its colors from it.
    fps_now: f64,
}

impl CharacterLook {
    /// Follow the events of the page in order, made while `fps_now`
    /// held `fps_now`.
    pub(crate) fn follow_at(&mut self, events: &Events, fps_now: f64) {
        self.fps_now = fps_now;
        self.follow(events);
    }

    /// Follow the events of the page in order, at the `fps_now` of the
    /// events followed last.
    pub(crate) fn follow(&mut self, events: &Events) {
        for event in &events.0 {
            self.follow_event(event);
        }
    }

    /// Follow one event.
    fn follow_event(&mut self, event: &Event) {
        match event {
            Event::LoadMap(made) => {
                for step in made {
                    self.follow_load(step);
                }
            }
            Event::PartFrame(index, slot, frame) => {
                if let Some(clip) = self.clip_mut(*index) {
                    set_frame(clip, *slot, *frame);
                }
            }
            Event::SpawnDisplay(index, SpawnStep::Nick) => {
                if let Some(clip) = self.clip_mut(*index) {
                    clip.label.source = LabelSource::Nick(None);
                }
            }
            Event::UpdateTeamColor(index, color) => {
                if let Some(clip) = self.clip_mut(*index) {
                    clip.label.color =
                        crate::desktop::game::display::text::field::fill_color(color.text());
                }
            }
            Event::Trigger(TriggerEvent::NickLabel(index, text)) => {
                if let Some(clip) = self.clip_mut(*index) {
                    clip.label.source = LabelSource::Value(
                        pb2_game::level_variables::VariableValue::Text(text.clone()),
                    );
                }
            }
            Event::Trigger(TriggerEvent::CharacterLabel(index, value)) => {
                if let Some(clip) = self.clip_mut(*index) {
                    clip.label.source = LabelSource::Value(value.clone());
                }
            }
            Event::Trigger(TriggerEvent::NickLabelShown(index, shown)) => {
                if let Some(clip) = self.clip_mut(*index) {
                    clip.label.visible = *shown;
                }
            }
            Event::SpawnDisplay(index, SpawnStep::Skin(skin, colors)) => {
                if let Some(clip) = self.clip_mut(*index) {
                    clip.skin = Some((*skin, *colors));
                }
            }
            Event::RedrawCharacter(index, _, parts) => {
                if let Some(clip) = self.clip_mut(*index) {
                    clip.redrawn.gui = parts.gui;
                    if parts.body_parts.is_some() {
                        clip.redrawn.body_parts = parts.body_parts;
                        clip.scaled_after_redraw = false;
                    }
                }
            }
            Event::LimbBones(index, bones) => {
                if let Some(clip) = self.clip_mut(*index) {
                    clip.bones = *bones;
                }
            }
            Event::RedrawClipScales(index, scale_x, scale_y) => {
                if let Some(clip) = self.clip_mut(*index) {
                    clip.scales = Some((*scale_x, *scale_y));
                    clip.scaled_after_redraw = true;
                }
            }
            Event::ShiftCharacterClips(index, horizontal, vertical) => {
                if let Some(clip) = self.clip_mut(*index) {
                    shift(&mut clip.redrawn, (*horizontal, *vertical));
                }
            }
            Event::GuiVisible(index, visible) => {
                if let Some(clip) = self.clip_mut(*index) {
                    clip.gui.visible = *visible;
                }
            }
            Event::ShowGui(index) => {
                if let Some(clip) = self.clip_mut(*index) {
                    clip.gui.alpha = 1.0;
                    clip.gui.visible = true;
                }
            }
            Event::GuiFrame(index, frame) => {
                let fps_now = self.fps_now;
                if let Some(clip) = self.clip_mut(*index) {
                    clip.gui.set_frame(*frame, fps_now);
                }
            }
            Event::UpdateHealthBar(index, real_hea, hea, hmax, gspeed) => {
                let fps_now = self.fps_now;
                if let Some(clip) = self.clip_mut(*index) {
                    clip.gui.update(
                        (*real_hea, *hea, *hmax),
                        *gspeed,
                        (RENDER_RESOLUTION, fps_now),
                    );
                }
            }
            Event::RemoveCharacterClip(index) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.characters.remove(&at);
                }
            }
            Event::LimbDisplay(index, change) => {
                if let Some(clip) = self.clip_mut(*index) {
                    change_limbs(clip, *change);
                }
            }
            Event::SpawnDisplay(index, SpawnStep::Models) => {
                if let Some(clip) = self.clip_mut(*index)
                    && !clip.gore.body_broken
                {
                    clip.gore.toe_blood_shown = false;
                }
            }
            _ => {}
        }
    }

    /// Follow one step of the level's load.
    fn follow_load(&mut self, step: &MapEvent) {
        match step {
            MapEvent::ClipMade(pb2_game::map_load::level::ClipRef::Character(at)) => {
                self.characters.insert(*at, CharacterClip::default());
            }
            MapEvent::SkinColors {
                character,
                skin,
                colors,
            } => {
                if let Some(clip) = self.characters.get_mut(character) {
                    clip.skin = Some((*skin, *colors));
                }
            }
            MapEvent::Simulation(event) => self.follow_event(event),
            _ => {}
        }
    }

    /// The clip of character `index`.
    fn clip_mut(&mut self, index: f64) -> Option<&mut CharacterClip> {
        self.characters.get_mut(&pb2_game::atom::slot(index)?)
    }

    /// The clip of character `at` in `game`, drawn with `parts`; `None`
    /// for a character the page made no clip of.
    pub(crate) fn clip(&self, game: &Game, at: usize, parts: &CharacterParts<'_>) -> Option<Clip> {
        let kept = self.characters.get(&at)?;
        let mover = game.world.mens.get(at)?;
        let (side_scale, scale_y) = kept.scales.unwrap_or((1.0, 1.0));
        let filter = |place: SkinPlace| skin_filter(kept.skin, place);
        let mut body_parts = kept.redrawn.body_parts.unwrap_or_default();
        if kept.scaled_after_redraw {
            for place in [
                &mut body_parts.leg1,
                &mut body_parts.leg2,
                &mut body_parts.toe,
                &mut body_parts.body,
                &mut body_parts.arm1,
                &mut body_parts.arm2,
                &mut body_parts.head,
            ] {
                place.scale_x = side_scale;
            }
        }
        let color_of = |color: Option<PartColor>| {
            color.map(|found| match found {
                PartColor::Blood(blood) => {
                    ColorTransform::of_numbers([blood.red, blood.green, blood.blue])
                }
                PartColor::Plain => ColorTransform::of_numbers(PLAIN_COLOR),
            })
        };
        let part_clip = |slot: PartSlot, place: SkinPlace| {
            let at = clip_index(slot);
            let is_restored = kept.gore.restored.get(at).copied().unwrap_or(false);
            let color_filter = if is_restored {
                restored_filter()
            } else {
                filter(place)
            };
            Clip {
                graphics: frame_graphics(
                    parts.parts.get(part_index(slot)).copied().flatten(),
                    kept.frames.get(at).copied().flatten(),
                ),
                color_filter,
                color_transform: color_of(kept.gore.colors.get(at).copied().flatten()),
                visible: !kept.gore.hidden.get(at).copied().unwrap_or(false),
                ..Clip::default()
            }
        };
        let toe_blood = Clip {
            graphics: frame_graphics(
                parts.parts.get(TOE_BLOOD_PART).copied().flatten(),
                Some(TOE_BLOOD_FRAME),
            ),
            color_filter: filter(SkinPlace::Legs),
            color_transform: color_of(kept.gore.toe_blood_color),
            visible: kept.gore.toe_blood_shown,
            ..Clip::default()
        };
        let glow = |frame_at: usize, visible: bool| Clip {
            graphics: frame_graphics(
                parts.parts.get(GLOW_PART).copied().flatten(),
                kept.frames.get(frame_at).copied().flatten(),
            ),
            color_filter: filter(SkinPlace::Arms),
            blending: Blending::Additive,
            visible,
            ..Clip::default()
        };
        let leg = |place: PartPlace, bone: usize, slots: [PartSlot; 3]| {
            let bend = kept.bones.legs.get(bone).copied().unwrap_or_default();
            let [upper, middle, lower] = slots;
            Clip {
                children: vec![
                    Clip {
                        rotation: bend.upper_rotation,
                        ..part_clip(upper, SkinPlace::Legs)
                    },
                    placed(part_clip(lower, SkinPlace::Legs), bend.lower),
                    placed(part_clip(middle, SkinPlace::Legs), bend.middle),
                ],
                ..limb(place, scale_y)
            }
        };
        let arm = |place: PartPlace, bone: usize, slots: [PartSlot; 2], glow_clip: Clip| {
            let bend = kept.bones.arms.get(bone).copied().unwrap_or_default();
            let [upper, lower] = slots;
            let mut lower_clip = placed(part_clip(lower, SkinPlace::Arms), bend.lower);
            lower_clip.children.push(glow_clip);
            Clip {
                children: vec![
                    Clip {
                        rotation: bend.upper_rotation,
                        ..part_clip(upper, SkinPlace::Arms)
                    },
                    lower_clip,
                ],
                ..limb(place, scale_y)
            }
        };
        let (first_glow, second_glow) = GLOWS;
        let gui = Clip {
            horizontal: kept.redrawn.gui.0,
            vertical: kept.redrawn.gui.1,
            visible: kept.gui.visible,
            alpha: kept.gui.alpha,
            graphics: parts
                .gui_outline
                .map(|outline| vec![Operation::Image(outline)]),
            children: vec![
                Clip {
                    graphics: Some(vec![Operation::Bar(BarFill {
                        kind: crate::desktop::game::display::paths::gui::GuiKind::Character,
                        share: kept.gui.share,
                        colors: kept.gui.colors,
                    })]),
                    ..Clip::default()
                },
                Clip {
                    vertical: LABEL_TOP,
                    scale_x: LABEL_SCALE,
                    scale_y: LABEL_SCALE,
                    visible: kept.label.visible,
                    graphics: label_key(game, at, &kept.label).map(|key| {
                        parts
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
        };
        let children = vec![
            gui,
            arm(
                body_parts.arm2,
                1,
                [PartSlot::Arm2Upper, PartSlot::Arm2Lower],
                glow(second_glow, mover.arm2_psi_visible),
            ),
            leg(
                body_parts.leg2,
                1,
                [
                    PartSlot::Leg2Upper,
                    PartSlot::Leg2Middle,
                    PartSlot::Leg2Lower,
                ],
            ),
            Clip {
                children: vec![toe_blood],
                ..limb_with(
                    body_parts.toe,
                    scale_y,
                    part_clip(PartSlot::Toe, SkinPlace::Legs),
                )
            },
            limb_with(
                body_parts.body,
                scale_y,
                part_clip(PartSlot::Body, SkinPlace::Body),
            ),
            limb_with(
                body_parts.head,
                scale_y,
                part_clip(PartSlot::Head, SkinPlace::Head),
            ),
            leg(
                body_parts.leg1,
                0,
                [
                    PartSlot::Leg1Upper,
                    PartSlot::Leg1Middle,
                    PartSlot::Leg1Lower,
                ],
            ),
            arm(
                body_parts.arm1,
                0,
                [PartSlot::Arm1Upper, PartSlot::Arm1Lower],
                glow(first_glow, mover.arm1_psi_visible),
            ),
        ];
        Some(Clip {
            horizontal: mover.position_horizontal,
            vertical: mover.position_vertical,
            visible: mover.visible,
            alpha: mover.alpha,
            children,
            ..Clip::default()
        })
    }

    /// The nicks the spawns of the handler that just ended wrote into
    /// their labels, taken from `game` as that handler left it: within a
    /// handler a character's nick changes before its spawn (a match's
    /// first sync, the level's load) or with a label change of its own
    /// after it (case 52), so the nick now is the one the spawn read.
    pub(crate) fn take_nicks(&mut self, game: &Game) {
        for (at, clip) in &mut self.characters {
            if clip.label.source != LabelSource::Nick(None) {
                continue;
            }
            if let Some(record) = game.level.characters.get(*at) {
                clip.label.source = LabelSource::Nick(Some(record.nickname.clone()));
            }
        }
    }

    /// The labels the characters' clips draw in `game`.
    pub(crate) fn labels(&self, game: &Game) -> Vec<LabelKey> {
        self.characters
            .iter()
            .filter_map(|(at, kept)| label_key(game, *at, &kept.label))
            .collect()
    }

    /// The sprite sheet parts the characters' clips draw.
    pub(crate) fn parts(&self) -> Vec<&'static str> {
        if self.characters.is_empty() {
            return Vec::new();
        }
        CHARACTER_PARTS.to_vec()
    }
}

/// The text and color of character `at`'s label, `None` where its text
/// was never set: the nick its spawn wrote (the character's in `game`
/// before its handler ended), a trigger's value its `String(value)`.
fn label_key(game: &Game, at: usize, label: &Label) -> Option<LabelKey> {
    use pb2_game::level_variables::VariableValue;
    let text = match &label.source {
        LabelSource::Unset => return None,
        LabelSource::Nick(taken) => {
            let nick = match taken {
                Some(nick) => nick.clone(),
                None => game.level.characters.get(at)?.nickname.clone(),
            };
            LabelText {
                is_truthy: !nick.is_empty(),
                text: nick,
            }
        }
        LabelSource::Value(value) => {
            let is_truthy = match value {
                VariableValue::Undefined => false,
                VariableValue::Number(number) => *number != 0.0 && !number.is_nan(),
                VariableValue::Text(found) => !found.is_empty(),
                VariableValue::Array(_)
                | VariableValue::Object(_)
                | VariableValue::Inherited(_) => true,
            };
            LabelText {
                text: value.to_text(&game.state.level_variables.arrays),
                is_truthy,
            }
        }
    };
    Some((text, label.color))
}

/// `gui`, `body`, `head`, `toe`, `arm1`, `arm2`, `leg1` and `leg2` moved
/// by `offset`, as a climb onto a ledge moves them.
fn shift(redrawn: &mut RedrawnParts, offset: (f64, f64)) {
    redrawn.gui.0 += offset.0;
    redrawn.gui.1 += offset.1;
    let parts = redrawn.body_parts.get_or_insert_default();
    for place in [
        &mut parts.body,
        &mut parts.head,
        &mut parts.toe,
        &mut parts.arm1,
        &mut parts.arm2,
        &mut parts.leg1,
        &mut parts.leg2,
    ] {
        place.horizontal += offset.0;
        place.vertical += offset.1;
    }
}

/// A part clip's frame change to `frame`; the lower arms' glows follow a
/// whole frame (the frame logic throws before them at any other).
fn set_frame(clip: &mut CharacterClip, slot: PartSlot, frame: f64) {
    if let Some(kept) = clip.frames.get_mut(clip_index(slot)) {
        *kept = Some(frame);
    }
    let is_whole = frame.fract() == 0.0;
    let glow = match slot {
        PartSlot::Arm1Lower => Some(GLOWS.0),
        PartSlot::Arm2Lower => Some(GLOWS.1),
        PartSlot::Leg1Upper
        | PartSlot::Leg1Middle
        | PartSlot::Leg1Lower
        | PartSlot::Leg2Upper
        | PartSlot::Leg2Middle
        | PartSlot::Leg2Lower
        | PartSlot::Arm1Upper
        | PartSlot::Arm2Upper
        | PartSlot::Toe
        | PartSlot::Body
        | PartSlot::Head => None,
    };
    if let (true, Some(at)) = (is_whole, glow)
        && let Some(kept) = clip.frames.get_mut(at)
    {
        *kept = Some(frame);
    }
}

/// The graphics a part clip of `part` at `frame` draws: none before its
/// first frame change or at a frame that is not a whole number (its
/// graphics were cleared), else the frame.
fn frame_graphics(
    part: Option<&Part>,
    frame: Option<f64>,
) -> Option<Vec<crate::desktop::game::display::Operation>> {
    let (part, frame) = (part?, frame?);
    if frame.fract() != 0.0 {
        return Some(Vec::new());
    }
    let last = num_traits::ToPrimitive::to_f64(&part.frames.len())?;
    part.frame_graphics(frame.min(last), 1.0)
}

/// A limb clip at `place` with `scaleY` `scale_y`.
fn limb(place: PartPlace, scale_y: f64) -> Clip {
    Clip {
        horizontal: place.horizontal,
        vertical: place.vertical,
        rotation: place.rotation,
        scale_x: place.scale_x,
        scale_y,
        ..Clip::default()
    }
}

/// `part`, a clip with its own graphics, at `place` with `scaleY`
/// `scale_y`.
fn limb_with(place: PartPlace, scale_y: f64, part: Clip) -> Clip {
    Clip {
        graphics: part.graphics,
        color_filter: part.color_filter,
        color_transform: part.color_transform,
        visible: part.visible,
        ..limb(place, scale_y)
    }
}

/// `restore_limb_color`: the filters `[clrs[0]]`.
fn restored_filter() -> Option<ColorFilter> {
    let matrix = PALETTE.first()?.to_vec();
    Some(ColorFilter {
        matrix: FilterMatrix::Numbers(matrix),
    })
}

/// `hurt_nopain`'s display of `change` on a character's part clips:
/// the broken parts' filters restored, their frames, colors and the
/// parts they hide; the mended ones' colors reset.
fn change_limbs(clip: &mut CharacterClip, change: LimbChange) {
    let (legs_frame, arms_frame, body_frame, head_frame) = BROKEN_FRAMES;
    let middles = [PartSlot::Leg1Middle, PartSlot::Leg2Middle];
    let lowers = [PartSlot::Leg1Lower, PartSlot::Leg2Lower];
    let arms = [PartSlot::Arm1Lower, PartSlot::Arm2Lower];
    let restore = |clip: &mut CharacterClip, slot: PartSlot| {
        if let Some(kept) = clip.gore.restored.get_mut(clip_index(slot)) {
            *kept = true;
        }
    };
    let color = |clip: &mut CharacterClip, slot: PartSlot, color: PartColor| {
        if let Some(kept) = clip.gore.colors.get_mut(clip_index(slot)) {
            *kept = Some(color);
        }
    };
    let hide = |clip: &mut CharacterClip, slot: PartSlot, hidden: bool| {
        if let Some(kept) = clip.gore.hidden.get_mut(clip_index(slot)) {
            *kept = hidden;
        }
    };
    match change {
        LimbChange::LegsBroken(blood) => {
            for slot in middles {
                restore(clip, slot);
            }
            for slot in lowers {
                hide(clip, slot, true);
            }
            for slot in middles {
                set_frame(clip, slot, legs_frame);
            }
            for slot in middles {
                color(clip, slot, PartColor::Blood(blood));
            }
        }
        LimbChange::LegsMended => {
            for slot in lowers {
                hide(clip, slot, false);
            }
            for slot in middles {
                color(clip, slot, PartColor::Plain);
            }
        }
        LimbChange::ArmsBroken => {
            for slot in arms {
                restore(clip, slot);
            }
            for slot in arms {
                set_frame(clip, slot, arms_frame);
            }
        }
        LimbChange::ArmsBlood(blood) => {
            for slot in arms {
                color(clip, slot, PartColor::Blood(blood));
            }
        }
        LimbChange::ArmsMended => {
            for slot in arms {
                color(clip, slot, PartColor::Plain);
            }
        }
        LimbChange::BodyBroken => {
            restore(clip, PartSlot::Body);
            clip.gore.toe_blood_shown = true;
            clip.gore.body_broken = true;
            set_frame(clip, PartSlot::Body, body_frame);
        }
        LimbChange::BodyBlood(blood) => {
            color(clip, PartSlot::Body, PartColor::Blood(blood));
            clip.gore.toe_blood_color = Some(PartColor::Blood(blood));
        }
        LimbChange::BodyMended => {
            clip.gore.toe_blood_shown = false;
            clip.gore.body_broken = false;
            color(clip, PartSlot::Body, PartColor::Plain);
        }
        LimbChange::HeadBroken(blood) => {
            restore(clip, PartSlot::Head);
            set_frame(clip, PartSlot::Head, head_frame);
            color(clip, PartSlot::Head, PartColor::Blood(blood));
        }
        LimbChange::HeadMended => {
            color(clip, PartSlot::Head, PartColor::Plain);
        }
    }
}

/// `clip` at a bone's placement.
fn placed(clip: Clip, placement: Placement) -> Clip {
    Clip {
        horizontal: placement.horizontal,
        vertical: placement.vertical,
        rotation: placement.rotation,
        ..clip
    }
}

/// The filter `update_player_color_sp` gives a part clip of `place` for
/// `skin`: `clrs[skin_color_<place>[skin]]`, the hero's color as it was
/// when the page colored the parts, where the skin is 0 or 1;
/// none for another skin or before it, or where the palette has no such
/// matrix.
#[expect(clippy::float_cmp, reason = "The page compares with `==`")]
fn skin_filter(skin: Option<(f64, SkinPartColors)>, place: SkinPlace) -> Option<ColorFilter> {
    let (skin, colors) = skin?;
    let (first, second) = COLORED_SKINS;
    if skin != first && skin != second {
        return None;
    }
    let color = match place {
        SkinPlace::Head => colors.head,
        SkinPlace::Body => colors.body,
        SkinPlace::Arms => colors.arms,
        SkinPlace::Legs => colors.legs,
    };
    let matrix = match color {
        ScriptValue::Number(color) => pb2_game::atom::slot(color)
            .and_then(|at| PALETTE.get(at))
            .map(|found| found.to_vec()),
        _ => None,
    }?;
    Some(ColorFilter {
        matrix: FilterMatrix::Numbers(matrix),
    })
}

#[cfg(test)]
mod tests;
