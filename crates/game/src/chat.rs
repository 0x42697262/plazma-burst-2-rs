//! The chat lines of the clip `$pОеlО` (frame2.js:41890–41981): each shown
//! line fades toward its target opacity as its timer runs down, and while
//! one line sits below the top of the box every line rises a pixel. The
//! global `ok` tells whether one does; the loop variable is the global
//! `chat_i`.
use crate::contact::{State, js_max, js_min};
use crate::frame::FrameLocals;
use alloc::vec::Vec;

/// Lines of the chat clip, `item0` to `item10`.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:41892–41892
pub const CHAT_LINES: usize = 11;

/// Number of chat lines as the loops count them.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:41892–41892
const LINE_COUNT: f64 = 11.0;

/// Height of a chat line, and the lines above the box's top past which a
/// line fades out: a line above `-18*1.5` is dimmed.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:41910–41910
const ABOVE_TOP: (f64, f64) = (18.0, 1.5);

/// Opacity of a line in time above the top, of a line in time, of a line
/// out of time.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:41910–41910
const TARGET_ALPHA: (f64, f64, f64) = (0.5, 1.0, 0.0);

/// `display_chat` at or below which lines run out four times faster.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:41913–41913
const SHORT_CHAT: f64 = 1.0;

/// Factor of the timer's speed with a short chat.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:41915–41915
const SHORT_CHAT_SPEED: f64 = 4.0;

/// Least step of the fade, and its step per tick of `GSPEED2`.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:41940–41949
const FADE_STEP: (f64, f64) = (0.01, 0.05);

/// Pixels the lines rise per frame.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:41953–41953
const RISE: f64 = 1.0;

/// `display_chat` where it is declared.
///
/// Original: literal in `$HАМММ`, game/scripts/frame2.js:2416–2416
const DISPLAY_CHAT: f64 = 2.0;

/// One line `item<n>` of the chat clip.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ChatLine {
    /// Shown, `visible`; hidden at a level start (frame18.js:418).
    pub visible: bool,
    /// Its `y` in the chat clip.
    pub position_vertical: f64,
    /// Ticks left in time, `timer`: 300 for a new line (frame2.js:19830),
    /// 0 at a level start (frame18.js:419).
    pub timer: f64,
    /// Opacity, `alpha`.
    pub alpha: f64,
}

/// The chat clip and the globals of its loop.
#[derive(Debug, Clone, PartialEq)]
pub struct Chat {
    /// `item0` to `item10`.
    pub lines: [ChatLine; CHAT_LINES],
    /// The loop variable `chat_i` (`$0OcpА`): 0 where it is declared
    /// (frame2.js:4855).
    pub chat_i: f64,
    /// The setting `display_chat` (`$HАМММ`): 2 where it is declared
    /// (frame2.js:2416), saved with the settings (2988).
    pub display_chat: f64,
    /// `chat_i2` (`$HlеОI`): the highest line of `ChatNewMsg`, 0 where it
    /// is declared (frame2.js:4856).
    pub chat_i2: f64,
    /// `chat_i3` (`$рТеео`): the lowest line of `ChatNewMsg`, 0 where it
    /// is declared (frame2.js:4857).
    pub chat_i3: f64,
    /// `chat_xx` (`$pосОА`): how far `ChatNewMsg` moved the lines up, 0
    /// where it is declared (frame2.js:4858).
    pub chat_xx: f64,
    /// `$МTМpсI`: `ChatNewMsg` traces each text; `false` where it is
    /// declared (frame2.js:19773) and never set.
    pub is_traced: bool,
    /// `globalThis.$pОеlО` is missing or removed (frame2.js:19788): the
    /// game scene makes it (GameScene.js:599) before a level runs.
    pub is_clip_removed: bool,
    /// `$сOсMe` (frame2.js:9): the boxes on the stage that show the chat
    /// without the clip.
    pub chat_boxes: Vec<crate::chat_message::ChatBox>,
    /// The number the next box of [`Chat::chat_boxes`] is named by.
    pub chat_box_serial: f64,
}

impl Default for Chat {
    fn default() -> Self {
        Self {
            lines: [ChatLine::default(); CHAT_LINES],
            chat_i: 0.0,
            display_chat: DISPLAY_CHAT,
            chat_i2: 0.0,
            chat_i3: 0.0,
            chat_xx: 0.0,
            is_traced: false,
            is_clip_removed: false,
            chat_boxes: Vec::new(),
            chat_box_serial: 0.0,
        }
    }
}

/// The line `item<chat_i>`; `None` where `chat_i` names no line.
fn line_at(state: &mut State) -> Option<&mut ChatLine> {
    let index = crate::atom::slot(state.chat.chat_i)?;
    state.chat.lines.get_mut(index)
}

/// Fade, time and raise the chat lines.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:41890–41981
pub fn update_chat(state: &mut State, locals: &mut FrameLocals) -> Option<()> {
    state.ok = false;
    state.chat.chat_i = 0.0;
    while state.chat.chat_i < LINE_COUNT {
        let line = line_at(state)?;
        if line.visible && line.position_vertical > 0.0 {
            state.ok = true;
            break;
        }
        state.chat.chat_i += 1.0;
    }
    state.chat.chat_i = 0.0;
    while state.chat.chat_i < LINE_COUNT {
        fade_line(state, locals)?;
        if state.ok {
            line_at(state)?.position_vertical -= RISE;
        }
        state.chat.chat_i += 1.0;
    }
    Some(())
}

/// The opacity a shown line starts toward: dimmed above the top while in
/// time, gone out of time.
///
/// Original: expression in `$cHIIH`, game/scripts/frame2.js:41910–41910
fn target_alpha(line: &ChatLine) -> f64 {
    let (dimmed, full, gone) = TARGET_ALPHA;
    let (height, lines) = ABOVE_TOP;
    match (line.timer > 0.0, line.position_vertical < -height * lines) {
        (true, true) => dimmed,
        (true, false) => full,
        (false, _) => gone,
    }
}

/// One shown line's timer and fade.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:41904–41951
#[expect(clippy::float_cmp, reason = "The original compares with `===`")]
fn fade_line(state: &mut State, locals: &mut FrameLocals) -> Option<()> {
    let gspeed2 = state.gspeed2;
    let display_chat = state.chat.display_chat;
    let line = line_at(state)?;
    if !line.visible {
        return Some(());
    }
    let mut target = target_alpha(line);
    locals.chat_target_alpha = Some(target);
    if display_chat <= SHORT_CHAT {
        line.timer -= gspeed2 * SHORT_CHAT_SPEED;
        let (height, lines) = ABOVE_TOP;
        if line.position_vertical < -height * lines {
            target = TARGET_ALPHA.2;
            locals.chat_target_alpha = Some(target);
        }
    } else {
        line.timer -= gspeed2;
    }
    let (least, per_tick) = FADE_STEP;
    if line.alpha > target {
        line.alpha = js_max(target, line.alpha - js_max(least, per_tick * gspeed2));
        if line.alpha <= target && target == TARGET_ALPHA.2 {
            line.visible = false;
        }
    } else {
        line.alpha = js_min(target, line.alpha + js_max(least, per_tick * gspeed2));
    }
    Some(())
}
