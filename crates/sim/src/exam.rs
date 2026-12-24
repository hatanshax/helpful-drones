//! Practical tests: courses to follow by hand, watched the way an examiner would.
//!
//! The courses for aircraft follow the figures and the marking that Japan publishes for its skill tests with multirotors:
//! mlit.go.jp/koku/content/001971375.pdf for the second class and 001971374.pdf for the first. A hundred marks to begin
//! with, deductions as listed there, and every part has to end with enough of them left.

use crate::site::Text;
use crate::unit::{Craft, Unit};
use crate::vehicle::Mode;
use hd_physics::{Pose, Vec2, Vec3, wrap};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::f64::consts::TAU;

/// Metres off the line that cost marks, and that end the test.
const LIMITS: [f64; 2] = [1.5, 2.5];
/// Radius of the circle to hover above and to land in, m.
pub const CIRCLE: f64 = 1.0;
/// Seconds in which the line may be found again the first time it is left on a leg.
const GRACE: f64 = 2.0;
/// Error in height that is plain to see, m, and for how long, s.
const LEVEL: [f64; 2] = [1.0, 2.0];
/// The same for the nose, rad. Askew over this share of a straight leg, or a quarter of a circle, it is no slip any more.
const ASKEW: [f64; 2] = [0.45, 1.5];
const WHOLE: f64 = 0.7;
const QUARTER: f64 = 0.25;
/// Shares of the time asked for in which a turn on the spot is too fast and too slow.
const TURN: [f64; 2] = [0.8, 1.3];
/// Speed that counts as dangerous, m/s.
const WILD: f64 = 5.0;
/// How hard a landing, a push against something and the usual accelerations may be, m/s and m/s2.
const THUD: f64 = 1.2;
const PUSH: f64 = 1.0;
const JERKS: f64 = 2.4;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Exam {
    pub unit: String,
    /// Marks that have to be left at the end of every part.
    pub pass: f64,
    /// Heights count from here.
    #[serde(default)]
    pub datum: f64,
    /// As fast as sticks go, m/s: a setting for beginners and for narrow places.
    #[serde(default)]
    pub pace: Option<f64>,
    /// What the examiner says, by name.
    #[serde(default)]
    pub says: BTreeMap<String, Text>,
    pub parts: Vec<Part>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Part {
    pub title: Text,
    /// Seconds from the first instruction to the landing.
    pub limit: f64,
    /// Whether the aircraft holds its position by itself.
    #[serde(default)]
    pub mode: Option<Mode>,
    pub legs: Vec<Leg>,
}

/// One instruction.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Leg {
    /// Name of the words that go with it.
    #[serde(default)]
    pub say: String,
    #[serde(flatten)]
    pub task: Task,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "go", rename_all = "snake_case")]
pub enum Task {
    /// Climb to a height and stay for a while.
    Hover {
        at: Vec3,
        seconds: f64,
    },
    /// Straight to a point, nose along the track or on a compass bearing.
    Line {
        to: Vec3,
        #[serde(default)]
        heading: Option<f64>,
        /// Share of the way after which the examiner breaks it off.
        #[serde(default)]
        cut: Option<f64>,
        /// Only the outer limit counts: between the pad and the course, and on the way out of an emergency.
        #[serde(default)]
        wide: bool,
    },
    /// Around a centre, counter-clockwise when `radius` is positive.
    Arc {
        centre: Vec2,
        radius: f64,
        turns: f64,
        height: f64,
    },
    /// Stop wherever that is, and stay.
    Halt {
        seconds: f64,
    },
    /// Turn on the spot, counter-clockwise when `turns` is positive, taking about `seconds` for each turn.
    Spin {
        at: Vec3,
        turns: f64,
        seconds: f64,
    },
    Land {
        at: Vec2,
    },
    /// Pass a gate, for ground vehicles and boats.
    Gate {
        at: Vec2,
        radius: f64,
    },
    /// Stop inside a circle for a while.
    Stay {
        at: Vec2,
        radius: f64,
        seconds: f64,
        /// Any closer and it would touch what is in the middle, m.
        #[serde(default)]
        clear: f64,
    },
    /// Bring something into the middle of the picture from close by.
    Read {
        at: Vec3,
        within: f64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Fault {
    OffLine,
    WayOff,
    /// At a height that was not asked for.
    Height,
    /// Not the way it was told, all along.
    Astray,
    Heading,
    Jerky,
    HardLanding,
    MissedCircle,
    Collision,
    TooFast,
    TooSlow,
    /// So fast that it is a danger.
    Wild,
    Crash,
    Overtime,
}

impl Fault {
    pub fn points(self) -> f64 {
        match self {
            Self::Heading | Self::Jerky => 1.0,
            Self::OffLine | Self::Height | Self::Astray | Self::TooFast | Self::TooSlow | Self::MissedCircle | Self::HardLanding | Self::Collision => 5.0,
            Self::WayOff | Self::Wild | Self::Crash | Self::Overtime => 100.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Passed,
    Failed,
}

#[derive(Clone, Debug)]
pub struct Trial {
    pub exam: Exam,
    pub part: usize,
    pub leg: usize,
    pub marks: f64,
    pub faults: Vec<Fault>,
    pub verdict: Option<Verdict>,
    /// Off the ideal line right now, m: sideways and in height.
    pub off: [f64; 2],
    /// How far off to the side costs marks and ends the test, where anybody looks at that.
    pub room: Option<[f64; 2]>,
    /// 0 to 1 within the leg.
    pub progress: f64,
    /// Seconds since the part began.
    pub spent: f64,
    /// Where the leg began.
    pub from: Option<Vec3>,
    seen: Seen,
    motion: Motion,
}

/// What has been seen on this leg.
#[derive(Clone, Copy, Debug, Default)]
struct Seen {
    waited: f64,
    angle: Option<f64>,
    swept: f64,
    spot: Option<Vec3>,
    /// Seconds off the line, how often it was left, and whether this time has been marked.
    out: f64,
    outs: u32,
    marked: bool,
    /// Seconds at a wrong height, and with the nose askew, the progress at which that began, and whether it was charged as
    /// going the wrong way.
    high: f64,
    askew: f64,
    since: Option<f64>,
    astray: bool,
}

#[derive(Clone, Copy, Debug, Default)]
struct Motion {
    vel: Vec3,
    rough: f64,
    /// Seconds in which the same is not held against anybody again.
    quiet: f64,
}

/// Where a vehicle is compared with where it should be.
#[derive(Default)]
struct Place {
    off: [f64; 2],
    room: Option<[f64; 2]>,
    /// Where the nose belongs, ENU radians.
    nose: Option<f64>,
    done: bool,
}

impl Trial {
    pub fn new(exam: Exam) -> Self {
        Self {
            exam,
            part: 0,
            leg: 0,
            marks: 100.0,
            faults: Vec::new(),
            verdict: None,
            off: [0.0; 2],
            room: None,
            progress: 0.0,
            spent: 0.0,
            from: None,
            seen: Seen::default(),
            motion: Motion::default(),
        }
    }

    pub fn section(&self) -> &Part {
        &self.exam.parts[self.part]
    }
    pub fn now(&self) -> &Leg {
        &self.section().legs[self.leg]
    }

    fn charge(&mut self, fault: Fault) {
        self.faults.push(fault);
        self.marks = (self.marks - fault.points()).max(0.0);
        if self.marks < self.exam.pass {
            self.verdict = Some(Verdict::Failed);
        }
    }

    /// The course as it is drawn: points along every leg of every part.
    pub fn lines(exam: &Exam) -> Vec<Vec<Vec<Vec3>>> {
        let lift = |p: Vec3| p + Vec3::Z * exam.datum;
        exam.parts
            .iter()
            .map(|part| {
                let mut at: Option<Vec3> = None;
                let mut legs = Vec::new();
                for leg in &part.legs {
                    let points = match &leg.task {
                        Task::Hover { at: p, .. } => vec![at.unwrap_or(p.truncate().extend(0.0)), *p],
                        Task::Line { to, .. } => vec![at.unwrap_or(*to), *to],
                        Task::Arc { centre, radius, turns, height } => {
                            let start = at.map_or(0.0, |f| (f.y - centre.y).atan2(f.x - centre.x));
                            let n = (64.0 * turns.abs()).ceil() as usize;
                            (0..=n)
                                .map(|i| {
                                    let a = start + radius.signum() * TAU * turns * i as f64 / n as f64;
                                    (*centre + Vec2::new(a.cos(), a.sin()) * radius.abs()).extend(*height)
                                })
                                .collect()
                        }
                        Task::Land { at: p } => vec![at.unwrap_or(p.extend(3.0)), p.extend(0.0)],
                        Task::Gate { at: p, .. } | Task::Stay { at: p, .. } => vec![at.unwrap_or(p.extend(0.0)), p.extend(0.0)],
                        Task::Spin { .. } | Task::Halt { .. } | Task::Read { .. } => Vec::new(),
                    };
                    at = points.last().copied().or(at);
                    legs.push(points.into_iter().map(lift).collect());
                }
                legs
            })
            .collect()
    }

    fn next(&mut self, at: Vec3) {
        self.from = Some(match &self.now().task {
            Task::Hover { at, .. } | Task::Spin { at, .. } => *at,
            Task::Line { to, cut: None, .. } => *to,
            Task::Arc { height, .. } => at.truncate().extend(*height),
            Task::Land { at } | Task::Gate { at, .. } | Task::Stay { at, .. } => at.extend(0.0),
            Task::Line { .. } | Task::Halt { .. } | Task::Read { .. } => at,
        });
        (self.seen, self.progress) = (Seen::default(), 0.0);
        self.leg += 1;
        if self.leg == self.section().legs.len() {
            if self.part + 1 == self.exam.parts.len() {
                self.leg -= 1;
                self.verdict.get_or_insert(Verdict::Passed);
            } else {
                (self.part, self.leg, self.spent, self.from) = (self.part + 1, 0, 0.0, None);
            }
        }
    }

    /// Looks at the vehicle for `dt` seconds. `truth` is where it stands or its skids are, `eye` its camera.
    pub fn watch(&mut self, unit: &Unit, truth: Vec3, eye: &Pose, dt: f64) {
        if self.verdict.is_some() {
            return;
        }
        self.spent += dt;
        self.motion.quiet -= dt;
        let at = truth - Vec3::Z * self.exam.datum;
        let task = self.now().task.clone();
        let place = self.compare(&task, unit, at, eye, dt);
        (self.off, self.room) = (place.off, place.room);
        if unit.harm.is_some() {
            return self.charge(Fault::Crash);
        }
        if self.spent > self.section().limit {
            return self.charge(Fault::Overtime);
        }
        if matches!(unit.craft, Craft::Air(_)) {
            self.judge(&task, unit, &place, dt);
        } else if unit.bump > PUSH && self.motion.quiet <= 0.0 {
            self.motion.quiet = 3.0;
            self.charge(Fault::Collision);
        }
        if place.done && self.verdict.is_none() {
            self.next(at);
        }
    }

    fn compare(&mut self, task: &Task, unit: &Unit, at: Vec3, eye: &Pose, dt: f64) -> Place {
        let from = *self.from.get_or_insert(at);
        let seen = &mut self.seen;
        let flat = at.truncate();
        let mut out = Place::default();
        match task {
            Task::Hover { at: p, seconds } => {
                out.off = [(flat - p.truncate()).length(), at.z - p.z];
                // Nobody minds how it gets up there.
                if seen.waited > 0.0 || out.off[1].abs() < 0.5 && unit.nav.vel.z.abs() < 0.5 {
                    out.room = Some([CIRCLE, LIMITS[1]]);
                    seen.waited += dt;
                }
                self.progress = seen.waited / seconds;
                out.done = seen.waited >= *seconds;
            }
            Task::Line { to, heading, cut, wide } => {
                let d = *to - from;
                let long = d.length().max(0.1);
                let s = (at - from).dot(d) / long;
                let near = from + d / long * s.clamp(0.0, long);
                let way = d.truncate().normalize_or_zero();
                out.off = [way.perp_dot(flat - near.truncate()), at.z - near.z];
                if !(0.0..=long).contains(&s) {
                    out.off[0] = (flat - near.truncate()).length();
                }
                out.room = Some([if *wide { LIMITS[1] } else { LIMITS[0] }, LIMITS[1]]);
                self.progress = (s / long).clamp(0.0, 1.0);
                out.nose = (0.12..0.88).contains(&self.progress).then(|| heading.map_or(way.to_angle(), |h| std::f64::consts::FRAC_PI_2 - h.to_radians())).filter(|_| !wide);
                out.done = cut.map_or((flat - to.truncate()).length() < 0.6 && (at.z - to.z).abs() < LEVEL[0], |c| self.progress >= c);
            }
            Task::Arc { centre, radius, turns, height } => {
                let r = flat - *centre;
                out.off = [r.length() - radius.abs(), at.z - height];
                out.room = Some(LIMITS);
                let a = r.y.atan2(r.x);
                if let Some(last) = seen.angle {
                    seen.swept += wrap(a - last) * radius.signum();
                }
                seen.angle = Some(a);
                self.progress = (seen.swept / (TAU * turns)).clamp(0.0, 1.0);
                out.nose = (seen.swept > 0.35).then(|| a + radius.signum() * TAU / 4.0);
                out.done = seen.swept >= TAU * turns - 0.10;
            }
            Task::Halt { seconds } => {
                if seen.spot.is_none() && (seen.waited > 3.0 || unit.nav.vel.length() < 0.35) {
                    seen.spot = Some(at);
                    seen.waited = 0.0;
                    self.from = Some(at);
                }
                seen.waited += dt;
                if let Some(spot) = seen.spot {
                    out.off = [(flat - spot.truncate()).length(), at.z - spot.z];
                    out.room = Some([CIRCLE, LIMITS[1]]);
                    self.progress = seen.waited / seconds;
                    out.done = seen.waited >= *seconds;
                }
            }
            Task::Spin { at: p, turns, seconds } => {
                let nose = unit.nav.yaw();
                out.off = [(flat - p.truncate()).length(), at.z - p.z];
                out.room = Some(LIMITS);
                if let Some(last) = seen.angle {
                    seen.swept += wrap(nose - last) * turns.signum();
                }
                seen.angle = Some(nose);
                seen.waited += if seen.swept.abs() > 0.05 { dt } else { 0.0 };
                let whole = TAU * turns.abs();
                self.progress = (seen.swept / whole).clamp(0.0, 1.0);
                out.done = seen.swept > whole - 0.08;
                let (took, asked, wrong) = (seen.waited, seconds * turns.abs(), !seen.astray && seen.swept < -0.6);
                seen.astray |= wrong;
                if seen.astray {
                    // Told that once, one turns the other way from wherever that is.
                    seen.swept = seen.swept.max(0.0);
                }
                if wrong {
                    self.charge(Fault::Astray);
                } else if out.done && took < asked * TURN[0] {
                    self.charge(Fault::TooFast);
                } else if out.done && took >= asked * TURN[1] {
                    self.charge(Fault::TooSlow);
                }
            }
            Task::Land { at: p } => {
                out.off = [(flat - *p).length(), 0.0];
                out.room = Some([CIRCLE, LIMITS[1]]);
                self.progress = 1.0 - (unit.nav.height / from.z.max(1.0)).clamp(0.0, 1.0);
                out.done = matches!(&unit.craft, Craft::Air(c) if !c.flying()) && unit.nav.touching;
            }
            Task::Gate { at: p, radius } => {
                let left = (flat - *p).length();
                self.progress = 1.0 - (left / (from.truncate() - *p).length().max(1.0)).min(1.0);
                out.done = left < *radius;
            }
            Task::Stay { at: p, radius, seconds, .. } => {
                if (flat - *p).length() < *radius && unit.nav.vel.truncate().length() < 0.5 {
                    seen.waited += dt;
                }
                self.progress = (seen.waited / seconds.max(0.1)).min(1.0);
                out.done = seen.waited >= *seconds;
            }
            Task::Read { at: p, within } => {
                let q = *p + Vec3::Z * self.exam.datum;
                if unit.eye.project(eye, q).is_some_and(|c| c.length() < 0.4) && (q - eye.p).length() < *within {
                    seen.waited += dt;
                }
                self.progress = (seen.waited / 1.5).min(1.0);
                out.done = seen.waited > 1.5;
            }
        }
        out
    }

    /// What an examiner holds against somebody flying.
    fn judge(&mut self, task: &Task, unit: &Unit, place: &Place, dt: f64) {
        if let Some([warn, end]) = place.room {
            let side = place.off[0].abs();
            let circle = warn == CIRCLE;
            if side > end {
                return self.charge(Fault::WayOff);
            }
            if side > warn {
                if self.seen.out == 0.0 {
                    self.seen.outs += 1;
                }
                self.seen.out += dt;
                // Put right at once, the first time on a leg is forgiven.
                let grace = if circle || self.seen.outs > 1 { 0.0 } else { GRACE };
                if self.seen.out > grace && !self.seen.marked {
                    self.seen.marked = true;
                    self.charge(if matches!(task, Task::Land { .. }) { Fault::MissedCircle } else { Fault::OffLine });
                }
            } else if side < warn * 0.9 {
                (self.seen.out, self.seen.marked) = (0.0, false);
            }
            let before = self.seen.high;
            self.seen.high = if place.off[1].abs() > LEVEL[0] {
                before + dt
            } else if before > LEVEL[1] {
                before
            } else {
                0.0
            };
            if before <= LEVEL[1] && self.seen.high > LEVEL[1] {
                self.charge(Fault::Height);
            }
        }
        if place.nose.is_some_and(|nose| wrap(unit.nav.yaw() - nose).abs() > ASKEW[0]) {
            let since = *self.seen.since.get_or_insert(self.progress);
            let before = self.seen.askew;
            self.seen.askew += dt;
            if before <= ASKEW[1] && self.seen.askew > ASKEW[1] {
                self.charge(Fault::Heading);
            }
            let most = if let Task::Arc { turns, .. } = task { QUARTER / turns } else { WHOLE };
            if !self.seen.astray && self.progress - since > most {
                self.seen.astray = true;
                self.charge(Fault::Astray);
            }
        } else {
            (self.seen.askew, self.seen.since) = (0.0, None);
        }
        if unit.nav.vel.length() > WILD {
            return self.charge(Fault::Wild);
        }
        let m = &mut self.motion;
        m.rough += (((unit.nav.vel - m.vel) / dt).truncate().length() - m.rough) * dt * 0.8;
        m.vel = unit.nav.vel;
        if m.quiet > 0.0 {
            return;
        }
        if matches!(task, Task::Land { .. }) && unit.knock > THUD {
            m.quiet = 4.0;
            self.charge(Fault::HardLanding);
        } else if m.rough > JERKS && unit.airborne() {
            m.quiet = 6.0;
            self.charge(Fault::Jerky);
        }
    }
}
