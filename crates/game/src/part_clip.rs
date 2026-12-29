//! The part clips of a character's clip and the frame change a spawn gives each.
//! `AssembleCharacterMovieClip` makes every character's clip with its limb, toe,
//! body and head clips, and `part_psi_positions` replaces each part clip's
//! `gotoAndStop`: a number goes to that frame of the part's sprite sheet, anything
//! else is a custom skin's text. The frame logic the part installs then reads the
//! frame's sheet entry, which a frame that is not a whole number does not have: the
//! read throws. The drawing itself is the display's; this module keeps where the
//! original throws.
use crate::contact::{Event, Events, State, js_max, js_min};
use crate::map_load::character::{CharacterValue, PartModels};
use crate::script_value::ScriptValue;
use crate::site::Site;
use pb2_js_number::js_floor;

/// The line where the frame logic reads the size of the frame's sheet
/// entry, `part_frames_entry.frame_count`, which throws when the entry
/// is `undefined`.
const FRAME_ENTRY_LINE: Site = Site::FrameEntry;

/// The line where the replaced `gotoAndStop` reads a custom skin's id,
/// `frame_label.substring(1)`, which throws on a value with no
/// `substring` method: `undefined`, `null` or a boolean.
const SKIN_ID_LINE: Site = Site::SkinId;

/// The first frame of a clip, below which `gotoAndStop` does not go.
const FIRST_FRAME: f64 = 1.0;

/// A part clip of a character's clip, by the sprite sheet part it shows
/// (`SpriteSheets.recognized_parts`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartClip {
    /// `leg1.upper` and `leg2.upper`: `UpperLeg`.
    UpperLeg,
    /// `leg1.middle` and `leg2.middle`: `LowerLeg`.
    MiddleLeg,
    /// `leg1.lower` and `leg2.lower`: `FootLeg`.
    LowerLeg,
    /// `arm1.upper` and `arm2.upper`: `upperarm`.
    UpperArm,
    /// `arm1.lower` and `arm2.lower`: `lowrerarm copy`, with its glow
    /// `psi` as the one part that follows its frame.
    LowerArm,
    /// The lower arm's glow `psi`: `lowrerarm copy 2`.
    LowerArmGlow,
    /// `toe`: `Toe copy`.
    Toe,
    /// `body`: `body`.
    Body,
    /// `head`: `head`.
    Head,
}

impl PartClip {
    /// The name of the sprite sheet part.
    const fn sheet_part(self) -> &'static str {
        match self {
            Self::UpperLeg => "UpperLeg",
            Self::MiddleLeg => "LowerLeg",
            Self::LowerLeg => "FootLeg",
            Self::UpperArm => "upperarm",
            Self::LowerArm => "lowrerarm copy",
            Self::LowerArmGlow => "lowrerarm copy 2",
            Self::Toe => "Toe copy",
            Self::Body => "body",
            Self::Head => "head",
        }
    }

    /// The part clips whose frame follows this one's.
    const fn followers(self) -> Option<Self> {
        match self {
            Self::LowerArm => Some(Self::LowerArmGlow),
            Self::UpperLeg
            | Self::MiddleLeg
            | Self::LowerLeg
            | Self::UpperArm
            | Self::LowerArmGlow
            | Self::Toe
            | Self::Body
            | Self::Head => None,
        }
    }
}

/// A part clip of a character's clip by its place in the clip; each shows
/// the sprite sheet part of its [`PartClip`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartSlot {
    /// `leg1.upper`.
    Leg1Upper,
    /// `leg1.middle`.
    Leg1Middle,
    /// `leg1.lower`.
    Leg1Lower,
    /// `leg2.upper`.
    Leg2Upper,
    /// `leg2.middle`.
    Leg2Middle,
    /// `leg2.lower`.
    Leg2Lower,
    /// `arm1.upper`.
    Arm1Upper,
    /// `arm1.lower`, whose glow `psi` follows its frame.
    Arm1Lower,
    /// `arm2.upper`.
    Arm2Upper,
    /// `arm2.lower`, whose glow `psi` follows its frame.
    Arm2Lower,
    /// `toe`.
    Toe,
    /// `body`.
    Body,
    /// `head`.
    Head,
}

impl PartSlot {
    /// The sprite sheet part the clip shows.
    #[must_use]
    pub const fn part(self) -> PartClip {
        match self {
            Self::Leg1Upper | Self::Leg2Upper => PartClip::UpperLeg,
            Self::Leg1Middle | Self::Leg2Middle => PartClip::MiddleLeg,
            Self::Leg1Lower | Self::Leg2Lower => PartClip::LowerLeg,
            Self::Arm1Upper | Self::Arm2Upper => PartClip::UpperArm,
            Self::Arm1Lower | Self::Arm2Lower => PartClip::LowerArm,
            Self::Toe => PartClip::Toe,
            Self::Body => PartClip::Body,
            Self::Head => PartClip::Head,
        }
    }
}

/// The part clip's `gotoAndStop(model)` as `part_psi_positions` replaced
/// it. A number: the custom skin clips of the part and its followers are
/// hidden (`set_part_visible(false)`, display), and the clip's own
/// `gotoAndStop` sets `currentFrame` to the number held between 1 and the
/// part's frame count, which goes to the display
/// ([`Event::PartFrame`]); its frame logic ([`change_frame`]) runs. A text: a
/// custom skin is shown from its id (`set_part_visible(true, id)`,
/// display). Anything else has no `substring` and throws. `None` where
/// the original throws, with the exception recorded ([`crate::thrown`]).
pub(crate) fn go_to_model(
    state: &mut State,
    (events, character): (&mut Events, f64),
    slot: PartSlot,
    model: &CharacterValue,
) -> Option<()> {
    match model {
        CharacterValue::Script(ScriptValue::Number(frame)) => {
            let part = slot.part();
            let current_frame = held_frame(part, *frame)?;
            events.push(Event::PartFrame(character, slot, current_frame));
            change_frame(state, part, current_frame)
        }
        CharacterValue::Text(_) => Some(()),
        CharacterValue::Script(
            ScriptValue::Undefined | ScriptValue::Null | ScriptValue::Boolean(_),
        ) => crate::thrown::throw(state, SKIN_ID_LINE),
    }
}

/// The number branch of the replaced `gotoAndStop` and the clip's own
/// `gotoAndStop` of a number: the frame is held between 1 and `totalFrames`,
/// the part's frame count since its frame logic was installed, and the frame
/// logic runs. `Math.min` and `Math.max` of NaN are NaN.
fn go_to_frame(state: &mut State, part: PartClip, frame: f64) -> Option<()> {
    let current_frame = held_frame(part, frame)?;
    change_frame(state, part, current_frame)
}

/// `Math.max(1,Math.min(totalFrames,frame))` of a clip of `part`.
fn held_frame(part: PartClip, frame: f64) -> Option<f64> {
    let total_frames = crate::sprite_sheet::part_frames(part.sheet_part())?;
    Some(js_max(FIRST_FRAME, js_min(total_frames, frame)))
}

/// The frame logic `InstallFrameChangeLogic` gives a part
/// (`onFrameChanged`): `arr[currentFrame-1]` is the frame's sheet entry
/// only at a whole number, which the hold between 1 and the frame count
/// keeps inside the list; at any other, NaN included, the entry is
/// `undefined` and reading its size throws. The drawing is the display's;
/// then each follower goes to the same frame, and the clip and its
/// parents and children forget their occlusion radius
/// (`forget_occlusion`, display); a character's part has no frame scripts
/// (`frame_scripts_of` is `null`).
#[expect(
    clippy::float_cmp,
    reason = "A whole number is its own floor, exactly as the key is an index"
)]
fn change_frame(state: &mut State, part: PartClip, current_frame: f64) -> Option<()> {
    let has_entry = js_floor(current_frame) == current_frame;
    if !has_entry {
        return crate::thrown::throw(state, FRAME_ENTRY_LINE);
    }
    if let Some(follower) = part.followers() {
        go_to_frame(state, follower, current_frame)?;
    }
    Some(())
}

/// Whether a character's breakable parts are broken: `brk_legs`,
/// `brk_arms`, `brk_body` and `brk_head`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Four flags of the original character"
)]
pub(crate) struct Broken {
    /// `brk_legs`.
    pub(crate) legs: bool,
    /// `brk_arms`.
    pub(crate) arms: bool,
    /// `brk_body`.
    pub(crate) body: bool,
    /// `brk_head`.
    pub(crate) head: bool,
}

/// The model frames a spawn gives the part clips, in source order: each
/// leg's upper part, and its middle and lower part unless the legs are
/// broken; each arm's upper part, and its lower part unless the arms are
/// broken; the toe and body unless the body is broken (the toe's blood
/// clip is hidden, display); the head unless it is broken. `None` at the
/// first that throws ([`go_to_model`]), the parts after it left as they
/// were.
pub(crate) fn show_models(
    state: &mut State,
    (events, character): (&mut Events, f64),
    models: &PartModels,
    broken: Broken,
) -> Option<()> {
    go_to_model(
        state,
        (events, character),
        PartSlot::Leg1Upper,
        &models.leg1_upper,
    )?;
    if !broken.legs {
        go_to_model(
            state,
            (events, character),
            PartSlot::Leg1Middle,
            &models.leg1_middle,
        )?;
        go_to_model(
            state,
            (events, character),
            PartSlot::Leg1Lower,
            &models.leg1_lower,
        )?;
    }
    go_to_model(
        state,
        (events, character),
        PartSlot::Leg2Upper,
        &models.leg2_upper,
    )?;
    if !broken.legs {
        go_to_model(
            state,
            (events, character),
            PartSlot::Leg2Middle,
            &models.leg2_middle,
        )?;
        go_to_model(
            state,
            (events, character),
            PartSlot::Leg2Lower,
            &models.leg2_lower,
        )?;
    }
    go_to_model(
        state,
        (events, character),
        PartSlot::Arm1Upper,
        &models.arm1_upper,
    )?;
    if !broken.arms {
        go_to_model(
            state,
            (events, character),
            PartSlot::Arm1Lower,
            &models.arm1_lower,
        )?;
    }
    go_to_model(
        state,
        (events, character),
        PartSlot::Arm2Upper,
        &models.arm2_upper,
    )?;
    if !broken.arms {
        go_to_model(
            state,
            (events, character),
            PartSlot::Arm2Lower,
            &models.arm2_lower,
        )?;
    }
    if !broken.body {
        go_to_model(state, (events, character), PartSlot::Toe, &models.toe)?;
        go_to_model(state, (events, character), PartSlot::Body, &models.body)?;
    }
    if !broken.head {
        go_to_model(state, (events, character), PartSlot::Head, &models.head)?;
    }
    Some(())
}
