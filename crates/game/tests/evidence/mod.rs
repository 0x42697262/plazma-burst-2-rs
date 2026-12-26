//! Replays read their samples from the committed fixtures and from local
//! captures under `target/`. A fresh clone, and CI, have the fixtures only:
//! when neither holds a line, `tools/oracle/replay-values.ts` exits with
//! [`NO_EVIDENCE`] and says so, and the replay is reported as skipped
//! instead of failing. A capture that exists but holds no sample of the
//! line still fails the replay.
//!
//! Each skipped test leaves the reader's message in
//! `<target>/tmp/skipped-replays/`, which `tools/ci.sh` lists at the end.
use std::cell::Cell;
use std::fs;
use std::path::Path;
use std::process::Output;

/// Exit status of `tools/oracle/replay-values.ts` when no committed fixture
/// holds the line and no local capture exists for it.
const NO_EVIDENCE: i32 = 77;

/// Folder under `CARGO_TARGET_TMPDIR` that lists the skipped tests.
const SKIPPED_FOLDER: &str = "skipped-replays";

/// Name of a test whose thread has no name.
const UNNAMED_TEST: &str = "unnamed";

thread_local! {
    /// Whether the running test met a line without evidence. Every test
    /// runs on a thread of its own, so this belongs to one test.
    static SKIPPED: Cell<bool> = const { Cell::new(false) };
}

/// Whether `output` of the sample reader says there is no evidence. When so,
/// prints the reader's message, marks the running test as skipped and
/// records it for `tools/ci.sh`.
///
/// # Errors
///
/// The record of the skipped test cannot be written.
pub(crate) fn is_missing(output: &Output) -> std::io::Result<bool> {
    let missing = output.status.code() == Some(NO_EVIDENCE);
    if missing {
        record(&String::from_utf8_lossy(&output.stderr))?;
    }
    Ok(missing)
}

/// Prints `message`, marks the running test as skipped and writes the
/// message where `tools/ci.sh` lists it: the reader's message, or
/// `<test> skipped: missing <file>` where a local file a test needs,
/// such as a recording, is missing.
///
/// # Errors
///
/// The record of the skipped test cannot be written.
pub(crate) fn record(message: &str) -> std::io::Result<()> {
    eprint!("{message}");
    SKIPPED.with(|skipped| skipped.set(true));
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(SKIPPED_FOLDER);
    fs::create_dir_all(&folder)?;
    let thread = std::thread::current();
    let test = thread.name().unwrap_or(UNNAMED_TEST).replace("::", "-");
    let file = format!("{}--{test}.txt", env!("CARGO_CRATE_NAME"));
    fs::write(folder.join(file), message.as_bytes())
}

/// Whether the running test was skipped for missing evidence, so that a
/// count of zero samples is not a failure.
pub(crate) fn skipped() -> bool {
    SKIPPED.with(Cell::get)
}
