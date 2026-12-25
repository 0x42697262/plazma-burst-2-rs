//! Why the game stopped: the original line where `pb2_game` reaches code
//! it does not translate yet, shown in the window.
use pb2_game::main_timeline::start_game::StartError;
use pb2_game::map_load::LoadError;
use std::fmt;

/// Where the level start or a tick stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stop {
    /// The random draw queue ran out before the level start or in a tick.
    Draws,
    /// The level start `StartGame` stopped.
    Start(StartError),
    /// A frame change of the stage returned `None` outside the level
    /// start.
    FrameChange,
    /// A page timeout returned `None`.
    Timeout,
    /// The stage's listener of the game's timer lists
    /// ([`pb2_game::timeouts::run_timeouts`]) returned `None`.
    TimerLists,
    /// The key handler of this key code returned `None`.
    KeyHandler(u32),
    /// The trigger runner stopped at an action it does not translate: the
    /// action's case label and its line of game/scripts/actions.js.
    Trigger(Option<u32>, u32),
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
            Self::Start(StartError::Untranslated(script, line)) => {
                write!(formatter, "stopped at {script}:{line} (StartGame)")
            }
            Self::Start(StartError::Thrown(script, line)) => {
                write!(formatter, "stopped at {script}:{line} (StartGame threw)")
            }
            Self::Start(StartError::Unrepresentable(script, line)) => {
                write!(formatter, "stopped at {script}:{line} (StartGame value)")
            }
            Self::Start(StartError::Load(LoadError::Untranslated(line))) => {
                write!(formatter, "stopped at frame2.js:{line} (LoadMap)")
            }
            Self::Start(StartError::Load(LoadError::Unrepresentable(line))) => {
                write!(formatter, "stopped at frame2.js:{line} (LoadMap value)")
            }
            Self::Start(StartError::Load(LoadError::Thrown(line))) => {
                write!(formatter, "stopped at frame2.js:{line} (LoadMap threw)")
            }
            Self::Start(StartError::Load(LoadError::Trigger(case, line)))
            | Self::Trigger(case, line) => {
                let label = case.map_or_else(|| String::from("?"), |case| case.to_string());
                write!(
                    formatter,
                    "stopped at actions.js:{line} (trigger action {label})"
                )
            }
            Self::Start(StartError::Load(LoadError::Xml(_))) => {
                write!(formatter, "stopped: unreadable map text")
            }
            Self::FrameChange => write!(formatter, "stopped: a frame change is not translated"),
            Self::Timeout => write!(formatter, "stopped: a page timeout is not translated"),
            Self::TimerLists => write!(formatter, "stopped at frame2.js:42106 (timer lists)"),
            Self::KeyHandler(code) => {
                write!(
                    formatter,
                    "stopped: the handler of key {code} is not translated"
                )
            }
            Self::Frame {
                callee,
                script,
                line,
            } => write!(formatter, "stopped at {script}:{line} ({callee})"),
        }
    }
}
