//! The operator's board: everything the control station knows, and nothing it cannot know, but for one thing: it goes on telling
//! what a vehicle measures that nobody hears. [`Board::held`] is without that.
//!
//! Positions are as measured by the vehicles. The same structure feeds the game, the network API and Python.

use crate::exam::{Fault, Task, Trial, Verdict};
use crate::log::{Entry, Fate, Mark, Perils, Score, score};
use crate::ops::blaze::{Attack, Hot};
use crate::ops::{LISTEN, events, help};
use crate::people::{Stage, Tag, Work};
use crate::scenario::Posture;
use crate::sense::camera::Sighting;
use crate::sim::Sim;
use crate::site::Text;
use crate::twin::bearings;
use crate::unit::{Craft, Hands, Harm, Hearing, Item, Model, Why};
use crate::vehicle::{Course, Fix, Mode, Rates};
use hd_physics::{Vec2, Vec3, wrap};
use serde::Serialize;
use std::f64::consts::FRAC_PI_2;

/// Nearer than this, what an aircraft feels beside it is worth telling, m.
const CLOSE: f64 = 12.0;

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
    /// The place it keeps to, if any, or the rate at which it goes on turning, rad/s.
    pub on: Option<Vec3>,
    pub pan: f64,
    /// The vehicle it keeps to.
    pub ward: Option<WardView>,
    /// It has got where it was sent, so what it does not show is not to be seen from here.
    pub settled: bool,
}

/// Another vehicle that a camera keeps to, and how much around it shows, m.
#[derive(Clone, Debug, Serialize)]
pub struct WardView {
    pub unit: String,
    pub across: f64,
}

/// A water cannon.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct NozzleView {
    pub open: bool,
    /// The place it keeps to; without one it follows the camera.
    pub on: Option<Vec3>,
    /// Whether it finds its targets by itself.
    pub auto: bool,
    /// How the vehicle gets at the fire, as far as that is known.
    pub attack: Option<Attack>,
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
    /// Over ground and upwards, m/s; then the same as a vector.
    pub speed: f64,
    pub climb: f64,
    pub velocity: Vec3,
    /// What sticks pushed all the way ask for.
    pub rates: Rates,
    /// Where they are now.
    pub hands: Hands,
    /// Above whatever is below, m.
    pub height: f64,
    pub flying: bool,
    /// Aircraft report `mode`, the others `course`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<Mode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub course: Option<Course>,
    pub duty: Option<Why>,
    /// Flown or driven from outside; the operator cannot move it, but has its camera and cargo.
    pub remote: bool,
    /// 0 to 1.
    pub charge: f64,
    /// Charge at which it has to set out for home.
    pub bingo: f64,
    pub volts: f64,
    pub watts: f64,
    /// Seconds of work left, and seconds to get home.
    pub left: f64,
    pub back: f64,
    pub video: f64,
    pub control: f64,
    /// Seconds since it was last heard, and since it last sent a picture.
    pub silent: f64,
    pub dark: f64,
    pub relayed: bool,
    pub fix: Fix,
    /// How far off its position may be, m.
    pub doubt: f64,
    pub sky: f64,
    pub wind: f64,
    /// Compass bearing the wind comes from.
    pub from: f64,
    pub camera: Camera,
    pub sightings: Vec<Sighting>,
    pub noise: f64,
    pub hearing: Option<Hearing>,
    /// How far off a robot standing still would feel a faint knock in the rubble right now, m.
    pub earshot: f64,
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
    /// What an aircraft feels close beside it: compass bearing, degrees, and metres.
    pub around: Vec<[f64; 2]>,
    pub mast: f64,
    pub nozzle: Option<NozzleView>,
    pub flippers: Option<[f64; 4]>,
    pub slip: f64,
    /// Cannot get on this way.
    pub stuck: bool,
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
    /// It is a gas leak: detectors or noses say so.
    pub gas: bool,
    /// The crew dealing with it.
    pub crew: Option<String>,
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
    /// Breathing fast, voice failing: getting worse.
    pub weak: Option<bool>,
    /// In the middle of telling something.
    pub talking: bool,
    /// Whether they can walk, once asked.
    pub walks: Option<bool>,
    /// How they were seen; unknown while they have only been heard.
    pub posture: Option<Posture>,
    pub heard: Vec<Text>,
    /// What they ask for.
    pub needs: Option<Item>,
    pub kit: Vec<Item>,
    /// How well a voice gets through right now.
    pub hail: f64,
    /// The boat they sit in.
    pub aboard: Option<String>,
    /// Who comes for them: a crew that can walk there, a boat, or only the helicopter.
    pub crew: Option<String>,
    pub open: bool,
    pub boat: bool,
    pub air: bool,
    /// Ground to survey before a crew gets in, or they get out on foot.
    pub wants: Option<Vec2>,
    /// Compass bearings from which a building hides them from an aircraft close by.
    pub hidden: Vec<f64>,
}

/// A place somebody called about, until people have been found there.
#[derive(Clone, Debug, Serialize)]
pub struct CallView {
    pub time: f64,
    pub at: Vec2,
}

/// Something that showed or was heard, may be a person, and has not been looked into yet.
#[derive(Clone, Debug, Serialize)]
pub struct ClueView {
    pub id: usize,
    /// The vehicle that came across it last, and when.
    pub unit: String,
    pub time: f64,
    pub at: Vec3,
    /// Knocking heard from below rather than a shape.
    pub heard: bool,
    pub confidence: f64,
    /// Compass bearings from which a building hides it from an aircraft close by.
    pub hidden: Vec<f64>,
}

/// A collapsed house, once somebody has seen it.
#[derive(Clone, Debug, Serialize)]
pub struct RuinView {
    pub id: String,
    pub at: Vec2,
    /// A robot has stood beside it in silence long enough to hear a knock.
    pub listened: bool,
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
    /// Under a roof, where only a robot gets.
    pub inside: bool,
    pub seen: f64,
    /// What has not been looked at yet, the largest part first. Under a roof, the place from which most of it will show.
    pub gaps: Vec<Vec2>,
}

/// A building on fire.
#[derive(Clone, Debug, Serialize)]
pub struct BlazeView {
    pub building: String,
    pub outline: [Vec2; 4],
    /// Height of its ridge.
    pub top: f64,
    /// Smoke still rises from it.
    pub burning: bool,
    /// Which sides have been looked at; the first runs from the first corner to the second.
    pub sides: [bool; 4],
    /// Where thermal cameras have found it burning, strongest first.
    pub hot: Vec<Hot>,
}

/// A practical test under way.
#[derive(Clone, Debug, Serialize)]
pub struct TrialView {
    pub unit: String,
    /// Titles of its parts, and which one is on.
    pub parts: Vec<Text>,
    pub part: usize,
    pub legs: usize,
    pub leg: usize,
    /// 0 to 1 within the leg.
    pub progress: f64,
    /// Seconds left for this part, and how many it had.
    pub left: f64,
    pub limit: f64,
    pub marks: f64,
    pub pass: f64,
    /// Where the leg leads: its points count from here in height.
    pub datum: f64,
    pub task: Task,
    pub from: Option<Vec3>,
    /// Off the line, sideways and in height, m; then how far to the side costs marks and ends the test.
    pub off: [f64; 2],
    pub room: Option<[f64; 2]>,
    /// The examiner's words, and their name.
    pub say: Option<Text>,
    pub voice: String,
    pub faults: Vec<Fault>,
    pub verdict: Option<Verdict>,
}

impl TrialView {
    fn of(t: &Trial) -> Self {
        let (exam, part, leg) = (&t.exam, t.section(), t.now());
        Self {
            unit: exam.unit.clone(),
            parts: exam.parts.iter().map(|p| p.title.clone()).collect(),
            part: t.part,
            legs: part.legs.len(),
            leg: t.leg,
            progress: t.progress,
            left: (part.limit - t.spent).max(0.0),
            limit: part.limit,
            marks: t.marks,
            pass: exam.pass,
            datum: exam.datum,
            task: leg.task.clone(),
            from: t.from,
            off: t.off,
            room: t.room,
            say: exam.says.get(&leg.say).cloned(),
            voice: leg.say.clone(),
            faults: t.faults.clone(),
            verdict: t.verdict,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Board {
    pub time: f64,
    pub limit: f64,
    pub over: bool,
    /// How many people are missed, where that is known.
    pub missing: Option<usize>,
    pub base: Vec2,
    /// Where a boat may hand people over.
    pub landings: Vec<Vec2>,
    pub units: Vec<UnitView>,
    pub reports: Vec<ReportView>,
    pub people: Vec<PersonView>,
    pub crews: Vec<CrewView>,
    pub sectors: Vec<SectorView>,
    pub ruins: Vec<RuinView>,
    pub calls: Vec<CallView>,
    pub clues: Vec<ClueView>,
    /// Seconds until shaking, negative while it lasts.
    pub shake: Option<f64>,
    /// Seconds until a crewed helicopter arrives, negative while it is here.
    pub helicopter: Option<f64>,
    /// Where it reports to be.
    pub visitor: Option<Vec3>,
    pub airspace_closed: bool,
    /// Seconds of silence left.
    pub quiet: f64,
    pub blaze: Option<BlazeView>,
    pub trial: Option<TrialView>,
    pub score: Option<Score>,
}

impl Board {
    /// The same for whoever sits at the station: a vehicle that is no longer heard, with everybody in it, stays as it was on the last
    /// board.
    pub fn held(&self, last: &Self) -> Self {
        let mut out = self.clone();
        for u in out.units.iter_mut().filter(|u| u.control <= 0.0) {
            if let Some(old) = last.units.iter().find(|o| o.id == u.id) {
                let now = std::mem::replace(u, old.clone());
                (u.video, u.control, u.silent, u.dark) = (now.video, now.control, now.silent, now.dark);
                (u.harm, u.sightings, u.hands) = (now.harm, now.sightings, now.hands);
            }
        }
        let unheard = |id: &String| self.units.iter().any(|u| u.id == *id && u.control <= 0.0);
        for p in out.people.iter_mut().filter(|p| p.aboard.as_ref().is_some_and(unheard)) {
            if let Some(old) = last.people.iter().find(|o| o.id == p.id) {
                p.at = old.at;
            }
        }
        out
    }

    pub fn of(s: &Sim) -> Self {
        Self {
            time: s.time,
            limit: s.scenario.limit,
            over: s.over,
            missing: s.scenario.missing,
            base: s.scenario.base,
            landings: s.scenario.landings.clone(),
            units: (0..s.units.len()).map(|k| unit(s, k)).collect(),
            reports: s
                .reports
                .iter()
                .filter(|r| !r.gone)
                .map(|r| ReportView { id: r.id, mark: r.mark, at: r.at, time: r.time, person: r.person.map(|i| s.people[i].spec.id.clone()), gas: r.gas, crew: handling(s, r.id) })
                .collect(),
            people: (0..s.people.len()).filter(|i| s.people[*i].stage >= Stage::Located).map(|i| person(s, i)).collect(),
            crews: s
                .crews
                .iter()
                .map(|c| CrewView {
                    id: c.id.clone(),
                    name: c.name.clone(),
                    at: c.at.truncate(),
                    masked: c.masked,
                    free: c.free(),
                    work: c.work,
                    path: c.path.iter().copied().collect(),
                })
                .collect(),
            sectors: s
                .scenario
                .sectors
                .iter()
                .zip(s.ops.coverage.iter().zip(&s.ops.gaps))
                .map(|(k, (seen, gaps))| SectorView { name: k.name.clone(), outline: k.outline.clone(), inside: k.inside, seen: *seen, gaps: gaps.clone() })
                .collect(),
            ruins: s
                .site
                .buildings
                .iter()
                .zip(&s.ops.listened)
                .filter(|(b, _)| b.ruin.is_some() && s.twin.known(b.spec.at))
                .map(|(b, t)| RuinView { id: b.spec.id.clone(), at: b.spec.at, listened: *t >= LISTEN })
                .collect(),
            calls: s
                .ops
                .calls
                .iter()
                .filter(|c| !s.people.iter().any(|p| p.stage >= Stage::Located && (p.at.truncate() - c.1).length() < 20.0))
                .map(|c| CallView { time: c.0, at: c.1 })
                .collect(),
            clues: s
                .ops
                .clues
                .open()
                .iter()
                .map(|c| ClueView {
                    id: c.id,
                    unit: s.units[c.unit].id.clone(),
                    time: c.time,
                    at: c.at,
                    heard: c.heard,
                    confidence: c.confidence,
                    hidden: bearings(s.twin.hidden(c.at) | c.barred).collect(),
                })
                .collect(),
            shake: s.ops.shake.as_ref().map(|k| k.at - s.time),
            helicopter: s.visitor.as_ref().map(|v| v.start - s.time),
            visitor: s.visitor.as_ref().and_then(|v| v.at(s.time)),
            airspace_closed: s.airspace_closed(),
            quiet: (s.quiet_until - s.time).max(0.0),
            blaze: s.ops.blaze.as_ref().map(|b| {
                let house = &s.site.buildings[b.house()];
                BlazeView { building: house.spec.id.clone(), outline: house.outline(), top: house.top(), burning: s.fires.power() > 5.0, sides: b.sides(), hot: b.hot(s) }
            }),
            trial: s.trial.as_ref().map(TrialView::of),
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
    let (mut route, mut around) = (Vec::new(), Vec::new());
    match &u.craft {
        Craft::Air(c) => {
            mode = Some(c.pilot.mode);
            failed = c.failed.iter().filter(|f| **f).count();
            guard = Some(c.pilot.guard);
            transit = Some(c.pilot.transit);
            near = c.pilot.near.iter().filter(|w| w.0.z > -0.7).map(|w| w.1).reduce(f64::min);
            let beside = c.pilot.near.iter().filter(|(way, reach)| way.z.abs() < 0.3 && *reach < CLOSE);
            around = beside.map(|(way, reach)| [compass(way.y.atan2(way.x)), reach.max(0.0)]).collect();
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
        velocity: n.vel,
        rates: u.rates(),
        hands: u.held(),
        height: n.height.max(0.0),
        flying: u.airborne(),
        mode,
        course,
        duty: u.duty,
        remote: u.remote,
        charge: u.battery().charge,
        bingo: u.bingo(),
        volts: u.battery().volts,
        watts: u.watts(),
        left,
        back,
        video: u.link.video,
        control: u.link.control,
        silent: u.link.silent,
        dark: u.link.dark,
        relayed: u.link.relayed,
        fix: n.fix,
        doubt: u.gnss.doubt,
        sky: u.gnss.sky,
        wind: wind.length(),
        from: compass((-wind).y.atan2((-wind).x)),
        camera: Camera {
            yaw: u.eye.yaw,
            pitch: u.eye.pitch,
            fov: u.eye.fov,
            zoom: u.eye.zoom(),
            thermal: u.eye.thermal,
            // Another vehicle is where that says it is, however well the picture shows it.
            on: u.ward.map_or(u.gaze, |w| Some(s.units[w.unit].heard)),
            pan: u.eye.pan,
            ward: u.ward.map(|w| WardView { unit: s.units[w.unit].id.clone(), across: w.across }),
            settled: u.eye.settled(),
        },
        // The vehicle knows where things are only as well as it knows its own place.
        sightings: u.watch.sightings.iter().map(|v| Sighting { at: v.at + u.gnss.error, ..v.clone() }).collect(),
        noise: u.noise,
        hearing: u.hearing,
        earshot: u.earshot,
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
        around,
        mast: u.mast,
        nozzle: u.nozzle.as_ref().map(|n| NozzleView { open: n.open, on: n.on, auto: n.auto, attack: s.ops.attacks[k] }),
        flippers: if let Craft::Ground(c) = &u.craft { Some(c.lifts(&s.world)) } else { None },
        slip,
        stuck: u.helm.stuck(),
        aboard: s.people.iter().filter(|p| p.aboard == Some(k)).count(),
        route,
    }
}

fn person(s: &Sim, i: usize) -> PersonView {
    let p = &s.people[i];
    let report = s.reports.iter().find(|r| !r.gone && r.mark == Mark::Person && r.person == Some(i));
    let met = p.stage >= Stage::Contacted;
    let talked = p.told > 0;
    PersonView {
        id: p.spec.id.clone(),
        report: report.map(|r| r.id),
        stage: p.stage,
        at: s.placed(i),
        tag: p.tag,
        name: talked.then(|| p.spec.name.clone()),
        age: talked.then_some(p.spec.age),
        responds: met.then(|| p.conscious()),
        weak: met.then_some(p.vitality < 0.5),
        talking: p.hail > 0.0 && p.told < p.spec.story.len(),
        walks: (talked && p.conscious()).then_some(p.spec.walks && p.spec.pinned == 0.0),
        posture: (p.sighted || met).then_some(p.posture),
        heard: p.spec.story[..p.told].to_vec(),
        // They come to it in the course of what they tell.
        needs: p.spec.needs.filter(|n| p.told == p.spec.story.len() && !p.kit.contains(n)),
        kit: p.kit.clone(),
        hail: p.hail,
        aboard: p.aboard.map(|k| s.units[k].id.clone()),
        crew: p.crew.map(|c| s.crews[c].id.clone()).or_else(|| report.and_then(|r| handling(s, r.id))),
        open: p.open,
        boat: help::afloat(s, p.at),
        air: events::by_air(s, p),
        wants: p.wants,
        hidden: bearings(s.twin.hidden(s.placed(i))).collect(),
    }
}

/// The crew on its way to a report.
fn handling(s: &Sim, report: usize) -> Option<String> {
    s.crews.iter().find(|c| c.work == Work::Going { report }).map(|c| c.id.clone())
}

impl Sim {
    /// Where somebody who has been found is on the map: where they were reported, until they are on their way.
    pub fn placed(&self, i: usize) -> Vec3 {
        let p = &self.people[i];
        let report = || self.reports.iter().rev().find(|r| r.mark == Mark::Person && r.person == Some(i));
        if p.stage >= Stage::Extracting { p.at } else { report().map_or(p.at, |r| r.at) }
    }

    pub fn score(&self) -> Score {
        let fates: Vec<Fate> = self
            .people
            .iter()
            .map(|p| Fate { id: p.spec.id.clone(), stage: p.stage, vitality: p.vitality, start: p.spec.vitality, knocks: p.spec.call == Some(crate::scenario::Call::Knock) })
            .collect();
        score(&self.log, &fates, &self.ops.searched, Perils { leaks: !self.scenario.leaks.is_empty(), blaze: self.scenario.blaze.is_some() })
    }

    /// Log entries from an index on.
    pub fn since(&self, index: usize) -> &[Entry] {
        &self.log.entries[index.min(self.log.entries.len())..]
    }
}
