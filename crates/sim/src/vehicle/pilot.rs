//! The multirotor autopilot. It sees only what its sensors estimate, never the true state.
//!
//! Position, velocity, attitude and body rate loops are nested; each mode decides where the chain starts.

use super::rotorcraft::{Airframe, torque_for};
use hd_physics::{G, Mat3, Quat, Vec2, Vec3, power, wrap};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// As far above its place of take-off as an aircraft climbs, whoever asks for it, m.
pub const CEILING: f64 = 150.0;
/// How far ahead its proximity sensors see, m: as those of the DJI Matrice 350 RTK.
pub const SIGHT: f64 = 40.0;
/// Room it leaves to what they show, m, and how hard it brakes for that, m/s².
const MARGIN: f64 = 2.2;
const BRAKE: f64 = 2.5;

/// What sticks pushed all the way ask for: m/s ahead, up and down, rad/s round, and m/s2 to the side where nothing holds
/// an aircraft in place.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Rates {
    pub speed: f64,
    pub climb: f64,
    pub sink: f64,
    pub turn: f64,
    pub lean: f64,
}

/// Stick deflections from -1 to 1 as the operator means them: right, forward, clockwise, up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sticks {
    pub roll: f64,
    pub pitch: f64,
    pub yaw: f64,
    pub climb: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Off,
    /// Sticks set the tilt. Height is held, position is not: the aircraft drifts with the wind.
    Attitude,
    /// Sticks set the velocity; released, it holds position.
    Hold,
    /// Follows waypoints, then holds.
    Go,
    Home,
    Land,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Waypoint {
    pub at: Vec3,
    #[serde(default = "cruise")]
    pub speed: f64,
    /// ENU yaw in radians; along the track when absent.
    #[serde(default)]
    pub yaw: Option<f64>,
    /// Seconds to hover here.
    #[serde(default)]
    pub pause: f64,
}

fn cruise() -> f64 {
    8.0
}

impl Waypoint {
    pub fn new(at: Vec3, speed: f64) -> Self {
        Self { at, speed, yaw: None, pause: 0.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fix {
    None,
    /// On its own: metres.
    Single,
    /// Corrected, but with too little sky to settle: decimetres.
    Float,
    /// By laser, against walls that are on the map: about a decimetre, sky or no sky.
    Scan,
    /// Corrected and settled: centimetres.
    Rtk,
}

/// The estimate the autopilot works from.
#[derive(Clone, Copy, Debug)]
pub struct Nav {
    pub pos: Vec3,
    pub vel: Vec3,
    pub q: Quat,
    pub fix: Fix,
    /// Downward rangefinder, m.
    pub height: f64,
    pub touching: bool,
}

impl Nav {
    pub fn yaw(&self) -> f64 {
        let x = self.q * Vec3::X;
        x.y.atan2(x.x)
    }
}

#[derive(Clone, Debug)]
pub struct Pilot {
    pub mode: Mode,
    pub sticks: Sticks,
    pub route: VecDeque<Waypoint>,
    pub home: Vec3,
    /// Height above home at which it returns.
    pub transit: f64,
    /// Stops short of what the proximity sensors see.
    pub guard: bool,
    /// Distances measured by the proximity sensors, by direction.
    pub near: Vec<(Vec3, f64)>,
    /// Which way and how fast it would go if nothing were near, m/s.
    pub wish: Vec3,
    pub mass: f64,
    /// Collective thrust wanted, N.
    pub thrust: f64,
    /// Thrust there is at the present charge, N.
    pub most: f64,
    /// Holding attitude only, because the position fix was lost.
    pub blind: bool,
    /// Heading given up, because a motor is out and roll needs what is left.
    pub loose: bool,
    limits: Limits,
    aim: Quat,
    yaw: f64,
    turn: f64,
    leg: Option<Vec3>,
    anchor: Option<Vec2>,
    level: Option<f64>,
    pace: Vec3,
    sum: Vec3,
    rate_sum: Vec3,
    still: f64,
    waited: f64,
}

#[derive(Clone, Debug)]
struct Limits {
    tilt: f64,
    /// Sideways acceleration at full stick when no position is held, m/s2.
    lean: f64,
    speed: f64,
    climb: f64,
    sink: f64,
    /// Yaw rate at full stick, rad/s.
    turn: f64,
}

fn toward(now: Vec3, goal: Vec3, step: f64) -> Vec3 {
    let d = goal - now;
    if d.length() <= step { goal } else { now + d.normalize() * step }
}

/// Fastest approach from which it can still stop.
fn braking(distance: f64, decel: f64) -> f64 {
    (2.0 * decel * distance.max(0.0)).sqrt().min(1.1 * distance.max(0.0))
}

impl Pilot {
    pub fn new(frame: &Airframe) -> Self {
        Self {
            mode: Mode::Off,
            sticks: Sticks::default(),
            route: VecDeque::new(),
            home: Vec3::ZERO,
            transit: 40.0,
            guard: true,
            near: Vec::new(),
            wish: Vec3::ZERO,
            mass: frame.mass,
            thrust: 0.0,
            most: f64::INFINITY,
            blind: false,
            loose: false,
            limits: Limits { tilt: frame.tilt, lean: G * frame.tilt.tan() * 0.8, speed: frame.speed, climb: frame.climb, sink: frame.sink, turn: 1.1 },
            aim: Quat::IDENTITY,
            yaw: 0.0,
            turn: 0.0,
            leg: None,
            anchor: None,
            level: None,
            pace: Vec3::ZERO,
            sum: Vec3::ZERO,
            rate_sum: Vec3::ZERO,
            still: 0.0,
            waited: 0.0,
        }
    }

    /// Slower sticks, for beginners and for narrow places.
    pub fn restrain(&mut self, speed: f64) {
        let l = &mut self.limits;
        let share = (speed / l.speed).min(1.0);
        *l = Limits { tilt: l.tilt, lean: l.lean * share.sqrt(), speed: l.speed * share, climb: l.climb.min(speed * 0.5), sink: l.sink.min(speed * 0.4), turn: l.turn * 0.7 };
    }

    pub fn rates(&self) -> Rates {
        let l = &self.limits;
        Rates { speed: self.swift(), climb: l.climb, sink: l.sink, turn: l.turn, lean: l.lean }
    }

    /// The most speed it takes up: with its guard on, what it can still stop from within what its sensors show.
    fn swift(&self) -> f64 {
        if self.guard { self.limits.speed.min(braking(SIGHT - MARGIN, BRAKE)) } else { self.limits.speed }
    }

    pub fn live(&self) -> bool {
        self.mode != Mode::Off
    }

    /// Changes mode without a jolt.
    pub fn set_mode(&mut self, mode: Mode, nav: &Nav) {
        if self.mode == Mode::Off && mode != Mode::Off {
            self.yaw = nav.yaw();
            (self.sum, self.rate_sum) = (Vec3::ZERO, Vec3::ZERO);
            self.home = nav.pos;
        }
        self.mode = mode;
        // A route begins where it can come to a stop.
        let flat = nav.vel.truncate();
        let rest = nav.pos + (flat * flat.length() / (2.0 * BRAKE)).extend(0.0);
        (self.anchor, self.level, self.leg, self.still, self.waited) = (None, None, Some(rest), 0.0, 0.0);
        self.pace = nav.vel;
        if mode != Mode::Go {
            self.route.clear();
        }
    }

    pub fn take_off(&mut self, height: f64, nav: &Nav) {
        self.set_mode(Mode::Go, nav);
        self.route = [Waypoint { yaw: Some(self.yaw), ..Waypoint::new(nav.pos + Vec3::Z * height, 3.0) }].into();
    }

    pub fn follow(&mut self, route: Vec<Waypoint>, nav: &Nav) {
        self.set_mode(Mode::Go, nav);
        self.route = route.into();
    }

    pub(super) fn steer(&mut self, nav: &Nav, dt: f64) {
        if self.mode == Mode::Off {
            (self.thrust, self.blind) = (0.0, false);
            return;
        }
        self.blind = nav.fix == Fix::None;
        let mode = if self.blind && self.mode != Mode::Land { Mode::Attitude } else { self.mode };
        self.turn = -self.sticks.yaw * self.limits.turn;

        let grounded = nav.touching && nav.vel.length() < 0.6;
        let (mut goal, mut lean) = (Vec3::ZERO, None);
        match mode {
            Mode::Off => {}
            Mode::Attitude | Mode::Hold => {
                let s = self.sticks;
                let (f, r) = self.heading();
                let push = (f * s.pitch + r * s.roll).clamp_length_max(1.0);
                goal.z = self.climb_rate(nav, s.climb);
                if mode == Mode::Attitude {
                    lean = Some(push * self.limits.lean);
                } else {
                    goal += self.hold_or_move(nav, push * self.swift()).extend(0.0);
                }
                if grounded && s.climb < 0.1 {
                    self.still = if s.climb < -0.5 { self.still + dt } else { 0.0 };
                    if self.still > 1.0 {
                        self.mode = Mode::Off;
                    }
                    self.idle(nav);
                    return;
                }
            }
            Mode::Go => goal = self.track(nav, dt),
            Mode::Home => {
                let to = (self.home - nav.pos).truncate();
                if to.length() > 1.5 {
                    let height = self.home.z + self.transit;
                    let up = height - nav.pos.z;
                    goal.z = (up * 1.0).clamp(-self.limits.sink, self.limits.climb);
                    if up < 2.0 {
                        goal += (to.normalize() * braking(to.length(), 2.0).min(self.swift() * 0.7)).extend(0.0);
                        self.face(to.y.atan2(to.x), dt);
                    }
                } else {
                    goal = self.descend(nav, self.home.truncate());
                }
            }
            Mode::Land => {
                let spot = *self.anchor.get_or_insert(nav.pos.truncate());
                goal = self.descend(nav, spot);
                if self.blind {
                    lean = Some(Vec2::ZERO);
                }
            }
        }
        if matches!(mode, Mode::Land | Mode::Home) && grounded {
            self.still += dt;
            if self.still > 0.6 {
                self.mode = Mode::Off;
            }
        }
        self.wish = goal;
        if self.guard && lean.is_none() {
            goal = self.keep_clear(goal, nav);
        }
        self.yaw = if self.loose { nav.yaw() } else { wrap(self.yaw + self.turn * dt) };

        let flat = goal.truncate();
        let hurry = if flat.length() < self.pace.truncate().length() { 5.0 } else { 4.0 };
        self.pace = toward(self.pace.truncate().extend(0.0), flat.extend(0.0), hurry * dt) + Vec3::Z * toward(Vec3::Z * self.pace.z, Vec3::Z * goal.z, 4.0 * dt).z;
        let miss = self.pace - nav.vel;
        let gain = Vec3::new(2.4, 2.4, 5.0);
        if !grounded {
            let limit = Vec3::new(5.0, 5.0, 12.0);
            self.sum = (self.sum + miss * Vec3::new(0.7, 0.7, 4.0) * dt).clamp(-limit, limit);
            self.sum.z = self.sum.z.min((self.most / self.mass - G).max(0.0));
        }
        let mut accel = miss * gain + self.sum;
        if let Some(lean) = lean {
            // No position reference: nothing to integrate against.
            (self.sum.x, self.sum.y) = (0.0, 0.0);
            accel = lean.extend(accel.z);
        }
        let lift = accel.z.clamp(-0.6 * G, 1.5 * G) + G;
        // What the motors have to give goes first into not sinking, then into keeping its place or its course, and only what
        // is left into climbing.
        let most = power(self.most / self.mass, 2);
        let keep = (lift - gain.z * self.pace.z.max(0.0)).max(0.4 * G).min(lift);
        let flat = accel.truncate().clamp_length_max((most - keep * keep).max(0.0).sqrt());
        let lift = lift.min((most - flat.length_squared()).max(0.0).sqrt());
        let up = flat.clamp_length_max(lift * self.limits.tilt.tan()).extend(lift);
        self.thrust = (self.mass * up.dot(nav.q * Vec3::Z)).max(0.1 * self.mass * G);
        self.aim = attitude(up.normalize(), self.yaw);
    }

    fn idle(&mut self, nav: &Nav) {
        self.thrust = 0.12 * self.mass * G;
        self.aim = attitude(Vec3::Z, self.yaw);
        self.sum = Vec3::ZERO;
        self.rate_sum = Vec3::ZERO;
        self.pace = Vec3::ZERO;
        self.anchor = Some(nav.pos.truncate());
        self.level = None;
    }

    /// Forward and right on the map.
    fn heading(&self) -> (Vec2, Vec2) {
        let f = Vec2::new(self.yaw.cos(), self.yaw.sin());
        (f, Vec2::new(f.y, -f.x))
    }

    fn face(&mut self, yaw: f64, dt: f64) {
        self.turn = (wrap(yaw - self.yaw) * 2.0).clamp(-1.0, 1.0);
        if self.turn.abs() * dt > wrap(yaw - self.yaw).abs() {
            self.turn = wrap(yaw - self.yaw) / dt;
        }
    }

    /// What is left up to the ceiling, m; above it, how far it has to come down again.
    fn headroom(&self, nav: &Nav) -> f64 {
        self.home.z + CEILING - nav.pos.z
    }

    fn climb_rate(&mut self, nav: &Nav, stick: f64) -> f64 {
        if stick.abs() > 0.05 {
            self.level = None;
            // Slow down close to the ground, and below the ceiling.
            return if stick > 0.0 { (stick * self.limits.climb).min(self.headroom(nav)) } else { (stick * self.limits.sink).max(-0.5 - 0.6 * nav.height) };
        }
        if self.level.is_none() && nav.vel.z.abs() < 0.4 {
            self.level = Some(nav.pos.z);
        }
        self.level.map_or(0.0, |z| (z - nav.pos.z).clamp(-1.5, 1.5) * 1.2)
    }

    fn hold_or_move(&mut self, nav: &Nav, wish: Vec2) -> Vec2 {
        if wish.length() > 0.05 * self.swift() {
            self.anchor = None;
            return wish;
        }
        if self.anchor.is_none() && nav.vel.truncate().length() < 0.5 {
            self.anchor = Some(nav.pos.truncate());
        }
        self.anchor.map_or(Vec2::ZERO, |a| ((a - nav.pos.truncate()) * 0.9).clamp_length_max(2.0))
    }

    fn descend(&mut self, nav: &Nav, spot: Vec2) -> Vec3 {
        let rate = if nav.height > 12.0 {
            self.limits.sink
        } else if nav.height > 3.0 {
            1.0
        } else {
            0.5
        };
        ((spot - nav.pos.truncate()) * 0.9).clamp_length_max(1.5).extend(-rate)
    }

    fn track(&mut self, nav: &Nav, dt: f64) -> Vec3 {
        let Some(point) = self.route.front().cloned() else {
            let spot = *self.anchor.get_or_insert(nav.pos.truncate());
            let level = *self.level.get_or_insert(nav.pos.z);
            return ((spot.extend(level) - nav.pos) * 0.9).clamp_length_max(2.0);
        };
        let from = *self.leg.get_or_insert(nav.pos);
        let to = point.at - nav.pos;
        let last = self.route.len() == 1 || point.pause > 0.0;
        let reached = if last { 0.6 } else { 2.5 };
        if to.length() < reached {
            self.waited += dt;
            if self.waited >= point.pause {
                self.waited = 0.0;
                self.leg = Some(point.at);
                self.route.pop_front();
                if self.route.is_empty() {
                    (self.anchor, self.level) = (Some(point.at.truncate()), Some(point.at.z));
                }
            }
            if last {
                return (to * 0.9).clamp_length_max(2.0);
            }
        }
        // Along the leg, with a pull back onto it, and back to its end from anywhere beyond.
        let leg = point.at - from;
        let along = if leg.length() > 1.0 { leg.normalize() } else { to.normalize_or_zero() };
        let ahead = to.dot(along).max(0.0);
        let off = to - along * ahead;
        let limit = if last || ahead == 0.0 { braking(ahead, 2.2) } else { braking(ahead, 2.2).max(0.45 * point.speed) };
        let speed = point.speed.min(self.swift()).min(limit);
        let mut v = along * speed + off.normalize_or_zero() * braking(off.length(), 2.2);
        if to.truncate().length() > 3.0 || point.yaw.is_some() {
            self.face(point.yaw.unwrap_or(to.y.atan2(to.x)), dt);
        }
        v.z = v.z.clamp(-self.limits.sink, self.limits.climb);
        v.truncate().clamp_length_max(self.swift()).extend(v.z)
    }

    /// Slows down in time for what the proximity sensors show, and sinks no further towards what is below. On a route of its
    /// own it rises over what stands between it and the next point; whoever steers by hand is only stopped.
    fn keep_clear(&self, mut goal: Vec3, nav: &Nav) -> Vec3 {
        let next = match self.mode {
            Mode::Go => self.route.front().map(|p| p.at),
            Mode::Home => Some(self.home),
            _ => None,
        };
        let left = next.map_or(Vec2::ZERO, |p| (p - nav.pos).truncate());
        // Landing needs the ground, and a stick pulled all the way down means landing.
        let landing = matches!(self.mode, Mode::Land | Mode::Home) || self.sticks.climb < -0.6;
        for (way, distance) in self.near.iter().filter(|(way, _)| !landing || way.z >= 0.0) {
            let margin = if way.z < -0.7 { 0.4 } else { MARGIN };
            let limit = braking(distance - margin, BRAKE);
            let mut excess = goal.dot(*way) - limit;
            if excess > 0.0 && (nav.vel.dot(*way) > -0.5) {
                if way.z < 0.0 {
                    let level = (excess / -way.z).min(-goal.z).max(0.0);
                    goal.z += level;
                    excess += level * way.z;
                }
                goal -= *way * excess;
                if left.dot(way.truncate()) > left.length() * 0.9 && left.length() > *distance {
                    goal.z = goal.z.max((self.limits.climb * 0.6).min(self.headroom(nav)));
                }
            }
        }
        goal
    }

    /// Attitude and rate loops: the torque that turns the airframe to the wanted attitude.
    pub(super) fn twist(&mut self, q: Quat, rate: Vec3, inertia: Mat3, h: f64) -> Vec3 {
        let e = q.inverse() * self.aim;
        let error = Vec3::new(e.x, e.y, e.z) * if e.w < 0.0 { -2.0 } else { 2.0 };
        let lead = q.inverse() * (Vec3::Z * self.turn);
        let want = (error * Vec3::new(5.5, 5.5, 2.2) + lead).clamp(Vec3::new(-3.5, -3.5, -1.6), Vec3::new(3.5, 3.5, 1.6));
        let mut miss = want - rate;
        if self.loose {
            miss.z = 0.0;
            self.rate_sum.z = 0.0;
        }
        self.rate_sum = (self.rate_sum + miss * Vec3::new(22.0, 22.0, 3.0) * h).clamp(Vec3::splat(-8.0), Vec3::splat(8.0));
        torque_for(inertia, rate, miss * Vec3::new(17.0, 17.0, 6.0) + self.rate_sum)
    }
}

/// Body z along `up`, nose towards `yaw`.
fn attitude(up: Vec3, yaw: f64) -> Quat {
    let nose = Vec3::new(yaw.cos(), yaw.sin(), 0.0);
    let y = up.cross(nose).normalize();
    Quat::from_mat3(&Mat3::from_cols(y.cross(up), y, up)).normalize()
}
