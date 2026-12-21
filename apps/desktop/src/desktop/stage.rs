use crate::desktop::{BOUNDS, FLOOR, LEFT_WALL, RIGHT_WALL, spawn};
use pb2_sim::{Rectangle, World};

pub(crate) struct Stage {
    pub(crate) initial: World,
    pub(crate) edges: Vec<(Rectangle, bool)>,
    pub(crate) walls: Vec<Rectangle>,
    pub(crate) backgrounds: Vec<(Rectangle, bool)>,
    pub(crate) bottom: f64,
    pub(crate) omissions: String,
    pub(crate) campaign: bool,
}

impl Stage {
    pub(crate) fn demo() -> Result<Self, String> {
        Ok(Self {
            initial: spawn()?,
            edges: Vec::new(),
            walls: vec![FLOOR, LEFT_WALL, RIGHT_WALL],
            backgrounds: Vec::new(),
            bottom: BOUNDS.height,
            omissions: String::new(),
            campaign: false,
        })
    }

    #[cfg(feature = "play")]
    pub(crate) fn load(name: &str) -> Result<Self, String> {
        use pb2_map_format::{Kind, Mode, decode, inspect};
        const CAMPAIGN: &str = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../maps/campaign/c24a.map"
        ));
        const FLAT: &str = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../maps/test/floor.xml"
        ));
        const CORRIDOR: &str = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../maps/test/corridor.xml"
        ));
        /// `flash/pb2_re34_fla/MainTimeline.as:12508–12526`.
        /// Slider background in game/scripts/frame2.js:10891–10904.
        const SLIDER: f64 = 4.;
        const MARGIN: f64 = 200.;
        let (source, mode) = match name {
            crate::desktop::settings::CAMPAIGN_SCENE => (CAMPAIGN, Mode::Play),
            crate::desktop::settings::FLOOR_SCENE => (FLAT, Mode::Parity),
            crate::desktop::settings::CORRIDOR_SCENE => (CORRIDOR, Mode::Parity),
            crate::desktop::settings::DEMO_SCENE => return Self::demo(),
            _ => return Err(format!("Unknown scene {name}")),
        };
        let failure = |error| format!("Map {name} — {error:?}");
        let elements = decode(source).map_err(failure)?;
        let geometry = inspect(&elements).map_err(failure)?;
        let level = geometry
            .load(mode)
            .map_err(|missing| format!("Unsupported {missing:?}"))?;
        let walls = level.walls().to_vec();
        let bottom = walls
            .iter()
            .map(|wall| wall.top + wall.height)
            .reduce(f64::max)
            .ok_or(crate::desktop::SCENE_ERROR)?
            + MARGIN;
        let mut backgrounds = Vec::new();
        for item in elements.iter().filter(|item| item.kind == Kind::Background) {
            let number = |key| item.number(key).map_err(failure);
            let bounds = Rectangle {
                left: number("x")?,
                top: number("y")?,
                width: number("w")?,
                height: number("h")?,
            };
            backgrounds.push((bounds, number("m")?.to_bits() == SLIDER.to_bits()));
        }
        let omissions = geometry
            .omissions()
            .iter()
            .cloned()
            .collect::<Vec<_>>()
            .join(", ");
        if !omissions.is_empty() {
            eprintln!("{name} omitted from simulation — {omissions}");
        }
        Ok(Self {
            initial: World::from_level(level).ok_or(crate::desktop::SCENE_ERROR)?,
            edges: exposed(&walls),
            walls,
            backgrounds,
            bottom,
            omissions,
            campaign: matches!(mode, Mode::Play),
        })
    }
}

/// Exposed spans in game/scripts/frame2.js:13162–13199,13408–13455
/// and `flash/pb2_re34_fla/MainTimeline.as:14306–14345,14538–14590`.
#[cfg(feature = "play")]
pub(crate) fn exposed(walls: &[Rectangle]) -> Vec<(Rectangle, bool)> {
    const CELL: f64 = 10.;
    let mut edges = Vec::new();
    for wall in walls {
        for lower in [false, true] {
            let mut left = wall.left;
            let end = left + wall.width;
            let height = if lower {
                wall.top + wall.height
            } else {
                wall.top
            };
            let visible = |column: f64| {
                !walls.iter().any(|other| {
                    let bottom = other.top + other.height;
                    let covered = if lower {
                        height < bottom
                    } else {
                        height <= bottom
                    };
                    height > other.top
                        && covered
                        && column >= other.left
                        && column < other.left + other.width
                })
            };
            while left < end {
                if !visible(left) {
                    left += CELL;
                    continue;
                }
                let start = left;
                while left < end && visible(left) {
                    left += CELL;
                }
                edges.push((
                    Rectangle {
                        left: start,
                        width: left - start,
                        ..*wall
                    },
                    lower,
                ));
            }
        }
    }
    edges
}
