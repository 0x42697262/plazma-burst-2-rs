//! Rich-text field model (`TextField`): plain text, HTML parsing with
//! `<font color="#rrggbb">`, `</font>`, `<s v="n" />` and `/s<n>`
//! sticker expansion, entity restoration (`&lt;`, `&gt;`), font size
//! line-height parsing, and CSS color validation.
use crate::number_text::number_to_string;
use crate::script_text::parse_int;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// Default CSS font of a fresh `TextField`.
pub const DEFAULT_FONT: &str = "8px Times New Roman";

/// Default text alignment.
pub const DEFAULT_ALIGN: &str = "left";

/// Default text color.
pub const DEFAULT_COLOR: &str = "#ffffff";

/// Default `line_height_extra_mult`.
pub const DEFAULT_LINE_HEIGHT_MULT: f64 = 1.2;

/// Initial font pixel size matching [`DEFAULT_FONT`].
const DEFAULT_FONT_SIZE: f64 = 8.0;

/// Fallback color returned by `TextField.AsHexColor`.
pub const DEFAULT_FALLBACK_COLOR: &str = "#000000";

/// Error thrown when `textColor` is assigned a non-string value.
pub const COLOR_TYPE_ERROR: &str = "CSS color string expected";

/// A chat sticker entry: its trigger phrases and source image width.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StickerEntry {
    /// Emote aliases associated with this sticker frame.
    pub triggers: &'static [&'static str],
    /// Source width in pixels (`w`).
    pub width: f64,
}

/// Sticker table (`TextField.STICKER_WIDTHS`), 1-indexed (`None` at
/// slot 0, 18 stickers at slots 1..=18).
pub const STICKER_WIDTHS: [Option<StickerEntry>; 19] = [
    None,
    Some(StickerEntry {
        triggers: &[">:)", ":>"],
        width: 96.0,
    }),
    Some(StickerEntry {
        triggers: &[":'(", ":("],
        width: 96.0,
    }),
    Some(StickerEntry {
        triggers: &["heal", "defibrillator", "defib"],
        width: 64.0,
    }),
    Some(StickerEntry {
        triggers: &["hacks", "hax"],
        width: 160.0,
    }),
    Some(StickerEntry {
        triggers: &["lags", "lag"],
        width: 128.0,
    }),
    Some(StickerEntry {
        triggers: &[":/", ":?"],
        width: 160.0,
    }),
    Some(StickerEntry {
        triggers: &["grr", "pissed", "angry", "fuck you"],
        width: 160.0,
    }),
    Some(StickerEntry {
        triggers: &[":!", ":O"],
        width: 160.0,
    }),
    Some(StickerEntry {
        triggers: &[":!?", "???"],
        width: 96.0,
    }),
    Some(StickerEntry {
        triggers: &["thumbs up", "nice"],
        width: 128.0,
    }),
    Some(StickerEntry {
        triggers: &["LOL", "lol", "xD", "xd", "XD"],
        width: 160.0,
    }),
    Some(StickerEntry {
        triggers: &[">:O", "AAA"],
        width: 160.0,
    }),
    Some(StickerEntry {
        triggers: &["^o^", ":D", ":3", "uwu", "owo"],
        width: 128.0,
    }),
    Some(StickerEntry {
        triggers: &[">:(", ">:c"],
        width: 160.0,
    }),
    Some(StickerEntry {
        triggers: &["-kill"],
        width: 96.0,
    }),
    Some(StickerEntry {
        triggers: &["8)"],
        width: 96.0,
    }),
    Some(StickerEntry {
        triggers: &["potato-aim"],
        width: 160.0,
    }),
    Some(StickerEntry {
        triggers: &["..."],
        width: 128.0,
    }),
];

/// `TextField.is6DigitHexCode(text)`: `#` followed by 6 ASCII
/// hexadecimal digits.
#[must_use]
pub fn is_six_digit_hex_code(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.len() != 7 || bytes.first().copied() != Some(b'#') {
        return false;
    }
    bytes
        .get(1..)
        .is_some_and(|rest| rest.iter().all(u8::is_ascii_hexdigit))
}

/// `TextField.AsHexColor(text, fallback)`: returns `text` if it is a
/// 6-digit hex color code, else `fallback`.
#[must_use]
pub fn as_hex_color<'text>(text: &'text str, fallback: &'text str) -> &'text str {
    if is_six_digit_hex_code(text) {
        return text;
    }
    fallback
}

/// `TextField.QuickReplaceMyEmojis(text)`: identity pass-through.
#[must_use]
pub fn quick_replace_my_emojis(text: &str) -> &str {
    text
}

/// `RestoreSpecialCharacters(text)`: replaces `&lt;` with `<` and
/// `&gt;` with `>`.
#[must_use]
pub fn restore_special_characters(text: &str) -> String {
    text.replace("&lt;", "<").replace("&gt;", ">")
}

/// One parsed fragment of `TextField._parts`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HtmlPart {
    /// A text run on `line` with an optional `<font color="…">` override.
    Text {
        /// Zero-based line index.
        line: usize,
        /// Entity-decoded text.
        text: String,
        /// Active color from the `<font>` stack, `None` for the field's
        /// base color.
        color: Option<String>,
    },
    /// An inline sticker frame index (`1..=18`).
    Sticker(usize),
}

/// Rich text display field (`TextField`).
#[derive(Debug, Clone, PartialEq)]
pub struct TextField {
    /// Plain text set via `text`, `None` when cleared or HTML is set.
    pub plain_text: Option<String>,
    /// Expanded HTML text set via `htmlText`, `None` when plain text is
    /// set.
    pub html_source: Option<String>,
    /// Parsed parts of `html_source`, `None` when plain text is active.
    pub parts: Option<Vec<HtmlPart>>,
    /// CSS font specification.
    pub font: String,
    /// Horizontal alignment (`"left"`, `"center"`, `"right"`).
    pub align: String,
    /// Default text color.
    pub color: String,
    /// Extra letter spacing in pixels.
    pub letter_spacing: f64,
    /// Multiplier applied to font pixel size to compute `line_height`.
    pub line_height_extra_mult: f64,
    /// Computed line height in pixels.
    pub line_height: f64,
    /// Whether custom antialiasing is enabled.
    pub use_flash_custom_antialias: bool,
    /// Whether text/color writes immediately trigger graphics updates.
    pub trigger_updates_on_text_change: bool,
}

impl Default for TextField {
    fn default() -> Self {
        Self {
            plain_text: None,
            html_source: None,
            parts: None,
            font: String::from(DEFAULT_FONT),
            align: String::from(DEFAULT_ALIGN),
            color: String::from(DEFAULT_COLOR),
            letter_spacing: 0.0,
            line_height_extra_mult: DEFAULT_LINE_HEIGHT_MULT,
            line_height: DEFAULT_FONT_SIZE * DEFAULT_LINE_HEIGHT_MULT,
            use_flash_custom_antialias: false,
            trigger_updates_on_text_change: true,
        }
    }
}

/// Byte index of `needle` at or after `from`, or `usize::MAX` if absent.
fn find_or_max(haystack: &str, needle: char, from: usize) -> usize {
    haystack
        .get(from..)
        .and_then(|tail| tail.find(needle))
        .map_or(usize::MAX, |offset| from + offset)
}

/// Next quoted attribute substring after `start` (matching `"` or `'`).
fn quoted_value(line: &str, start: usize) -> Option<&str> {
    let first = find_or_max(line, '"', start).min(find_or_max(line, '\'', start));
    if first == usize::MAX {
        return None;
    }
    let after_first = first + 1;
    let second = find_or_max(line, '"', after_first).min(find_or_max(line, '\'', after_first));
    if second == usize::MAX {
        return None;
    }
    line.get(after_first..second)
}

impl TextField {
    /// `get text`: `plain_text || html_source || ""`.
    #[must_use]
    pub fn text(&self) -> &str {
        if let Some(plain) = self.plain_text.as_deref()
            && !plain.is_empty()
        {
            return plain;
        }
        if let Some(html) = self.html_source.as_deref()
            && !html.is_empty()
        {
            return html;
        }
        ""
    }

    /// `get htmlText`: `html_source || plain_text || ""`.
    #[must_use]
    pub fn html_text(&self) -> &str {
        if let Some(html) = self.html_source.as_deref()
            && !html.is_empty()
        {
            return html;
        }
        if let Some(plain) = self.plain_text.as_deref()
            && !plain.is_empty()
        {
            return plain;
        }
        ""
    }

    /// `set textColor`: updates `color` when different; returns whether
    /// graphics must be updated.
    pub fn set_text_color(&mut self, value: &str) -> bool {
        if self.color != value {
            self.color = String::from(value);
            return self.trigger_updates_on_text_change;
        }
        false
    }

    /// `set text`: replaces `plain_text`, clears HTML state; returns
    /// whether graphics must be updated.
    pub fn set_text(&mut self, value: &str) -> bool {
        if self.plain_text.as_deref() != Some(value) {
            self.html_source = None;
            self.plain_text = Some(String::from(value));
            self.parts = None;
            return self.trigger_updates_on_text_change;
        }
        false
    }

    /// `set font`: updates `font` and recomputes `line_height` from the
    /// number preceding `"px"`.
    pub fn set_font(&mut self, value: &str) {
        self.font = String::from(value);
        let before_px = value.split("px").next().unwrap_or("");
        let size_token = before_px.split(' ').next_back().unwrap_or("");
        let parsed = crate::script_text::parse_float(size_token);
        self.line_height = parsed * self.line_height_extra_mult;
    }

    /// `set htmlText`: expands `/s18`..`/s1` into `<s v="n" />`, splits
    /// on `\n`, parses `<font color="#rrggbb">`, `</font>`, `<s v="n" />`,
    /// `<b>` and `</b>`, restoring `&lt;` and `&gt;` on text parts.
    /// Returns whether graphics must be updated.
    pub fn set_html_text(&mut self, raw: &str) -> bool {
        if self.html_source.as_deref() == Some(raw) {
            return false;
        }
        let mut expanded = String::from(raw);
        let mut sticker_index = STICKER_WIDTHS.len().saturating_sub(1);
        while sticker_index > 0 {
            let number =
                crate::atom::index_value(sticker_index).map_or_else(String::new, number_to_string);
            let code = format!("/s{number}");
            let tag = format!("<s v=\"{number}\" />");
            expanded = expanded.replace(&code, &tag);
            sticker_index -= 1;
        }
        self.plain_text = None;
        self.html_source = Some(expanded.clone());
        let mut parsed_parts: Vec<HtmlPart> = Vec::new();
        let mut color_stack: Vec<Option<String>> = alloc::vec![None];
        for (line_index, line) in expanded.split('\n').enumerate() {
            let mut cursor = 0;
            while cursor < line.len() {
                let open = find_or_max(line, '<', cursor);
                if open == usize::MAX {
                    break;
                }
                let close = find_or_max(line, '>', open);
                if close == usize::MAX {
                    break;
                }
                let first_after_open = open + 1;
                let name_search = line
                    .get(first_after_open..)
                    .and_then(|tail| tail.chars().next())
                    .map_or(line.len(), |character| {
                        first_after_open + character.len_utf8()
                    });
                let name_end = find_or_max(line, ' ', name_search)
                    .min(find_or_max(line, '/', name_search))
                    .min(find_or_max(line, '>', name_search));
                if open != cursor
                    && let Some(segment) = line.get(cursor..open)
                {
                    let active_color = color_stack.last().cloned().flatten();
                    parsed_parts.push(HtmlPart::Text {
                        line: line_index,
                        text: restore_special_characters(segment),
                        color: active_color,
                    });
                }
                let tag_name = line.get((open + 1)..name_end).unwrap_or("");
                if tag_name == "font" {
                    if let Some(color_unsafe) = quoted_value(line, name_end)
                        && is_six_digit_hex_code(color_unsafe)
                    {
                        color_stack.push(Some(String::from(color_unsafe)));
                    }
                } else if tag_name == "/font" {
                    if color_stack.len() > 1 {
                        color_stack.pop();
                    }
                } else if tag_name == "s"
                    && let Some(frame_text) = quoted_value(line, name_end)
                {
                    let frame_number = parse_int(frame_text);
                    if frame_number >= 1.0
                        && let Some(frame_id) = crate::atom::slot(frame_number)
                        && frame_id < STICKER_WIDTHS.len()
                    {
                        parsed_parts.push(HtmlPart::Sticker(frame_id));
                    }
                }
                cursor = close + 1;
            }
            let tail = line.get(cursor..).unwrap_or("");
            let active_color = color_stack.last().cloned().flatten();
            parsed_parts.push(HtmlPart::Text {
                line: line_index,
                text: restore_special_characters(tail),
                color: active_color,
            });
        }
        self.parts = Some(parsed_parts);
        self.trigger_updates_on_text_change
    }
}

/// Size conversion from the sticker atlas into the text line's units.
const STICKER_SCALE: f64 = 4.0;

/// One call to the stage's text renderer. The width it returns includes
/// the letter spacing and becomes the next run's horizontal position.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextRun<'field> {
    /// Literal text after tag parsing and entity replacement.
    pub text: &'field str,
    /// The field's CSS font.
    pub font: &'field str,
    /// The field's alignment.
    pub align: &'field str,
    /// Position within the field.
    pub position: (f64, f64),
    /// Color of the innermost active font tag, or the field color.
    pub color: &'field str,
    /// Pixels between letters.
    pub letter_spacing: f64,
}

/// Canvas and child-clip operations supplied by the display. Each host
/// represents one field and retains its graphics and sticker children.
pub trait TextGraphics {
    /// Clear the existing graphics or create them on the first update.
    fn clear_or_create(&mut self);
    /// Remove the last sticker child. Return false when none remain.
    fn remove_last_sticker(&mut self) -> bool;
    /// Whether this clip has active filters.
    fn has_filters(&self) -> bool;
    /// Merge and install the field's filters with the sprite cache enabled.
    fn set_merged_filter(&mut self);
    /// Write a run and return its advance in field units.
    fn write_text(&mut self, run: TextRun<'_>) -> f64;
    /// Append a sticker, set its scale and stop on `frame`. Return the
    /// vertical extent of its graphics in local units.
    fn add_sticker(&mut self, scale: (f64, f64), frame: usize) -> (f64, f64);
    /// Move the last sticker to the given top and left coordinates.
    fn position_sticker(&mut self, top: f64, left: f64);
    /// Apply the text-specific antialiasing pass to the completed canvas.
    fn antialias(&mut self);
}

impl TextField {
    /// Redraw the field after a text or color change. A sticker has no
    /// line number: only the next text part can advance to another line.
    pub fn update_graphics(&self, graphics: &mut impl TextGraphics, scale: (f64, f64)) {
        graphics.clear_or_create();
        while graphics.remove_last_sticker() {}
        let has_content = self
            .plain_text
            .as_ref()
            .is_some_and(|text| !text.is_empty())
            || self.parts.as_ref().is_some_and(|parts| !parts.is_empty());
        if has_content && graphics.has_filters() {
            graphics.set_merged_filter();
        }
        let mut run = TextRun {
            text: "",
            font: &self.font,
            align: &self.align,
            position: (0.0, 0.0),
            color: &self.color,
            letter_spacing: self.letter_spacing,
        };
        if let Some(text) = &self.plain_text {
            run.text = text;
            graphics.write_text(run);
        } else if let Some(parts) = &self.parts {
            let mut old_line = 0;
            for part in parts {
                match part {
                    HtmlPart::Sticker(frame) => {
                        if self.align == DEFAULT_ALIGN {
                            let (top, bottom) =
                                graphics.add_sticker((1.0 / scale.0, 1.0 / scale.1), *frame);
                            let (left, baseline) = run.position;
                            graphics.position_sticker(
                                baseline - self.line_height / 2.0 - (bottom - top) / 2.0,
                                left,
                            );
                            if let Some(Some(entry)) = STICKER_WIDTHS.get(*frame) {
                                run.position.0 += entry.width / scale.0 / STICKER_SCALE;
                            }
                        }
                    }
                    HtmlPart::Text { line, text, color } => {
                        if *line > old_line {
                            let distance =
                                crate::atom::index_value(*line - old_line).unwrap_or(f64::NAN);
                            run.position.1 += self.line_height * distance;
                            run.position.0 = 0.0;
                            old_line = *line;
                        }
                        run.text = text;
                        run.color = color
                            .as_deref()
                            .filter(|value| !value.is_empty())
                            .unwrap_or(&self.color);
                        run.position.0 += graphics.write_text(run);
                    }
                }
            }
        } else {
            return;
        }
        if self.use_flash_custom_antialias {
            graphics.antialias();
        }
    }
}
