//! Practical tests: a course to follow, watched the way an examiner would.
//!
//! The aircraft courses follow the published dimensions and marking of Japan's national skill test
//! (mlit.go.jp/koku/content/001971375.pdf): deductions beyond 1.5 m from the line, failure beyond 2.5 m.

use crate::site::Text;
use crate::unit::{Craft, Unit};
use crate::vehicle::Mode;
use hd_physics::{Vec2, Vec3, wrap};
use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "go", rename_all = "snake_case")]
pub enum Leg {
    /// Climb to a height and stay for a while.
    Hover {
        at: Vec3,
        seconds: f64,
    },
    /// Straight to a point, nose along the track unless `heading` says otherwise.
    Line {
        to: Vec3,
        #[serde(default)]
        heading: Option<f64>,
    },
    /// Around a centre, counter-clockwise when `radius` is positive.
    Arc {
        centre: Vec2,
        radius: f64,
        turns: f64,
        height: f64,
    },
    /// Turn once on the spot, taking about `seconds`.
    Spin {
        at: Vec3,
        seconds: f64,
    },
    Land {
        at: Vec2,
        radius: f64,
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
    },
    /// Bring a marker into the middle of the picture.
    Read {
        at: Vec3,
        within: f64,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Exam {
    pub unit: String,
    /// Heights in legs count from here.
    #[serde(default)]
    pub datum: f64,
    pub legs: Vec<Leg>,
    #[serde(default)]
    pub say: Vec<Text>,
    pub pass: f64,
    /// Flight mode the test must be flown in.
    #[serde(default)]
    pub mode: Option<Mode>,
    /// Metres off the line that cost marks, and that end the test.
    #[serde(default = "limits")]
    pub limits: [f64; 2],
}

fn limits() -> [f64; 2] {
    [1.5, 2.5]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Fault {
    OffLine,
    WayOff,
    Heading,
    Jerky,
    WrongMode,
    HardLanding,
    MissedCircle,
    Collision,
    TooFast,
    TooSlow,
    Overtime,
}

impl Fault {
    pub fn points(self) -> f64 {
        match self {
            Self::OffLine | Self::MissedCircle | Self::HardLanding | Self::WrongMode | Self::Collision => 5.0,
            Self::Heading | Self::Jerky | Self::TooFast | Self::TooSlow => 1.0,
            Self::WayOff | Self::Overtime => 100.0,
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
    pub leg: usize,
    pub marks: f64,
    pub faults: Vec<(f64, Fault)>,
    pub verdict: Option<Verdict>,
    /// Off the ideal line right now: sideways and vertical.
    pub off: (f64, f64),
    /// 0 to 1 within the leg.
    pub progress: f64,
    from: Option<Vec3>,
    waited: f64,
    angle: Option<f64>,
    swept: f64,
    began: f64,
    out: bool,
    crooked: f64,
    last_vel: Vec3,
    rough: f64,
    quiet: f64,
}

impl Trial {
    pub fn new(exam: Exam) -> Self {
        Self {
            exam,
            leg: 0,
            marks: 100.0,
            faults: Vec::new(),
            verdict: None,
            off: (0.0, 0.0),
            progress: 0.0,
            from: None,
            waited: 0.0,
            angle: None,
            swept: 0.0,
            began: 0.0,
            out: false,
            crooked: 0.0,
            last_vel: Vec3::ZERO,
            rough: 0.0,
            quiet: 0.0,
        }
    }

    fn charge(&mut self, time: f64, fault: Fault) {
        self.faults.push((time, fault));
        self.marks = (self.marks - fault.points()).max(0.0);
        if self.marks < self.exam.pass {
            self.verdict.get_or_insert(Verdict::Failed);
        }
    }

    /// The line to follow, leg by leg, for the display.
    pub fn line(&self) -> Vec<Vec<Vec3>> {
        let lift = |p: Vec3| p + Vec3::Z * self.exam.datum;
        let mut at = None;
        self.exam
            .legs
            .iter()
            .map(|leg| {
                let from = at;
                let points = match leg {
                    Leg::Hover { at: p, .. } | Leg::Spin { at: p, .. } => vec![from.unwrap_or(p.truncate().extend(0.0)), *p],
                    Leg::Line { to, .. } => vec![from.unwrap_or(*to), *to],
                    Leg::Arc { centre, radius, turns, height } => {
                        let start = from.map_or(0.0, |f: Vec3| (f.y - centre.y).atan2(f.x - centre.x));
                        (0..=64)
                            .map(|i| {
                                let a = start + radius.signum() * TAU * turns * i as f64 / 64.0;
                                (*centre + Vec2::new(a.cos(), a.sin()) * radius.abs()).extend(*height)
                            })
                            .collect()
                    }
                    Leg::Land { at: p, .. } => vec![from.unwrap_or(p.extend(3.0)), p.extend(0.0)],
                    Leg::Gate { at: p, .. } | Leg::Stay { at: p, .. } => vec![from.unwrap_or(p.extend(0.0)), p.extend(0.0)],
                    Leg::Read { at: p, .. } => vec![*p],
                };
                if !matches!(leg, Leg::Read { .. }) {
                    at = points.last().copied();
                }
                points.into_iter().map(lift).collect()
            })
            .collect()
    }

    fn next(&mut self, at: Vec3) {
        let _ = at;
        self.from = Some(match &self.exam.legs[self.leg] {
            Leg::Hover { at, .. } | Leg::Spin { at, .. } => *at,
            Leg::Line { to, .. } => *to,
            Leg::Arc { height, .. } => at.truncate().extend(*height),
            Leg::Land { at, .. } | Leg::Gate { at, .. } | Leg::Stay { at, .. } => at.extend(0.0),
            Leg::Read { .. } => self.from.unwrap_or(at),
        });
        self.leg += 1;
        (self.waited, self.angle, self.swept, self.progress) = (0.0, None, 0.0, 0.0);
        if self.leg == self.exam.legs.len() {
            self.verdict.get_or_insert(Verdict::Passed);
        }
    }

    pub fn watch(&mut self, unit: &Unit, truth: Vec3, eye: &hd_physics::Pose, time: f64, dt: f64) {
        if self.verdict.is_some() || self.leg >= self.exam.legs.len() {
            return;
        }
        let at = truth - Vec3::Z * self.exam.datum;
        let from = *self.from.get_or_insert(at);
        let air = matches!(unit.craft, Craft::Air(_));
        let nose = unit.nav.yaw();
        let leg = self.exam.legs[self.leg].clone();
        if self.began == 0.0 && (unit.airborne() || !air) {
            self.began = time;
        }
        let mut track: Option<f64> = None;
        let mut off = (0.0, 0.0);
        match &leg {
            Leg::Hover { at: p, seconds } => {
                off = ((at - *p).truncate().length(), if self.waited > 0.0 { at.z - p.z } else { 0.0 });
                if (at.z - p.z).abs() < 0.6 && off.0 < self.exam.limits[1] {
                    self.waited += dt;
                }
                self.progress = self.waited / seconds.max(0.1);
                if self.waited >= *seconds {
                    self.next(at);
                }
            }
            Leg::Line { to, heading } => {
                let d = *to - from;
                let long = d.length().max(0.1);
                let s = (at - from).dot(d) / long;
                let near = from + d / long * s.clamp(0.0, long);
                off = ((at - near).truncate().length(), at.z - near.z);
                self.progress = (s / long).clamp(0.0, 1.0);
                track = (0.1..0.9).contains(&self.progress).then(|| heading.map_or(d.y.atan2(d.x), f64::to_radians));
                if (at - *to).length() < 0.7 {
                    self.next(at);
                }
            }
            Leg::Arc { centre, radius, turns, height } => {
                let r = at.truncate() - *centre;
                off = (r.length() - radius.abs(), at.z - height);
                let a = r.y.atan2(r.x);
                if let Some(last) = self.angle {
                    self.swept += wrap(a - last) * radius.signum();
                }
                self.angle = Some(a);
                self.progress = (self.swept / (TAU * turns)).clamp(0.0, 1.0);
                track = (self.swept > 0.35).then(|| a + radius.signum() * TAU / 4.0);
                if self.swept >= TAU * turns - 0.12 {
                    self.next(at);
                }
            }
            Leg::Spin { at: p, seconds } => {
                off = ((at - *p).truncate().length(), at.z - p.z);
                if let Some(last) = self.angle {
                    self.swept += wrap(nose - last);
                }
                self.angle = Some(nose);
                self.waited += if self.swept.abs() > 0.05 { dt } else { 0.0 };
                self.progress = (self.swept.abs() / TAU).min(1.0);
                if self.swept.abs() > TAU - 0.1 {
                    if self.waited < seconds * 0.8 {
                        self.charge(time, Fault::TooFast);
                    } else if self.waited > seconds * 1.3 {
                        self.charge(time, Fault::TooSlow);
                    }
                    self.next(at);
                }
            }
            Leg::Land { at: p, radius } => {
                off.0 = (at.truncate() - *p).length();
                self.progress = (1.0 - unit.nav.height / 3.0).clamp(0.0, 1.0);
                let down = matches!(&unit.craft, Craft::Air(c) if !c.flying()) && unit.nav.touching;
                if unit.knock > 1.2 {
                    self.charge(time, Fault::HardLanding);
                }
                if down {
                    if off.0 > *radius {
                        self.charge(time, Fault::MissedCircle);
                    }
                    off.0 = 0.0;
                    self.next(at);
                }
            }
            Leg::Gate { at: p, radius } => {
                self.progress = 1.0 - ((at.truncate() - *p).length() / (from.truncate() - *p).length().max(1.0)).min(1.0);
                if (at.truncate() - *p).length() < *radius {
                    self.next(at);
                }
            }
            Leg::Stay { at: p, radius, seconds } => {
                if (at.truncate() - *p).length() < *radius && unit.nav.vel.length() < 0.5 {
                    self.waited += dt;
                }
                self.progress = self.waited / seconds.max(0.1);
                if self.waited >= *seconds {
                    self.next(at);
                }
            }
            Leg::Read { at: p, within } => {
                let q = *p + Vec3::Z * self.exam.datum;
                let centred = unit.eye.project(eye, q).is_some_and(|c| c.length() < 0.35);
                if centred && (q - eye.p).length() < *within {
                    self.waited += dt;
                }
                self.progress = (self.waited / 1.5).min(1.0);
                if self.waited > 1.5 {
                    self.next(at);
                }
            }
        }
        self.off = off;
        if !air {
            if unit.knock > 1.5 && self.quiet <= 0.0 {
                self.charge(time, Fault::Collision);
                self.quiet = 3.0;
            }
            self.quiet -= dt;
            return;
        }
        // One deduction each time the line is left, not one per moment spent away.
        let far = off.0.abs().max(off.1.abs());
        if far > self.exam.limits[1] {
            self.charge(time, Fault::WayOff);
        } else if far > self.exam.limits[0] && !self.out {
            self.out = true;
            self.charge(time, Fault::OffLine);
        } else if far < self.exam.limits[0] * 0.8 {
            self.out = false;
        }
        if let Some(track) = track {
            self.crooked = if wrap(nose - track).abs() > 0.45 { self.crooked + dt } else { 0.0 };
            if self.crooked > 2.0 {
                self.crooked = -4.0;
                self.charge(time, Fault::Heading);
            }
        }
        let accel = (unit.nav.vel - self.last_vel) / dt;
        self.last_vel = unit.nav.vel;
        self.rough += (accel.truncate().length() - self.rough) * dt * 0.8;
        self.quiet -= dt;
        if self.rough > 2.4 && self.quiet <= 0.0 {
            self.quiet = 6.0;
            self.charge(time, Fault::Jerky);
        }
        if let (Some(mode), Craft::Air(c)) = (self.exam.mode, &unit.craft)
            && unit.airborne()
            && matches!(c.pilot.mode, Mode::Hold | Mode::Go)
            && c.pilot.mode != mode
            && self.quiet <= 0.0
            && self.leg > 0
        {
            self.quiet = 6.0;
            self.charge(time, Fault::WrongMode);
        }
    }
}
