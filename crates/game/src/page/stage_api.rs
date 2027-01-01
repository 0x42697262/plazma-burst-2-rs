//! Display-layer primitives and runtime support types: angle conversions,
//! one-shot trace/throw filters, color and CSS filter transforms, 2D
//! geometry (`Rectangle`, `Matrix`, `Point`), cursor CSS state, URL
//! request/loader caching and validation, stage event identifiers, and
//! text/capability constants.
use crate::map_load::first_pass::skin_properties::{SkinValue, parse_json};
use crate::number_text::number_to_string;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::fmt::Write;

/// Radians per degree (`Math.PI / 180`).
pub const DEG_TO_RAD: f64 = core::f64::consts::PI / 180.0;

/// Degrees per radian (`180 / Math.PI`).
pub const RAD_TO_DEG: f64 = 180.0 / core::f64::consts::PI;

/// Error message thrown when setting `ColorTransform.color`.
pub const COLOR_SETTER_ERROR: &str = "Recreate graphics instead with proper color. Color transforms like this can't be cached anyway.";

/// SVG filter reference written to `ColorTransform::filter_cache`.
const SVG_FILTER_URL: &str = "url(#svg_filter)";

/// CSS filter value returned when no filter applies.
const NO_CSS_FILTER: &str = "none";

/// Divisors used by `AdjustColorFilter::to_css_filter` for contrast,
/// brightness and saturation.
const ADJUST_COLOR_DIVISORS: (f64, f64, f64) = (100.0, 110.0, 100.0);

/// Half factor applied to horizontal blur radius in CSS `blur(...)`.
const BLUR_CSS_SCALE: f64 = 0.5;

/// Default `TextFormat::size`.
pub const DEFAULT_TEXT_FORMAT_SIZE: f64 = 30.0;

/// Capabilities `playerType` constant.
pub const CAPABILITIES_PLAYER_TYPE: &str = "HTML5";

/// Capabilities `version` constant.
pub const CAPABILITIES_VERSION: &str = "Win 42,0";

/// HTTP methods accepted by `URLRequest`.
pub const URL_METHOD_GET: &str = "GET";

/// HTTP POST method constant.
pub const URL_METHOD_POST: &str = "POST";

/// Maximum concurrent `URLLoader` fetches before deferring by 200 ms.
pub const MAX_ACTIVE_LOADS: usize = 15;

/// Deferral delay in milliseconds when `active_loads > 15`.
pub const DEFERRED_LOAD_DELAY_MS: f64 = 200.0;

/// Initial `bytesTotal` on a fresh `URLLoader`.
pub const INITIAL_LOADER_BYTES_TOTAL: f64 = 3.0;

/// HTTP OK status code required before caching responses.
const HTTP_STATUS_OK: u16 = 200;

/// URL substring identifying custom-image cache requests.
const MIMAGE_CACHE_MARKER: &str = "mimage_cache";

/// URL substring identifying approval-only custom-image requests.
const APPROVED_STATUS_ONLY_MARKER: &str = "approved_status_only";

/// Approval text cached when `approved_status_only` is requested.
const APPROVED_YES: &str = "yes";

/// Reference error response whose length times four sets the minimum
/// cacheable payload size for custom-image responses.
const NOT_FOUND_REFERENCE: &str =
    "Image not found, was removed or exists but not yet approved for public use.";

/// Multiplier applied to [`NOT_FOUND_REFERENCE`] length for the minimum
/// cacheable custom-image payload size.
const MIN_CACHE_LENGTH_FACTOR: usize = 4;

/// URL protocol prefixes checked by `navigateToURL`.
const HTTP_PREFIX: &str = "http://";

/// HTTPS protocol prefix required by `navigateToURL`.
const HTTPS_PREFIX: &str = "https://";

/// Legacy HTTP origin exempted by `navigateToURL`.
const COOLBUDDY_ORIGIN: &str = "http://www.coolbuddy.com";

/// Prefix of the chat error shown for a rejected URL.
const INCORRECT_URL_PREFIX: &str = "Incorrect URL: ";

/// Text returned by `Event.IDToString` when no event matches the ID.
pub const UNKNOWN_EVENT_ID: &str = "THIS EVENT_ID DOES NOT EXIST";

/// Deduplicating logger for `traceOnce` and `throwOnce`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OnceLogger {
    /// Messages already logged by `traceOnce`.
    pub traced: Vec<String>,
    /// Messages already thrown by `throwOnce`.
    pub thrown: Vec<String>,
}

impl OnceLogger {
    /// `traceOnce(message)`: returns `true` the first time `message` is
    /// seen when `!is_compiled`, and `false` otherwise.
    pub fn trace_once(&mut self, is_compiled: bool, message: &str) -> bool {
        if is_compiled || self.traced.iter().any(|seen| seen == message) {
            return false;
        }
        self.traced.push(String::from(message));
        true
    }

    /// `throwOnce(message)`: returns `Err(message)` the first time
    /// `message` is seen when `!is_compiled`, and `Ok(())` otherwise.
    ///
    /// # Errors
    /// Returns the message string when a new uncompiled error is seen.
    pub fn throw_once(&mut self, is_compiled: bool, message: &str) -> Result<(), String> {
        if is_compiled || self.thrown.iter().any(|seen| seen == message) {
            return Ok(());
        }
        self.thrown.push(String::from(message));
        Err(String::from(message))
    }
}

/// RGBA multiplicative and additive color transform (`ColorTransform`).
#[derive(Debug, Clone, PartialEq)]
pub struct ColorTransform {
    /// Red multiplier.
    pub red_multiplier: f64,
    /// Green multiplier.
    pub green_multiplier: f64,
    /// Blue multiplier.
    pub blue_multiplier: f64,
    /// Alpha multiplier.
    pub alpha_multiplier: f64,
    /// Red offset.
    pub red_offset: f64,
    /// Green offset.
    pub green_offset: f64,
    /// Blue offset.
    pub blue_offset: f64,
    /// Alpha offset.
    pub alpha_offset: f64,
    /// Whether the cached CSS filter needs regenerating.
    pub needs_update: bool,
    /// Cached CSS filter string.
    pub filter_cache: String,
    /// Sprite-sheet quality version at which the cache was built.
    pub sprite_sheet_quality_version: f64,
    /// Whether the SVG `feColorMatrix` filter is active.
    pub use_svg_filter: bool,
    /// Additional CSS filter appended after the cached filter.
    pub extra_filter: String,
}

impl Default for ColorTransform {
    fn default() -> Self {
        Self::new((1.0, 1.0, 1.0, 1.0), (0.0, 0.0, 0.0, 0.0), 0.0)
    }
}

impl ColorTransform {
    /// Construct a `ColorTransform` with multipliers, offsets and
    /// current `sprite_sheet_quality_version`.
    #[must_use]
    pub const fn new(
        multipliers: (f64, f64, f64, f64),
        offsets: (f64, f64, f64, f64),
        quality_version: f64,
    ) -> Self {
        let (red_multiplier, green_multiplier, blue_multiplier, alpha_multiplier) = multipliers;
        let (red_offset, green_offset, blue_offset, alpha_offset) = offsets;
        Self {
            red_multiplier,
            green_multiplier,
            blue_multiplier,
            alpha_multiplier,
            red_offset,
            green_offset,
            blue_offset,
            alpha_offset,
            needs_update: true,
            filter_cache: String::new(),
            sprite_sheet_quality_version: quality_version,
            use_svg_filter: true,
            extra_filter: String::new(),
        }
    }

    /// `ColorTransform.prototype.clone`: copies multipliers, offsets,
    /// `filter_cache`, `use_svg_filter` and `extra_filter` (with
    /// `needs_update` reset to `true`).
    #[must_use]
    pub fn duplicate(&self, quality_version: f64) -> Self {
        let mut copy = Self::new(
            (
                self.red_multiplier,
                self.green_multiplier,
                self.blue_multiplier,
                self.alpha_multiplier,
            ),
            (
                self.red_offset,
                self.green_offset,
                self.blue_offset,
                self.alpha_offset,
            ),
            quality_version,
        );
        copy.filter_cache.clone_from(&self.filter_cache);
        copy.use_svg_filter = self.use_svg_filter;
        copy.extra_filter.clone_from(&self.extra_filter);
        copy
    }

    /// `set color`: always throws [`COLOR_SETTER_ERROR`].
    ///
    /// # Errors
    /// Always returns [`COLOR_SETTER_ERROR`].
    pub const fn set_color(&mut self, _value: f64) -> Result<(), &'static str> {
        Err(COLOR_SETTER_ERROR)
    }

    /// `toSVGFilter`: 20-element `feColorMatrix` values string joined
    /// with spaces.
    #[must_use]
    pub fn to_svg_filter(&self) -> String {
        let values = [
            self.red_multiplier,
            0.0,
            0.0,
            0.0,
            self.red_offset,
            0.0,
            self.green_multiplier,
            0.0,
            0.0,
            self.green_offset,
            0.0,
            0.0,
            self.blue_multiplier,
            0.0,
            self.blue_offset,
            0.0,
            0.0,
            0.0,
            self.alpha_multiplier,
            self.alpha_offset,
        ];
        values
            .iter()
            .map(|value| number_to_string(*value))
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// `toCSSFilter(use_cache)`: returns `(css_filter, updated_svg_values)`.
    #[expect(clippy::float_cmp, reason = "Exact version check (!==)")]
    pub fn to_css_filter(
        &mut self,
        global_quality_version: f64,
        use_cache: bool,
    ) -> (String, Option<String>) {
        if global_quality_version != self.sprite_sheet_quality_version {
            self.needs_update = true;
        }
        let mut svg_values = None;
        if self.needs_update || use_cache {
            self.needs_update = false;
            if self.use_svg_filter {
                svg_values = Some(self.to_svg_filter());
                self.filter_cache = String::from(SVG_FILTER_URL);
            } else {
                self.filter_cache.clear();
            }
        }
        let combined = format!("{}{}", self.filter_cache, self.extra_filter);
        if combined.is_empty() {
            return (String::from(NO_CSS_FILTER), svg_values);
        }
        (combined, svg_values)
    }
}

/// Wrapper around [`ColorTransform`] tracking whether a custom color
/// transform was assigned (`Transform`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DisplayTransform {
    /// Underlying color transform.
    pub color_transform: ColorTransform,
    /// Whether `colorTransform` has been set explicitly.
    pub use_color_transform: bool,
}

impl DisplayTransform {
    /// Assign `colorTransform` and mark it active.
    pub fn set_color_transform(&mut self, value: ColorTransform) {
        self.color_transform = value;
        self.use_color_transform = true;
    }

    /// `Transform.prototype.clone`.
    #[must_use]
    pub fn duplicate(&self, quality_version: f64) -> Self {
        Self {
            color_transform: self.color_transform.duplicate(quality_version),
            use_color_transform: self.use_color_transform,
        }
    }
}

/// CSS brightness, contrast, saturation and hue filter
/// (`AdjustColorFilter`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct AdjustColorFilter {
    /// Brightness adjustment (divided by 110).
    pub brightness: f64,
    /// Contrast adjustment (divided by 100).
    pub contrast: f64,
    /// Saturation adjustment (divided by 100).
    pub saturation: f64,
    /// Hue rotation in degrees.
    pub hue: f64,
}

impl AdjustColorFilter {
    /// Format active CSS filter functions in source order (contrast,
    /// brightness, saturate, hue-rotate).
    #[must_use]
    pub fn to_css_filter(&self) -> String {
        let (contrast_div, brightness_div, saturation_div) = ADJUST_COLOR_DIVISORS;
        let mut parts = Vec::new();
        if self.contrast != 0.0 {
            let factor = number_to_string(1.0 + self.contrast / contrast_div);
            parts.push(format!("contrast({factor})"));
        }
        if self.brightness != 0.0 {
            let factor = number_to_string(1.0 + self.brightness / brightness_div);
            parts.push(format!("brightness({factor})"));
        }
        if self.saturation != 0.0 {
            let factor = number_to_string(1.0 + self.saturation / saturation_div);
            parts.push(format!("saturate({factor})"));
        }
        if self.hue != 0.0 {
            let angle = number_to_string(self.hue);
            parts.push(format!("hue-rotate({angle}deg)"));
        }
        parts.join("")
    }

    /// Bounds extension of a base filter (`0`).
    #[must_use]
    pub const fn bounds_extension(&self) -> f64 {
        0.0
    }
}

/// Gaussian blur filter (`BlurFilter`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct BlurFilter {
    /// Horizontal blur radius.
    pub horizontal: f64,
    /// Vertical blur radius.
    pub vertical: f64,
}

impl BlurFilter {
    /// `blur(${0.5 * horizontal}px)`.
    #[must_use]
    pub fn to_css_filter(&self) -> String {
        let radius = number_to_string(BLUR_CSS_SCALE * self.horizontal);
        format!("blur({radius}px)")
    }

    /// Bounds extension (`horizontal`).
    #[must_use]
    pub const fn bounds_extension(&self) -> f64 {
        self.horizontal
    }
}

/// Axis-aligned rectangle (`Rectangle`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Rectangle {
    /// Left horizontal coordinate.
    pub horizontal: f64,
    /// Top vertical coordinate.
    pub vertical: f64,
    /// Width.
    pub width: f64,
    /// Height.
    pub height: f64,
}

/// 2D point (`Point`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Point {
    /// Horizontal coordinate.
    pub horizontal: f64,
    /// Vertical coordinate.
    pub vertical: f64,
}

/// 2D affine matrix (`Matrix`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Matrix {
    /// Horizontal scale.
    pub scale_horizontal: f64,
    /// Vertical skew.
    pub skew_vertical: f64,
    /// Horizontal skew.
    pub skew_horizontal: f64,
    /// Vertical scale.
    pub scale_vertical: f64,
    /// Horizontal translation.
    pub translate_horizontal: f64,
    /// Vertical translation.
    pub translate_vertical: f64,
}

impl Default for Matrix {
    fn default() -> Self {
        Self {
            scale_horizontal: 1.0,
            skew_vertical: 0.0,
            skew_horizontal: 0.0,
            scale_vertical: 1.0,
            translate_horizontal: 0.0,
            translate_vertical: 0.0,
        }
    }
}

impl Matrix {
    /// Add `(horizontal, vertical)` to translation.
    pub fn translate(&mut self, horizontal: f64, vertical: f64) {
        self.translate_horizontal += horizontal;
        self.translate_vertical += vertical;
    }

    /// Multiply diagonal scale entries by `(horizontal, vertical)`.
    pub fn scale(&mut self, horizontal: f64, vertical: f64) {
        self.scale_horizontal *= horizontal;
        self.scale_vertical *= vertical;
    }
}

/// Text format descriptor (`TextFormat`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextFormat {
    /// Font size in pixels (`30` by default).
    pub size: f64,
}

impl Default for TextFormat {
    fn default() -> Self {
        Self {
            size: DEFAULT_TEXT_FORMAT_SIZE,
        }
    }
}

/// Visibility state of the browser cursor (`Mouse`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MouseCursor {
    /// Whether the browser cursor is hidden.
    pub is_hidden: bool,
    /// Non-zero debug mode keeps the browser cursor visible.
    pub debug: f64,
}

impl MouseCursor {
    /// `Mouse.debug = value`: when truthy (non-zero, non-NaN), shows the
    /// cursor.
    pub fn set_debug(&mut self, value: f64) {
        self.debug = value;
        if value != 0.0 && !value.is_nan() {
            self.show();
        }
    }

    /// `Mouse.show()`: clears `is_hidden`; returns `true` when CSS needs
    /// updating.
    pub fn show(&mut self) -> bool {
        if self.is_hidden {
            self.is_hidden = false;
            return true;
        }
        false
    }

    /// `Mouse.hide()`: sets `is_hidden` unless debug is truthy; returns
    /// `true` when CSS needs updating.
    pub fn hide(&mut self) -> bool {
        if (self.debug != 0.0 && !self.debug.is_nan()) || self.is_hidden {
            return false;
        }
        self.is_hidden = true;
        true
    }

    /// CSS `cursor` value once the custom cursor sprite is loaded, or
    /// `None` if `SetCSS` must retry after 100 ms.
    #[must_use]
    pub const fn css_cursor(&self, cursor_sprite_loaded: bool) -> Option<&'static str> {
        if !cursor_sprite_loaded {
            return None;
        }
        if self.is_hidden {
            Some("none")
        } else {
            Some("")
        }
    }
}

/// A URL request (`URLRequest`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UrlRequest {
    /// Target URL.
    pub url: String,
    /// HTTP method (`"GET"` by default).
    pub method: String,
    /// Ordered request fields submitted when the method is POST.
    pub data: Vec<(String, String)>,
}

impl UrlRequest {
    /// Create a new `GET` request for `url`.
    #[must_use]
    pub fn new(url: &str) -> Self {
        Self {
            url: String::from(url),
            method: String::from(URL_METHOD_GET),
            data: Vec::new(),
        }
    }
}

/// Validate a URL for `navigateToURL`: allows `https://` URLs without
/// `http://`, or URLs containing `http://www.coolbuddy.com`.
///
/// # Errors
/// Returns `"Incorrect URL: <url>"` when the URL is rejected.
pub fn validate_navigate_url(request: &UrlRequest) -> Result<&str, String> {
    let url = request.url.as_str();
    let is_disallowed_scheme = url.contains(HTTP_PREFIX) || !url.contains(HTTPS_PREFIX);
    if is_disallowed_scheme && !url.contains(COOLBUDDY_ORIGIN) {
        return Err(format!("{INCORRECT_URL_PREFIX}{url}"));
    }
    Ok(url)
}

/// Shared static state of `URLLoader`: active fetch counter, load group
/// counter and session cache for `mimage_cache` responses.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UrlLoaderPool {
    /// Number of in-flight fetches (`URLLoader.active_loads`).
    pub active_loads: usize,
    /// Incremented to abort queued deferred loads
    /// (`URLLoader.load_group_counter`).
    pub load_group_counter: u64,
    /// Cached responses keyed by URL (`URLLoader.session_cache`).
    pub session_cache: Vec<(String, String)>,
}

impl UrlLoaderPool {
    /// `URLLoader.GiveUpOnPreviousLoadGroup()`.
    pub fn give_up_on_previous_load_group(&mut self) {
        self.load_group_counter = self.load_group_counter.wrapping_add(1);
    }

    /// Look up a cached response when the URL targets `mimage_cache`.
    #[must_use]
    pub fn lookup_cache(&self, url: &str) -> Option<&str> {
        if !url.contains(MIMAGE_CACHE_MARKER) {
            return None;
        }
        self.session_cache
            .iter()
            .find(|(key, _)| key == url)
            .map(|(_, value)| value.as_str())
    }

    /// Whether a new load must wait [`DEFERRED_LOAD_DELAY_MS`] ms before
    /// starting (`active_loads > 15`).
    #[must_use]
    pub const fn should_defer(&self) -> bool {
        self.active_loads > MAX_ACTIVE_LOADS
    }

    /// `URLLoader.prototype.AttemptCaching`: stores `body` in
    /// `session_cache` when `url` targets `mimage_cache`, `status == 200`,
    /// and the payload passes the approval or minimum-size check.
    pub fn attempt_caching(&mut self, url: &str, status: u16, body: &str) -> bool {
        if !url.contains(MIMAGE_CACHE_MARKER) || status != HTTP_STATUS_OK {
            return false;
        }
        let approved_only = url.contains(APPROVED_STATUS_ONLY_MARKER);
        if approved_only {
            if body != APPROVED_YES {
                return false;
            }
        } else {
            let min_length = NOT_FOUND_REFERENCE.len() * MIN_CACHE_LENGTH_FACTOR;
            if body.encode_utf16().count() < min_length {
                return false;
            }
        }
        match self.session_cache.iter_mut().find(|(key, _)| key == url) {
            Some((_, kept)) => *kept = String::from(body),
            None => self
                .session_cache
                .push((String::from(url), String::from(body))),
        }
        true
    }
}

/// Numeric stage event identifiers (`Event`, `IOErrorEvent`,
/// `SecurityErrorEvent`, `ProgressEvent`, `MouseEvent`, `KeyboardEvent`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageEventId {
    /// `Event.CLOSE` (1).
    Close = 1,
    /// `Event.CONNECT` (2).
    Connect = 2,
    /// `Event.SOUND_COMPLETE` (3).
    SoundComplete = 3,
    /// `Event.COMPLETE` (4).
    Complete = 4,
    /// `Event.ENTER_FRAME` (5).
    EnterFrame = 5,
    /// `Event.ACTIVATE` (6).
    Activate = 6,
    /// `Event.DEACTIVATE` (7).
    Deactivate = 7,
    /// `IOErrorEvent.IO_ERROR` (8).
    IoError = 8,
    /// `SecurityErrorEvent.SECURITY_ERROR` (9).
    SecurityError = 9,
    /// `ProgressEvent.SOCKET_DATA` (10).
    SocketData = 10,
    /// `MouseEvent.CLICK` (11).
    Click = 11,
    /// `MouseEvent.MOUSE_DOWN` (12).
    MouseDown = 12,
    /// `MouseEvent.RIGHT_MOUSE_DOWN` (13).
    RightMouseDown = 13,
    /// `MouseEvent.MOUSE_OVER` (14).
    MouseOver = 14,
    /// `MouseEvent.MOUSE_MOVE` (15).
    MouseMove = 15,
    /// `MouseEvent.MOUSE_UP` (16).
    MouseUp = 16,
    /// `MouseEvent.MOUSE_WHEEL` (17).
    MouseWheel = 17,
    /// `MouseEvent.MOUSE_OUT` (18).
    MouseOut = 18,
    /// `MouseEvent.MOUSE_UP_ANYWHERE` (19).
    MouseUpAnywhere = 19,
    /// `MouseEvent.MOUSE_MOVE_ANYWHERE` (20).
    MouseMoveAnywhere = 20,
    /// `KeyboardEvent.KEY_DOWN` (23).
    KeyDown = 23,
    /// `KeyboardEvent.KEY_UP` (24).
    KeyUp = 24,
}

impl StageEventId {
    /// `Event.IDToString(id)`: name of the event with numeric `id`, or
    /// [`UNKNOWN_EVENT_ID`] if none matches.
    #[must_use]
    pub const fn name_of(id: i32) -> &'static str {
        match id {
            1 => "CLOSE",
            2 => "CONNECT",
            3 => "SOUND_COMPLETE",
            4 => "COMPLETE",
            5 => "ENTER_FRAME",
            6 => "ACTIVATE",
            7 => "DEACTIVATE",
            8 => "IO_ERROR",
            9 => "SECURITY_ERROR",
            10 => "SOCKET_DATA",
            11 => "CLICK",
            12 => "MOUSE_DOWN",
            13 => "RIGHT_MOUSE_DOWN",
            14 => "MOUSE_OVER",
            15 => "MOUSE_MOVE",
            16 => "MOUSE_UP",
            17 => "MOUSE_WHEEL",
            18 => "MOUSE_OUT",
            19 => "MOUSE_UP_ANYWHERE",
            20 => "MOUSE_MOVE_ANYWHERE",
            23 => "KEY_DOWN",
            24 => "KEY_UP",
            _ => UNKNOWN_EVENT_ID,
        }
    }
}

/// `StageQuality` string constants.
pub const STAGE_QUALITY_LOW: &str = "low";

/// Medium stage quality constant.
pub const STAGE_QUALITY_MEDIUM: &str = "medium";

/// High stage quality constant.
pub const STAGE_QUALITY_HIGH: &str = "high";

/// Best stage quality constant.
pub const STAGE_QUALITY_BEST: &str = "best";

/// Default JSON object text used by `SharedObject.getLocal` when storage
/// holds no entry for a key.
const EMPTY_SHARED_OBJECT_JSON: &str = "{}";

/// Backing key-value store for `SharedObject.getLocal` (`localStorage`).
pub trait StorageHost {
    /// `localStorage.getItem(key)`.
    fn get_item(&self, key: &str) -> Option<String>;
    /// `localStorage.setItem(key, value)`.
    fn set_item(&mut self, key: &str, value: &str);
}

/// A `SharedObject` handle opened with [`SharedObject::get_local`].
#[derive(Debug, Clone, PartialEq)]
pub struct SharedObject {
    /// Storage key passed to `getLocal`.
    pub storage_name: String,
    /// The parsed `data` value, mutable until the next flush.
    pub data: SkinValue,
}

impl SharedObject {
    /// `SharedObject.getLocal(storage_name)`: parse the stored JSON,
    /// defaulting to an empty object only if the key is absent. `None`
    /// where the browser's JSON parser throws.
    #[must_use]
    pub fn get_local(storage_name: &str, host: &impl StorageHost) -> Option<Self> {
        let data_json = host
            .get_item(storage_name)
            .unwrap_or_else(|| String::from(EMPTY_SHARED_OBJECT_JSON));
        Some(Self {
            storage_name: String::from(storage_name),
            data: parse_json(&data_json)?,
        })
    }

    /// `so.flush()`: serialize the current data rather than the text
    /// originally loaded. Storage converts an undefined result to text.
    pub fn flush(&self, host: &mut impl StorageHost) {
        let stored = if self.data == SkinValue::Undefined {
            String::from("undefined")
        } else {
            json_text(&self.data)
        };
        host.set_item(&self.storage_name, &stored);
    }

    /// `so.clear()`: reset only the in-memory data.
    pub fn clear(&mut self) {
        self.data = SkinValue::Object(Vec::new());
    }
}

/// JSON escaping for keys and string values in local storage.
fn quoted(text: &str) -> String {
    let mut result = String::from("\"");
    for character in text.chars() {
        match character {
            '"' => result.push_str("\\\""),
            '\\' => result.push_str("\\\\"),
            '\n' => result.push_str("\\n"),
            '\r' => result.push_str("\\r"),
            '\t' => result.push_str("\\t"),
            '\u{8}' => result.push_str("\\b"),
            '\u{c}' => result.push_str("\\f"),
            control if control < ' ' => {
                let _ = write!(result, "\\u{:04x}", u32::from(control));
            }
            other => result.push(other),
        }
    }
    result.push('"');
    result
}

/// `JSON.stringify` of a saved value. Integer keys precede the other
/// object keys, which keep insertion order. Missing entries are omitted
/// in objects and become `null` in arrays.
fn json_text(value: &SkinValue) -> String {
    match value {
        SkinValue::Boolean(flag) => format!("{flag}"),
        SkinValue::Number(number) if number.is_finite() => number_to_string(*number),
        SkinValue::Undefined | SkinValue::Null | SkinValue::Number(_) => String::from("null"),
        SkinValue::Text(text) => quoted(text),
        SkinValue::Array(items) => {
            let entries: Vec<_> = items.iter().map(json_text).collect();
            format!("[{}]", entries.join(","))
        }
        SkinValue::Object(fields) => {
            let mut ordered: Vec<_> = fields
                .iter()
                .filter(|(_, item)| *item != SkinValue::Undefined)
                .collect();
            ordered.sort_by_key(|(name, _)| {
                name.parse::<u32>()
                    .ok()
                    .filter(|index| format!("{index}") == *name)
                    .unwrap_or(u32::MAX)
            });
            let entries: Vec<_> = ordered
                .into_iter()
                .map(|(name, item)| format!("{}:{}", quoted(name), json_text(item)))
                .collect();
            format!("{{{}}}", entries.join(","))
        }
    }
}

/// Outcome of `Loader.prototype.HandleData` after caching and image
/// decode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoaderOutcome {
    /// Image decoded cleanly: `bytesLoaded = bytesTotal` and `COMPLETE`
    /// fires.
    Complete,
    /// Image decode failed: `IO_ERROR` fires.
    IoError,
}

/// Image loader extending `URLLoader` (`Loader`).
#[derive(Debug, Clone, PartialEq)]
pub struct ImageLoader {
    /// Bytes loaded so far.
    pub bytes_loaded: f64,
    /// Expected total bytes (`3` initially).
    pub bytes_total: f64,
    /// Whether decoded image content is present (`content !== null`).
    pub has_content: bool,
}

impl Default for ImageLoader {
    fn default() -> Self {
        Self {
            bytes_loaded: 0.0,
            bytes_total: INITIAL_LOADER_BYTES_TOTAL,
            has_content: false,
        }
    }
}

impl ImageLoader {
    /// `Loader.prototype.HandleData`: caches uncached responses through
    /// `pool`, then settles with [`LoaderOutcome::Complete`] (updating
    /// `bytes_loaded` and `has_content`) or [`LoaderOutcome::IoError`].
    pub fn handle_data(
        &mut self,
        pool: &mut UrlLoaderPool,
        url_hint: &str,
        status: u16,
        body: &str,
        is_cached: bool,
        decoded_ok: bool,
    ) -> LoaderOutcome {
        if !is_cached {
            pool.attempt_caching(url_hint, status, body);
        }
        if decoded_ok {
            self.has_content = true;
            self.bytes_loaded = self.bytes_total;
            return LoaderOutcome::Complete;
        }
        LoaderOutcome::IoError
    }
}

/// Width and height of a water clip's filled rectangle.
pub const WATER_RECT_SIZE: f64 = 100.0;

/// Water clip blend mode selected on frame changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaterBlend {
    /// `Blending.OVERLAY`.
    Overlay,
    /// `Blending.MULTIPLY`.
    Multiply,
}

/// Fill color and blend mode of one water clip frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WaterFrameStyle {
    /// CSS fill color string.
    pub color: &'static str,
    /// Blend mode applied to the water clip.
    pub blend: WaterBlend,
}

/// Frame 1 (acid) water fill color.
const WATER_COLOR_ACID: &str = "#91fa0c";

/// Frame 2 (water) fill color.
const WATER_COLOR_WATER: &str = "#CBE6EE";

/// Frame 3 (bright overlay) fill color.
const WATER_COLOR_BRIGHT: &str = "#ffffffcc";

/// Fill color and blend mode of a `water` clip at `frame` (1, 2 or 3).
#[must_use]
#[expect(
    clippy::float_cmp,
    reason = "The original switches on frame numbers 1, 2, 3"
)]
pub fn water_frame_style(frame: f64) -> Option<WaterFrameStyle> {
    if frame == 1.0 {
        return Some(WaterFrameStyle {
            color: WATER_COLOR_ACID,
            blend: WaterBlend::Overlay,
        });
    }
    if frame == 2.0 {
        return Some(WaterFrameStyle {
            color: WATER_COLOR_WATER,
            blend: WaterBlend::Multiply,
        });
    }
    if frame == 3.0 {
        return Some(WaterFrameStyle {
            color: WATER_COLOR_BRIGHT,
            blend: WaterBlend::Overlay,
        });
    }
    None
}

/// Audio backend notification after a transform property changes.
type SoundUpdate = dyn Fn(&crate::gravitator_sound::SoundTransform) + Send + Sync;

/// A listener's identity is its shared handle. Distinct closures with
/// the same code may capture different channels.
#[derive(Clone)]
pub struct SoundListener(Arc<SoundUpdate>);

impl SoundListener {
    /// Bind one audio channel's update callback.
    pub fn new(
        callback: impl Fn(&crate::gravitator_sound::SoundTransform) + Send + Sync + 'static,
    ) -> Self {
        Self(Arc::new(callback))
    }
}

impl core::fmt::Debug for SoundListener {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.write_str("SoundListener")
    }
}

/// Proxied sound transform matching the page's `SoundTransform` class:
/// each setter updates its backing field before calling every listener
/// in registration order.
#[derive(Debug, Clone)]
pub struct SoundTransformProxy {
    /// Underlying volume and stereo pan values.
    pub inner: crate::gravitator_sound::SoundTransform,
    /// Callbacks registered by the audio backend, in order.
    callbacks: Vec<SoundListener>,
}

impl Default for SoundTransformProxy {
    fn default() -> Self {
        Self::new(1.0)
    }
}

impl SoundTransformProxy {
    /// Construct a `SoundTransform` with initial `volume` and identity
    /// stereo routing.
    #[must_use]
    pub fn new(volume: f64) -> Self {
        Self {
            inner: crate::gravitator_sound::SoundTransform::new(volume),
            callbacks: Vec::new(),
        }
    }

    /// Attach a channel once, preserving the insertion order of the set.
    pub fn subscribe(&mut self, listener: SoundListener) {
        if !self
            .callbacks
            .iter()
            .any(|entry| Arc::ptr_eq(&entry.0, &listener.0))
        {
            self.callbacks.push(listener);
        }
    }

    /// Detach just the given channel.
    pub fn unsubscribe(&mut self, listener: &SoundListener) {
        self.callbacks
            .retain(|entry| !Arc::ptr_eq(&entry.0, &listener.0));
    }

    /// Notify all registered proxied callbacks (`_UpdateProxiedObject`).
    pub fn update_proxied_object(&mut self) {
        for callback in &self.callbacks {
            (callback.0)(&self.inner);
        }
    }

    /// Set `volume` and notify proxied callbacks.
    pub fn set_volume(&mut self, value: f64) {
        self.inner.volume = value;
        self.update_proxied_object();
    }

    /// Set `leftToLeft` and notify proxied callbacks.
    pub fn set_left_to_left(&mut self, value: f64) {
        self.inner.left_to_left = value;
        self.update_proxied_object();
    }

    /// Set `leftToRight` and notify proxied callbacks.
    pub fn set_left_to_right(&mut self, value: f64) {
        self.inner.left_to_right = value;
        self.update_proxied_object();
    }

    /// Set `rightToLeft` and notify proxied callbacks.
    pub fn set_right_to_left(&mut self, value: f64) {
        self.inner.right_to_left = value;
        self.update_proxied_object();
    }

    /// Set `rightToRight` and notify proxied callbacks.
    pub fn set_right_to_right(&mut self, value: f64) {
        self.inner.right_to_right = value;
        self.update_proxied_object();
    }

    /// `SoundTransform.prototype.clone`: copies volume and all four pan
    /// channels with an empty callback set.
    #[must_use]
    pub fn duplicate(&self) -> Self {
        let mut copy = Self::new(self.inner.volume);
        copy.set_left_to_left(self.inner.left_to_left);
        copy.set_left_to_right(self.inner.left_to_right);
        copy.set_right_to_left(self.inner.right_to_left);
        copy.set_right_to_right(self.inner.right_to_right);
        copy
    }
}

/// A playback channel with its own transform and one callback per event.
/// The host owns callback identities, not copies of their function bodies.
#[derive(Debug, Clone)]
pub struct PlaybackInstance {
    /// Cloned sound transform.
    pub sound_transform: SoundTransformProxy,
    /// Event IDs and host callback identities in registration order.
    pub callbacks: Vec<(i32, u64)>,
}

impl PlaybackInstance {
    /// `new PlaybackInstance(soundTransform)`.
    #[must_use]
    pub fn new(sound_transform: &SoundTransformProxy) -> Self {
        Self {
            sound_transform: sound_transform.duplicate(),
            callbacks: Vec::new(),
        }
    }

    /// `addEventListener(event_id, callback)`.
    pub fn add_event_listener(&mut self, event_id: i32, callback: u64) {
        if let Some((_, previous)) = self.callbacks.iter_mut().find(|entry| entry.0 == event_id) {
            *previous = callback;
        } else {
            self.callbacks.push((event_id, callback));
        }
    }

    /// The channel's own `stop()` has an empty body and leaves its
    /// transform and callbacks untouched.
    pub const fn stop(&mut self) {}
}

/// Default missing-image `BitmapData` side length (`2`).
pub const MISSING_IMAGE_SIDE: usize = 2;

/// Default missing-image fill color (`#FF000066`).
pub const MISSING_IMAGE_COLOR: &str = "#FF000066";

/// RGBA byte count per pixel.
const RGBA_STRIDE: usize = 4;

/// Maximum byte value in an RGBA channel.
const MAX_CHANNEL_VALUE: f64 = 255.0;

/// Offscreen RGBA pixel buffer modeling `BitmapData`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BitmapData {
    /// Width in pixels.
    pub width: usize,
    /// Height in pixels.
    pub height: usize,
    /// Whether the buffer is still allocated (`false` after `dispose`).
    pub is_live: bool,
    /// Interleaved RGBA bytes (`width * height * 4`).
    pub pixels: Vec<u8>,
}

impl BitmapData {
    /// Construct a live `BitmapData` filled with `fill_rgba`.
    #[must_use]
    pub fn new(width: usize, height: usize, fill_rgba: [u8; 4]) -> Self {
        let pixel_count = width.saturating_mul(height);
        let mut pixels = Vec::with_capacity(pixel_count.saturating_mul(RGBA_STRIDE));
        for _ in 0..pixel_count {
            pixels.extend_from_slice(&fill_rgba);
        }
        Self {
            width,
            height,
            is_live: true,
            pixels,
        }
    }

    /// `BitmapData.GetMissingImageBitmapData()`: 2×2 buffer filled with
    /// `#FF000066` (`[255, 0, 0, 102]`).
    #[must_use]
    pub fn missing_image() -> Self {
        Self::new(
            MISSING_IMAGE_SIDE,
            MISSING_IMAGE_SIDE,
            [0xff, 0x00, 0x00, 0x66],
        )
    }

    /// `get rect`: `Rectangle(0, 0, width, height)`.
    #[must_use]
    pub fn rect(&self) -> Rectangle {
        let width = crate::atom::index_value(self.width).unwrap_or(0.0);
        let height = crate::atom::index_value(self.height).unwrap_or(0.0);
        Rectangle {
            horizontal: 0.0,
            vertical: 0.0,
            width,
            height,
        }
    }

    /// `dispose()`: releases pixel storage.
    pub fn dispose(&mut self) {
        self.is_live = false;
        self.pixels.clear();
    }

    /// `replaceContentWith(other)`: resizes and copies `other`'s pixels.
    pub fn replace_content_with(&mut self, other: &Self) {
        self.width = other.width;
        self.height = other.height;
        self.is_live = other.is_live;
        self.pixels.clone_from(&other.pixels);
    }

    /// `BitmapData.prototype.colorTransform`: transforms every pixel's
    /// alpha byte by `alpha * alpha_multiplier + alpha_offset`, clamped
    /// and rounded to `Uint8ClampedArray` semantics.
    pub fn apply_color_transform(&mut self, transform: &ColorTransform) {
        for chunk in self.pixels.chunks_exact_mut(RGBA_STRIDE) {
            if let Some(alpha) = chunk.get_mut(3) {
                let raw = f64::from(*alpha) * transform.alpha_multiplier + transform.alpha_offset;
                *alpha = clamp_u8_channel(raw);
            }
        }
    }
}

/// Convert `value` using ECMAScript `ToUint8Clamp` (ties to even,
/// clamped to `[0, 255]`, NaN -> 0).
#[expect(
    clippy::float_cmp,
    reason = "ECMAScript ToUint8Clamp exact half-to-even check"
)]
fn clamp_u8_channel(value: f64) -> u8 {
    if value.is_nan() || value <= 0.0 {
        return 0;
    }
    if value >= MAX_CHANNEL_VALUE {
        return u8::MAX;
    }
    let floored = pb2_js_number::js_floor(value);
    let mut rounded = floored;
    let fraction = value - floored;
    if fraction > 0.5 || (fraction == 0.5 && floored % 2.0 != 0.0) {
        rounded = floored + 1.0;
    }
    u8::try_from(pb2_js_number::to_int32(rounded)).unwrap_or(u8::MAX)
}

/// Sequential resource-name generator (`UUID_counter` /
/// `GetResourceName`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ResourceNamer {
    /// Next resource identifier (`UUID_counter`).
    pub next_id: u64,
}

impl ResourceNamer {
    /// A context keeps its first resource number across repeated lookups.
    pub fn next_name(&mut self, context_id: &mut Option<u64>) -> String {
        let assigned = context_id.get_or_insert_with(|| {
            let assigned = self.next_id;
            self.next_id = self.next_id.wrapping_add(1);
            assigned
        });
        format!("[ resource {assigned} ]")
    }
}
