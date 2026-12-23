//! What a program and a simulation say to each other: one JSON object per line, one answer per request.
//!
//! An answer is `{"ok": …}` or `{"error": "…"}`. Lengths in metres, x east, y north, z up; angles in radians unless a field says
//! otherwise.

use hd_sim::log::{Entry, Score};
use hd_sim::order::Order;
use hd_sim::people::Stage;
use hd_sim::physics::{Quat, Vec2, Vec3};
use hd_sim::scenario::Posture;
use hd_sim::site::Text;
use hd_sim::twin::Layer;
use hd_sim::unit::{Model, Real};
use hd_sim::view::Board;
use hd_sim::{Refusal, Scenario, Sim};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Request {
    /// Which missions there are.
    List,
    /// Begins a mission.
    Open {
        scenario: Plan,
        /// Other gusts and errors than the scenario's own.
        #[serde(default)]
        seed: Option<u64>,
    },
    /// Which mission is on, and where on the globe.
    Brief,
    /// A mission as it is written, to be changed and opened again.
    Scenario { name: String },
    /// Gives orders, lets time pass, and tells what came of both.
    Step {
        #[serde(default)]
        seconds: f64,
        #[serde(default)]
        orders: Vec<Order>,
    },
    /// The next step by the book for every vehicle.
    Advice,
    /// One layer of the shared map.
    Chart { layer: Layer },
    /// Distances in the picture of a vehicle's camera, as a depth camera or a scanner would measure them.
    Depth {
        unit: String,
        #[serde(default = "wide")]
        width: usize,
        #[serde(default = "high")]
        height: usize,
        /// Of the height of the picture; the camera's own when left out.
        #[serde(default)]
        fov: Option<f64>,
        #[serde(default = "far")]
        reach: f64,
    },
    /// Where everything really is. No operator could know; programs that learn or are examined may.
    Truth,
    /// Has the coach play, or leaves the controls to the program.
    Coach { on: bool },
    /// Hands a vehicle to ArduPilot, which is expected to call on this UDP port. Without a port the vehicle is handed back.
    Ardupilot {
        unit: String,
        #[serde(default)]
        port: Option<u16>,
    },
    /// Puts a vehicle where the real one it stands for reports to be. Without a report it is a simulated one again.
    Mirror {
        unit: String,
        #[serde(default)]
        real: Option<Real>,
    },
}

fn wide() -> usize {
    64
}
fn high() -> usize {
    48
}
fn far() -> f64 {
    100.0
}

/// A mission by name, or written out.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum Plan {
    Named(String),
    Written(Box<Scenario>),
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    Ok(serde_json::Value),
    Error(String),
}

#[derive(Serialize)]
pub struct Head {
    pub name: String,
    pub title: Text,
    pub brief: Vec<Text>,
    pub level: u8,
    pub test: bool,
}

/// What there is to know before a mission begins.
#[derive(Serialize)]
pub struct Opening {
    pub scenario: String,
    pub title: Text,
    pub brief: Vec<Text>,
    pub site: Place,
    pub board: Board,
}

/// Where x 0, y 0 lies on the globe, and which part of it the site covers.
#[derive(Serialize)]
pub struct Place {
    pub name: Text,
    pub lat: f64,
    pub lon: f64,
    pub alt: f64,
    pub from: Vec2,
    pub to: Vec2,
}

impl Opening {
    pub fn of(s: &Sim) -> Self {
        let (site, g) = (&s.site.spec, &s.site.spec.grid);
        Self {
            scenario: format!("{}/{}", s.scenario.site, s.scenario.id),
            title: s.scenario.title.clone(),
            brief: s.scenario.brief.clone(),
            site: Place {
                name: site.name.clone(),
                lat: site.geo.lat,
                lon: site.geo.lon,
                alt: site.geo.alt,
                from: g.origin,
                to: g.origin + Vec2::new((g.nx - 1) as f64, (g.ny - 1) as f64) * g.cell,
            },
            board: Board::of(s),
        }
    }
}

#[derive(Serialize)]
pub struct Step {
    /// One per order: nothing, or why it was refused.
    pub answers: Vec<Option<Refusal>>,
    /// What happened since the last step.
    pub facts: Vec<Entry>,
    pub board: Board,
}

#[derive(Serialize)]
pub struct Chart {
    /// South-west corner, edge of a cell, and how many there are eastwards and northwards.
    pub origin: Vec2,
    pub cell: f64,
    pub nx: usize,
    pub ny: usize,
    /// Row by row from the south-west; null where nobody has looked yet.
    pub values: Vec<Option<f32>>,
}

#[derive(Serialize)]
pub struct Depth {
    pub at: Vec3,
    /// From the camera's axes (ahead, left, up) to the world's: x, y, z, w.
    pub attitude: Quat,
    pub fov: f64,
    pub width: usize,
    pub height: usize,
    /// Row by row from the upper left, along each ray; null where nothing is within reach.
    pub distance: Vec<Option<f32>>,
}

#[derive(Serialize)]
pub struct Truth {
    pub time: f64,
    pub units: Vec<TrueUnit>,
    pub people: Vec<TruePerson>,
    pub crews: Vec<TrueCrew>,
    /// Escaping gas that nobody has shut off yet.
    pub leaks: Vec<Vec2>,
    /// Heat of the fire, kW.
    pub fire: f64,
    pub score: Score,
}

#[derive(Serialize)]
pub struct TrueUnit {
    pub id: String,
    pub model: Model,
    pub at: Vec3,
    /// From the vehicle's axes (ahead, left, up) to the world's: x, y, z, w.
    pub attitude: Quat,
    pub velocity: Vec3,
    /// About the vehicle's axes, rad/s.
    pub spin: Vec3,
    pub wind: Vec3,
}

#[derive(Serialize)]
pub struct TruePerson {
    pub id: String,
    pub at: Vec3,
    pub posture: Posture,
    pub stage: Stage,
    pub vitality: f64,
}

#[derive(Serialize)]
pub struct TrueCrew {
    pub id: String,
    pub at: Vec3,
}

impl Truth {
    pub fn of(s: &Sim) -> Self {
        Self {
            time: s.time,
            units: s
                .units
                .iter()
                .map(|u| {
                    let body = s.world.body(u.body());
                    let pose = body.frame();
                    TrueUnit { id: u.id.clone(), model: u.model, at: pose.p, attitude: pose.q, velocity: body.vel, spin: pose.q.inverse() * body.spin, wind: u.around.wind }
                })
                .collect(),
            people: s.people.iter().map(|p| TruePerson { id: p.spec.id.clone(), at: p.at, posture: p.posture, stage: p.stage, vitality: p.vitality }).collect(),
            crews: s.crews.iter().map(|c| TrueCrew { id: c.id.clone(), at: c.at }).collect(),
            leaks: s.leaks.iter().map(|l| l.at).collect(),
            fire: s.fires.power(),
            score: s.score(),
        }
    }
}
