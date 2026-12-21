//! Static geometry and explicit support reports.
use crate::{Element, Error, Kind};
use pb2_sim::{Level, Rectangle, Spawn};
use std::collections::BTreeSet;

/// A play-only opt-in is required before ignoring unsupported elements.
#[derive(Debug, Clone, Copy)]
pub enum Mode {
    /// Refuse any loss of simulation data.
    Parity,
    /// Load collision geometry with a visible omissions report.
    #[cfg(feature = "play")]
    Play,
}

/// Static comparison data. Loading a simulation requires an explicit policy.
#[derive(Debug)]
pub struct Geometry {
    level: Level,
    materials: Vec<f64>,
    omitted: BTreeSet<String>,
}

impl Geometry {
    /// Load a world definition or return all unsupported names.
    /// # Errors
    /// Parity rejects every unmodeled tag and non-default player setting.
    pub fn load(&self, mode: Mode) -> Result<&Level, &BTreeSet<String>> {
        match mode {
            Mode::Parity if !self.omitted.is_empty() => Err(&self.omitted),
            _ => Ok(&self.level),
        }
    }
    /// Unsupported features, sorted for display.
    #[must_use]
    pub fn omissions(&self) -> &BTreeSet<String> {
        &self.omitted
    }

    /// Wall arrays including material IDs, in the observer's slot order.
    pub fn walls(&self) -> impl Iterator<Item = [f64; 5]> + '_ {
        self.level
            .walls()
            .iter()
            .zip(&self.materials)
            .map(|(wall, material)| [wall.left, wall.top, wall.width, wall.height, *material])
    }
    /// Loaded spawn and velocity, before the first dispatch.
    #[must_use]
    pub fn spawn(&self) -> [f64; 4] {
        let spawn = self.level.spawn();
        [
            spawn.horizontal,
            spawn.vertical,
            spawn.speed_horizontal,
            spawn.speed_vertical,
        ]
    }
    /// Column-major cell contents for static comparison.
    #[must_use]
    pub fn grid(&self) -> serde_json::Value {
        let (left, top) = self.level.grid().origin();
        let (side, columns, rows) = self.level.grid().dimensions();
        let cells = (0..columns)
            .map(|column| {
                (0..rows)
                    .map(|row| {
                        self.level
                            .candidates(
                                left + f64::from(column) * f64::from(side),
                                top + f64::from(row) * f64::from(side),
                            )
                            .map(|(index, _)| index)
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        serde_json::json!({"origin":[left,top],"size":side,"cells":cells})
    }
}

/// Read box and player records from `game/scripts/frame2.js:10737–10778,11446–11534,12253–12294`
/// and `flash/pb2_re34_fla/MainTimeline.as:12443–12478,13015–13069,13583–13627`.
/// # Errors
/// Missing geometry, bad coordinates and invalid dimensions have no static world.
pub fn inspect(elements: &[Element]) -> Result<Geometry, Error> {
    let mut walls = Vec::new();
    let mut materials = Vec::new();
    let mut spawn = None;
    let mut omitted = BTreeSet::new();
    for item in elements {
        match &item.kind {
            Kind::Wall => {
                walls.push(Rectangle {
                    left: item.number("x")?,
                    top: item.number("y")?,
                    width: item.number("w")?,
                    height: item.number("h")?,
                });
                let material = item.number("m")?;
                materials.push(material);
                if material.to_bits() != 1_f64.to_bits() {
                    omitted.insert(format!("box material {material}"));
                }
                for key in item.attributes.keys() {
                    if !matches!(key.as_str(), "x" | "y" | "w" | "h" | "m") {
                        omitted.insert(format!("box.{key}"));
                    }
                }
            }
            Kind::Player if spawn.is_none() => {
                spawn = Some(Spawn {
                    horizontal: item.number("x")?,
                    vertical: item.number("y")?,
                    speed_horizontal: item.number("tox")?,
                    speed_vertical: item.number("toy")?,
                });
                for (key, value) in &item.attributes {
                    if !matches!(
                        (key.as_str(), value.as_str()),
                        ("x" | "y" | "tox" | "toy", _)
                            | ("hea" | "hmax", "100")
                            | ("team" | "botaction" | "char", "0")
                            | ("side", "1")
                            | ("incar" | "ondeath", "-1")
                    ) {
                        omitted.insert(format!("player.{key}"));
                    }
                }
            }
            kind => {
                omitted.insert(kind.name().to_owned());
            }
        }
    }
    let level = Level::from_geometry(spawn.ok_or(Error::Syntax)?, walls).ok_or(Error::Number)?;
    Ok(Geometry {
        level,
        materials,
        omitted,
    })
}

#[test]
fn parity_names_every_unsupported_kind() -> Result<(), Error> {
    let data = crate::decode(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../maps/campaign/c24a.map"
    )))?;
    let geometry = inspect(&data)?;
    assert!(geometry.load(Mode::Parity).is_err());
    for name in ["door", "trigger", "enemy", "player.char", "box material 0"] {
        assert!(geometry.omissions().contains(name));
    }
    Ok(())
}
