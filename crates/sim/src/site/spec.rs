//! The site file: a place as it stood before the disaster. Written by tools, read by the simulation.
//!
//! Lengths in metres, angles in degrees counter-clockwise from east, x east and y north of the origin.

use super::parts::Skin;
use hd_physics::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

/// Words shown to people, in both languages.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Text {
    pub ja: String,
    pub en: String,
}

impl Text {
    pub fn new(ja: &str, en: &str) -> Self {
        Self { ja: ja.into(), en: en.into() }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Geo {
    pub lat: f64,
    pub lon: f64,
    pub alt: f64,
}

/// A regular grid shared by heights, surfaces and water: sample (0, 0) lies at `origin`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Grid {
    pub origin: Vec2,
    pub cell: f64,
    pub nx: usize,
    pub ny: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// Timber house.
    House,
    /// Reinforced concrete block: school, flats, clinic.
    Block,
    /// Steel-framed hall with an open interior.
    Hall,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Roof {
    #[default]
    Gable,
    Flat,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Building {
    pub id: String,
    pub kind: Kind,
    pub at: Vec2,
    #[serde(default)]
    pub yaw: f64,
    pub size: Vec2,
    #[serde(default = "one")]
    pub floors: u32,
    #[serde(default)]
    pub roof: Roof,
    pub wall: Skin,
    /// Of the roof.
    pub skin: Skin,
    #[serde(default)]
    pub seed: u64,
    /// Modelled inside, so that vehicles can enter.
    #[serde(default)]
    pub open: bool,
    #[serde(default)]
    pub name: Option<Text>,
}

fn one() -> u32 {
    1
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Road {
    pub points: Vec<Vec2>,
    pub width: f64,
    /// `highway` has lane markings; `lane` and `path` do not.
    #[serde(default)]
    pub class: String,
}

/// Something placed by name: a tree, a pole, a vehicle, a sign.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Prop {
    pub kind: String,
    pub at: Vec2,
    #[serde(default)]
    pub yaw: f64,
    #[serde(default = "unit")]
    pub scale: f64,
    /// Above ground.
    #[serde(default)]
    pub lift: f64,
}

fn unit() -> f64 {
    1.0
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Fence {
    pub points: Vec<Vec2>,
    pub height: f64,
    pub skin: Skin,
}

/// A utility pole; wires run between pairs of them.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pole {
    pub at: Vec2,
    #[serde(default)]
    pub yaw: f64,
    #[serde(default)]
    pub lamp: bool,
    #[serde(default)]
    pub transformer: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Bridge {
    pub ends: [Vec2; 2],
    pub width: f64,
    /// Elevation of the deck.
    pub level: f64,
    /// Piers, as x coordinates along the deck.
    #[serde(default)]
    pub piers: Vec<f64>,
}

/// Where water comes in, where it leaves, and the dyke that may fail.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct River {
    /// Corners of the upstream strip that feeds the channel.
    pub inflow: [Vec2; 2],
    /// Downstream direction there.
    pub course: Vec2,
    /// Everything south of this line is sea.
    pub shore: f64,
    pub tide: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Spec {
    pub id: String,
    pub name: Text,
    #[serde(default)]
    pub credit: String,
    pub geo: Geo,
    pub grid: Grid,
    #[serde(default)]
    pub river: Option<River>,
    #[serde(default)]
    pub roads: Vec<Road>,
    #[serde(default)]
    pub buildings: Vec<Building>,
    #[serde(default)]
    pub fences: Vec<Fence>,
    #[serde(default)]
    pub props: Vec<Prop>,
    #[serde(default)]
    pub poles: Vec<Pole>,
    #[serde(default)]
    pub wires: Vec<[usize; 2]>,
    #[serde(default)]
    pub bridges: Vec<Bridge>,
    /// By species: x, y, scale, yaw.
    #[serde(default)]
    pub trees: std::collections::BTreeMap<String, Vec<[f64; 4]>>,
    /// Named places for briefings, the map and spoken reports.
    #[serde(default)]
    pub places: Vec<Place>,
    #[serde(default)]
    pub far: Option<Far>,
}

/// Land around the grid, for the eye only: heights on square rings from the grid's edge outwards in `far.f32`, and what
/// covers it in `far.png` (distance to a shore, woodland, settlement).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Far {
    /// Half widths.
    pub rings: Vec<f64>,
    /// Samples along one side of a ring.
    pub side: usize,
    /// Half the width of the picture.
    pub reach: f64,
    #[serde(default, skip_serializing)]
    pub houses: Vec<Outlier>,
    /// By species: x, y, z, scale, yaw.
    #[serde(default, skip_serializing)]
    pub trees: std::collections::BTreeMap<String, Vec<[f64; 5]>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Outlier {
    pub z: f64,
    #[serde(flatten)]
    pub building: Building,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Place {
    pub name: Text,
    pub at: Vec3,
}
