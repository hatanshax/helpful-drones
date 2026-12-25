//! One unmanned vehicle on the job: airframe, sensors, link, cargo and the failsafes tying them together.

use crate::env::radio::{Band, Path};
use crate::env::sound::{self, Cry, Noise};
use crate::env::{Air, Fires, Smoke, Water, stream};
use crate::sense::camera::{Target, Watch};
use crate::sense::{Eye, Gnss};
use crate::site::Text;
use crate::vehicle::crawler::{TRACK_RADIUS, Trim};
use crate::vehicle::helm::{Course, Helm};
use crate::vehicle::pilot::SIGHT;
use crate::vehicle::*;
use crate::{DT, layer};
use hd_physics::{BodyId, Hull, Pose, Quat, Vec2, Vec3, World};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::Arc;

/// Within this distance an aircraft also minds what it is not flying towards, m.
const BESIDE: f64 = 18.0;
/// Quality below which a link carries no picture any more.
const PICTURE: f64 = 0.03;

/// How far something `half` as wide, and as high as from the lower to the upper of two levels, gets before it meets anything.
fn lane(world: &World, from: Vec3, way: Vec3, half: f64, [low, high]: [f64; 2]) -> f64 {
    let turn = Quat::from_rotation_z(way.y.atan2(way.x)) * Quat::from_rotation_y(-way.z.asin());
    let tall = (high - low) * 0.5 * way.truncate().length() + half * way.z.abs();
    let blocked = |far: f64| {
        let middle = from + Vec3::Z * (low + high) * 0.5 + way * far * 0.5;
        world.blocked(&Arc::new(Hull::cuboid(Vec3::new(far * 0.5, half, tall))), &Pose::new(middle, turn), layer::SOLID | layer::FOLIAGE)
    };
    if !blocked(SIGHT) {
        return f64::INFINITY;
    }
    let (mut free, mut shut) = (0.0, SIGHT);
    while shut - free > 0.2 {
        let far = (free + shut) * 0.5;
        *if blocked(far) { &mut shut } else { &mut free } = far;
    }
    free
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Model {
    Hexa,
    Quad,
    Crawler,
    Boat,
}

impl Model {
    pub fn flies(self) -> bool {
        matches!(self, Self::Hexa | Self::Quad)
    }
}

/// Things a vehicle can carry to people.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Item {
    /// Water, food, warm blanket.
    Relief,
    LifeBuoy,
    Medicine,
    Handset,
}

impl Item {
    pub fn mass(self) -> f64 {
        match self {
            Self::Relief => 2.0,
            Self::LifeBuoy => 2.5,
            Self::Medicine => 1.0,
            Self::Handset => 0.6,
        }
    }
    pub fn half(self) -> Vec3 {
        match self {
            Self::LifeBuoy => Vec3::new(0.36, 0.36, 0.055),
            Self::Relief => Vec3::new(0.16, 0.12, 0.11),
            Self::Medicine => Vec3::new(0.12, 0.09, 0.07),
            Self::Handset => Vec3::new(0.06, 0.04, 0.03),
        }
    }
}

pub enum Craft {
    Air(Box<Rotorcraft>),
    Ground(Box<Crawler>),
    Sea(Box<Boat>),
}

/// Stick deflections as sent by the operator: forward, right, up, clockwise.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hands {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub r: f64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Link {
    /// 0 lost, 1 clean.
    pub video: f64,
    pub control: f64,
    /// Seconds without control, and without a picture: what goes through walls for the one is not enough for the other, and a camera
    /// may be broken.
    pub silent: f64,
    pub dark: f64,
    /// Through the relay rather than directly.
    pub relayed: bool,
}

/// An aircraft that passes on the radio of the others.
#[derive(Clone, Copy, Debug)]
pub struct Hop {
    pub at: Vec3,
    /// How well it hears the antenna itself.
    pub up: f64,
}

/// Why a failsafe took over.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    LinkLost,
    LowBattery,
}

/// What a real vehicle tells of itself. Its stand-in in the simulation goes where it goes.
#[derive(Clone, Debug, Deserialize)]
pub struct Real {
    pub at: Vec3,
    #[serde(default)]
    pub velocity: Vec3,
    /// Compass bearing of the nose, degrees; nose up and right side down, rad.
    pub heading: f64,
    #[serde(default)]
    pub pitch: f64,
    #[serde(default)]
    pub roll: f64,
    /// Motors turning.
    #[serde(default)]
    pub running: bool,
    /// 0 to 1.
    #[serde(default)]
    pub charge: Option<f64>,
}

impl Real {
    /// Reports older than this are no longer carried forward, s.
    const STALE: f64 = 2.0;
    /// Time in which the stand-in makes up for a difference, s, and a difference it does not cross but jumps, m.
    const PULL: f64 = 0.15;
    const JUMP: f64 = 8.0;

    fn attitude(&self) -> Quat {
        let yaw = std::f64::consts::FRAC_PI_2 - self.heading.to_radians();
        Quat::from_rotation_z(yaw) * Quat::from_rotation_y(-self.pitch) * Quat::from_rotation_x(self.roll)
    }

    /// Takes a body along, `age` seconds after the report.
    fn lead(&self, world: &mut World, body: BodyId, age: f64) {
        let goal = Pose::new(self.at + self.velocity * age.clamp(0.0, Self::STALE), self.attitude());
        let body = world.body_mut(body);
        let now = body.frame();
        let off = goal.p - now.p;
        if off.length() > Self::JUMP {
            body.set_frame(goal);
        }
        let turn = goal.q * now.q.inverse();
        let (axis, angle) = if turn.w < 0.0 { -turn } else { turn }.to_axis_angle();
        body.vel = if age < Self::STALE { self.velocity } else { Vec3::ZERO } + off.clamp_length_max(Self::JUMP) / Self::PULL;
        body.spin = axis * (angle / Self::PULL);
    }
}

/// A parcel on its way down on a line.
#[derive(Clone, Copy, Debug)]
pub struct Winch {
    /// Index among the released items.
    pub drop: usize,
    pub joint: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Harm {
    Crashed,
    Drowned,
    Overheated,
    Drained,
    /// A boat on its back.
    Capsized,
}

/// The water cannon of a robot that tows a hose.
#[derive(Clone, Debug, Default)]
pub struct Nozzle {
    /// Whether water comes out.
    pub open: bool,
    /// A place on the map it keeps to. Without one it follows the camera.
    pub on: Option<Vec3>,
    /// Whether it finds its targets by itself.
    pub auto: bool,
    /// Relative to the robot, rad: left and up.
    pub yaw: f64,
    pub pitch: f64,
    /// The hose as it lies behind the robot, from where it began.
    pub line: Vec<Vec3>,
}

impl Nozzle {
    /// In the robot's frame.
    const MOUNT: Vec3 = Vec3::new(0.30, 0.0, 0.26);
    /// Where the hose touches the ground behind it.
    const STERN: Vec3 = Vec3::new(-0.62, -0.15, -TRACK_RADIUS);
    /// How far it turns to either side, down and up, rad, and how fast, rad/s.
    const SIDE: f64 = 1.5;
    const LOW: f64 = -0.35;
    const HIGH: f64 = 1.0;
    const TURN: f64 = 1.4;
    /// Drag of a filled hose on the ground, N per metre, and the length beyond which more hands help pulling.
    const WEIGHT: f64 = 1.5;
    const PULLED: f64 = 50.0;
    /// Between two points of the hose, m.
    const KINK: f64 = 0.5;

    /// Ready beside its robot, the hose laid out from where it is coupled.
    pub fn laid(from: Vec3, robot: Vec3) -> Self {
        let n = ((robot - from).length() / Self::KINK).ceil().max(1.0);
        Self { line: (0..=n as usize).map(|i| from.lerp(robot, i as f64 / n)).collect(), ..Default::default() }
    }

    pub fn way(&self) -> Vec3 {
        Quat::from_rotation_z(self.yaw) * Quat::from_rotation_y(-self.pitch) * Vec3::X
    }

    /// Where the stream begins and which way it leaves.
    pub fn muzzle(&self, robot: &Pose) -> (Vec3, Vec3) {
        (robot.point(Self::MOUNT), robot.q * self.way())
    }

    /// Turns towards what the stream is to hit. Returns the heading the robot itself should take when that lies too far aside.
    fn aim(&mut self, robot: &Pose, goal: Vec3, dt: f64) -> Option<f64> {
        let d = robot.inv_point(goal) - Self::MOUNT;
        let ahead = d.truncate().length().max(0.5);
        let (yaw, pitch) = (d.y.atan2(d.x), stream::elevate(ahead, d.z).unwrap_or(0.7));
        let step = |from: f64, to: f64| from + (to - from).clamp(-Self::TURN * dt, Self::TURN * dt);
        self.yaw = step(self.yaw, yaw.clamp(-Self::SIDE, Self::SIDE));
        self.pitch = step(self.pitch, pitch.clamp(Self::LOW, Self::HIGH));
        let flat = goal - robot.p;
        (yaw.abs() > Self::SIDE - 0.1).then(|| flat.y.atan2(flat.x))
    }

    /// The hose follows, and is drawn in again when the robot comes back over it.
    fn trail(&mut self, at: Vec3) {
        if self.line.last().is_some_and(|p| (*p - at).length() < Self::KINK) {
            return;
        }
        let n = self.line.len();
        if let Some(i) = self.line[..n.saturating_sub(4)].iter().position(|p| (*p - at).length() < 0.8) {
            self.line.truncate(i + 1);
        }
        self.line.push(at);
    }

    fn length(&self) -> f64 {
        self.line.len() as f64 * Self::KINK
    }
}

/// Another vehicle that a camera keeps to.
#[derive(Clone, Copy, Debug)]
pub struct Ward {
    pub unit: usize,
    /// How much of its surroundings the picture shows from top to bottom, m.
    pub across: f64,
}

impl Ward {
    pub const LEAST: f64 = 2.0;
    pub const MOST: f64 = 200.0;
}

/// Something heard that is not a machine.
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Hearing {
    /// dB above everything else; useful from about 3.
    pub margin: f64,
    /// ENU angle towards it.
    pub bearing: f64,
    /// Knocking rather than a voice.
    pub knock: bool,
    /// About how far off somebody knocks, m, when it was felt through the ground.
    pub range: Option<f64>,
    #[serde(skip)]
    pub person: Option<usize>,
}

pub struct Unit {
    pub id: String,
    pub name: Text,
    pub model: Model,
    pub craft: Craft,
    pub eye: Eye,
    /// A place on the map the camera keeps to, and whom it follows there.
    pub gaze: Option<Vec3>,
    pub ward: Option<Ward>,
    /// Where it was, as far as it knew, when it was last heard.
    pub heard: Vec3,
    /// How far off the measured position is, going by where that place shows in the picture.
    slip: Vec3,
    pub watch: Watch,
    pub gnss: Gnss,
    pub nav: Nav,
    pub helm: Helm,
    pub link: Link,
    pub home: Vec3,
    pub cargo: Vec<Item>,
    pub lamp: bool,
    pub speaker: bool,
    pub relay: bool,
    /// Camera and light raised on the mast, 0 to 1.
    pub mast: f64,
    pub mast_goal: f64,
    pub nozzle: Option<Nozzle>,
    pub winch: Option<Winch>,
    /// Share of the lower explosive limit, %.
    pub gas: f64,
    /// Looked over before use.
    pub checked: bool,
    /// Being given fresh batteries until this time, and what will then be on board.
    pub service: Option<(f64, Vec<Item>)>,
    /// Set while a failsafe is in charge.
    pub duty: Option<Why>,
    /// The operator declined to come home on low battery.
    overruled: bool,
    pub hearing: Option<Hearing>,
    pub noise: f64,
    /// How far off it would feel a faint knock in the rubble right now, m.
    pub earshot: f64,
    /// Inside the electronics bay, C.
    pub warmth: f64,
    pub harm: Option<Harm>,
    /// Hardest knock of the current step, m/s, and the hardest against something upright.
    pub knock: f64,
    pub bump: f64,
    /// Seconds a boat has been lying on its side or back.
    over: f64,
    pub around: Around,
    pub trail: Vec<Vec3>,
    /// Driven from outside, by another autopilot or by the vehicle it stands for, which then owns modes and failsafes.
    pub remote: bool,
    /// The latest report of the real vehicle, and when it came.
    real: Option<(Real, f64)>,
    hands: VecDeque<(f64, Hands)>,
    shelter: f64,
    due: f64,
}

/// What a unit needs to know about its surroundings to take a step.
pub struct Scene<'a> {
    pub air: &'a Air,
    pub water: Option<&'a Water>,
    pub smoke: Option<&'a Smoke>,
    pub fires: &'a Fires,
    pub time: f64,
}

/// Where the mast has to be for a robot's camera to see over its own raised flippers.
pub const LOOKOUT: f64 = 0.35;
/// How much warmer than the air around it a machine gets in radiant heat, K per kW/m2.
const GLARE: f64 = 25.0;
/// Voltage collapses near empty: aircraft come down while there is still thrust to land with, wherever they are.
const RESERVE: f64 = 0.045;

impl Unit {
    pub fn new(world: &mut World, id: &str, name: Text, model: Model, at: Vec3, yaw: f64, corrected: bool, seed: u64) -> Self {
        let deg = f64::to_radians;
        let stance = match model {
            Model::Hexa => Airframe::hexa().stance(),
            Model::Quad => Airframe::quad().stance(),
            Model::Crawler => crawler::TRACK_RADIUS + 0.005,
            Model::Boat => 0.20,
        };
        let frame = crate::site::parts::yawed(at + Vec3::Z * (stance + 0.01), yaw);
        let (craft, eye) = match model {
            Model::Hexa => {
                (Craft::Air(Box::new(Rotorcraft::new(world, Airframe::hexa(), frame))), Eye::new(Vec3::new(0.24, 0.0, -0.16), true, (deg(3.2), deg(55.0)), (deg(-90.0), deg(25.0))))
            }
            Model::Quad => {
                (Craft::Air(Box::new(Rotorcraft::new(world, Airframe::quad(), frame))), Eye::new(Vec3::new(0.20, 0.0, -0.13), true, (deg(2.4), deg(55.0)), (deg(-90.0), deg(30.0))))
            }
            Model::Crawler => (Craft::Ground(Box::new(Crawler::new(world, frame))), Eye::new(Vec3::new(0.16, 0.0, 0.24), false, (deg(12.0), deg(68.0)), (deg(-60.0), deg(70.0)))),
            Model::Boat => (Craft::Sea(Box::new(Boat::new(world, frame).moor(world))), Eye::new(Vec3::new(0.10, 0.0, 1.50), true, (deg(6.0), deg(60.0)), (deg(-50.0), deg(30.0)))),
        };
        let nav = Nav { pos: frame.p, vel: Vec3::ZERO, q: frame.q, fix: Fix::Single, height: 0.0, touching: true };
        Self {
            id: id.into(),
            name,
            model,
            craft,
            eye,
            gaze: None,
            ward: None,
            heard: frame.p,
            slip: Vec3::ZERO,
            watch: Watch::new(seed, id),
            gnss: Gnss::new(corrected, model == Model::Crawler, seed, id),
            nav,
            helm: Helm::default(),
            link: Link { video: 1.0, control: 1.0, ..Default::default() },
            home: frame.p,
            cargo: Vec::new(),
            lamp: false,
            speaker: false,
            relay: model.flies(),
            mast: LOOKOUT,
            mast_goal: LOOKOUT,
            nozzle: None,
            winch: None,
            gas: 0.0,
            checked: false,
            service: None,
            duty: None,
            overruled: false,
            hearing: None,
            noise: 0.0,
            earshot: 0.0,
            warmth: 25.0,
            harm: None,
            knock: 0.0,
            bump: 0.0,
            over: 0.0,
            around: Around { wind: Vec3::ZERO, density: 1.2, height: 0.0 },
            trail: Vec::new(),
            remote: false,
            real: None,
            hands: VecDeque::new(),
            shelter: 0.0,
            due: 0.0,
        }
    }

    pub fn body(&self) -> BodyId {
        match &self.craft {
            Craft::Air(c) => c.body,
            Craft::Ground(c) => c.body,
            Craft::Sea(c) => c.body,
        }
    }
    /// Whether a body is the vehicle or one of its flippers.
    pub fn owns(&self, body: BodyId) -> bool {
        match &self.craft {
            Craft::Ground(c) => c.ids().contains(&body),
            _ => self.body() == body,
        }
    }
    pub fn battery(&self) -> &Battery {
        match &self.craft {
            Craft::Air(c) => &c.battery,
            Craft::Ground(c) => &c.battery,
            Craft::Sea(c) => &c.battery,
        }
    }
    pub fn battery_mut(&mut self) -> &mut Battery {
        match &mut self.craft {
            Craft::Air(c) => &mut c.battery,
            Craft::Ground(c) => &mut c.battery,
            Craft::Sea(c) => &mut c.battery,
        }
    }
    pub fn watts(&self) -> f64 {
        match &self.craft {
            Craft::Air(c) => c.watts,
            Craft::Ground(c) => c.watts,
            Craft::Sea(c) => c.watts,
        }
    }
    pub fn frame(&self, world: &World) -> Pose {
        world.body(self.body()).frame()
    }
    /// Whether its camera shows the operator anything worth having.
    pub fn watching(&self) -> bool {
        self.harm.is_none() && self.link.video > 0.15 && (!matches!(self.craft, Craft::Air(_)) || self.airborne())
    }
    pub fn airborne(&self) -> bool {
        matches!(&self.craft, Craft::Air(c) if c.flying()) && self.around.height > 0.8
    }
    /// What it may carry, kg.
    pub fn capacity(&self) -> f64 {
        match &self.craft {
            Craft::Air(c) => c.frame.payload,
            Craft::Ground(_) => 12.0,
            Craft::Sea(_) => 40.0,
        }
    }
    /// The operator has taken charge again.
    pub fn free(&mut self) {
        self.overruled |= self.duty == Some(Why::LowBattery);
        self.duty = None;
    }
    /// Metres from the body origin to the ground it stands on.
    pub fn stance(&self) -> f64 {
        match &self.craft {
            Craft::Air(c) => c.frame.stance(),
            Craft::Ground(_) => crawler::TRACK_RADIUS,
            Craft::Sea(_) => 0.1,
        }
    }

    /// Charge an aircraft has to be down with.
    fn reserve(&self) -> f64 {
        if matches!(self.craft, Craft::Air(_)) { RESERVE } else { 0.0 }
    }

    /// Share of the battery that a second of the present work takes.
    fn drain(&self) -> f64 {
        self.watts().max(30.0) / (self.battery().energy() * 3600.0)
    }

    /// Seconds of work left at the present draw, and seconds needed to get home.
    pub fn endurance(&self) -> (f64, f64) {
        let left = (self.battery().charge - self.reserve()).max(0.0) / self.drain();
        let way = (self.home - self.nav.pos).truncate().length();
        let back = match &self.craft {
            Craft::Air(c) if c.flying() => way / (c.frame.speed * 0.6) + self.nav.height / 1.5 + (c.pilot.transit - (self.nav.pos.z - self.home.z)).max(0.0) / 3.0 + 15.0,
            Craft::Air(_) => 0.0,
            Craft::Ground(_) => way / 0.6,
            Craft::Sea(_) => way / 2.0,
        };
        (left, back)
    }

    /// Charge at which it has to set out for home to arrive with its reserve.
    pub fn bingo(&self) -> f64 {
        self.reserve() + self.endurance().1 * 1.08 * self.drain()
    }

    /// What sticks pushed all the way ask for.
    pub fn rates(&self) -> Rates {
        match &self.craft {
            Craft::Air(c) => c.pilot.rates(),
            Craft::Ground(_) => helm::CRAWL,
            Craft::Sea(_) => helm::SAIL,
        }
    }

    /// Raw motor commands from an outside autopilot: 0 to 1 for rotors, -1 to 1 for tracks and jets, the left one first.
    /// With `None` the vehicle looks after itself again, and stays where it is.
    pub fn drive(&mut self, motors: Option<&[f64]>) {
        let pair = |m: &[f64]| [0, 1].map(|i| m.get(i).copied().unwrap_or(0.0));
        if motors.is_none() && self.remote {
            match &mut self.craft {
                Craft::Air(c) => {
                    c.pilot.set_mode(if self.nav.height > 0.2 { Mode::Hold } else { Mode::Off }, &self.nav);
                    c.pilot.home = self.home;
                }
                _ => self.helm.set(Course::Hold),
            }
        }
        self.remote = motors.is_some();
        match &mut self.craft {
            Craft::Air(c) => c.direct = motors.map(<[f64]>::to_vec),
            Craft::Ground(c) => c.direct = motors.map(pair),
            // Whoever steers it knows nothing of a boat hook.
            Craft::Sea(c) => (c.throttle, c.aground) = (motors.map_or([0.0; 2], pair), false),
        }
    }

    /// Stands for a real vehicle from its first report on. With `None` it is a simulated one again.
    pub fn mirror(&mut self, real: Option<Real>, time: f64) {
        if let Some(charge) = real.as_ref().and_then(|r| r.charge) {
            self.battery_mut().charge = charge.clamp(0.0, 1.0);
        }
        // Rotors at the speed of a hover, tracks and jets at rest: they only have to look alive.
        let idle = match &self.craft {
            Craft::Air(c) => real.as_ref().map(|r| vec![if r.running { 0.6 } else { 0.0 }; c.frame.rotors.len()]),
            _ => real.as_ref().map(|_| vec![0.0; 2]),
        };
        self.drive(idle.as_deref());
        if let Craft::Sea(c) = &mut self.craft {
            c.berth = None;
        }
        self.real = real.map(|r| (r, time));
    }

    pub fn hands(&mut self, time: f64, hands: Hands) {
        self.hands.push_back((time, hands));
    }

    /// Where the vehicle takes the sticks to be.
    pub fn held(&self) -> Hands {
        match &self.craft {
            Craft::Air(c) => {
                let s = c.pilot.sticks;
                Hands { x: s.pitch, y: s.roll, z: s.climb, r: s.yaw }
            }
            _ => Hands { x: self.helm.x, r: self.helm.r, ..Default::default() },
        }
    }

    /// Estimation, link, failsafes and outer control loops, once per step.
    pub fn think(&mut self, world: &mut World, scene: &Scene) {
        let body = world.body(self.body());
        let (truth, vel, spin) = (body.frame(), body.vel, body.spin);
        self.gnss.step(world, truth.p + Vec3::Z * 0.3, self.body(), DT);
        if self.real.is_some() {
            // It reports what it measures.
            self.gnss.error = Vec3::ZERO;
        }
        self.survey(world, scene, &truth);

        let touching = world.touches().any(|t| t.body == self.body());
        self.nav = Nav { pos: truth.p + self.gnss.error, vel, q: truth.q, fix: self.gnss.fix, height: self.around.height - self.stance(), touching };
        if self.link.control > 0.0 {
            self.heard = self.nav.pos;
        }
        self.obey(scene.time);
        self.failsafe();

        if self.harm.is_some() {
            return self.fail();
        }
        match &mut self.craft {
            Craft::Air(c) => {
                if c.direct.is_none() {
                    c.think(&self.nav, DT);
                } else if self.nav.height < 0.2 {
                    // An outside autopilot does not say where it takes off.
                    self.home = self.nav.pos;
                }
            }
            Craft::Ground(c) => {
                match c.direct {
                    Some([left, right]) => _ = Driver::flip(c, world, (left + right) * 0.5 * crawler::TOP_SPEED),
                    None => self.helm.crawler(c, world, &self.nav, DT),
                }
                c.think(world, DT);
            }
            Craft::Sea(_) if self.remote => {}
            Craft::Sea(c) => {
                let flow = scene.water.and_then(|w| w.at(truth.p.truncate())).map_or(Vec2::ZERO, |h| h.flow);
                self.helm.boat(c, world, &self.nav, spin.z, flow, scene.water, DT);
            }
        }
        let seen = Pose::new(self.nav.pos + self.slip, self.nav.q);
        if let Some(goal) = self.gaze {
            self.eye.face(&seen, goal);
        }
        self.eye.step(DT);
        self.point(world, &truth, &seen);
        if self.trail.last().is_none_or(|p| (*p - truth.p).length() > 0.5) {
            self.trail.push(truth.p);
        }
    }

    /// Once the place to look at or to hit is in the picture, it is followed there and no longer on the map.
    fn follow(&mut self, world: &World, truth: &Pose) {
        let Some(goal) = self.nozzle.as_ref().and_then(|n| n.on).or(self.gaze) else { return };
        if self.shows(world, &self.eye.pose(truth), goal) {
            self.slip += (truth.p - self.nav.pos - self.slip) * 0.06;
        }
    }

    /// Whether a place is in the picture with nothing in front of it.
    fn shows(&self, world: &World, eye: &Pose, goal: Vec3) -> bool {
        let d = goal - eye.p;
        self.eye.project(eye, goal).is_some_and(|q| q.abs().max_element() < 1.2)
            && world.ray(eye.p, d.normalize(), d.length(), layer::SOLID, Some(self.body())).is_none_or(|h| (h.point - goal).length() < 1.5)
    }

    /// Shows more or less by a factor, as far as the lens goes.
    pub fn zoom(&mut self, world: &World, by: f64) {
        self.eye.aim(self.eye.want.0, self.eye.want.1, self.eye.want.2 * by);
        let from = self.eye.pose(&self.frame(world)).p;
        if let (Some(w), Some(goal)) = (&mut self.ward, self.gaze) {
            w.across = (2.0 * (self.eye.want.2 * 0.5).tan() * (goal - from).length()).clamp(Ward::LEAST, Ward::MOST);
        }
    }

    /// Turns the camera after another vehicle: to where the picture shows it, or else to where that says it is. What has fallen silent
    /// is looked for where it was seen last.
    pub fn attend(&mut self, world: &World, across: f64, other: &Self) {
        let eye = self.eye.pose(&self.frame(world));
        let shown = Some(other.frame(world).p).filter(|at| self.shows(world, &eye, *at));
        let goal = shown.or((other.link.control > 0.0).then_some(other.heard)).or(self.gaze).unwrap_or(other.heard);
        self.gaze = Some(goal);
        self.eye.aim(self.eye.want.0, self.eye.want.1, 2.0 * (across * 0.5 / (goal - eye.p).length().max(0.5)).atan());
    }

    /// Keeps the stream on its goal: a place on the map, or whatever is in the middle of the picture.
    fn point(&mut self, world: &World, truth: &Pose, robot: &Pose) {
        let me = self.body();
        let Some(n) = &mut self.nozzle else { return };
        n.trail(truth.point(Nozzle::STERN));
        if !n.open {
            self.helm.face = None;
            return;
        }
        let goal = n.on.unwrap_or_else(|| {
            let eye = self.eye.pose(robot);
            let way = eye.q * Vec3::X;
            let real = self.eye.pose(truth);
            eye.p + way * world.ray(real.p, way, 40.0, layer::SOLID, Some(me)).map_or(25.0, |h| h.distance)
        });
        let turn = n.aim(robot, goal, DT);
        self.helm.face = turn.filter(|_| n.on.is_some());
    }

    fn fail(&mut self) {
        match &mut self.craft {
            Craft::Air(c) => {
                c.direct = None;
                c.pilot.mode = Mode::Off;
            }
            Craft::Ground(c) => c.powered = false,
            Craft::Sea(c) => c.powered = false,
        }
        (self.lamp, self.relay, self.speaker) = (false, false, false);
        if let Some(n) = &mut self.nozzle {
            (n.open, n.auto) = (false, false);
        }
    }

    /// Slow measurements: height, wind, shelter, proximity.
    fn survey(&mut self, world: &mut World, scene: &Scene, truth: &Pose) {
        self.due -= DT;
        if self.due > 0.0 {
            return;
        }
        self.due = 0.05;
        self.follow(world, truth);
        let me = self.body();
        let at = truth.p;
        let down = world.ray(at, -Vec3::Z, 300.0, layer::SOLID | layer::FOLIAGE, Some(me)).map_or(300.0, |h| h.distance);
        let surface = scene.water.and_then(|w| w.at(at.truncate())).map_or(300.0, |h| at.z - h.level).max(0.0);
        let height = down.min(surface);
        let up = scene.air.way().extend(0.0);
        // Ask upwind for shelter; a house at ten metres still takes the edge off.
        let lee = world.ray(at, -up, 45.0, layer::SOLID | layer::FOLIAGE, Some(me)).map_or(0.0, |h| (-h.distance / 14.0).exp());
        let roofed = if self.gnss.sky < 0.2 { 1.0 } else { 0.0_f64 };
        self.shelter += (lee.max(roofed) - self.shelter) * 0.15;
        self.around = Around { wind: scene.air.at(at, height, self.shelter), density: scene.air.density, height };
        if let Craft::Air(c) = &mut self.craft {
            // Its sensors look into cones: an edge just below the feet or above the rotors shows from afar as well. What it
            // flies over closely does not count as standing in the way.
            let heights = [-(c.frame.stance() + 0.7).min(down - 0.5).max(0.0), 0.0, 0.5];
            let look = |up: f64, way: Vec3| world.ray(at + Vec3::Z * up, way, BESIDE, layer::SOLID | layer::FOLIAGE, Some(me)).map_or(f64::INFINITY, |h| h.distance);
            let round = (0..8).map(|k| {
                let way = Vec2::from_angle(k as f64 * std::f64::consts::FRAC_PI_4).extend(0.0);
                (way, heights.map(|up| look(up, way)).into_iter().fold(f64::INFINITY, f64::min))
            });
            // Where it is going, and where it is meant to go, nothing is too thin to be seen: straight ahead, or down there if
            // it sinks.
            let way = |v: Vec3, least: f64| Some(if v.z < -0.3 { v } else { v.with_z(0.0) }).filter(|v| v.length() > least).map(|v| v.normalize());
            let going = way(self.nav.vel, 1.0);
            let meant = way(c.pilot.wish, 0.3).filter(|w| going.is_none_or(|g| g.dot(*w) < 0.998));
            let lanes = [going, meant].into_iter().flatten().map(|way| (way, lane(world, at, way, c.frame.reach() + 0.25, [heights[0], heights[2]])));
            let sides = round.chain(lanes).chain([(Vec3::Z, look(0.0, Vec3::Z))]).map(|(way, reach)| (way, reach - 0.6));
            c.pilot.near = sides.chain([(-Vec3::Z, down - c.frame.stance())]).filter(|(_, reach)| *reach < SIGHT).collect();
        }
    }

    /// Commands take effect after the delay of the link.
    fn obey(&mut self, time: f64) {
        let delay = 0.06 + 0.30 * (1.0 - self.link.control);
        let mut now = None;
        while self.hands.front().is_some_and(|(t, _)| t + delay <= time) {
            now = self.hands.pop_front().map(|h| h.1);
        }
        if self.link.control <= 0.0 {
            now = Some(Hands::default());
        }
        let Some(h) = now else { return };
        let firm = h.x.abs().max(h.y.abs()).max(h.z.abs()).max(h.r.abs());
        match &mut self.craft {
            Craft::Air(c) => {
                c.pilot.sticks = Sticks { roll: h.y, pitch: h.x, yaw: h.r, climb: h.z };
                // A firm stick input takes over from any automatic flight, except when the battery calls it home.
                if firm > 0.35 && matches!(c.pilot.mode, Mode::Go | Mode::Home | Mode::Land) && self.duty != Some(Why::LowBattery) {
                    c.pilot.set_mode(Mode::Hold, &self.nav);
                    self.duty = None;
                }
            }
            _ => {
                (self.helm.x, self.helm.r) = (h.x, h.r + h.y);
                if firm > 0.08 && self.helm.course != Course::Manual {
                    self.helm.set(Course::Manual);
                    self.duty = None;
                }
            }
        }
    }

    /// As a relay for the others: where it is and how well it hears the antenna itself.
    pub fn hop(&self, world: &World, base: Vec3) -> Hop {
        let at = self.frame(world).p;
        Hop { at, up: Path::between(world, base, at).quality(&Band::VIDEO) }
    }

    /// Radio quality to the operator's antenna, directly or through whichever aircraft passes it on best.
    pub fn listen_for<'a>(&mut self, world: &World, base: Vec3, hops: impl IntoIterator<Item = &'a Hop>, dt: f64) {
        let dark = self.link.dark + dt;
        // A cable runs along the hose.
        if self.nozzle.is_some() {
            self.link = Link { video: 1.0, control: 1.0, ..Default::default() };
        } else {
            self.tune(world, base, hops, dt);
        }
        self.link.dark = if self.link.video >= PICTURE && self.harm.is_none() { 0.0 } else { dark };
    }

    fn tune<'a>(&mut self, world: &World, base: Vec3, hops: impl IntoIterator<Item = &'a Hop>, dt: f64) {
        let at = self.frame(world).p + Vec3::Z * 0.35;
        let path = Path::between(world, base, at);
        let direct = path.quality(&Band::VIDEO);
        let hop = hops.into_iter().map(|h| Path::between(world, h.at, at).quality(&Band::VIDEO).min(h.up)).fold(0.0, f64::max);
        self.link.relayed = hop > direct + 0.05;
        self.link.video += (direct.max(hop) - self.link.video) * (dt * 3.0).min(1.0);
        let control = match self.craft {
            Craft::Ground(_) => path.quality(&Band::CONTROL).max(self.link.video),
            _ => self.link.video,
        };
        self.link.control = if control < 0.04 { 0.0 } else { control };
        self.link.silent = if self.link.control > 0.0 { 0.0 } else { self.link.silent + dt };
    }

    fn failsafe(&mut self) {
        if self.remote {
            return;
        }
        let lost = self.link.silent > 3.0;
        let bingo = self.bingo();
        match &mut self.craft {
            Craft::Air(c) => {
                let p = &mut c.pilot;
                let busy = matches!(p.mode, Mode::Attitude | Mode::Hold | Mode::Go);
                if busy && lost {
                    p.set_mode(Mode::Home, &self.nav);
                    self.duty = Some(Why::LinkLost);
                }
                if c.battery.charge < RESERVE && p.live() && p.mode != Mode::Land {
                    p.set_mode(Mode::Land, &self.nav);
                    self.duty = Some(Why::LowBattery);
                } else if busy && c.battery.charge < bingo && self.nav.height > 1.0 && !self.overruled {
                    p.set_mode(Mode::Home, &self.nav);
                    self.duty = Some(Why::LowBattery);
                }
                if !p.live() {
                    (self.duty, self.overruled) = (None, false);
                }
            }
            Craft::Ground(_) => {
                if lost && self.helm.course != Course::Retrace {
                    self.helm.set(if self.link.silent > 12.0 { Course::Retrace } else { Course::Hold });
                    self.duty = Some(Why::LinkLost);
                } else if !lost && self.duty.is_some() {
                    self.helm.set(Course::Hold);
                    self.duty = None;
                }
            }
            Craft::Sea(c) if c.berth.is_none() => match self.helm.course {
                // It ends the way it is on, unless it gets nowhere.
                Course::Hold | Course::Route if self.link.silent > 15.0 && self.helm.been_elsewhere() && (self.helm.route.is_empty() || self.helm.stuck()) => {
                    self.helm.set(Course::Retrace);
                }
                Course::Manual if lost => self.helm.set(Course::Hold),
                Course::Retrace if self.link.control > 0.3 => self.helm.set(Course::Hold),
                _ => {}
            },
            Craft::Sea(_) => {}
        }
    }

    /// Loads for one physics sub-step.
    pub fn actuate(&mut self, world: &mut World, scene: &Scene, h: f64) {
        match &mut self.craft {
            Craft::Air(c) => c.actuate(world, &self.around, h),
            Craft::Ground(c) => {
                c.actuate(world);
                if let Some(n) = &self.nozzle {
                    let body = world.body_mut(c.body);
                    let (q, vel) = (body.pose.q, body.vel);
                    if n.open {
                        body.push(q * n.way() * -stream::RECOIL, q * Vec3::new(0.2, 0.0, 0.2));
                    }
                    let tow = Nozzle::WEIGHT * n.length().min(Nozzle::PULLED);
                    body.push(-vel * (tow / vel.length().max(0.2)), Vec3::ZERO);
                }
            }
            Craft::Sea(c) => c.actuate(world, scene.water, scene.air, scene.time, h),
        }
        if let Some((real, since)) = &self.real {
            real.lead(world, self.body(), scene.time - since);
        }
    }

    /// Consequences of the step just taken: knocks, broken propellers, water, heat.
    pub fn endure(&mut self, world: &mut World, scene: &Scene) {
        let me = self.body();
        let struck: Vec<_> = world.touches().filter(|t| self.owns(t.body) && !t.other.is_some_and(|o| self.owns(o))).collect();
        self.knock = struck.iter().map(|t| t.approach).fold(0.0, f64::max);
        self.bump = struck.iter().map(|t| t.approach * t.normal.truncate().length()).fold(0.0, f64::max);
        let Pose { p: at, q } = world.body(me).frame();
        if let Craft::Air(c) = &mut self.craft {
            let n = c.failed.len();
            for t in struck {
                // Colliders 1..=n are the propeller discs: a turning blade that touches anything breaks.
                if (1..=n).contains(&t.collider) && t.force > 2.0 && c.spins[t.collider - 1].speed > 60.0 {
                    c.failed[t.collider - 1] = true;
                }
                if t.approach > 4.0 {
                    self.harm.get_or_insert(Harm::Crashed);
                }
            }
            if c.failed.iter().filter(|f| **f).count() > 2 {
                self.harm.get_or_insert(Harm::Crashed);
            }
            if scene.water.and_then(|w| w.at(at.truncate())).is_some_and(|w| w.level > at.z - 0.05) {
                self.harm.get_or_insert(Harm::Drowned);
            }
        }
        if let Craft::Ground(_) = &self.craft
            && scene.water.and_then(|w| w.at(at.truncate())).is_some_and(|w| w.level > at.z + 0.42)
        {
            self.harm.get_or_insert(Harm::Drowned);
        }
        if let Craft::Sea(_) = &self.craft {
            self.over = if (q * Vec3::Z).z < 0.2 { self.over + DT } else { 0.0 };
            if self.over > 4.0 {
                self.harm.get_or_insert(Harm::Capsized);
            }
            if self.knock > 4.5 {
                self.harm.get_or_insert(Harm::Crashed);
            }
        }
        if let Some(s) = scene.smoke {
            let gas = s.at(at + Vec3::Z * 0.1).celsius + GLARE * scene.fires.flux(at + Vec3::Z * 0.2);
            let slow = if matches!(self.craft, Craft::Ground(_)) { 240.0 } else { 60.0 };
            self.warmth += (gas - self.warmth) * DT / slow;
            if self.warmth > 95.0 {
                self.harm.get_or_insert(Harm::Overheated);
            }
        }
        if self.battery().empty() {
            self.harm.get_or_insert(Harm::Drained);
        }
    }

    /// Sound this vehicle makes, at one metre and at its own microphone.
    pub fn loudness(&self) -> (f64, f64) {
        match &self.craft {
            Craft::Air(c) if c.spins.iter().any(|s| s.speed > 100.0) => (89.0, 84.0),
            Craft::Air(_) => (30.0, 25.0),
            Craft::Ground(c) => {
                let v = c.belts.iter().map(|b| b.abs()).fold(0.0, f64::max);
                if v > 0.05 { (66.0, 64.0) } else { (36.0, 32.0) }
            }
            Craft::Sea(c) => {
                let j = c.jets.iter().map(|j| j.abs()).fold(0.0, f64::max);
                if j > 0.05 { (62.0 + 16.0 * j, 58.0 + 14.0 * j) } else { (38.0, 36.0) }
            }
        }
    }

    /// The loudest human sound above the noise, if any stands out. A robot standing still also feels knocking through
    /// the ground.
    pub fn hark(&mut self, world: &World, cries: &[Cry], noises: &[Noise], ambient: f64) {
        let at = self.frame(world).p + Vec3::Z * 0.25;
        let me = Some(self.body());
        let others = || noises.iter().filter(|n| n.from != me);
        self.noise = sound::sum(others().map(|n| sound::heard(world, n.at, n.level, at)).chain([ambient, self.loudness().1]));
        // Machines nearby shake the ground as well, this one most of all.
        let still = matches!(self.craft, Craft::Ground(_)) && self.loudness().1 < 40.0;
        let tremor = if still { sound::sum(others().map(|n| sound::shaken(n, at)).chain([sound::REST])) } else { f64::INFINITY };
        self.earshot = sound::earshot(tremor);
        self.hearing = cries
            .iter()
            .map(|c| (c, (sound::heard(world, c.at, c.level, at) - self.noise).max(if c.knock { sound::felt(c.at, c.level, at) - tremor } else { 0.0 })))
            .filter(|c| c.1 > 0.0)
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(c, margin)| {
                let d = c.at - at;
                Hearing { margin, bearing: d.y.atan2(d.x), knock: c.knock, range: (c.knock && still).then(|| sound::range(margin, tremor)), person: Some(c.who) }
            });
    }

    pub fn look(&mut self, world: &World, targets: &[Option<Target>], dt: f64, clear: impl Fn(Vec3, Vec3) -> f64) {
        let pose = self.frame(world);
        let me = self.body();
        if self.harm.is_some() || self.link.video < 0.1 {
            self.watch.sightings.clear();
            return;
        }
        self.watch.look(world, &self.eye, &pose, me, targets, dt, clear);
    }

    /// Balance after cargo or mast moved.
    pub fn trim(&mut self, world: &mut World) {
        let cargo: f64 = self.cargo.iter().map(|i| i.mass()).sum();
        match &mut self.craft {
            Craft::Air(c) => c.carry(world, cargo),
            Craft::Ground(c) => c.trim(world, &Trim { payload: cargo, arm: Vec3::new(0.05 + 0.05 * self.mast, 0.0, 0.15 + 0.45 * self.mast) }),
            Craft::Sea(_) => {}
        }
        if matches!(self.craft, Craft::Ground(_)) {
            self.eye.mount.z = 0.24 + 0.75 * self.mast;
        }
    }
}
