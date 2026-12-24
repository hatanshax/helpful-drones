//! Those in need, and the crews who walk in to them.

use crate::env::{Smoke, Water};
use crate::scenario::{Call, CrewSpec, PersonSpec, Posture, StaffSpec};
use crate::sense::camera::Target;
use crate::site::Text;
use crate::unit::Item;
use hd_physics::{Vec2, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// How far help has come for one person.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Unknown,
    Suspected,
    Located,
    Contacted,
    Supported,
    Extracting,
    Safe,
}

/// START triage categories an operator may assign. Declaring death is left to physicians.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tag {
    /// Walking wounded.
    Minor,
    /// Answers, but cannot leave alone.
    Delayed,
    /// Does not respond, or is failing.
    Immediate,
}

/// Vitality lost to a dose of smoke and heat that would make a healthy person collapse.
const TOXIC: f64 = 0.3;

/// Below this a person no longer responds.
pub const RESPONSIVE: f64 = 0.35;

/// Somebody at work: `at` is where the feet are, or the seat.
#[derive(Clone, Debug)]
pub struct Staff {
    pub spec: StaffSpec,
    pub at: Vec3,
}

#[derive(Clone, Debug)]
pub struct Person {
    pub spec: PersonSpec,
    pub at: Vec3,
    pub yaw: f64,
    pub posture: Posture,
    pub vitality: f64,
    pub stage: Stage,
    pub tag: Option<Tag>,
    /// Seconds of conversation, and of close observation.
    pub talked: f64,
    pub watched: f64,
    pub told: usize,
    pub kit: Vec<Item>,
    /// Index of the boat carrying them.
    pub aboard: Option<usize>,
    /// Taken to hospital by the helicopter.
    pub flown: bool,
    pub crew: Option<usize>,
    /// Smoke inhaled, 1 being incapacitating.
    pub dose: f64,
    pub path: VecDeque<Vec2>,
    /// When each stage was reached.
    pub reached: [Option<f64>; 7],
    /// How well a voice is getting through right now, 0 to 1.
    pub hail: f64,
    /// Seconds spent climbing into a boat.
    pub climb: f64,
    /// Seconds of work left to free them, once a crew has begun.
    pub labour: Option<f64>,
    /// Ground to survey before a crew gets in, or they get out on foot.
    pub wants: Option<Vec2>,
    /// The way there is known to be safe.
    pub open: bool,
    /// Since when no way at all leads there, whatever is surveyed.
    pub cut: Option<f64>,
    /// When that was last worked out, and from which state of the map and its marks.
    pub asked: (f64, u64, [usize; 2]),
    /// Seen by a camera, not only heard.
    pub sighted: bool,
    /// Their body as an obstacle in the physics world.
    pub solid: Option<usize>,
}

impl Person {
    pub fn new(spec: PersonSpec, at: Vec3, yaw: f64) -> Self {
        Self {
            at,
            yaw,
            posture: spec.posture,
            vitality: spec.vitality,
            stage: Stage::Unknown,
            tag: None,
            talked: 0.0,
            watched: 0.0,
            told: 0,
            kit: Vec::new(),
            aboard: None,
            flown: false,
            crew: None,
            dose: 0.0,
            path: VecDeque::new(),
            reached: [None; 7],
            hail: 0.0,
            climb: 0.0,
            labour: None,
            wants: None,
            open: false,
            cut: None,
            asked: (f64::NEG_INFINITY, 0, [0; 2]),
            sighted: false,
            solid: None,
            spec,
        }
    }

    pub fn conscious(&self) -> bool {
        self.vitality > RESPONSIVE && self.dose < 1.0
    }

    pub fn advance(&mut self, stage: Stage, time: f64) -> bool {
        if stage <= self.stage {
            return false;
        }
        self.stage = stage;
        self.reached[stage as usize].get_or_insert(time);
        true
    }

    pub fn condition(&self) -> Tag {
        if !self.conscious() || self.vitality < 0.5 {
            Tag::Immediate
        } else if self.spec.walks && self.spec.pinned == 0.0 {
            Tag::Minor
        } else {
            Tag::Delayed
        }
    }

    /// Where a voice has to get to.
    pub fn ear(&self) -> Vec3 {
        self.at + Vec3::Z * if matches!(self.posture, Posture::Standing | Posture::Waving | Posture::Walking) { 1.5 } else { 0.6 }
    }

    /// Feet and long axis, for cameras.
    pub fn target(&self) -> Target {
        let lying = Vec3::new(self.yaw.cos(), self.yaw.sin(), 0.0);
        let (at, axis, length) = match self.posture {
            Posture::Standing | Posture::Waving | Posture::Walking => (self.at, Vec3::Z, 1.65),
            Posture::Sitting | Posture::Crouching => (self.at, Vec3::Z, 0.95),
            Posture::Lying => (self.at - lying * 0.8 + Vec3::Z * 0.05, lying, 1.6),
            // Head and shoulders are all that shows.
            Posture::Floating => (self.at - Vec3::Z * 0.12, Vec3::Z, 0.40),
            Posture::Clinging => (self.at - Vec3::Z * 0.1, Vec3::Z, 0.75),
        };
        Target { at, axis, length, lively: self.conscious() && matches!(self.posture, Posture::Waving | Posture::Walking | Posture::Clinging | Posture::Floating) }
    }

    /// A knock or shout at this moment: level at one metre, dB.
    pub fn calling(&self, time: f64) -> Option<f64> {
        if !self.conscious() || self.stage >= Stage::Extracting {
            return None;
        }
        let call = self.spec.call?;
        // Bursts of three seconds; people tire and pause.
        let beat = (time + self.spec.age as f64 * 1.7) % if call == Call::Knock { 9.0 } else { 14.0 };
        (beat < 3.0).then_some(if call == Call::Knock { 74.0 } else { 82.0 } + 8.0 * (self.vitality - 0.7))
    }

    /// The body's side of things: injuries, cold water, smoke. `dt` in seconds.
    pub fn endure(&mut self, water: Option<&Water>, smoke: Option<&Smoke>, dt: f64) {
        if self.stage == Stage::Safe {
            return;
        }
        let mut decline = self.spec.decline;
        let wet = matches!(self.posture, Posture::Floating | Posture::Clinging) && self.aboard.is_none();
        if wet {
            decline += if self.kit.contains(&Item::LifeBuoy) { 0.018 } else { 0.045 };
        }
        if self.kit.contains(&Item::Relief) {
            decline *= 0.5;
        }
        if self.kit.contains(&Item::Medicine) {
            decline *= 0.35;
        }
        if self.crew.is_some() || self.aboard.is_some() {
            decline *= 0.3;
        }
        if let Some(s) = smoke {
            let nose = self.at + Vec3::Z * if self.posture == Posture::Lying { 0.25 } else { 1.0 };
            let gas = s.at(nose);
            // Fractional effective dose: carbon monoxide after Purser, heat after ISO 13571.
            let monoxide = gas.monoxide() / 35_000.0;
            let heat = if gas.celsius > 45.0 { gas.celsius.powf(3.4) / 5e7 } else { 0.0 };
            self.dose += (monoxide + heat) * dt / 60.0;
            decline += (monoxide + heat) * TOXIC;
        }
        self.vitality = (self.vitality - decline * dt / 60.0).max(0.03);
        if !self.conscious() && matches!(self.posture, Posture::Standing | Posture::Waving | Posture::Sitting | Posture::Crouching | Posture::Walking) {
            self.posture = Posture::Lying;
        }
        if self.posture == Posture::Floating
            && self.aboard.is_none()
            && let Some(here) = water.and_then(|w| w.at(self.at.truncate()))
        {
            if here.depth > 0.6 {
                self.at += (here.flow * dt).extend(0.0);
            }
            self.at.z = here.level;
        }
    }
}

/// Where a crew is with its task.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case", tag = "is")]
pub enum Work {
    Standby,
    /// Walking to a report.
    Going {
        report: usize,
    },
    /// Freeing a person; seconds left.
    Freeing {
        person: usize,
        left: f64,
    },
    /// Shutting off escaping gas.
    Closing {
        leak: usize,
        left: f64,
    },
    Carrying {
        person: usize,
    },
    Returning,
    Hurt,
}

#[derive(Clone, Debug)]
pub struct Crew {
    pub id: String,
    pub name: Text,
    pub masked: bool,
    pub at: Vec3,
    pub yaw: f64,
    pub work: Work,
    pub path: VecDeque<Vec2>,
    pub walking: bool,
    pub hurry: bool,
    /// Its place at the command post, and the way from there to where it is.
    pub post: Vec2,
    trail: Vec<Vec2>,
}

impl Work {
    /// Whether anybody can be called out: whoever carries somebody is on the way already.
    pub fn recallable(self) -> bool {
        matches!(self, Self::Going { .. } | Self::Freeing { .. } | Self::Closing { .. })
    }
}

impl Crew {
    pub fn new(spec: &CrewSpec, at: Vec3) -> Self {
        Self {
            id: spec.id.clone(),
            name: spec.name.clone(),
            masked: spec.masked,
            at,
            yaw: 0.0,
            work: Work::Standby,
            path: VecDeque::new(),
            walking: false,
            hurry: false,
            post: at.truncate(),
            trail: Vec::new(),
        }
    }

    pub fn free(&self) -> bool {
        matches!(self.work, Work::Standby | Work::Returning)
    }

    /// Cutters and hammers, unless everyone was asked to be still. Level at one metre, dB.
    pub fn loudness(&self, quiet: bool) -> Option<f64> {
        match self.work {
            _ if quiet => None,
            Work::Freeing { .. } => Some(96.0),
            _ => self.walking.then_some(55.0),
        }
    }

    pub fn send(&mut self, path: Vec<Vec2>, work: Work) {
        // Sent on halfway home, what is left of that way still leads there.
        self.trail = std::iter::once(self.post).chain(self.path.iter().rev().copied()).chain(path.iter().copied()).collect();
        self.path = path.into();
        self.work = work;
        self.hurry = false;
    }

    /// Back to its place, by a way found for it or else the way it came.
    pub fn turn_back(&mut self, work: Work, way: Option<Vec<Vec2>>) {
        let at = self.at.truncate();
        self.path = match way {
            Some(way) => way.into(),
            None => {
                let near = (0..self.trail.len()).min_by(|a, b| (self.trail[*a] - at).length().total_cmp(&(self.trail[*b] - at).length())).unwrap_or(0);
                self.trail.iter().take(near + 1).rev().copied().collect()
            }
        };
        self.path.push_back(self.post);
        self.work = work;
    }

    /// Walks on; true on arrival.
    pub fn walk(&mut self, pace: f64, height: impl Fn(Vec2) -> f64, dt: f64) -> bool {
        self.walking = false;
        let mut left = pace * dt;
        while let Some(goal) = self.path.front() {
            let to = *goal - self.at.truncate();
            let d = to.length();
            if d > 1e-6 {
                self.yaw = to.y.atan2(to.x);
            }
            self.walking = true;
            if d > left {
                let p = self.at.truncate() + to / d * left;
                self.at = p.extend(height(p));
                return false;
            }
            left -= d;
            self.at = goal.extend(height(*goal));
            self.path.pop_front();
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crew_sent_on_halfway_still_finds_its_way_home() {
        let post = Vec2::new(3.0, 1.0);
        let spec = CrewSpec { id: "alpha".into(), name: Text::default(), at: post, masked: false };
        let mut crew = Crew::new(&spec, post.extend(0.0));
        let walk = |crew: &mut Crew, seconds: f64| (0..(seconds * 10.0) as usize).any(|_| crew.walk(1.0, |_| 0.0, 0.1));
        crew.send(vec![Vec2::new(10.0, 1.0), Vec2::new(10.0, 20.0)], Work::Going { report: 0 });
        assert!(walk(&mut crew, 60.0));
        crew.turn_back(Work::Returning, None);
        assert!(!walk(&mut crew, 9.0));
        crew.send(vec![Vec2::new(18.0, 11.0)], Work::Going { report: 1 });
        assert!(walk(&mut crew, 60.0));
        crew.turn_back(Work::Returning, None);
        assert!(walk(&mut crew, 60.0));
        assert!((crew.at.truncate() - post).length() < 1e-6, "{}", crew.at);
    }
}
