//! Why the game stopped: the original line where `pb2_game` reaches code
//! it does not translate yet, shown in the window.
use pb2_game::main_timeline::start_game::StartError;
use pb2_game::map_load::LoadError;
use pb2_game::site::Site;
use std::fmt;

/// The place of the stage's listener of the game's timer lists.
const TIMER_LISTS_LINE: Site = Site::TimerLists;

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
    /// The mouse down handler returned `None`.
    MouseHandler,
    /// The trigger runner stopped at an action it does not translate: the
    /// action's case label and its place in the original.
    Trigger(Option<u32>, Site),
    /// A character or a gun could not be placed for drawing.
    Render,
    /// `onEnterFrame` returned `None` in this callee, whose original starts
    /// at this place.
    Frame { callee: &'static str, site: Site },
}

impl fmt::Display for Stop {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Draws => write!(formatter, "stopped: no random draws left"),
            Self::Start(StartError::Untranslated(site)) => {
                write!(formatter, "stopped at {site} (StartGame)")
            }
            Self::Start(StartError::Thrown(site)) => {
                write!(formatter, "stopped at {site} (StartGame threw)")
            }
            Self::Start(StartError::Unrepresentable(site)) => {
                write!(formatter, "stopped at {site} (StartGame value)")
            }
            Self::Start(StartError::Load(LoadError::Untranslated(site))) => {
                write!(formatter, "stopped at {site} (LoadMap)")
            }
            Self::Start(StartError::Load(LoadError::Unrepresentable(site))) => {
                write!(formatter, "stopped at {site} (LoadMap value)")
            }
            Self::Start(StartError::Load(LoadError::Thrown(site))) => {
                write!(formatter, "stopped at {site} (LoadMap threw)")
            }
            Self::Start(StartError::Load(LoadError::Trigger(case, site)))
            | Self::Trigger(case, site) => {
                let label = case.map_or_else(|| String::from("?"), |case| case.to_string());
                write!(formatter, "stopped at {site} (trigger action {label})")
            }
            Self::Start(StartError::Load(LoadError::Xml(_))) => {
                write!(formatter, "stopped: unreadable map text")
            }
            Self::FrameChange => write!(formatter, "stopped: a frame change is not translated"),
            Self::Timeout => write!(formatter, "stopped: a page timeout is not translated"),
            Self::TimerLists => write!(formatter, "stopped at {TIMER_LISTS_LINE} (timer lists)"),
            Self::KeyHandler(code) => {
                write!(
                    formatter,
                    "stopped: the handler of key {code} is not translated"
                )
            }
            Self::MouseHandler => write!(
                formatter,
                "stopped: the mouse down handler is not translated here"
            ),
            Self::Render => write!(formatter, "stopped: a character or gun cannot be drawn"),
            Self::Frame { callee, site } => write!(formatter, "stopped at {site} ({callee})"),
        }
    }
}
