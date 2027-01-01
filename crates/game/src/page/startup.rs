//! Page startup helpers, hash parameters, benchmark reporting, loading
//! progress ETA, debug lines and page-level event rules.
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use pb2_js_number::{js_ceil, js_floor, js_round};

/// Hash value the page restores on startup and on every `hashchange`.
pub const PAGE_HASH_MARKER: &str = "🕹";

/// Minimum ticks and renders in a level before the benchmark stats
/// emit a performance report (`30 * 7`).
const BENCHMARK_SAMPLES: f64 = 210.0;

/// Trace prefix before the serialized performance report.
const PERFORMANCE_REPORT_PREFIX: &str = "Sending performance report: ";

/// Default stroke color of a debug line.
pub const DEFAULT_DEBUG_LINE_COLOR: &str = "#33ff33";

/// Seconds in one minute, for the loading progress ETA label.
const SECONDS_PER_MINUTE: f64 = 60.0;

/// Milliseconds in one second.
const MILLISECONDS_PER_SECOND: f64 = 1000.0;

/// Minimum elapsed milliseconds before an ETA estimate is shown.
const ETA_START_DELAY_MS: f64 = 1000.0;

/// Milliseconds between ETA label updates.
const ETA_UPDATE_INTERVAL_MS: f64 = 500.0;

/// Percentage multiplier (`100`).
const PERCENT_SCALE: f64 = 100.0;

/// HTML tag names that keep the browser's default context menu.
const CONTEXT_MENU_TAGS: [&str; 2] = ["INPUT", "TEXTAREA"];

/// A parsed value of `location.hash`: a number where `isNaN(value)` is
/// false, else the decoded text.
#[derive(Debug, Clone, PartialEq)]
pub enum HashValue {
    /// Numeric hash parameter.
    Number(f64),
    /// Non-numeric text hash parameter.
    Text(String),
}

/// Percent-decode a URI component (`decodeURIComponent`); returns `None`
/// on malformed percent sequences or invalid UTF-8.
#[must_use]
pub fn decode_uri_component(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let byte = *bytes.get(index)?;
        if byte == b'%' {
            let high = hex_nibble(*bytes.get(index + 1)?)?;
            let low = hex_nibble(*bytes.get(index + 2)?)?;
            decoded.push((high << 4) | low);
            index += 3;
        } else {
            decoded.push(byte);
            index += 1;
        }
    }
    String::from_utf8(decoded).ok()
}

/// Hexadecimal digit value of one ASCII byte.
fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// Parse URL hash parameters (`key=value&...`, stripping a leading `#`
/// when present): pairs without exactly one `=` are skipped, keys and
/// values are percent-decoded, and values that convert to a non-NaN
/// number become [`HashValue::Number`]. A malformed escape throws and
/// aborts the entire parse (`None`), not just the offending pair.
#[must_use]
pub fn parse_hash_params(hash: &str) -> Option<Vec<(String, HashValue)>> {
    let mut trimmed = "";
    if hash.len() > 1 {
        trimmed = hash.strip_prefix('#').unwrap_or(hash);
    }
    if trimmed.is_empty() {
        return Some(Vec::new());
    }
    let mut params: Vec<(String, HashValue)> = Vec::new();
    for pair in trimmed.split('&') {
        let parts: Vec<&str> = pair.split('=').collect();
        if parts.len() != 2 {
            continue;
        }
        let Some(raw_key) = parts.first().copied() else {
            continue;
        };
        let Some(raw_value) = parts.get(1).copied() else {
            continue;
        };
        let key = decode_uri_component(raw_key)?;
        let text = decode_uri_component(raw_value)?;
        if key == crate::level_variables::PROTOTYPE_KEY {
            continue;
        }
        let numeric = crate::script_value::string_to_number(&text);
        let mut value = HashValue::Number(numeric);
        if numeric.is_nan() {
            value = HashValue::Text(text);
        }
        match params.iter_mut().find(|(existing, _)| *existing == key) {
            Some((_, kept)) => *kept = value,
            None => params.push((key, value)),
        }
    }
    Some(params)
}

/// Accumulator for the page's startup performance benchmark report
/// (`[tick_sum, render_sum, tick_count, render_count]`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BenchmarkStats {
    /// Active counters, `None` when not collecting or once reported.
    pub counters: Option<[f64; 4]>,
}

impl BenchmarkStats {
    /// Start or restart benchmark collection (`[0, 0, 0, 0]`).
    pub fn reset(&mut self) {
        self.counters = Some([0.0, 0.0, 0.0, 0.0]);
    }

    /// Record one tick duration while a level runs with all assets
    /// loaded; returns `(trace_line, json_payload)` once both tick and
    /// render counts exceed 210, clearing the counters.
    pub fn record_tick(
        &mut self,
        duration_ms: f64,
        canvas_size: (f64, f64),
        display_scale: f64,
    ) -> Option<(String, String)> {
        let [tick_sum, render_sum, tick_count, render_count] = self.counters.as_mut()?;
        *tick_sum += duration_ms;
        *tick_count += 1.0;
        if *tick_count > BENCHMARK_SAMPLES && *render_count > BENCHMARK_SAMPLES {
            let avg_tick = crate::number_text::number_to_string(*tick_sum / *tick_count);
            let avg_render = crate::number_text::number_to_string(*render_sum / *render_count);
            let (width, height) = canvas_size;
            let scaled_width =
                crate::number_text::number_to_string(js_round(width * display_scale));
            let scaled_height =
                crate::number_text::number_to_string(js_round(height * display_scale));
            let payload = format!("[{avg_tick},{avg_render},\"{scaled_width}x{scaled_height}\"]");
            let trace_line = format!("{PERFORMANCE_REPORT_PREFIX}{payload}");
            self.counters = None;
            return Some((trace_line, payload));
        }
        None
    }

    /// Record one render duration while a level runs with all assets
    /// loaded.
    pub fn record_render(&mut self, duration_ms: f64) {
        if let Some([_, render_sum, _, render_count]) = self.counters.as_mut() {
            *render_sum += duration_ms;
            *render_count += 1.0;
        }
    }
}

/// A timed debug overlay line queued when debug drawing is active.
#[derive(Debug, Clone, PartialEq)]
pub struct DebugLine {
    /// Start horizontal coordinate.
    pub start_horizontal: f64,
    /// Start vertical coordinate.
    pub start_vertical: f64,
    /// End horizontal coordinate.
    pub end_horizontal: f64,
    /// End vertical coordinate.
    pub end_vertical: f64,
    /// Expiration timestamp (`Date.now() + expiration`).
    pub expires_at: f64,
    /// CSS stroke color.
    pub color: String,
}

/// Queue of active debug lines drawn over the stage.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DebugLines {
    /// Lines waiting to expire.
    pub lines: Vec<DebugLine>,
}

impl DebugLines {
    /// Queue a line when `debug_enabled` is true.
    pub fn add(
        &mut self,
        debug_enabled: bool,
        now: f64,
        start: (f64, f64),
        end: (f64, f64),
        expiration: f64,
        color: &str,
    ) {
        if !debug_enabled {
            return;
        }
        let (start_horizontal, start_vertical) = start;
        let (end_horizontal, end_vertical) = end;
        self.lines.push(DebugLine {
            start_horizontal,
            start_vertical,
            end_horizontal,
            end_vertical,
            expires_at: now + expiration,
            color: String::from(color),
        });
    }

    /// Drop lines whose expiration has passed (`now > expires_at`).
    #[expect(
        clippy::neg_cmp_op_on_partial_ord,
        reason = "NaN expiration stays retained like !(now > expires_at)"
    )]
    pub fn prune(&mut self, now: f64) {
        self.lines.retain(|line| !(now > line.expires_at));
    }
}

/// Loading screen progress readout computed every 32 ms while assets
/// load.
#[derive(Debug, Clone, PartialEq)]
pub struct LoadingProgress {
    /// Whole completion percentage `floor(loaded / requested * 100)`.
    pub percent: f64,
    /// Updated ETA text when the 500 ms ETA interval elapsed after the
    /// first second, `None` otherwise.
    pub eta_text: Option<String>,
}

/// Compute loading screen percentage and optional ETA label, advancing
/// `next_eta_at` when an ETA is produced.
#[expect(clippy::float_cmp, reason = "Exact singular-unit checks (=== 1)")]
pub fn loading_progress(
    files_loaded: f64,
    files_requested: f64,
    started_at: f64,
    now: f64,
    next_eta_at: &mut f64,
) -> LoadingProgress {
    let ratio = files_loaded / files_requested;
    let percent = js_floor(ratio * PERCENT_SCALE);
    let mut eta_text = None;
    if now > *next_eta_at && files_loaded > 0.0 && now > started_at + ETA_START_DELAY_MS {
        *next_eta_at = now + ETA_UPDATE_INTERVAL_MS;
        let elapsed_seconds = (now - started_at) / MILLISECONDS_PER_SECOND;
        let total_seconds = js_ceil((1.0 - ratio) / (ratio / elapsed_seconds));
        let minutes = js_floor(total_seconds / SECONDS_PER_MINUTE);
        let seconds = total_seconds - minutes * SECONDS_PER_MINUTE;
        let seconds_text = crate::number_text::number_to_string(seconds);
        let mut seconds_part = format!("{seconds_text} seconds");
        if seconds == 1.0 {
            seconds_part = format!("{seconds_text} second");
        }
        if minutes > 0.0 {
            let minutes_text = crate::number_text::number_to_string(minutes);
            let mut minutes_part = format!("{minutes_text} minutes");
            if minutes == 1.0 {
                minutes_part = format!("{minutes_text} minute");
            }
            eta_text = Some(format!("{minutes_part} {seconds_part}"));
        } else {
            eta_text = Some(seconds_part);
        }
    }
    LoadingProgress { percent, eta_text }
}

/// Whether the browser's default context menu is prevented on `tag_name`.
#[must_use]
pub fn should_prevent_context_menu(tag_name: &str) -> bool {
    !CONTEXT_MENU_TAGS.contains(&tag_name)
}

/// Whether canvas image smoothing is enabled for `sprite_details`.
#[must_use]
pub fn image_smoothing_enabled(sprite_details: f64) -> bool {
    sprite_details != 0.0
}

/// The browser runs the loading indicator even while neither resource
/// promise has resolved.
const LOADING_INTERVAL_MS: f64 = 32.0;

/// Libraries and sprite sheets are requested in parallel. Each completion
/// belongs to one of these two promises, not to a file-count threshold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceGroup {
    /// Embedded library data.
    Library,
    /// Sprite sheets and their recognized parts.
    SpriteSheets,
}

/// Browser calls during page startup. Each invocation is synchronous;
/// resource completion comes back separately through [`Loading::loaded`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StartupAction {
    /// Initialize the serialization hooks on the page's save object.
    InitializeMultiplayer,
    /// Resolve the indicator elements and schedule its interval.
    StartIndicator(f64),
    /// Start one resource promise.
    Load(ResourceGroup),
    /// Cancel the interval and remove the loading display.
    RemoveIndicator,
    /// Initialize the audio context.
    InitializeAudio,
    /// Construct the stage clips from the loaded sprite sheets.
    InitializeClips,
    /// Register the game's repeating sound callbacks.
    RegisterSounds,
    /// Install the browser context menu handler.
    BindContextMenu,
    /// Register the two animation-frame callbacks, tick first.
    RequestFrames,
    /// Install the mouse, key, wheel and focus handlers.
    BindInput,
    /// Set the browser location fragment.
    SetHash(&'static str),
    /// Register the hash restoration callback.
    BindHashChange,
}

/// The part of startup kept alive across the two resource promises.
#[derive(Debug, Clone, PartialEq)]
pub struct Loading {
    started_at: f64,
    next_eta_at: f64,
    pending: Vec<ResourceGroup>,
}

impl Loading {
    /// Run the page's settings load and start both resource requests,
    /// without waiting for the earlier request before starting the other.
    pub fn begin(
        page: &mut crate::page::Page,
        host: &mut impl crate::page::PageHost,
        mut apply: impl FnMut(StartupAction),
    ) -> Self {
        crate::page::settings::load_settings(
            &mut page.save,
            &mut page.game.state,
            &mut page.settings,
        );
        apply(StartupAction::InitializeMultiplayer);
        let started_at = host.date_now();
        apply(StartupAction::StartIndicator(LOADING_INTERVAL_MS));
        let pending = alloc::vec![ResourceGroup::Library, ResourceGroup::SpriteSheets];
        for group in &pending {
            apply(StartupAction::Load(*group));
        }
        Self {
            started_at,
            next_eta_at: 0.0,
            pending,
        }
    }

    /// The loading interval has no further effect after it is cleared.
    pub fn progress(&mut self, loaded: f64, requested: f64, now: f64) -> Option<LoadingProgress> {
        if self.pending.is_empty() {
            return None;
        }
        Some(loading_progress(
            loaded,
            requested,
            self.started_at,
            now,
            &mut self.next_eta_at,
        ))
    }

    /// Resume after both resource promises have resolved. The two startup
    /// frames are entered in order; a stop in the first prevents the second.
    ///
    /// # Errors
    /// The first frame script that cannot run. The current timeline stops
    /// on the startup frame before executing its screen script.
    pub fn loaded(
        &mut self,
        group: ResourceGroup,
        page: &mut crate::page::Page,
        host: &mut impl crate::page::PageHost,
        inner_size: (f64, f64),
        mut apply: impl FnMut(StartupAction),
    ) -> Result<(), crate::page::PageStop> {
        use crate::main_timeline::FrameLabel;
        let Some(index) = self.pending.iter().position(|entry| *entry == group) else {
            return Ok(());
        };
        self.pending.remove(index);
        if !self.pending.is_empty() {
            return Ok(());
        }
        let _loaded_at = host.date_now();
        apply(StartupAction::RemoveIndicator);
        crate::page::input::resize(page, inner_size.0, inner_size.1);
        apply(StartupAction::InitializeAudio);
        apply(StartupAction::InitializeClips);
        apply(StartupAction::RegisterSounds);
        apply(StartupAction::BindContextMenu);
        crate::page::main_loop::start(page, host);
        apply(StartupAction::RequestFrames);
        apply(StartupAction::BindInput);
        apply(hash_changed());
        apply(StartupAction::BindHashChange);
        page.game.change_frame(FrameLabel::Startup, host)?;
        page.game.change_frame(FrameLabel::NamePrompt, host)
    }
}

/// Each location fragment change restores the marker, not the parameters
/// read from the incoming URL before loading.
#[must_use]
pub const fn hash_changed() -> StartupAction {
    StartupAction::SetHash(PAGE_HASH_MARKER)
}
