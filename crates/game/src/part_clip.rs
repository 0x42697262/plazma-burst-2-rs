//! The part clips of a character's clip and the frame change a spawn
//! gives each. `AssembleCharacterMovieClip` (game/scripts/spritesheets.js:1508–1612)
//! makes every character's clip with its limb, toe, body and head clips,
//! and `$M1Аeee` (1327–1507) replaces each part clip's `gotoAndStop`: a
//! number goes to that frame of the part's sprite sheet, anything else is
//! a custom skin's text. The frame logic the part installs then reads the
//! frame's sheet entry, which a frame that is not a whole number does not
//! have: the read throws. The drawing itself is the display's; this module
//! keeps where the original throws.
use crate::contact::{State, js_max, js_min};
use crate::map_load::character::{CharacterValue, PartModels};
use crate::script_value::ScriptValue;
use pb2_js_number::js_floor;

/// The script of the sprite sheets.
const SPRITE_SHEETS_SCRIPT: &str = "spritesheets.js";

/// The line where the frame logic reads the size of the frame's sheet
/// entry, `$THоОcA.$TpOТoA`, which throws when the entry is `undefined`.
///
/// Original: block in `onFrameChanged`, game/scripts/spritesheets.js:364–364
const FRAME_ENTRY_LINE: u32 = 364;

/// The line where the replaced `gotoAndStop` reads a custom skin's id,
/// `$pcMеoM.substring(1)`, which throws on a value with no `substring`
/// method: `undefined`, `null` or a boolean.
///
/// Original: block in `$M1Аeee`, game/scripts/spritesheets.js:1494–1494
const SKIN_ID_LINE: u32 = 1494;

/// The first frame of a clip, below which `gotoAndStop` does not go.
///
/// Original: literal in `gotoAndStop`, game/scripts/flash.js:1011–1011
const FIRST_FRAME: f64 = 1.0;

/// A part clip of a character's clip, by the sprite sheet part it shows
/// (`SpriteSheets.recognized_parts`, spritesheets.js:1525–1564).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartClip {
    /// `leg1.upper` and `leg2.upper`: `UpperLeg` (`$cеeAА`).
    UpperLeg,
    /// `leg1.middle` and `leg2.middle`: `LowerLeg` (`$MpсOI`).
    MiddleLeg,
    /// `leg1.lower` and `leg2.lower`: `FootLeg` (`$MрHcc`).
    LowerLeg,
    /// `arm1.upper` and `arm2.upper`: `upperarm` (`$0сAоc`).
    UpperArm,
    /// `arm1.lower` and `arm2.lower`: `lowrerarm copy` (`$рoMН1`), with
    /// its glow `$оАОНА` as the one part that follows its frame.
    LowerArm,
    /// The lower arm's glow `$оАОНА`: `lowrerarm copy 2` (`$cрТc0`).
    LowerArmGlow,
    /// `toe`: `Toe copy` (`$ОIОМН`).
    Toe,
    /// `body`: `body` (`$еcMMМ`).
    Body,
    /// `head`: `head` (`$HрНMO`).
    Head,
}

impl PartClip {
    /// The name of the sprite sheet part.
    ///
    /// Original: `$cеeAА`, `$MpсOI`, `$MрHcc`, `$0сAоc`, `$рoMН1`, `$cрТc0`, `$ОIОМН`, `$еcMMМ` and `$HрНMO`, game/_strings.js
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

    /// The part clips whose frame follows this one's (`$MоIpMр`,
    /// spritesheets.js:1527, 1558).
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

/// The part clip's `gotoAndStop(model)` as `$M1Аeee` replaced it. A
/// number: the custom skin clips of the part and its followers are hidden
/// (`$eIHеoe(false)`, display), and the clip's own `gotoAndStop` sets
/// `currentFrame` to the number held between 1 and the part's frame
/// count; its frame logic ([`change_frame`]) runs. A text: a custom skin
/// is shown from its id (`$eIHеoe(true, id)`, display). Anything else has
/// no `substring` and throws. `None` where the original throws, with the
/// exception recorded ([`crate::thrown`]).
///
/// Original: block in `$M1Аeee`, game/scripts/spritesheets.js:1465–1504
/// Original: block in `gotoAndStop`, game/scripts/flash.js:993 and 1010–1017
pub(crate) fn go_to_model(state: &mut State, part: PartClip, model: &CharacterValue) -> Option<()> {
    match model {
        CharacterValue::Script(ScriptValue::Number(frame)) => go_to_frame(state, part, *frame),
        CharacterValue::Text(_) => Some(()),
        CharacterValue::Script(
            ScriptValue::Undefined | ScriptValue::Null | ScriptValue::Boolean(_),
        ) => crate::thrown::throw(state, SPRITE_SHEETS_SCRIPT, SKIN_ID_LINE),
    }
}

/// The number branch of the replaced `gotoAndStop` (spritesheets.js:1471–1479)
/// and the clip's own `gotoAndStop` of a number (flash.js:1011–1015): the
/// frame is held between 1 and `totalFrames`, the part's frame count since
/// its frame logic was installed (spritesheets.js:1506, 353), and the frame
/// logic runs. `Math.min` and `Math.max` of NaN are NaN.
fn go_to_frame(state: &mut State, part: PartClip, frame: f64) -> Option<()> {
    let total_frames = crate::sprite_sheet::part_frames(part.sheet_part())?;
    let current_frame = js_max(FIRST_FRAME, js_min(total_frames, frame));
    change_frame(state, part, current_frame)
}

/// The frame logic `InstallFrameChangeLogic` gives a part
/// (`onFrameChanged`): `arr[currentFrame-1]` is the frame's sheet entry
/// only at a whole number, which the hold between 1 and the frame count
/// keeps inside the list; at any other, NaN included, the entry is
/// `undefined` and reading its size throws. The drawing is the display's;
/// then each follower goes to the same frame, and the clip and its
/// parents and children forget their occlusion radius (`$сOАMe`,
/// display); a character's part has no frame scripts (`$сH0HTo` is
/// `null`).
///
/// Original: block in `onFrameChanged`, game/scripts/spritesheets.js:345–364, 412–413, 415 and 431
#[expect(
    clippy::float_cmp,
    reason = "A whole number is its own floor, exactly as the key is an index"
)]
fn change_frame(state: &mut State, part: PartClip, current_frame: f64) -> Option<()> {
    let has_entry = js_floor(current_frame) == current_frame;
    if !has_entry {
        return crate::thrown::throw(state, SPRITE_SHEETS_SCRIPT, FRAME_ENTRY_LINE);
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
    /// `brk_legs` (`$AIpAe`).
    pub(crate) legs: bool,
    /// `brk_arms` (`$ААpес`).
    pub(crate) arms: bool,
    /// `brk_body` (`$еТеAO`).
    pub(crate) body: bool,
    /// `brk_head` (`$lTITl`).
    pub(crate) head: bool,
}

/// The model frames a spawn gives the part clips, in source order: each
/// leg's upper part, and its middle and lower part unless the legs are
/// broken; each arm's upper part, and its lower part unless the arms are
/// broken; the toe and body unless the body is broken (the toe's blood
/// clip is hidden, display); the head unless it is broken. `None` at the
/// first that throws ([`go_to_model`]), the parts after it left as they
/// were.
///
/// Original: block in `$AOеоО`, game/scripts/frame2.js:24222–24266
pub(crate) fn show_models(state: &mut State, models: &PartModels, broken: Broken) -> Option<()> {
    go_to_model(state, PartClip::UpperLeg, &models.leg1_upper)?;
    if !broken.legs {
        go_to_model(state, PartClip::MiddleLeg, &models.leg1_middle)?;
        go_to_model(state, PartClip::LowerLeg, &models.leg1_lower)?;
    }
    go_to_model(state, PartClip::UpperLeg, &models.leg2_upper)?;
    if !broken.legs {
        go_to_model(state, PartClip::MiddleLeg, &models.leg2_middle)?;
        go_to_model(state, PartClip::LowerLeg, &models.leg2_lower)?;
    }
    go_to_model(state, PartClip::UpperArm, &models.arm1_upper)?;
    if !broken.arms {
        go_to_model(state, PartClip::LowerArm, &models.arm1_lower)?;
    }
    go_to_model(state, PartClip::UpperArm, &models.arm2_upper)?;
    if !broken.arms {
        go_to_model(state, PartClip::LowerArm, &models.arm2_lower)?;
    }
    if !broken.body {
        go_to_model(state, PartClip::Toe, &models.toe)?;
        go_to_model(state, PartClip::Body, &models.body)?;
    }
    if !broken.head {
        go_to_model(state, PartClip::Head, &models.head)?;
    }
    Some(())
}
