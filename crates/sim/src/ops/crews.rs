//! Rescue crews on foot. They walk only where the vehicles have shown the ground to be passable.

use super::help;
use crate::log::{Fact, Mark};
use crate::order::Refusal;
use crate::people::{Stage, Work};
use crate::scenario::Posture;
use crate::sim::Sim;
use hd_physics::Vec2;

/// Walking pace over broken ground, with a stretcher, and in a hurry, m/s.
const WALK: f64 = 1.3;
const CARRY: f64 = 0.8;
const RUN: f64 = 2.4;
/// How close a crew gets to someone under rubble, m.
const REACH: f64 = 4.5;
/// Seconds to assess and package a casualty.
const PACK: f64 = 25.0;
/// Seconds to find and shut a gas valve.
const VALVE: f64 = 20.0;
/// This far from a collapsed building one is in the open, m.
const OPEN: f64 = 3.0;
/// Kept clear around a place where gas was noticed, m.
pub const GAS: f64 = 14.0;

/// How dangerous a place is known to be, from 0 to 1 (no entry), for a crew that sets out from `from`: whoever stands within a
/// marked hazard has to be able to leave it. A crew sent to deal with one report is prepared for that.
fn danger(s: &Sim, from: Vec2, p: Vec2, masked: bool, target: Option<usize>) -> f64 {
    let hazard = s
        .reports
        .iter()
        .filter(|r| !r.gone && r.mark == Mark::Hazard && Some(r.id) != target)
        // Gas spreads well beyond where it was noticed.
        .map(|r| (r, if r.gas { (GAS, GAS + 4.0) } else { (5.0, 8.0) }))
        .filter(|(r, (shut, _))| (r.at.truncate() - from).length() > *shut)
        .map(|(r, (shut, wary))| {
            let d = (r.at.truncate() - p).length();
            if d < shut { 1.0 } else { ((wary - d) / (wary - shut)).clamp(0.0, 1.0) * 0.5 }
        })
        .fold(0.0, f64::max);
    let heat = s.smoke.as_ref().map_or(0.0, |m| {
        let gas = m.at(p.extend(s.site.now.height(p.x, p.y) + 1.2));
        let flux = s.fires.flux(p.extend(s.site.now.height(p.x, p.y) + 1.0));
        let limit = if masked { 130.0 } else { 55.0 };
        let blind = if masked { 0.0 } else { 8.0 / gas.visibility() };
        ((gas.celsius - 25.0) / limit).max(flux / if masked { 6.0 } else { 1.7 }).max(blind)
    });
    hazard.max(heat)
}

/// A walk over known ground, or the ground to survey first.
pub fn way(s: &Sim, from: Vec2, to: Vec2, reach: f64, masked: bool, target: Option<usize>) -> Result<Vec<Vec2>, Option<Vec2>> {
    s.twin.route(from, to, reach, s.water.as_ref(), |p| danger(s, from, p, masked, target))
}

/// Finds out for one person after another whether a crew could get there by now, or which ground to survey first. That takes a
/// search of the whole map: right away when marks have changed or that ground has been seen, but not for every bit of any other.
pub fn scout(s: &mut Sim, turn: usize) {
    let needy: Vec<usize> = (0..s.people.len())
        .filter(|i| matches!(s.people[*i].stage, Stage::Located | Stage::Contacted | Stage::Supported) && s.people[*i].crew.is_none() && s.people[*i].aboard.is_none())
        .collect();
    let Some(i) = needy.get(turn % needy.len().max(1)).copied() else { return };
    let p = &s.people[i];
    let marks = [s.reports.len(), s.reports.iter().filter(|r| r.gone).count()];
    let (time, map, before) = p.asked;
    let wait = if marks != before || p.wants.is_some_and(|w| s.twin.known(w)) {
        0.0
    } else if map != s.twin.version {
        2.0
    } else {
        12.0
    };
    if s.time < time + wait {
        return;
    }
    let to = s.reports.iter().find(|r| !r.gone && r.person == Some(i)).map_or(p.at, |r| r.at).truncate();
    let found = way(s, s.scenario.base, to, REACH, s.crews.iter().any(|c| c.masked), None);
    let (time, map) = (s.time, s.twin.version);
    let p = &mut s.people[i];
    p.asked = (time, map, marks);
    p.open = found.is_ok();
    p.wants = found.err().flatten();
    p.cut = (!p.open && p.wants.is_none()).then(|| p.cut.unwrap_or(time));
}

pub fn send(s: &mut Sim, k: usize, report: usize) -> Result<(), Refusal> {
    let c = &s.crews[k];
    if !c.free() {
        return Err(Refusal::CrewBusy);
    }
    let (from, to, masked) = (c.at.truncate(), s.reports[report].at.truncate(), c.masked);
    // Shutting off a leak means going up to the marked hazard itself.
    let reach = if s.reports[report].mark == Mark::Hazard { 6.0 } else { REACH };
    let path = way(s, from, to, reach, masked, Some(report)).map_err(|look| Refusal::NoRoute { look })?;
    s.crews[k].send(path, Work::Going { report });
    let crew = s.crews[k].id.clone();
    s.log.add(s.time, Some(from), Fact::Sent { crew, report });
    Ok(())
}

pub fn withdraw(s: &mut Sim, k: usize) {
    if let Work::Freeing { person, .. } = s.crews[k].work {
        s.people[person].crew = None;
    }
    if s.crews[k].work.recallable() {
        s.crews[k].hurry = true;
        back(s, k, Work::Returning);
    }
}

/// Home by the shortest way known to be safe.
fn back(s: &mut Sim, k: usize, work: Work) {
    let c = &s.crews[k];
    let way = way(s, c.at.truncate(), c.post, 3.0, c.masked, None).ok();
    s.crews[k].turn_back(work, way);
}

pub fn step(s: &mut Sim, dt: f64) {
    for k in 0..s.crews.len() {
        let work = s.crews[k].work;
        s.crews[k].walking = false;
        match work {
            Work::Standby | Work::Hurt => {}
            Work::Going { report } => {
                smell(s, k);
                if s.crews[k].work == work && march(s, k, WALK, dt) {
                    arrive(s, k, report);
                }
            }
            Work::Closing { leak, left } => {
                if left > dt {
                    s.crews[k].work = Work::Closing { leak, left: left - dt };
                } else {
                    let at = s.crews[k].at.truncate();
                    let leak = s.leaks.remove(leak);
                    // Whatever was marked because of it is dealt with.
                    for r in s.reports.iter_mut().filter(|r| r.mark == Mark::Hazard && (r.at.truncate() - leak.at).length() < leak.radius * 2.0) {
                        r.gone = true;
                    }
                    let crew = s.crews[k].id.clone();
                    s.log.add(s.time, Some(at), Fact::ValveShut { crew });
                    back(s, k, Work::Returning);
                }
            }
            Work::Freeing { person, .. } => free(s, k, person, dt),
            Work::Carrying { person } => {
                let there = march(s, k, CARRY, dt);
                let c = &s.crews[k];
                let (at, yaw) = (c.at, c.yaw);
                (s.people[person].at, s.people[person].yaw) = (at, yaw);
                if there {
                    s.crews[k].turn_back(Work::Returning, Some(Vec::new()));
                    help::settle(s, person);
                }
            }
            Work::Returning => {
                let pace = if s.crews[k].hurry { RUN } else { WALK };
                if march(s, k, pace, dt) {
                    s.crews[k].work = Work::Standby;
                    s.crews[k].hurry = false;
                }
            }
        }
    }
}

/// On along the path. While the ground shakes, or is about to, nobody leaves the open for what may come down.
fn march(s: &mut Sim, k: usize, pace: f64, dt: f64) -> bool {
    let mut crew = s.crews[k].clone();
    let there = crew.walk(pace, |p| s.footing(p), dt);
    if let Some(shake) = &s.ops.shake {
        let near = |p: Vec2| s.site.ruined(p, OPEN) || shake.threatens(p, 1.0);
        if near(crew.at.truncate()) && !near(s.crews[k].at.truncate()) {
            return false;
        }
    }
    s.crews[k] = crew;
    there
}

/// Smelling gas on the way to something else: out again, and everybody else is told.
fn smell(s: &mut Sim, k: usize) {
    let at = s.crews[k].at.truncate();
    let inside = s.leaks.iter().any(|l| (l.at - at).length() < l.radius * 0.8);
    let known = matches!(s.crews[k].work, Work::Going { report } if s.reports[report].mark == Mark::Hazard);
    if inside && !known {
        let crew = s.crews[k].id.clone();
        // Reported nearby a while ago, it should have been no surprise.
        let warned = s.reports.iter().any(|r| !r.gone && r.gas && (r.at.truncate() - at).length() < 2.0 * GAS && s.time - r.time > 10.0);
        s.log.add(s.time, Some(at), if warned { Fact::GasIgnored { crew } } else { Fact::GasMet { crew } });
        let report = s.report(Mark::Hazard, s.crews[k].at, None);
        s.reports[report].gas = true;
        s.crews[k].hurry = true;
        back(s, k, Work::Returning);
    }
}

fn arrive(s: &mut Sim, k: usize, report: usize) {
    let at = s.reports[report].at.truncate();
    let crew = s.crews[k].id.clone();
    let here = s.crews[k].at.truncate();
    if s.reports[report].mark == Mark::Hazard {
        if let Some(leak) = s.leaks.iter().position(|l| (l.at - at).length() < l.radius * 1.6) {
            s.crews[k].work = Work::Closing { leak, left: VALVE };
        } else {
            s.log.add(s.time, Some(at), Fact::NothingThere { crew, report });
            s.reports[report].gone = true;
            back(s, k, Work::Returning);
        }
        return;
    }
    let near = (0..s.people.len())
        .filter(|i| s.people[*i].stage < Stage::Extracting && s.people[*i].aboard.is_none() && s.people[*i].crew.is_none())
        .map(|i| (i, (s.people[i].at.truncate() - at).length().min((s.people[i].at.truncate() - here).length())))
        .filter(|(_, d)| *d < 6.0)
        .min_by(|a, b| (s.reports[report].person != Some(a.0)).cmp(&(s.reports[report].person != Some(b.0))).then(a.1.total_cmp(&b.1)));
    let Some((i, _)) = near else {
        s.log.add(s.time, Some(at), Fact::NothingThere { crew, report });
        back(s, k, Work::Returning);
        return;
    };
    // Not knowing who lies there, how, and under what costs time.
    let blind = if s.people[i].stage < Stage::Contacted { 1.4 } else { 1.0 };
    let whole = s.people[i].spec.pinned * 60.0 * blind + PACK;
    let left = *s.people[i].labour.get_or_insert(whole);
    s.crews[k].work = Work::Freeing { person: i, left };
    s.people[i].crew = Some(k);
    s.people[i].advance(Stage::Contacted, s.time);
}

fn free(s: &mut Sim, k: usize, i: usize, dt: f64) {
    if s.time < s.quiet_until {
        return;
    }
    let left = s.people[i].labour.unwrap_or(0.0) - dt;
    s.people[i].labour = Some(left.max(0.0));
    s.crews[k].work = Work::Freeing { person: i, left: left.max(0.0) };
    let d = s.people[i].at - s.crews[k].at;
    s.crews[k].yaw = d.y.atan2(d.x);
    if left > 0.0 {
        return;
    }
    let person = s.people[i].spec.id.clone();
    let at = s.people[i].at.truncate();
    s.log.add(s.time, Some(at), Fact::Freed { person: person.clone() });
    s.people[i].spec.pinned = 0.0;
    s.people[i].posture = Posture::Lying;
    if s.people[i].advance(Stage::Extracting, s.time) {
        s.log.add(s.time, Some(at), Fact::Progress { person, stage: Stage::Extracting });
    }
    back(s, k, Work::Carrying { person: i });
    let place = help::seat(s).0;
    s.crews[k].path.push_back(place);
}
