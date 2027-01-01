//! The page's integrity guard and periodic scan: records non-native
//! functions of the page and multiplayer class alongside the identities
//! of 23 watched game arrays, then every 300 milliseconds steps through
//! them and the protected array snapshots to detect tampering, report it
//! on the main connection and reload the page.
use crate::contact::{Event, Events, State};
use crate::map_load::level::Level;
use crate::multiplayer::connection::send;
use crate::multiplayer::{MessageType, NetworkClock, SendPart};
use crate::site::Site;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// Base64 encoding of the game author's login name, exempted from the
/// live-site scan check.
const AUTHOR_BASE64: &str = "RXJpYyBHdXJ0";

/// Substring in the page URL that identifies the live hosted path.
const LIVE_URL_SUBSTRING: &str = "/h5/";

/// Substring marking a host-provided native function, excluded from the
/// watched function list.
const NATIVE_CODE_MARKER: &str = "[native code]";

/// Expected value of the page path marker checked at the end of each
/// scan pass.
pub const EXPECTED_PATH_MARKER: &str = "/PB2HTML5/";

/// Milliseconds that must elapse after the last scan step before a new
/// scan pass starts.
const SCAN_INTERVAL_MS: f64 = 300.0;

/// Milliseconds before reloading the page after reporting a tamper hit.
const TAMPER_RELOAD_DELAY_MS: f64 = 300.0;

/// Maximum UTF-16 code units included from each function source in a
/// tamper report detail.
const SOURCE_PREVIEW_UNITS: usize = 50;

/// Tamper reason codes sent with the report message: reference identity
/// mismatch, function source mismatch, and protected array mismatch.
const TAMPER_REASONS: (f64, f64, f64) = (1.0, 2.0, 3.0);

/// Initial detail value before any tamper hit is recorded.
const NO_TAMPER_DETAIL: f64 = -1.0;

/// Standard Base64 alphabet for Latin-1 `btoa`.
const BASE64_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Padding character for Base64 encoding.
const BASE64_PAD: u8 = b'=';

/// Six-bit mask for one Base64 alphabet index.
const BASE64_MASK: u32 = 0x3f;

/// Which scope a watched function belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatchScope {
    /// Global scope (`globalThis`).
    Global,
    /// Multiplayer class object.
    Multiplayer,
}

/// One of the 23 game arrays whose reference identity the guard records
/// at setup and compares on each scan pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatchedReference {
    /// `skin_model`.
    SkinModel,
    /// `skin_color_head`.
    SkinColorHead,
    /// `skin_color_body`.
    SkinColorBody,
    /// `skin_color_arms`.
    SkinColorArms,
    /// `skin_color_legs`.
    SkinColorLegs,
    /// `boxx`.
    BoxHorizontal,
    /// `boxy`.
    BoxVertical,
    /// `boxw`.
    BoxWidth,
    /// `boxh`.
    BoxHeight,
    /// `pushx`.
    PusherHorizontal,
    /// `pushy`.
    PusherVertical,
    /// `pushtox`.
    PusherSpeedHorizontal,
    /// `pushtoy`.
    PusherSpeedVertical,
    /// `pushstab`.
    PusherStability,
    /// `pushdamage`.
    PusherDamage,
    /// `pushw`.
    PusherWidth,
    /// `pushh`.
    PusherHeight,
    /// `wax`.
    WaterHorizontal,
    /// `way`.
    WaterVertical,
    /// `waw`.
    WaterWidth,
    /// `wah`.
    WaterHeight,
    /// `wadamage`.
    WaterDamage,
    /// `wa_friction`.
    WaterFriction,
}

impl WatchedReference {
    /// All 23 watched array references, in registration order.
    pub const ALL: [Self; 23] = [
        Self::SkinModel,
        Self::SkinColorHead,
        Self::SkinColorBody,
        Self::SkinColorArms,
        Self::SkinColorLegs,
        Self::BoxHorizontal,
        Self::BoxVertical,
        Self::BoxWidth,
        Self::BoxHeight,
        Self::PusherHorizontal,
        Self::PusherVertical,
        Self::PusherSpeedHorizontal,
        Self::PusherSpeedVertical,
        Self::PusherStability,
        Self::PusherDamage,
        Self::PusherWidth,
        Self::PusherHeight,
        Self::WaterHorizontal,
        Self::WaterVertical,
        Self::WaterWidth,
        Self::WaterHeight,
        Self::WaterDamage,
        Self::WaterFriction,
    ];
}

/// An entry watched by the integrity guard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WatchedEntry {
    /// A non-native function on a watched scope, compared by its source
    /// text.
    Function {
        /// Which scope owns the property.
        scope: WatchScope,
        /// Property name on the scope.
        property: String,
        /// Captured `Function.prototype.toString()` text.
        source: String,
    },
    /// A watched array reference, compared by identity token.
    Reference {
        /// Which watched array this entry tracks.
        target: WatchedReference,
        /// Identity token captured at setup time.
        identity: u64,
    },
}

/// A protected array and its cloned snapshot, checked one array per
/// scan step.
#[derive(Debug, Clone, PartialEq)]
pub struct ProtectedArray {
    /// Snapshot values captured when the protected arrays were closed.
    pub snapshot: Vec<f64>,
    /// Live array values read during the scan.
    pub live: Vec<f64>,
}

/// Result of one protected-array scan step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProtectedStep {
    /// Current array matched and more remain in the pass.
    More,
    /// Current array matched and the cursor wrapped back to 0.
    PassComplete,
    /// Current array differed from its snapshot.
    Mismatch,
}

/// Detail payload attached to a tamper report.
#[derive(Debug, Clone, PartialEq)]
pub enum TamperDetail {
    /// Numeric index of the mismatched entry or protected array.
    Index(f64),
    /// Formatted mismatch string `"index/expected_prefix/actual_prefix"`.
    Text(String),
}

/// Action the page guard asks the host to perform after a scan pass.
#[derive(Debug, Clone, PartialEq)]
pub enum GuardAction {
    /// Reload the page after the given delay in milliseconds.
    ReloadAfter(f64),
    /// Trigger the anti-tamper corruption handler and reload
    /// immediately.
    CorruptAndReloadNow,
}

/// Live view of watched functions and reference identities supplied by
/// the host during setup and scanning.
pub trait GuardView: core::fmt::Debug {
    /// All enumerable function properties on `scope` as `(property,
    /// to_string)` pairs, in enumeration order.
    fn scope_functions(&self, scope: WatchScope) -> Vec<(String, String)>;
    /// Current `toString()` of `scope[property]`, `None` if no longer a
    /// string.
    fn function_source(&self, scope: WatchScope, property: &str) -> Option<String>;
    /// Current object identity token for `target`.
    fn reference_identity(&self, target: WatchedReference) -> u64;
}

/// State of the page's integrity guard.
#[derive(Debug, Clone, PartialEq)]
pub struct PageGuard {
    /// Whether `window.onload` has already run the initial setup.
    pub loaded: bool,
    /// Whether the setup function is still available to `restart`
    /// (`false` once a quick load restarts it).
    pub can_setup: bool,
    /// Watched functions and array references.
    pub entries: Vec<WatchedEntry>,
    /// Cursor into [`PageGuard::entries`].
    pub scan_index: usize,
    /// Timestamp (`Date.now()`) of the last scan step, or `f64::INFINITY`
    /// once tampering was detected.
    pub last_scan: f64,
    /// Cached check of whether the page is running on the live hosted
    /// path under a non-author login; `None` until the first scan.
    pub is_live_site: Option<bool>,
    /// Whether the build is compiled (`isCompiled`).
    pub is_compiled: bool,
    /// Value of the path marker checked on every scan pass.
    pub path_marker: String,
    /// Protected array snapshots checked after the watched entries.
    pub protected_arrays: Vec<ProtectedArray>,
    /// Cursor into [`PageGuard::protected_arrays`].
    pub protected_index: usize,
}

impl Default for PageGuard {
    fn default() -> Self {
        Self {
            loaded: false,
            can_setup: true,
            entries: Vec::new(),
            scan_index: 0,
            last_scan: 0.0,
            is_live_site: None,
            is_compiled: false,
            path_marker: String::from(EXPECTED_PATH_MARKER),
            protected_arrays: Vec::new(),
            protected_index: 0,
        }
    }
}

/// Encode a Latin-1 text using standard Base64 (`btoa`); returns `None`
/// if any character code exceeds 255.
#[must_use]
pub fn base64_latin1(input: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(input.len());
    for unit in input.chars() {
        let code = u32::from(unit);
        let byte = u8::try_from(code).ok()?;
        bytes.push(byte);
    }
    let mut output = Vec::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let first = chunk.first().copied().unwrap_or(0);
        let second = chunk.get(1).copied().unwrap_or(0);
        let third = chunk.get(2).copied().unwrap_or(0);
        let bits = (u32::from(first) << 16) | (u32::from(second) << 8) | u32::from(third);
        let index_0 = usize::try_from((bits >> 18) & BASE64_MASK).ok()?;
        let index_1 = usize::try_from((bits >> 12) & BASE64_MASK).ok()?;
        let index_2 = usize::try_from((bits >> 6) & BASE64_MASK).ok()?;
        let index_3 = usize::try_from(bits & BASE64_MASK).ok()?;
        output.push(*BASE64_ALPHABET.get(index_0)?);
        output.push(*BASE64_ALPHABET.get(index_1)?);
        if chunk.len() > 1 {
            output.push(*BASE64_ALPHABET.get(index_2)?);
        } else {
            output.push(BASE64_PAD);
        }
        if chunk.len() > 2 {
            output.push(*BASE64_ALPHABET.get(index_3)?);
        } else {
            output.push(BASE64_PAD);
        }
    }
    String::from_utf8(output).ok()
}

/// First `limit` UTF-16 code units of `text`, matching `substring(0, 50)`.
fn utf16_prefix(text: &str, limit: usize) -> String {
    let mut units = 0;
    let mut end = 0;
    for (offset, character) in text.char_indices() {
        let width = character.len_utf16();
        if units + width > limit {
            break;
        }
        units += width;
        end = offset + character.len_utf8();
    }
    String::from(text.get(..end).unwrap_or(text))
}

/// Element-wise comparison of two numeric arrays (exact `===` per entry
/// and equal length).
#[expect(clippy::float_cmp, reason = "The original compares entries with ===")]
fn arrays_equal(first: &[f64], second: &[f64]) -> bool {
    if first.len() != second.len() {
        return false;
    }
    first
        .iter()
        .zip(second.iter())
        .all(|(left, right)| left == right || (left.is_nan() && right.is_nan()))
}

impl PageGuard {
    /// `window.onload`: clears the one-shot load hook and runs
    /// [`PageGuard::setup`].
    pub fn on_load(&mut self, is_compiled: bool, view: &(impl GuardView + ?Sized), now: f64) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        self.setup(is_compiled, view, now);
    }

    /// Capture non-native functions of both watched scopes and the 23
    /// watched array identities, and reset the scan cursor and clock.
    pub fn setup(&mut self, is_compiled: bool, view: &(impl GuardView + ?Sized), now: f64) {
        self.can_setup = false;
        self.entries.clear();
        self.scan_index = 0;
        self.last_scan = now;
        self.is_live_site = None;
        self.is_compiled = is_compiled;
        for scope in [WatchScope::Global, WatchScope::Multiplayer] {
            for (property, source) in view.scope_functions(scope) {
                if !source.contains(NATIVE_CODE_MARKER) {
                    self.entries.push(WatchedEntry::Function {
                        scope,
                        property,
                        source,
                    });
                }
            }
        }
        for target in WatchedReference::ALL {
            self.entries.push(WatchedEntry::Reference {
                target,
                identity: view.reference_identity(target),
            });
        }
    }

    /// Close open protected arrays by cloning every live array into its
    /// snapshot (`close_protected_arrays`).
    pub fn close_protected_arrays(&mut self, level: &mut Level, events: &mut Events) {
        if level.protected_arrays_open {
            level.protected_arrays_open = false;
            for entry in &mut self.protected_arrays {
                entry.snapshot = entry.live.clone();
            }
            events.push(Event::TamperSnapshot);
        }
    }

    /// Check one protected array against its snapshot and advance the
    /// protected-array cursor.
    pub fn step_protected_arrays(
        &mut self,
        level: &mut Level,
        events: &mut Events,
    ) -> ProtectedStep {
        self.close_protected_arrays(level, events);
        let Some(entry) = self.protected_arrays.get(self.protected_index) else {
            return ProtectedStep::PassComplete;
        };
        if !arrays_equal(&entry.snapshot, &entry.live) {
            return ProtectedStep::Mismatch;
        }
        self.protected_index += 1;
        if self.protected_index >= self.protected_arrays.len() {
            self.protected_index = 0;
            return ProtectedStep::PassComplete;
        }
        ProtectedStep::More
    }

    /// Run one periodic integrity scan at the end of a tick.
    ///
    /// Returns any host reload/corruption actions requested during this
    /// scan pass.
    ///
    /// # Errors
    /// The login is not Latin-1, a watched property no longer has a
    /// source, or the network could not send the report.
    pub fn scan(
        &mut self,
        state: &mut State,
        level: &mut Level,
        events: &mut Events,
        location_href: &str,
        view: &(impl GuardView + ?Sized),
        clock: &mut impl NetworkClock,
    ) -> Result<Vec<GuardAction>, Site> {
        let mut actions = Vec::new();
        if self.is_live_site.is_none() {
            self.is_live_site = Some(false);
            let encoded_login = base64_latin1(&state.main_timeline.load_input.login_name)
                .ok_or(Site::GuardLogin)?;
            let is_non_author = encoded_login != AUTHOR_BASE64;
            self.is_live_site = Some(is_non_author && location_href.contains(LIVE_URL_SUBSTRING));
        }
        let is_live = self.is_live_site == Some(true);
        if !(self.is_compiled || is_live && state.mp_mode) {
            return Ok(actions);
        }
        let started = clock.date_now();
        let is_due = started > self.last_scan + SCAN_INTERVAL_MS;
        if !is_due {
            return Ok(actions);
        }
        let (reason_ref, reason_fn, reason_array) = TAMPER_REASONS;
        let mut tampered = false;
        let mut reason = 0.0;
        let mut detail = TamperDetail::Index(NO_TAMPER_DETAIL);
        if !self.entries.is_empty() {
            loop {
                let step_time = clock.date_now();
                if step_time > started {
                    break;
                }
                self.last_scan = step_time;
                let entry_index = self.scan_index % self.entries.len();
                let current_position =
                    crate::atom::index_value(self.scan_index).unwrap_or(f64::NAN);
                if let Some(entry) = self.entries.get(entry_index) {
                    match entry {
                        WatchedEntry::Reference { target, identity } => {
                            if *identity != view.reference_identity(*target) {
                                tampered = true;
                                reason = reason_ref;
                                detail = TamperDetail::Index(current_position);
                            }
                        }
                        WatchedEntry::Function {
                            scope,
                            property,
                            source,
                        } => {
                            let actual = view
                                .function_source(*scope, property)
                                .ok_or(Site::GuardFunction)?;
                            if actual != *source {
                                tampered = true;
                                reason = reason_fn;
                                let expected_head = utf16_prefix(source, SOURCE_PREVIEW_UNITS);
                                let actual_head = utf16_prefix(&actual, SOURCE_PREVIEW_UNITS);
                                let index_text =
                                    crate::number_text::number_to_string(current_position);
                                detail = TamperDetail::Text(format!(
                                    "{index_text}/{expected_head}/{actual_head}"
                                ));
                            }
                        }
                    }
                }
                if tampered {
                    break;
                }
                self.scan_index += 1;
                if self.scan_index >= self.entries.len() {
                    self.scan_index = 0;
                    break;
                }
            }
        }
        loop {
            let step_time = clock.date_now();
            if step_time > started {
                break;
            }
            self.last_scan = step_time;
            let step = self.step_protected_arrays(level, events);
            if step == ProtectedStep::Mismatch && !tampered {
                tampered = true;
                reason = reason_array;
                detail = TamperDetail::Index(
                    crate::atom::index_value(self.protected_index).unwrap_or(f64::NAN),
                );
            }
            if step == ProtectedStep::PassComplete {
                break;
            }
        }
        if tampered {
            if let Some(main_index) = state.multiplayer.main_connection {
                let detail_part = match &detail {
                    TamperDetail::Index(number) => SendPart::Number(*number),
                    TamperDetail::Text(text) => SendPart::Text(text.clone()),
                };
                let parts = [
                    SendPart::Number(MessageType::Ping.number()),
                    SendPart::Text(String::from("undefined")),
                    SendPart::Number(reason),
                    detail_part,
                ];
                send(state, main_index, true, &parts, None, clock).map_err(|stop| stop.site)?;
            }
            self.last_scan = f64::INFINITY;
            actions.push(GuardAction::ReloadAfter(TAMPER_RELOAD_DELAY_MS));
        }
        if self.path_marker != EXPECTED_PATH_MARKER {
            self.last_scan = f64::INFINITY;
            self.path_marker = String::from(EXPECTED_PATH_MARKER);
            actions.push(GuardAction::CorruptAndReloadNow);
        }
        Ok(actions)
    }
}
