//! The scenario file: what happened to a site, who is there, and what help is at hand.

use crate::env::Weather;
use crate::exam::Exam;
use crate::site::spec::Prop;
use crate::site::{Fall, Text};
use crate::unit::{Item, Model};
use hd_physics::{Vec2, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Scenario {
    #[serde(default)]
    pub id: String,
    /// Folder of the site bundle; the scenario's own folder when empty.
    #[serde(default)]
    pub site: String,
    pub title: Text,
    #[serde(default)]
    pub brief: Vec<Text>,
    /// How much it asks of the operator: lessons stay below 10, missions begin there.
    #[serde(default)]
    pub level: u8,
    #[serde(default)]
    pub seed: u64,
    #[serde(default)]
    pub weather: Weather,
    /// Name of the terrain the disaster left behind.
    #[serde(default)]
    pub ground: Option<String>,
    #[serde(default)]
    pub falls: HashMap<String, Fall>,
    #[serde(default)]
    pub flood: Option<Flood>,
    #[serde(default)]
    pub blaze: Option<Blaze>,
    #[serde(default)]
    pub leaks: Vec<Leak>,
    /// Command post: antenna and crews.
    pub base: Vec2,
    /// The antenna's place and height above the ground, if it is not on the command post's own 6 m mast.
    #[serde(default)]
    pub antenna: Option<Vec3>,
    /// Where medics take people over; beside the command post if not given.
    #[serde(default)]
    pub reception: Option<Vec2>,
    /// Further handover points, such as a landing stage.
    #[serde(default)]
    pub landings: Vec<Vec2>,
    #[serde(default)]
    pub units: Vec<UnitSpec>,
    #[serde(default)]
    pub people: Vec<PersonSpec>,
    #[serde(default)]
    pub crews: Vec<CrewSpec>,
    #[serde(default)]
    pub staff: Vec<StaffSpec>,
    #[serde(default)]
    pub events: Vec<Event>,
    #[serde(default)]
    pub sectors: Vec<Sector>,
    /// Extra objects on the ground: fallen poles, wrecks, boulders.
    #[serde(default)]
    pub props: Vec<Prop>,
    /// Seconds; zero for no limit.
    #[serde(default)]
    pub limit: f64,
    /// Reference corrections available, so positions are good to centimetres.
    #[serde(default)]
    pub corrected: bool,
    /// How many people are missed, where that is known.
    #[serde(default)]
    pub missing: Option<usize>,
    #[serde(default)]
    pub exam: Option<Exam>,
    /// In an exercise: what the instructor says when a step or fact comes up for the first time.
    #[serde(default)]
    pub says: BTreeMap<String, Text>,
}

impl Scenario {
    /// Place among the medics for the nth person handed over, and which way it faces: rows of four, looking at the command post.
    pub fn seat(&self, n: usize) -> (Vec2, f64) {
        let middle = self.reception.unwrap_or(self.base + Vec2::new(7.0, 7.0));
        let ahead = (self.base - middle).normalize_or(Vec2::X);
        let (row, place) = ((n / 4) as f64, (n % 4) as f64);
        (middle + ahead.perp() * (1.1 * (place - 1.5)) - ahead * (1.6 * row), ahead.to_angle())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Flood {
    /// River discharge, m3/s.
    pub discharge: f64,
    #[serde(default)]
    pub breach: Option<BreachSpec>,
    /// Seconds of flow already worked out before the mission starts.
    #[serde(default)]
    pub lead: f64,
    #[serde(default)]
    pub tide: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BreachSpec {
    /// Corners of the stretch of dyke that fails.
    pub from: Vec2,
    pub to: Vec2,
    pub sill: f64,
    pub start: f64,
    pub duration: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Blaze {
    pub building: String,
    /// In the building's frame.
    pub at: Vec2,
    /// kW when it is noticed.
    pub power: f64,
    /// Seconds from then until the mission starts, in which it grows and fills the building with smoke.
    #[serde(default)]
    pub lead: f64,
}

/// Escaping propane: heavier than air, it pools near the ground.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Leak {
    pub at: Vec2,
    pub radius: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UnitSpec {
    pub id: String,
    pub name: Text,
    pub model: Model,
    pub at: Vec2,
    #[serde(default)]
    pub yaw: f64,
    #[serde(default)]
    pub cargo: Vec<Item>,
    #[serde(default = "full")]
    pub charge: f64,
    /// Tows a fire hose that is coupled to something here.
    #[serde(default)]
    pub hose: Option<Vec2>,
}

fn full() -> f64 {
    1.0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Posture {
    Standing,
    Waving,
    Sitting,
    Crouching,
    Lying,
    Floating,
    Clinging,
    Walking,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Spot {
    #[default]
    Ground,
    /// On whatever is highest there.
    Top,
    /// On the slab of a collapsed or open building.
    Inside,
    Water,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Call {
    Knock,
    Shout,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PersonSpec {
    pub id: String,
    pub name: Text,
    pub age: u32,
    /// Avatar for the display.
    pub look: String,
    /// On the map, or in the building's frame when `building` is given.
    pub at: Vec2,
    #[serde(default)]
    pub building: Option<String>,
    #[serde(default)]
    pub spot: Spot,
    #[serde(default)]
    pub yaw: f64,
    pub posture: Posture,
    /// 1 well, below 0.35 unresponsive.
    #[serde(default = "full")]
    pub vitality: f64,
    /// Lost per minute without help.
    #[serde(default)]
    pub decline: f64,
    #[serde(default)]
    pub call: Option<Call>,
    /// Can go on foot once shown the way.
    #[serde(default)]
    pub walks: bool,
    /// What would help most, as they will tell.
    #[serde(default)]
    pub needs: Option<Item>,
    /// Minutes a crew needs to free this person.
    #[serde(default)]
    pub pinned: f64,
    /// What they say when reached, in order.
    #[serde(default)]
    pub story: Vec<Text>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CrewSpec {
    pub id: String,
    pub name: Text,
    pub at: Vec2,
    /// Breathing apparatus and heat protection.
    #[serde(default)]
    pub masked: bool,
}

/// Somebody at work who needs no help: an instructor, spotters, the people at the command post.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StaffSpec {
    /// Avatar for the display.
    pub look: String,
    pub at: Vec2,
    #[serde(default)]
    pub spot: Spot,
    /// Height of a seat above that, m.
    #[serde(default)]
    pub seat: Option<f64>,
    #[serde(default)]
    pub yaw: f64,
    #[serde(default)]
    pub talks: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Event {
    /// Announced `warning` seconds ahead by the early-warning system.
    Aftershock {
        at: f64,
        peak: f64,
        seconds: f64,
        warning: f64,
        /// What it brings down.
        #[serde(default)]
        debris: Vec<Prop>,
    },
    /// A crewed helicopter crosses the area; unmanned aircraft must be out of the way.
    Helicopter {
        at: f64,
        warning: f64,
        seconds: f64,
        line: [Vec3; 2],
        /// People it hoists on the way, provided their place has been reported.
        #[serde(default)]
        lift: Vec<String>,
    },
    /// A radio message, with the place it speaks of if that is known.
    Note {
        at: f64,
        text: Text,
        #[serde(default)]
        place: Option<Vec2>,
    },
}

impl Event {
    pub fn at(&self) -> f64 {
        match self {
            Self::Aftershock { at, warning, .. } | Self::Helicopter { at, warning, .. } => at - warning,
            Self::Note { at, .. } => *at,
        }
    }
}

/// An area to search, as a polygon.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Sector {
    pub name: Text,
    pub outline: Vec<Vec2>,
    /// Under a roof: only what drives in can search it.
    #[serde(default)]
    pub inside: bool,
}
