//! The shared fetch queue and one text loader's responses. Network I/O
//! belongs to the host. The response headers and the later body read are
//! separate tasks: the first releases the fetch slot, the second fires
//! the completion listeners.
use crate::page::stage_api::{
    DEFERRED_LOAD_DELAY_MS, INITIAL_LOADER_BYTES_TOTAL, StageEventId, UrlLoaderPool, UrlRequest,
};
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt::Write;

/// HTTP body type used even when the request has no body.
const FORM_CONTENT_TYPE: &str = "application/x-www-form-urlencoded";

/// Error delivered to a delayed load whose group was cancelled.
pub const ABORT_MESSAGE: &str = "Operation was aborted due to load group counter change";

/// What the page asks the host to schedule. A cache hit instead runs the
/// listeners during the original call and returns [`LoadTask::Complete`].
#[derive(Debug, Clone, PartialEq)]
pub enum LoadTask {
    /// No host task remains.
    Complete,
    /// Retry the same request after the delay, unless its group changed.
    Retry {
        /// Captured group number.
        group: u64,
        /// Delay in milliseconds.
        delay: f64,
    },
    /// Start one asynchronous fetch.
    Fetch {
        /// URL as passed to the loader.
        url: String,
        /// Lower-case HTTP method.
        method: String,
        /// Content-Type header.
        content_type: &'static str,
        /// Form body on POST only.
        body: Option<String>,
    },
}

/// A registered callback. Source comparison is used only in duplicate
/// listener debugging mode; identity always matters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listener {
    /// Stable handle to the callable in the host.
    pub identity: u64,
    /// Function text as returned by its string conversion.
    pub source: String,
}

/// Debugger and console effects of listener registration.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Registration {
    /// Request the once-only slow listener search warning.
    pub warn_about_search: bool,
    /// Log the identical source error and stop in the debugger.
    pub duplicate_source: bool,
    /// Stop in the debugger when the listener array grows past ten.
    pub too_many_listeners: bool,
}

/// The listener count above which the debugger stops.
const DEBUG_LISTENER_LIMIT: usize = 10;

/// The host calls a listener with either an event targeting the loader
/// itself or an error. It may change the list while dispatch is in progress.
pub trait ListenerHost {
    /// Run one registered function in the current task.
    fn invoke(&mut self, identity: u64, loader: &mut UrlLoader, error: Option<&str>);
}

/// The fields shared by all requests through one loader.
#[derive(Debug, Clone, PartialEq)]
pub struct UrlLoader {
    listeners: Vec<(StageEventId, Vec<Listener>)>,
    /// Last response text, undefined before the first success.
    pub data: Option<String>,
    /// Loaded bytes reported to progress listeners.
    pub bytes_loaded: f64,
    /// Total bytes reported to progress listeners.
    pub bytes_total: f64,
}

impl Default for UrlLoader {
    fn default() -> Self {
        Self {
            listeners: Vec::new(),
            data: None,
            bytes_loaded: 0.0,
            bytes_total: INITIAL_LOADER_BYTES_TOTAL,
        }
    }
}

impl UrlLoader {
    /// A lookup for dispatch does not create an empty event list.
    fn listeners_for(&mut self, event: StageEventId, create: bool) -> Option<&mut Vec<Listener>> {
        let index = match self.listeners.iter().position(|entry| entry.0 == event) {
            Some(index) => index,
            None if create => {
                let index = self.listeners.len();
                self.listeners.push((event, Vec::new()));
                index
            }
            None => return None,
        };
        self.listeners.get_mut(index).map(|entry| &mut entry.1)
    }

    /// Register a callback once by identity, checking source text first
    /// only if the display's duplicate-listener debugger is enabled.
    pub fn add_event_listener(
        &mut self,
        event: StageEventId,
        listener: Listener,
        debug_duplicates: bool,
    ) -> Registration {
        let mut effects = Registration::default();
        let Some(listeners) = self.listeners_for(event, true) else {
            return effects;
        };
        if debug_duplicates && !listeners.is_empty() {
            effects.warn_about_search = true;
            if listeners
                .iter()
                .any(|entry| entry.source == listener.source)
            {
                effects.duplicate_source = true;
                return effects;
            }
        }
        if !listeners
            .iter()
            .any(|entry| entry.identity == listener.identity)
        {
            listeners.push(listener);
        }
        effects.too_many_listeners = listeners.len() > DEBUG_LISTENER_LIMIT;
        effects
    }

    /// Remove the callback from this event alone, creating the event list
    /// on a miss as registration does.
    pub fn remove_event_listener(&mut self, event: StageEventId, identity: u64) {
        if let Some(listeners) = self.listeners_for(event, true)
            && let Some(index) = listeners
                .iter()
                .position(|entry| entry.identity == identity)
        {
            listeners.remove(index);
        }
    }

    /// Read the next callback from the live array, never a copied list.
    fn run_events(
        &mut self,
        event: StageEventId,
        error: Option<&str>,
        host: &mut impl ListenerHost,
    ) {
        let mut index = 0;
        while let Some(identity) = self
            .listeners_for(event, false)
            .and_then(|listeners| listeners.get(index))
            .map(|entry| entry.identity)
        {
            host.invoke(identity, self, error);
            index += 1;
        }
    }

    /// Start a load. Cache hits precede throttling. A deferred request has
    /// not taken a slot yet, even if it has already waited several times.
    pub fn load(
        &mut self,
        pool: &mut UrlLoaderPool,
        request: &UrlRequest,
        host: &mut impl ListenerHost,
    ) -> LoadTask {
        if let Some(text) = pool.lookup_cache(&request.url) {
            let cached = String::from(text);
            self.handle_data(pool, &request.url, None, cached, host);
            return LoadTask::Complete;
        }
        let group = pool.load_group_counter;
        if pool.should_defer() {
            return LoadTask::Retry {
                group,
                delay: DEFERRED_LOAD_DELAY_MS,
            };
        }
        pool.active_loads += 1;
        let method = request.method.to_lowercase();
        let body = if method == "post" {
            Some(form_data(&request.data))
        } else {
            None
        };
        LoadTask::Fetch {
            url: request.url.clone(),
            method,
            content_type: FORM_CONTENT_TYPE,
            body,
        }
    }

    /// The timer checks cancellation before looking in the cache again.
    pub fn retry(
        &mut self,
        pool: &mut UrlLoaderPool,
        request: &UrlRequest,
        group: u64,
        host: &mut impl ListenerHost,
    ) -> LoadTask {
        if group != pool.load_group_counter {
            self.run_events(StageEventId::IoError, Some(ABORT_MESSAGE), host);
            return LoadTask::Complete;
        }
        self.load(pool, request, host)
    }

    /// The host received headers and initiated the asynchronous body read,
    /// or fetch threw. In either case the active request is now released.
    pub fn fetch_ended(
        &mut self,
        pool: &mut UrlLoaderPool,
        error: Option<&str>,
        host: &mut impl ListenerHost,
    ) {
        if error.is_some() {
            self.run_events(StageEventId::IoError, error, host);
        }
        pool.active_loads = pool.active_loads.saturating_sub(1);
    }

    /// The response text arrived. A cached response has no HTTP status.
    pub fn handle_data(
        &mut self,
        pool: &mut UrlLoaderPool,
        url: &str,
        status: Option<u16>,
        text: String,
        host: &mut impl ListenerHost,
    ) {
        if let Some(status) = status {
            pool.attempt_caching(url, status, &text);
        }
        self.data = Some(text);
        self.bytes_loaded = self.bytes_total;
        self.run_events(StageEventId::Complete, None, host);
    }
}

/// Form-urlencode ordered string pairs, preserving repeated keys and
/// encoding spaces as plus signs, unlike URI component encoding.
fn form_data(fields: &[(String, String)]) -> String {
    let mut result = String::new();
    for (index, (name, value)) in fields.iter().enumerate() {
        if index > 0 {
            result.push('&');
        }
        form_component(&mut result, name);
        result.push('=');
        form_component(&mut result, value);
    }
    result
}

/// Append the UTF-8 bytes of a single name or value.
fn form_component(result: &mut String, value: &str) {
    for byte in value.bytes() {
        match byte {
            b' ' => result.push('+'),
            b'*' | b'-' | b'.' | b'_' | b'0'..=b'9' | b'A'..=b'Z' | b'a'..=b'z' => {
                result.push(char::from(byte));
            }
            _ => {
                let _ = write!(result, "%{byte:02X}");
            }
        }
    }
}
