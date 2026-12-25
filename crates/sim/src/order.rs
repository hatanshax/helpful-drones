//! Everything an operator can ask for. The game, the command line and programs on the network all speak this.

use crate::log::Mark;
use crate::people::Tag;
use crate::unit::{Hands, Item};
use crate::vehicle::Mode;
use hd_physics::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

/// A point on a route. `z` counts from the take-off point and only matters in the air.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Stop {
    pub x: f64,
    pub y: f64,
    #[serde(default)]
    pub z: Option<f64>,
    #[serde(default)]
    pub speed: Option<f64>,
    /// Compass bearing of the nose, degrees.
    #[serde(default)]
    pub heading: Option<f64>,
    #[serde(default)]
    pub pause: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Order {
    /// Sticks, sent as often as they change.
    Hands {
        unit: String,
        #[serde(flatten)]
        hands: Hands,
    },
    /// The pre-use check: battery, propellers, position fix, home point.
    Check {
        unit: String,
    },
    TakeOff {
        unit: String,
        #[serde(default = "ten")]
        height: f64,
    },
    Mode {
        unit: String,
        mode: Mode,
    },
    /// Along a route as it is given.
    Go {
        unit: String,
        route: Vec<Stop>,
        /// An aircraft climbs over whatever is known to stand between two places.
        #[serde(default)]
        over: bool,
    },
    /// Finds its own way to a place on the shared map: round buildings and what is known to block it on the ground,
    /// between the walls and out of the strongest current on the water, over everything known to stand there in the air.
    Reach {
        unit: String,
        x: f64,
        y: f64,
        /// Of an aircraft: above the place of take-off, but never close to what is known to stand there.
        #[serde(default)]
        z: Option<f64>,
        #[serde(default)]
        speed: Option<f64>,
        /// How close is close enough, m. As close as can be when left out.
        #[serde(default)]
        near: Option<f64>,
    },
    Hold {
        unit: String,
    },
    /// Height above home at which it returns.
    Transit {
        unit: String,
        height: f64,
    },
    /// Radians relative to the nose; field of view in radians. With `pan`, rad/s, the camera goes on turning from there.
    Look {
        unit: String,
        yaw: f64,
        pitch: f64,
        #[serde(default)]
        fov: Option<f64>,
        #[serde(default)]
        pan: f64,
    },
    /// Shows more by a factor, or less by one below 1, and goes on looking at the same: a camera that turns all round stops there.
    Zoom {
        unit: String,
        by: f64,
    },
    /// Keeps the camera on a place while the vehicle moves; leave `at` out to let go.
    Track {
        unit: String,
        #[serde(default)]
        at: Option<Vec3>,
    },
    /// Keeps the camera on another vehicle, however both move, with so many metres of its surroundings in the picture from top
    /// to bottom. Turning the camera by hand ends it.
    Watch {
        unit: String,
        whom: String,
        #[serde(default = "ten")]
        across: f64,
    },
    Thermal {
        unit: String,
        on: bool,
    },
    Lamp {
        unit: String,
        on: bool,
    },
    Relay {
        unit: String,
        on: bool,
    },
    Guard {
        unit: String,
        on: bool,
    },
    Speaker {
        unit: String,
        on: bool,
    },
    /// Radians; leave both out for automatic.
    Flippers {
        unit: String,
        #[serde(default)]
        front: Option<f64>,
        #[serde(default)]
        rear: Option<f64>,
    },
    Mast {
        unit: String,
        up: f64,
    },
    /// Water on or off. The stream goes where the camera looks, or stays on a place. Left to itself (`auto`), the nozzle
    /// finds its targets among what is known to burn within reach, and shuts when there is none.
    Hose {
        unit: String,
        on: bool,
        #[serde(default)]
        at: Option<Vec3>,
        #[serde(default)]
        auto: bool,
    },
    Release {
        unit: String,
        item: Item,
    },
    /// At the command post: fresh batteries and cargo.
    Service {
        unit: String,
        #[serde(default)]
        cargo: Vec<Item>,
    },
    /// Report what the camera sees at a picture coordinate (right, up; 1 at the upper edge).
    Mark {
        unit: String,
        mark: Mark,
        #[serde(default)]
        at: Vec2,
    },
    /// Report a place on the map.
    Pin {
        mark: Mark,
        at: Vec3,
    },
    Unmark {
        report: usize,
    },
    Triage {
        report: usize,
        tag: Tag,
    },
    Send {
        crew: String,
        report: usize,
    },
    /// Everyone out, or one crew.
    Withdraw {
        #[serde(default)]
        crew: Option<String>,
    },
    /// Crews down tools so that faint sounds can be heard.
    Quiet {
        seconds: f64,
    },
    /// Close the operation.
    Finish,
}

fn ten() -> f64 {
    10.0
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "why", rename_all = "snake_case")]
pub enum Refusal {
    NoSuch {
        name: String,
    },
    /// This vehicle has no such ability.
    NotFitted,
    NoLink,
    Broken,
    /// Must be at the command post, landed.
    NotAtBase,
    NotLanded,
    NotFlying,
    /// Being serviced.
    Busy,
    TooHeavy {
        limit: f64,
    },
    /// Nobody has talked to or looked closely at this person yet.
    Unassessed,
    NothingInView,
    /// Beyond the edge of the map.
    Outside,
    /// A test is taken by hand, and with the help that belongs to it.
    ByHand,
    /// Somebody outside flies or drives this vehicle.
    Remote,
    LowBattery,
    NoFix,
    NotCarried,
    CrewBusy,
    /// No proven way there; `look` is the ground to survey next.
    NoRoute {
        look: Option<Vec2>,
    },
    AirspaceClosed,
    TooWindy {
        gust: f64,
        limit: f64,
    },
    Finished,
}
