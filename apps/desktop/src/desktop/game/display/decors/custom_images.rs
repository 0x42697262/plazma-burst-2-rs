//! Local cache and bounded background fetcher for custom-image
//! decorations.
//!
//! Each `<image id="..." width="..." height="..." />` element emits a
//! `CustomImageRequested` event with the image's numeric id, declared
//! placeholder size, and fetch address. The store keeps one entry per
//! requested id for the running level, checks the local cache directory
//! (`PB2_IMAGE_CACHE`, or `pb2_desktop/custom_images` under the user's
//! cache folder) by numeric filename (`<id>`), and on a cache miss
//! fetches the image asynchronously into that cache when network fills
//! are enabled (or for local loopback test endpoints).
//!
//! Bytes are decoded in process by [`crate::desktop::media::decode_bytes`]
//! (sniffing JPEG or PNG headers regardless of filename) and counted
//! against the per-level 10 MiB cumulative limit; once decoded, a
//! decoration's `custom_bitmap` shows the loaded bitmap at its natural
//! size and updates its occlusion radius accordingly.
use num_traits::ToPrimitive;
use std::collections::{BTreeMap, VecDeque};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;
use tiny_skia::Pixmap;

/// Environment variable overriding the local custom-image cache folder.
const CACHE_VARIABLE: &str = "PB2_IMAGE_CACHE";

/// Default cache folder under `$XDG_CACHE_HOME` or `~/.cache`.
const CACHE_FOLDER: &str = "pb2_desktop/custom_images";

/// Cumulative per-level limit on downloaded custom-image bytes, 10 MiB.
pub(crate) const MAX_TOTAL_BYTES: usize = 10 * 1024 * 1024;

/// Maximum number of concurrent background fetch threads.
const MAX_CONCURRENT_FETCHES: usize = 4;

/// Timeout in seconds for each outbound fetch.
const FETCH_TIMEOUT_SECONDS: u64 = 15;

/// Allowed remote URL prefix for custom images.
const ALLOWED_HTTPS_PREFIX: &str = "https://www.plazmaburst2.com/mimage_cache.php?image_id=";

/// Allowed local loopback URL prefix for tests.
const ALLOWED_LOCAL_PREFIX: &str = "http://127.0.0.1:";

/// Temporary file suffix while writing a fetched cache entry atomically.
const PARTIAL_SUFFIX: &str = ".part";

/// Maximum HTTP response header size accepted from a loopback server.
const MAX_HEADER_BYTES: usize = 16 * 1024;

/// Read buffer chunk size for bounded HTTP reads.
const READ_CHUNK_BYTES: usize = 8192;

/// HTTP 200 status token.
const HTTP_OK_TOKEN: &str = " 200 ";

/// HTTP header terminator.
const HEADER_END: &[u8] = b"\r\n\r\n";

/// Convert a custom image's floating-point id to a safe numeric cache key.
#[expect(clippy::float_cmp, reason = "Check for exact non-negative integers")]
pub(crate) fn image_key(id: f64) -> Option<u64> {
    if !id.is_finite() || id < 0.0 || id.trunc() != id {
        return None;
    }
    id.to_u64()
}

/// Default local cache directory (`$XDG_CACHE_HOME`, `$LOCALAPPDATA`, or
/// `$HOME/.cache` plus [`CACHE_FOLDER`]).
fn default_cache_dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache")))?;
    Some(base.join(CACHE_FOLDER))
}

/// Loading state of one custom image.
enum ImageState {
    /// Still waiting on disk or network.
    Pending,
    /// Decoded into premultiplied RGBA pixels.
    Loaded {
        /// The decoded bitmap.
        pixmap: Pixmap,
    },
    /// Download, size limit, or decode failed.
    Failed,
}

impl std::fmt::Debug for ImageState {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Pending => formatter.write_str("Pending"),
            Self::Loaded { pixmap } => formatter
                .debug_struct("Loaded")
                .field("width", &pixmap.width())
                .field("height", &pixmap.height())
                .finish(),
            Self::Failed => formatter.write_str("Failed"),
        }
    }
}

/// One requested custom image of the running level.
#[derive(Debug)]
struct CustomImageEntry {
    /// `(width, height)` declared before the bitmap loads.
    requested_size: (f64, f64),
    /// Current loading state.
    state: ImageState,
}

/// Result delivered by a background fetch thread.
type FetchResult = (u64, Result<Vec<u8>, String>);

/// Per-level custom image store backed by a local disk cache.
pub(crate) struct CustomImageStore {
    /// Directory where cached image bytes are stored under `<id>`.
    cache_dir: Option<PathBuf>,
    /// Whether cache misses may fetch remote `https://` URLs.
    allow_network: bool,
    /// Per-level requested images, keyed by numeric id.
    entries: BTreeMap<u64, CustomImageEntry>,
    /// Cumulative bytes accepted across loaded images of the level.
    bytes_total: usize,
    /// Queued `(id, url)` fetches awaiting a worker slot.
    pending_queue: VecDeque<(u64, String)>,
    /// Number of active background fetch threads.
    in_flight: usize,
    /// Channel sender cloned into worker threads.
    sender: Sender<FetchResult>,
    /// Channel receiver polled by the frame loop.
    receiver: Receiver<FetchResult>,
    /// Monotonic version incremented whenever an entry becomes `Loaded`.
    version: u64,
    /// Optional loopback base URL (`http://127.0.0.1:<port>`) rewriting
    /// remote custom-image URLs in tests without touching the live site.
    #[cfg(test)]
    local_route_base: Option<String>,
}

impl std::fmt::Debug for CustomImageStore {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("CustomImageStore")
            .field("cache_dir", &self.cache_dir)
            .field("allow_network", &self.allow_network)
            .field("entries", &self.entries.len())
            .field("bytes_total", &self.bytes_total)
            .field("in_flight", &self.in_flight)
            .field("version", &self.version)
            .finish_non_exhaustive()
    }
}

impl Default for CustomImageStore {
    fn default() -> Self {
        Self::default_offline()
    }
}

impl CustomImageStore {
    /// A store backed by `cache_dir` with `allow_network` controlling
    /// remote fetches on cache miss.
    pub(crate) fn new(cache_dir: Option<PathBuf>, allow_network: bool) -> Self {
        let (sender, receiver) = mpsc::channel();
        Self {
            cache_dir,
            allow_network,
            entries: BTreeMap::new(),
            bytes_total: 0,
            pending_queue: VecDeque::new(),
            in_flight: 0,
            sender,
            receiver,
            version: 0,
            #[cfg(test)]
            local_route_base: None,
        }
    }

    /// Default store for offline/test runs: reads from `PB2_IMAGE_CACHE`
    /// or the user cache folder without making outbound remote requests.
    pub(crate) fn default_offline() -> Self {
        let cache_dir = std::env::var_os(CACHE_VARIABLE)
            .map(PathBuf::from)
            .or_else(default_cache_dir);
        Self::new(cache_dir, false)
    }

    /// Enable remote fetches on cache miss (used by the live window).
    pub(crate) const fn enable_network(&mut self) {
        self.allow_network = true;
    }

    /// Replace the cache directory and network policy (used by tests).
    #[cfg(test)]
    pub(crate) fn configure(&mut self, cache_dir: Option<PathBuf>, allow_network: bool) {
        self.cache_dir = cache_dir;
        self.allow_network = allow_network;
    }

    /// Rewrite remote custom-image URLs to a local loopback base URL
    /// (`http://127.0.0.1:<port>`) for local-route tests.
    #[cfg(test)]
    pub(crate) fn set_local_route_base(&mut self, base: Option<String>) {
        self.local_route_base = base;
    }

    /// Reset per-level state while keeping the cache directory and
    /// network policy.
    pub(crate) fn clear(&mut self) {
        self.entries.clear();
        self.bytes_total = 0;
        self.pending_queue.clear();
        self.version = self.version.wrapping_add(1);
    }

    /// Monotonic version of the set of loaded bitmaps.
    pub(crate) const fn version(&self) -> u64 {
        self.version
    }

    /// Request a custom image as the loader emits `CustomImageRequested`:
    /// read from the local cache if already present, otherwise enqueue a
    /// bounded background fetch when permitted.
    pub(crate) fn request(&mut self, id: f64, size: (f64, f64), url: &str) {
        let Some(key) = image_key(id) else {
            return;
        };
        if self.entries.contains_key(&key) {
            return;
        }
        self.entries.insert(
            key,
            CustomImageEntry {
                requested_size: size,
                state: ImageState::Pending,
            },
        );
        if let Some(bytes) = self.read_cached(key) {
            self.accept_bytes(key, &bytes);
            return;
        }
        #[cfg(test)]
        let resolved_url = match (
            &self.local_route_base,
            url.strip_prefix("https://www.plazmaburst2.com"),
        ) {
            (Some(base), Some(suffix)) => format!("{base}{suffix}"),
            _ => url.to_owned(),
        };
        #[cfg(not(test))]
        let resolved_url = url.to_owned();
        let is_local = resolved_url.starts_with(ALLOWED_LOCAL_PREFIX);
        let is_remote = self.allow_network && resolved_url.starts_with(ALLOWED_HTTPS_PREFIX);
        if (is_local || is_remote) && is_safe_url(&resolved_url) {
            self.pending_queue.push_back((key, resolved_url));
            self.pump_fetches();
        }
    }

    /// Drain finished background fetches, write newly fetched bytes into
    /// the local cache, decode them, and start queued fetches.
    pub(crate) fn poll(&mut self) {
        while let Ok((key, outcome)) = self.receiver.try_recv() {
            self.in_flight = self.in_flight.saturating_sub(1);
            if !self.entries.contains_key(&key) {
                continue;
            }
            match outcome {
                Ok(bytes) => {
                    self.write_cached(key, &bytes);
                    self.accept_bytes(key, &bytes);
                }
                Err(_) => {
                    if let Some(entry) = self.entries.get_mut(&key) {
                        entry.state = ImageState::Failed;
                    }
                }
            }
        }
        self.pump_fetches();
    }

    /// Whether any background fetches are still queued or running.
    #[cfg(test)]
    pub(crate) fn has_pending_fetches(&self) -> bool {
        self.in_flight > 0 || !self.pending_queue.is_empty()
    }

    /// Iterator over every loaded custom image `(id, pixmap)`.
    pub(crate) fn loaded_bitmaps(&self) -> impl Iterator<Item = (u64, &Pixmap)> {
        self.entries
            .iter()
            .filter_map(|(key, entry)| match &entry.state {
                ImageState::Loaded { pixmap } => Some((*key, pixmap)),
                ImageState::Pending | ImageState::Failed => None,
            })
    }

    /// Loaded bitmap of custom image `key`, if decoded.
    pub(crate) fn loaded_pixmap(&self, key: u64) -> Option<&Pixmap> {
        match &self.entries.get(&key)?.state {
            ImageState::Loaded { pixmap } => Some(pixmap),
            ImageState::Pending | ImageState::Failed => None,
        }
    }

    /// Dimensions of custom image `id`'s `BitmapData`: the loaded
    /// bitmap's natural dimensions once decoded, or the declared
    /// `(width, height)` while pending or failed.
    pub(crate) fn bitmap_size(&self, id: f64) -> Option<(f64, f64)> {
        let key = image_key(id)?;
        let entry = self.entries.get(&key)?;
        match &entry.state {
            ImageState::Loaded { pixmap } => {
                Some((f64::from(pixmap.width()), f64::from(pixmap.height())))
            }
            ImageState::Pending | ImageState::Failed => Some(entry.requested_size),
        }
    }

    /// Enforce the per-level 10 MiB byte cap and decode `bytes` into
    /// `entries[key]`.
    fn accept_bytes(&mut self, key: u64, bytes: &[u8]) {
        if self.bytes_total.saturating_add(bytes.len()) > MAX_TOTAL_BYTES {
            if let Some(entry) = self.entries.get_mut(&key) {
                entry.state = ImageState::Failed;
            }
            return;
        }
        let decoded = crate::desktop::media::decode_bytes(bytes, &key.to_string());
        match decoded {
            Ok(pixmap) => {
                self.bytes_total = self.bytes_total.saturating_add(bytes.len());
                if let Some(entry) = self.entries.get_mut(&key) {
                    entry.state = ImageState::Loaded { pixmap };
                    self.version = self.version.wrapping_add(1);
                }
            }
            Err(_) => {
                if let Some(entry) = self.entries.get_mut(&key) {
                    entry.state = ImageState::Failed;
                }
            }
        }
    }

    /// Start queued fetches up to [`MAX_CONCURRENT_FETCHES`].
    fn pump_fetches(&mut self) {
        while self.in_flight < MAX_CONCURRENT_FETCHES {
            let Some((key, url)) = self.pending_queue.pop_front() else {
                break;
            };
            let sender = self.sender.clone();
            self.in_flight += 1;
            let spawned = std::thread::Builder::new()
                .name(format!("pb2-image-{key}"))
                .spawn(move || {
                    let result = fetch_url(&url);
                    let _ = sender.send((key, result));
                });
            if spawned.is_err() {
                self.in_flight = self.in_flight.saturating_sub(1);
                if let Some(entry) = self.entries.get_mut(&key) {
                    entry.state = ImageState::Failed;
                }
            }
        }
    }

    /// Read cached bytes for `key` from `<cache_dir>/<key>`, bounded by
    /// [`MAX_TOTAL_BYTES`].
    fn read_cached(&self, key: u64) -> Option<Vec<u8>> {
        let path = self.cache_path(key)?;
        let metadata = std::fs::metadata(&path).ok()?;
        let limit = u64::try_from(MAX_TOTAL_BYTES).ok()?;
        if !metadata.is_file() || metadata.len() > limit {
            return None;
        }
        std::fs::read(&path).ok()
    }

    /// Atomically persist fetched `bytes` to `<cache_dir>/<key>`.
    fn write_cached(&self, key: u64, bytes: &[u8]) {
        let Some(path) = self.cache_path(key) else {
            return;
        };
        let Some(parent) = path.parent() else {
            return;
        };
        if std::fs::create_dir_all(parent).is_err() {
            return;
        }
        let partial = parent.join(format!("{key}{PARTIAL_SUFFIX}"));
        if std::fs::write(&partial, bytes).is_ok() {
            let _ = std::fs::rename(&partial, &path);
        }
    }

    /// Path `<cache_dir>/<key>` for a numeric key.
    fn cache_path(&self, key: u64) -> Option<PathBuf> {
        let folder = self.cache_dir.as_deref()?;
        Some(folder.join(key.to_string()))
    }
}

/// Reject control characters, whitespace, or non-ASCII bytes in fetch URLs.
fn is_safe_url(url: &str) -> bool {
    !url.is_empty()
        && url
            .bytes()
            .all(|byte| byte.is_ascii_graphic() && byte != b'\\' && byte != b'"')
}

/// Fetch one allowed custom image URL with bounded timeout and size cap.
fn fetch_url(url: &str) -> Result<Vec<u8>, String> {
    if let Some(rest) = url.strip_prefix(ALLOWED_LOCAL_PREFIX) {
        return fetch_loopback_http(rest);
    }
    if url.starts_with(ALLOWED_HTTPS_PREFIX) {
        return fetch_https_curl(url);
    }
    Err(String::from("disallowed custom image URL"))
}

/// Bounded HTTP/1.1 GET against a local `127.0.0.1:<port><path>` endpoint.
fn fetch_loopback_http(authority_and_path: &str) -> Result<Vec<u8>, String> {
    let (port_text, path) = match authority_and_path.find('/') {
        Some(slash) => (
            authority_and_path.get(..slash).unwrap_or_default(),
            authority_and_path.get(slash..).unwrap_or("/"),
        ),
        None => (authority_and_path, "/"),
    };
    let port: u16 = port_text
        .parse()
        .map_err(|_| String::from("invalid loopback port"))?;
    let address = SocketAddr::from(([127, 0, 0, 1], port));
    let timeout = Duration::from_secs(FETCH_TIMEOUT_SECONDS);
    let mut stream =
        TcpStream::connect_timeout(&address, timeout).map_err(|error| error.to_string())?;
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));
    let request =
        format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
    stream
        .write_all(request.as_bytes())
        .map_err(|error| error.to_string())?;
    let mut response = Vec::new();
    let mut buffer = [0_u8; READ_CHUNK_BYTES];
    let limit = MAX_HEADER_BYTES + MAX_TOTAL_BYTES + 1;
    loop {
        let count = stream
            .read(&mut buffer)
            .map_err(|error| error.to_string())?;
        if count == 0 {
            break;
        }
        let chunk = buffer.get(..count).unwrap_or_default();
        response.extend_from_slice(chunk);
        if response.len() > limit {
            return Err(String::from("custom image response exceeds size limit"));
        }
    }
    let header_end = find_subslice(&response, HEADER_END)
        .ok_or_else(|| String::from("missing HTTP header terminator"))?;
    let header_text =
        std::str::from_utf8(response.get(..header_end).unwrap_or_default()).unwrap_or_default();
    let status_line = header_text.lines().next().unwrap_or_default();
    if !status_line.contains(HTTP_OK_TOKEN) {
        return Err(format!("unexpected HTTP status: {status_line}"));
    }
    let body = response
        .get(header_end + HEADER_END.len()..)
        .unwrap_or_default();
    if body.len() > MAX_TOTAL_BYTES {
        return Err(String::from("custom image exceeds 10 MiB limit"));
    }
    Ok(body.to_vec())
}

/// Find the starting offset of `needle` inside `haystack`.
fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || needle.len() > haystack.len() {
        return None;
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

/// Bounded HTTPS fetch for `https://www.plazmaburst2.com/...` using the
/// platform `curl` binary when available.
fn fetch_https_curl(url: &str) -> Result<Vec<u8>, String> {
    let output = Command::new("curl")
        .args([
            "--silent",
            "--show-error",
            "--fail",
            "--location",
            "--max-time",
            &FETCH_TIMEOUT_SECONDS.to_string(),
            "--max-filesize",
            &MAX_TOTAL_BYTES.to_string(),
            "--",
            url,
        ])
        .output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(format!("curl exited with {}", output.status));
    }
    if output.stdout.len() > MAX_TOTAL_BYTES {
        return Err(String::from("custom image exceeds 10 MiB limit"));
    }
    Ok(output.stdout)
}

/// Store a cached file at `<dir>/<id>` for tests.
#[cfg(test)]
pub(crate) fn write_test_cache_file(
    dir: &std::path::Path,
    key: u64,
    bytes: &[u8],
) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|error| error.to_string())?;
    let path = dir.join(key.to_string());
    std::fs::write(&path, bytes).map_err(|error| error.to_string())?;
    Ok(path)
}
