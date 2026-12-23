//! The operator's board: everything the control station knows, and nothing it cannot know.
//!
//! Positions are as measured by the vehicles. The same structure feeds the game, the network API and Python.

use crate::exam::{Fault, Verdict};
use crate::log::{Entry, Mark, Score, score};
use crate::log::Fate;
use crate::people::{Stage, Tag, Work};
use crate::sense::camera::Sighting;
use crate::sim::Sim;
use crate::site::Text;
use crate::unit::{Craft, Harm, Hearing, Item, Model, Why};
use crate::vehicle::{Course, Fix, Mode};
use hd_physics::{Vec2, Vec3, wrap};
use serde::Serialize;
use std::f64::consts::FRAC_PI_2;

/// Compass bearing in degrees of an ENU angle.
pub fn compass(yaw: f64) -> f64 {
    (FRAC_PI_2 - yaw).to_degrees().rem_euclid(360.0)
}

#[derive(Clone, Debug, Serialize)]
pub struct Camera {
    /// Relative to the nose, rad, left positive.
    pub yaw: f64,
    pub pitch: f64,
    pub fov: f64,
    pub zoom: f64,
    pub thermal: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct UnitView {
    pub id: String,
    pub name: Text,
    pub model: Model,
    pub at: Vec3,
    pub home: Vec3,
    /// Compass bearing of the nose, degrees.
    pub heading: f64,
    /// Nose up and right side down, rad.
    pub pitch: f64,
    pub roll: f64,
    /// Over ground and upwards, m/s.
    pub speed: f64,
    pub climb: f64,
    /// Above whatever is below, m.
    pub height: f64,
    pub flying: bool,
    /// Aircraft report `mode`, the others `course`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<Mode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub course: Option<Course>,
    pub duty: Option<Why>,
    /// 0 to 1.
    pub charge: f64,
    pub volts: f64,
    pub watts: f64,
    /// Seconds of work left, and seconds to get home.
    pub left: f64,
    pub back: f64,
    pub video: f64,
    pub control: f64,
    pub relayed: bool,
    pub fix: Fix,
    pub sky: f64,
    pub wind: f64,
    /// Compass bearing the wind comes from.
    pub from: f64,
    pub camera: Camera,
    pub sightings: Vec<Sighting>,
    pub noise: f64,
    pub hearing: Option<Hearing>,
    pub gas: f64,
    pub warmth: f64,
    pub harm: Option<Harm>,
    pub failed: usize,
    pub checked: bool,
    /// Seconds until a battery change is done.
    pub service: Option<f64>,
    pub attended: bool,
    pub cargo: Vec<Item>,
    pub capacity: f64,
    pub winch: bool,
    pub lamp: bool,
    pub speaker: bool,
    pub relay: bool,
    pub guard: Option<bool>,
    pub transit: Option<f64>,
    pub near: Option<f64>,
    pub mast: f64,
    pub nozzle: bool,
    pub hose: bool,
    pub flippers: Option<[f64; 4]>,
    pub slip: f64,
    pub aboard: usize,
    pub route: Vec<Vec3>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ReportView {
    pub id: usize,
    pub mark: Mark,
    pub at: Vec3,
    pub time: f64,
    pub person: Option<String>,
}

/// A case card: only for people who have been found.
#[derive(Clone, Debug, Serialize)]
pub struct PersonView {
    pub id: String,
    pub report: Option<usize>,
    pub stage: Stage,
    pub at: Vec3,
    pub tag: Option<Tag>,
    /// Name and age are known once they have talked.
    pub name: Option<Text>,
    pub age: Option<u32>,
    pub responds: Option<bool>,
    pub heard: Vec<Text>,
    pub kit: Vec<Item>,
    /// How well a voice gets through right now.
    pub hail: f64,
    /// Ground to survey before they can walk out.
    pub wants: Option<Vec2>,
}

#[derive(Clone, Debug, Serialize)]
pub struct CrewView {
    pub id: String,
    pub name: Text,
    pub at: Vec2,
    pub masked: bool,
    pub free: bool,
    pub work: Work,
    pub path: Vec<Vec2>,
}

#[derive(Clone, Debug, Serialize)]
pub struct SectorView {
    pub name: Text,
    pub outline: Vec<Vec2>,
    pub seen: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct TrialView {
    pub unit: String,
    pub leg: usize,
    pub legs: usize,
    pub progress: f64,
    pub marks: f64,
    pub pass: f64,
    /// Off the line, sideways and in height, m.
    pub off: [f64; 2],
    pub limits: [f64; 2],
    pub say: Option<Text>,
    pub faults: Vec<Fault>,
    pub verdict: Option<Verdict>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Board {
    pub time: f64,
    pub limit: f64,
    pub over: bool,
    pub base: Vec2,
    pub units: Vec<UnitView>,
    pub reports: Vec<ReportView>,
    pub people: Vec<PersonView>,
    pub crews: Vec<CrewView>,
    pub sectors: Vec<SectorView>,
    /// Seconds until shaking, negative while it lasts.
    pub shake: Option<f64>,
    /// Seconds until a crewed helicopter arrives, negative while it is here.
    pub helicopter: Option<f64>,
    pub airspace_closed: bool,
    /// Seconds of silence left.
    pub quiet: f64,
    /// Total heat release, kW, as the thermal camera would estimate it.
    pub fire: f64,
    pub trial: Option<TrialView>,
    pub score: Option<Score>,
}

impl Board {
    pub fn of(s: &Sim) -> Self {
        Self {
            time: s.time,
            limit: s.scenario.limit,
            over: s.over,
            base: s.scenario.base,
            units: (0..s.units.len()).map(|k| unit(s, k)).collect(),
            reports: s.reports.iter().filter(|r| !r.gone).map(|r| ReportView { id: r.id, mark: r.mark, at: r.at, time: r.time, person: r.person.map(|i| s.people[i].spec.id.clone()) }).collect(),
            people: (0..s.people.len()).filter(|i| s.people[*i].stage >= Stage::Located).map(|i| person(s, i)).collect(),
            crews: s
                .crews
                .iter()
                .map(|c| CrewView { id: c.id.clone(), name: c.name.clone(), at: c.at.truncate(), masked: c.masked, free: c.free(), work: c.work, path: c.path.iter().copied().collect() })
                .collect(),
            sectors: s.scenario.sectors.iter().zip(&s.ops.coverage).map(|(k, seen)| SectorView { name: k.name.clone(), outline: k.outline.clone(), seen: *seen }).collect(),
            shake: s.ops.shake.as_ref().map(|k| k.at - s.time),
            helicopter: s.visitor.as_ref().map(|v| v.start - s.time),
            airspace_closed: s.airspace_closed(),
            quiet: (s.quiet_until - s.time).max(0.0),
            fire: s.fires.power(),
            trial: s.trial.as_ref().map(|t| TrialView {
                unit: t.exam.unit.clone(),
                leg: t.leg,
                legs: t.exam.legs.len(),
                progress: t.progress,
                marks: t.marks,
                pass: t.exam.pass,
                off: [t.off.0, t.off.1],
                limits: t.exam.limits,
                say: t.exam.say.get(t.leg).cloned(),
                faults: t.faults.iter().map(|f| f.1).collect(),
                verdict: t.verdict,
            }),
            score: s.over.then(|| s.score()),
        }
    }
}

fn unit(s: &Sim, k: usize) -> UnitView {
    let u = &s.units[k];
    let n = &u.nav;
    let (nose, side) = (n.q * Vec3::X, n.q * Vec3::Y);
    let (left, back) = u.endurance();
    let wind = u.around.wind.truncate();
    let (mut mode, mut course, mut failed, mut guard, mut transit, mut near, mut slip) = (None, None, 0, None, None, None, 0.0);
    let mut route = Vec::new();
    match &u.craft {
        Craft::Air(c) => {
            mode = Some(c.pilot.mode);
            failed = c.failed.iter().filter(|f| **f).count();
            guard = Some(c.pilot.guard);
            transit = Some(c.pilot.transit);
            near = c.pilot.near.iter().filter(|w| w.0.z > -0.7).map(|w| w.1).reduce(f64::min);
            route = c.pilot.route.iter().map(|w| w.at).collect();
        }
        Craft::Ground(c) => {
            course = Some(u.helm.course);
            slip = c.slip;
        }
        Craft::Sea(_) => course = Some(u.helm.course),
    }
    if course.is_some() {
        route = u.helm.route.iter().map(|p| p.extend(n.pos.z)).collect();
    }
    UnitView {
        id: u.id.clone(),
        name: u.name.clone(),
        model: u.model,
        at: n.pos,
        home: u.home,
        heading: compass(n.yaw()),
        pitch: nose.z.clamp(-1.0, 1.0).asin(),
        roll: wrap(side.z.atan2((n.q * Vec3::Z).z)),
        speed: n.vel.truncate().length(),
        climb: n.vel.z,
        height: n.height.max(0.0),
        flying: u.airborne(),
        mode,
        course,
        duty: u.duty,
        charge: u.battery().charge,
        volts: u.battery().volts,
        watts: u.watts(),
        left,
        back,
        video: u.link.video,
        control: u.link.control,
        relayed: u.link.relayed,
        fix: n.fix,
        sky: u.gnss.sky,
        wind: wind.length(),
        from: compass((-wind).y.atan2((-wind).x)),
        camera: Camera { yaw: u.eye.yaw, pitch: u.eye.pitch, fov: u.eye.fov, zoom: u.eye.zoom(), thermal: u.eye.thermal },
        sightings: u.watch.sightings.clone(),
        noise: u.noise,
        hearing: u.hearing,
        gas: u.gas,
        warmth: u.warmth,
        harm: u.harm,
        failed,
        checked: u.checked,
        service: u.service.as_ref().map(|(t, _)| (t - s.time).max(0.0)),
        attended: s.attended(k),
        cargo: u.cargo.clone(),
        capacity: u.capacity(),
        winch: u.winch.is_some(),
        lamp: u.lamp,
        speaker: u.speaker,
        relay: u.relay,
        guard,
        transit,
        near,
        mast: u.mast,
        nozzle: u.nozzle,
        hose: u.hose.is_some(),
        flippers: if let Craft::Ground(c) = &u.craft { Some(c.lifts(&s.world)) } else { None },
        slip,
        aboard: s.people.iter().filter(|p| p.aboard == Some(k)).count(),
        route,
    }
}

fn person(s: &Sim, i: usize) -> PersonView {
    let p = &s.people[i];
    let report = s.reports.iter().find(|r| !r.gone && r.mark == Mark::Person && r.person == Some(i));
    let met = p.stage >= Stage::Contacted;
    let talked = p.told > 0;
    let moving = p.stage >= Stage::Extracting;
    PersonView {
        id: p.spec.id.clone(),
        report: report.map(|r| r.id),
        stage: p.stage,
        at: if moving { p.at } else { report.map_or(p.at, |r| r.at) },
        tag: p.tag,
        name: talked.then(|| p.spec.name.clone()),
        age: talked.then_some(p.spec.age),
        responds: met.then(|| p.conscious()),
        heard: p.spec.story[..p.told].to_vec(),
        kit: p.kit.clone(),
        hail: p.hail,
        wants: p.wants,
    }
}

impl Sim {
    pub fn score(&self) -> Score {
        let fates: Vec<Fate> = self
            .people
            .iter()
            .map(|p| Fate { id: p.spec.id.clone(), stage: p.stage, vitality: p.vitality, start: p.spec.vitality, knocks: p.spec.call == Some(crate::scenario::Call::Knock) })
            .collect();
        score(&self.log, &fates, &self.ops.coverage, !self.scenario.leaks.is_empty())
    }

    /// Log entries from an index on.
    pub fn since(&self, index: usize) -> &[Entry] {
        &self.log.entries[index.min(self.log.entries.len())..]
    }
}
