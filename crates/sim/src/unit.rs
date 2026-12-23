//! One unmanned vehicle on the job: airframe, sensors, link, cargo and the failsafes tying them together.

use crate::env::radio::{self, Band};
use crate::env::sound::{self, Cry, Noise};
use crate::env::{Air, Smoke, Water};
use crate::sense::camera::{Target, Watch};
use crate::sense::{Eye, Gnss};
use crate::site::Text;
use crate::vehicle::crawler::Trim;
use crate::vehicle::helm::{Course, Helm};
use crate::vehicle::*;
use crate::{DT, layer};
use hd_physics::{BodyId, Pose, Vec2, Vec3, World};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Model {
    Hexa,
    Quad,
    Crawler,
    Boat,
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
    /// Seconds without control.
    pub silent: f64,
    /// Through the relay rather than directly.
    pub relayed: bool,
}

/// Why a failsafe took over.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    LinkLost,
    LowBattery,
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

/// Something heard that is not a machine.
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Hearing {
    /// dB above everything else; useful from about 3.
    pub margin: f64,
    /// ENU angle towards it.
    pub bearing: f64,
    #[serde(skip)]
    pub person: Option<usize>,
}

pub struct Unit {
    pub id: String,
    pub name: Text,
    pub model: Model,
    pub craft: Craft,
    pub eye: Eye,
    /// A place on the map the camera keeps to.
    pub gaze: Option<Vec3>,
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
    /// Tows a fire hose; `hose` is where the stream points while it runs.
    pub nozzle: bool,
    pub hose: Option<(f64, f64)>,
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
    /// Hardest knock of the current step, m/s.
    pub knock: f64,
    /// Seconds a boat has been lying on its side or back.
    over: f64,
    pub around: Around,
    pub trail: Vec<Vec3>,
    /// Driven by an outside autopilot, which then owns modes and failsafes.
    pub remote: bool,
    hands: VecDeque<(f64, Hands)>,
    shelter: f64,
    due: f64,
}

/// What a unit needs to know about its surroundings to take a step.
pub struct Scene<'a> {
    pub air: &'a Air,
    pub water: Option<&'a Water>,
    pub smoke: Option<&'a Smoke>,
    pub time: f64,
}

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
            Model::Boat => (Craft::Sea(Box::new(Boat::new(world, frame))), Eye::new(Vec3::new(0.10, 0.0, 0.95), true, (deg(6.0), deg(60.0)), (deg(-50.0), deg(30.0)))),
        };
        let nav = Nav { pos: frame.p, vel: Vec3::ZERO, q: frame.q, fix: Fix::Single, height: 0.0, touching: true };
        Self {
            id: id.into(),
            name,
            model,
            craft,
            eye,
            gaze: None,
            watch: Watch::new(seed, id),
            gnss: Gnss::new(corrected, seed, id),
            nav,
            helm: Helm::default(),
            link: Link { video: 1.0, control: 1.0, ..Default::default() },
            home: frame.p,
            cargo: Vec::new(),
            lamp: false,
            speaker: false,
            relay: matches!(model, Model::Hexa | Model::Quad),
            mast: 0.0,
            mast_goal: 0.0,
            nozzle: false,
            hose: None,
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
            over: 0.0,
            around: Around { wind: Vec3::ZERO, density: 1.2, height: 0.0 },
            trail: Vec::new(),
            remote: false,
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

    /// Seconds of work left at the present draw, and seconds needed to get home.
    pub fn endurance(&self) -> (f64, f64) {
        let b = self.battery();
        let left = b.energy() * b.charge * 3600.0 / self.watts().max(30.0);
        let way = (self.home - self.nav.pos).truncate().length();
        let back = match &self.craft {
            Craft::Air(c) if c.flying() => way / (c.frame.speed * 0.6) + self.nav.height / 1.5 + (c.pilot.transit - (self.nav.pos.z - self.home.z)).max(0.0) / 3.0 + 15.0,
            Craft::Air(_) => 0.0,
            Craft::Ground(_) => way / 0.6,
            Craft::Sea(_) => way / 2.0,
        };
        (left, back)
    }

    pub fn hands(&mut self, time: f64, hands: Hands) {
        self.hands.push_back((time, hands));
    }

    /// Estimation, link, failsafes and outer control loops, once per step.
    pub fn think(&mut self, world: &mut World, scene: &Scene) {
        let body = world.body(self.body());
        let (truth, vel, spin) = (body.frame(), body.vel, body.spin);
        self.gnss.step(world, truth.p + Vec3::Z * 0.3, self.body(), DT);
        self.survey(world, scene, &truth);

        let touching = world.touches().any(|t| t.body == self.body());
        self.nav = Nav { pos: truth.p + self.gnss.error, vel, q: truth.q, fix: self.gnss.fix, height: self.around.height - self.stance(), touching };
        self.obey(scene.time);
        self.failsafe();

        if self.harm.is_some() {
            return self.fail();
        }
        match &mut self.craft {
            Craft::Air(c) => {
                if c.direct.is_none() {
                    c.think(&self.nav, DT);
                }
            }
            Craft::Ground(c) => {
                self.helm.crawler(c, world, &self.nav, DT);
                c.think(world, DT);
            }
            Craft::Sea(c) => {
                let flow = scene.water.and_then(|w| w.at(truth.p.truncate())).map_or(Vec2::ZERO, |h| h.flow);
                self.helm.boat(c, world, &self.nav, spin.z, flow, DT);
            }
        }
        if let Some(goal) = self.gaze {
            self.eye.face(&Pose::new(self.nav.pos, self.nav.q), goal);
        }
        self.eye.step(DT);
        if self.trail.last().is_none_or(|p| (*p - truth.p).length() > 0.5) {
            self.trail.push(truth.p);
        }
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
        (self.lamp, self.relay, self.speaker, self.hose) = (false, false, false, None);
    }

    /// Slow measurements: height, wind, shelter, proximity.
    fn survey(&mut self, world: &mut World, scene: &Scene, truth: &Pose) {
        self.due -= DT;
        if self.due > 0.0 {
            return;
        }
        self.due = 0.05;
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
            c.pilot.near.clear();
            for k in 0..10 {
                let way = match k {
                    8 => Vec3::Z,
                    9 => -Vec3::Z,
                    _ => Vec3::new((k as f64 * std::f64::consts::FRAC_PI_4).cos(), (k as f64 * std::f64::consts::FRAC_PI_4).sin(), 0.0),
                };
                let reach = if k == 9 { down } else { world.ray(at, way, 18.0, layer::SOLID | layer::FOLIAGE, Some(me)).map_or(f64::INFINITY, |h| h.distance) };
                if reach < 18.0 {
                    c.pilot.near.push((way, reach - if k == 9 { c.frame.stance() } else { 0.6 }));
                }
            }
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

    /// Radio quality to the operator's antenna, directly or through a relay aircraft.
    pub fn listen_for(&mut self, world: &World, base: Vec3, relay: Option<(Vec3, f64)>, dt: f64) {
        let at = self.frame(world).p + Vec3::Z * 0.35;
        let gauge = |band: &Band, a: Vec3, b: Vec3| radio::quality(radio::received(world, band, a, b), band);
        let direct = gauge(&Band::VIDEO, base, at);
        let hop = relay.map_or(0.0, |(p, up)| gauge(&Band::VIDEO, p, at).min(up));
        self.link.relayed = hop > direct + 0.05;
        self.link.video += (direct.max(hop) - self.link.video) * (dt * 3.0).min(1.0);
        let control = match self.craft {
            Craft::Ground(_) => gauge(&Band::CONTROL, base, at).max(self.link.video),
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
        let (left, back) = self.endurance();
        match &mut self.craft {
            Craft::Air(c) => {
                let p = &mut c.pilot;
                let busy = matches!(p.mode, Mode::Attitude | Mode::Hold | Mode::Go);
                if busy && lost {
                    p.set_mode(Mode::Home, &self.nav);
                    self.duty = Some(Why::LinkLost);
                }
                // Voltage collapses near empty: come down while there is still thrust to land with.
                if c.battery.charge < 0.045 && p.live() && p.mode != Mode::Land {
                    p.set_mode(Mode::Land, &self.nav);
                    self.duty = Some(Why::LowBattery);
                } else if busy && left < back * 1.08 && self.nav.height > 1.0 && !self.overruled {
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
            Craft::Sea(_) => {
                if lost && self.helm.course != Course::Route {
                    if self.link.silent > 15.0 {
                        self.helm.set(Course::Retrace);
                    } else if self.helm.course != Course::Hold && self.helm.course != Course::Retrace {
                        self.helm.set(Course::Hold);
                    }
                }
            }
        }
    }

    /// Loads for one physics sub-step.
    pub fn actuate(&mut self, world: &mut World, scene: &Scene, h: f64) {
        match &mut self.craft {
            Craft::Air(c) => c.actuate(world, &self.around, h),
            Craft::Ground(c) => {
                c.actuate(world);
                if let Some((yaw, pitch)) = self.hose {
                    // 6.5 kg/s leaving at 24 m/s pushes back.
                    let q = world.body(c.body).pose.q;
                    let way = q * (hd_physics::Quat::from_rotation_z(yaw) * hd_physics::Quat::from_rotation_y(-pitch) * Vec3::X);
                    let arm = q * Vec3::new(0.2, 0.0, 0.2);
                    world.body_mut(c.body).push(way * -156.0, arm);
                }
            }
            Craft::Sea(c) => c.actuate(world, scene.water, scene.air, scene.time, h),
        }
    }

    /// Consequences of the step just taken: knocks, broken propellers, water, heat.
    pub fn endure(&mut self, world: &mut World, scene: &Scene) {
        let me = self.body();
        self.knock = 0.0;
        let mut struck = Vec::new();
        for t in world.touches().filter(|t| t.body == me) {
            self.knock = self.knock.max(t.approach);
            struck.push((t.collider, t.approach, t.force));
        }
        let Pose { p: at, q } = world.body(me).frame();
        if let Craft::Air(c) = &mut self.craft {
            let n = c.failed.len();
            for (collider, speed, force) in struck {
                // Colliders 1..=n are the propeller discs: a turning blade that touches anything breaks.
                if (1..=n).contains(&collider) && force > 2.0 && c.spins[collider - 1].speed > 60.0 {
                    c.failed[collider - 1] = true;
                }
                if speed > 4.0 {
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
            let gas = s.at(at + Vec3::Z * 0.1).celsius;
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
                Hearing { margin, bearing: d.y.atan2(d.x), person: Some(c.who) }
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
