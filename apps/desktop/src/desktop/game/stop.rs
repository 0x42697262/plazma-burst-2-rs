//! Why the game stopped: the original line where `pb2_game` reaches code
//! it does not translate yet, shown in the window.
use std::fmt;

/// Where the level start or a tick stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stop {
    /// The random draw queue ran out before the level start.
    Draws,
    /// `LoadMap` reaches this untranslated line of frame2.js.
    Load(u32),
    /// `LoadMap` writes a value at this line that `pb2_game` cannot hold.
    Unrepresentable(u32),
    /// `LoadMap` throws at this line, and its `catch` returns `false`.
    Thrown(u32),
    /// The map text could not be read.
    MapText,
    /// `LoadMap` returned `false`.
    NotLoaded,
    /// `onEnterFrame` returned `None` in this callee, whose original starts
    /// at this line of this script.
    Frame {
        callee: &'static str,
        script: &'static str,
        line: u32,
    },
}

impl fmt::Display for Stop {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Draws => write!(formatter, "stopped: no random draws left"),
            Self::Load(line) => write!(formatter, "stopped at frame2.js:{line} (LoadMap)"),
            Self::Unrepresentable(line) => {
                write!(formatter, "stopped at frame2.js:{line} (LoadMap value)")
            }
            Self::Thrown(line) => write!(formatter, "stopped at frame2.js:{line} (LoadMap threw)"),
            Self::MapText => write!(formatter, "stopped: unreadable map text"),
            Self::NotLoaded => write!(formatter, "stopped: LoadMap returned false"),
            Self::Frame {
                callee,
                script,
                line,
            } => write!(formatter, "stopped at {script}:{line} ({callee})"),
        }
    }
}
