//! The sample reader `tools/oracle/replay-values.ts` as a stream: the
//! replay reads one line at a time from the reader's output while the
//! reader writes it, and keeps no sample after it compared it.
//!
//! A test binary runs one reader at a time ([`Turn`]): a reader holds one
//! capture deserialized at once, up to [`READER_HEAP`], so two side by
//! side would double it. A test that streams waits for the turn; tests
//! that read no samples run beside it.
use std::error::Error;
use std::io::{BufRead, BufReader, Lines, Read};
use std::path::Path;
use std::process::{Child, ChildStdout, Command, Output, Stdio};
use std::sync::{Condvar, Mutex, PoisonError};
use std::thread::{JoinHandle, ThreadId};

use serde_json::Value;

/// The heap of one reader. The reader holds one capture at a time, a
/// whole-frame capture one half at a time: the largest leaves 2.5 GB live
/// (a segment of 100 whole-frame samples of a campaign level played as an
/// input script; a match of 200 samples leaves 2.1 GB), so this bounds the
/// reader whatever the number of captures.
const READER_HEAP: &str = "--max-old-space-size=3072";

/// The thread that holds the readers' turn and how many readers it runs.
static READERS: Mutex<Option<(ThreadId, usize)>> = Mutex::new(None);

/// Wakes the tests that wait for the turn when it is given back.
static TURN_FREED: Condvar = Condvar::new();

/// The turn to run a reader, held while its lines are read. The thread
/// that holds it may start another reader (a replay that reads a second
/// root while it reads the first).
#[derive(Debug)]
struct Turn;

impl Turn {
    /// Wait for the turn.
    fn take() -> Self {
        let current = std::thread::current().id();
        let mut owner = READERS.lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            match *owner {
                None => {
                    *owner = Some((current, 1));
                    return Self;
                }
                Some((thread, count)) if thread == current => {
                    *owner = Some((thread, count + 1));
                    return Self;
                }
                Some(_) => {
                    owner = TURN_FREED
                        .wait(owner)
                        .unwrap_or_else(PoisonError::into_inner);
                }
            }
        }
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        let mut owner = READERS.lock().unwrap_or_else(PoisonError::into_inner);
        *owner = match *owner {
            Some((thread, count)) if count > 1 => Some((thread, count - 1)),
            _ => None,
        };
        TURN_FREED.notify_all();
    }
}

/// The reader's command with `arguments`, run from the repository's root;
/// the caller adds the environment it needs.
pub(crate) fn command(arguments: &[&str]) -> Command {
    let mut command = Command::new("node");
    command
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .arg(READER_HEAP)
        .arg("tools/oracle/replay-values.ts")
        .args(arguments);
    command
}

/// The lines of a running reader.
#[derive(Debug)]
pub(crate) struct SampleLines {
    lines: Lines<BufReader<ChildStdout>>,
    child: Child,
    /// Collects the reader's messages, small, until it ends.
    messages: Option<JoinHandle<Vec<u8>>>,
    _turn: Turn,
}

impl SampleLines {
    /// Start `command` once this test binary's other reader ended.
    ///
    /// # Errors
    ///
    /// The reader cannot be started.
    pub(crate) fn spawn(mut command: Command) -> std::io::Result<Self> {
        let turn = Turn::take();
        let mut child = command
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| std::io::Error::other("no output of replay-values.ts"))?;
        let mut stderr = child
            .stderr
            .take()
            .ok_or_else(|| std::io::Error::other("no messages of replay-values.ts"))?;
        let messages = std::thread::spawn(move || {
            let mut text = Vec::new();
            if stderr.read_to_end(&mut text).is_err() {
                text.extend_from_slice(b"the reader's messages could not be read\n");
            }
            text
        });
        Ok(Self {
            lines: BufReader::new(stdout).lines(),
            child,
            messages: Some(messages),
            _turn: turn,
        })
    }

    /// Wait for the reader's end, after reading what is left of its output.
    /// `false` when it found no evidence, which marks the test as skipped
    /// ([`crate::evidence::is_missing`]); its messages are printed.
    ///
    /// # Errors
    ///
    /// The reader cannot be waited for, or the skipped test not recorded.
    ///
    /// # Panics
    ///
    /// The reader failed: its messages are the panic's.
    pub(crate) fn finish(mut self) -> std::io::Result<bool> {
        for line in self.lines.by_ref() {
            line?;
        }
        let status = self.child.wait()?;
        let stderr = self
            .messages
            .take()
            .and_then(|messages| messages.join().ok())
            .unwrap_or_default();
        let output = Output {
            status,
            stdout: Vec::new(),
            stderr,
        };
        if crate::evidence::is_missing(&output)? {
            return Ok(false);
        }
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        eprint!("{}", String::from_utf8_lossy(&output.stderr));
        Ok(true)
    }
}

impl Iterator for SampleLines {
    type Item = std::io::Result<String>;

    fn next(&mut self) -> Option<Self::Item> {
        self.lines.next()
    }
}

impl Drop for SampleLines {
    fn drop(&mut self) {
        if matches!(self.child.try_wait(), Ok(None)) && self.child.kill().is_ok() {
            self.child.wait().ok();
        }
    }
}

/// The names a test reads a sample's keys by: the readable names
/// (`names::readable`) or those the reader wrote (`Ok`).
pub(crate) type Rename = fn(Value) -> Result<Value, String>;

/// The samples of a running reader, one JSON object per line, each
/// renamed by its [`Rename`].
#[derive(Debug)]
pub(crate) struct Samples {
    lines: SampleLines,
    rename: Rename,
}

impl Samples {
    /// Start `command` ([`SampleLines::spawn`]); each sample is renamed
    /// by `rename`.
    ///
    /// # Errors
    ///
    /// The reader cannot be started.
    pub(crate) fn spawn(command: Command, rename: Rename) -> std::io::Result<Self> {
        Ok(Self {
            lines: SampleLines::spawn(command)?,
            rename,
        })
    }

    /// [`SampleLines::finish`].
    ///
    /// # Errors
    ///
    /// As [`SampleLines::finish`].
    pub(crate) fn finish(self) -> std::io::Result<bool> {
        self.lines.finish()
    }
}

impl Iterator for Samples {
    type Item = Result<Value, Box<dyn Error>>;

    fn next(&mut self) -> Option<Self::Item> {
        let line = self.lines.next()?;
        Some(parse(line, self.rename))
    }
}

/// One line of the reader as a sample renamed by `rename`.
fn parse(line: std::io::Result<String>, rename: Rename) -> Result<Value, Box<dyn Error>> {
    Ok(rename(serde_json::from_str(&line?)?)?)
}
