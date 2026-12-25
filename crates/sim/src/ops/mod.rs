//! The operation itself, ten times a second: what the vehicles sense, and what comes of it for people.

pub mod blaze;
pub mod clues;
pub mod crews;
pub(crate) mod events;
pub(crate) mod help;
mod watch;

pub use crews::GAS;
pub use help::{CLIMB, seat_of};
pub use watch::LISTEN;

use crate::exam::{Trial, Verdict};
use crate::log::{Fact, Mark};
use crate::people::Stage;
use crate::sim::Sim;
use crate::unit::{Craft, Unit};
use hd_physics::{Vec2, Vec3};
use std::collections::HashMap;
use std::f64::consts::FRAC_PI_4;

/// What has to be remembered between ticks.
#[derive(Default)]
pub struct State {
    pub(crate) before: Vec<watch::Before>,
    /// How much of each sector counts as searched, and the most that ever did.
    pub coverage: Vec<f64>,
    pub searched: Vec<f64>,
    /// Where to look next in each sector.
    pub gaps: Vec<Vec<Vec2>>,
    /// Places people have called about.
    pub calls: Vec<(f64, Vec2)>,
    /// What may be a person and has not been looked into.
    pub clues: clues::Clues,
    /// Seconds without a break in which a robot would have heard somebody knock in each ruin.
    pub listened: Vec<f64>,
    /// What is known about a building on fire, and for each vehicle with a hose how to fight it.
    pub blaze: Option<blaze::SizeUp>,
    pub attacks: Vec<Option<blaze::Attack>>,
    /// Twin cells of each sector.
    sectors: Vec<Vec<usize>>,
    /// When something was last pointed out, so that it is not repeated every tick.
    told: HashMap<(&'static str, usize, usize), f64>,
    /// Shaking to come: start and strength.
    pub(crate) shake: Option<events::Shake>,
    pub(crate) sortie: Option<events::Sortie>,
    pub(crate) smouldering: bool,
    /// Seconds for which everything has been searched and somebody still been missing.
    vain: f64,
    ticks: u64,
}

impl State {
    pub fn new(units: usize, buildings: usize, sectors: Vec<Vec<usize>>, blaze: Option<blaze::SizeUp>) -> Self {
        let n = sectors.len();
        Self {
            before: vec![watch::Before::default(); units],
            coverage: vec![0.0; n],
            searched: vec![0.0; n],
            gaps: vec![Vec::new(); n],
            listened: vec![0.0; buildings],
            attacks: vec![None; units],
            blaze,
            sectors,
            ..Default::default()
        }
    }

    /// True once per `gap` seconds for the same matter; with an infinite one, only once.
    fn fresh(&mut self, what: &'static str, a: usize, b: usize, time: f64, gap: f64) -> bool {
        let due = self.told.get(&(what, a, b)).is_none_or(|last| time - last > gap);
        if due {
            self.told.insert((what, a, b), time);
        }
        due
    }
}

pub fn tick(s: &mut Sim, dt: f64) {
    s.ops.ticks += 1;
    let n = s.ops.ticks;
    events::step(s);
    watch::radio(s, dt);
    if n.is_multiple_of(2) {
        watch::sight(s, dt * 2.0);
        blaze::look(s, dt * 2.0);
    }
    watch::sound(s);
    settle(s);
    watch::gas(s);
    watch::changes(s);
    help::talk(s, dt);
    help::supply(s);
    help::walk(s, dt);
    help::board(s, dt);
    help::harm(s);
    crews::step(s, dt);
    if n.is_multiple_of(5) {
        crews::scout(s, n as usize / 5);
    }
    let calm = s.trial.is_some();
    for p in &mut s.people {
        if !calm {
            p.endure(s.water.as_ref(), s.smoke.as_ref(), dt);
        }
    }
    help::fade(s);
    if n.is_multiple_of(10) {
        survey(s);
        blaze::attack(s, dt * 10.0);
    }
    finish(s);
    s.blows.clear();
}

/// Clues that lead to people whose place is known by now are done with.
fn settle(s: &mut Sim) {
    let wrong = s.reports.iter().filter(|r| !r.gone && r.mark == Mark::Person && r.person.is_none()).map(|r| r.at);
    let (mut found, mut about): (Vec<Vec3>, Vec<Vec3>) = (wrong.clone().collect(), wrong.collect());
    for (i, p) in s.people.iter().enumerate().filter(|(_, p)| (Stage::Located..Stage::Safe).contains(&p.stage) && p.aboard.is_none()) {
        found.extend((p.stage < Stage::Extracting).then(|| s.placed(i)));
        about.extend(p.crew.is_none().then(|| s.placed(i)));
    }
    s.ops.clues.settle(found, about);
}

/// Share of a sector that has to be looked at before it counts as searched.
const DONE: f64 = 0.9;
/// Seconds after which a building that was searched in vain is searched once more.
const AGAIN: f64 = 45.0;
/// Metres around a robot's camera over which the smoke is judged.
const AHEAD: f64 = 4.0;

/// How much of each sector has been looked at, once a second.
fn survey(s: &mut Sim) {
    for u in s.units.iter().filter(|u| matches!(u.craft, Craft::Ground(_)) && u.harm.is_none() && u.nav.vel.length() < 0.2) {
        s.twin.stand(u.nav.pos.truncate(), 1.0);
    }
    for k in 0..s.scenario.sectors.len() {
        let now = s.twin.coverage(&s.ops.sectors[k]);
        s.ops.coverage[k] = now;
        s.ops.searched[k] = now.max(s.ops.searched[k]);
        s.ops.gaps[k] = if s.scenario.sectors[k].inside { peek(s, k).into_iter().collect() } else { s.twin.gaps(&s.ops.sectors[k]) };
        if now >= DONE && s.ops.fresh("sector", k, 0, s.time, f64::INFINITY) {
            s.note(None, Fact::Searched { sector: k });
        }
    }
    // Under a roof every place counts that a robot gets a look into, and none that it does not.
    let robot = searcher(s).is_some();
    let done = |k: usize| if s.scenario.sectors[k].inside && robot { s.ops.gaps[k].is_empty() } else { s.ops.coverage[k] >= DONE };
    let vain = s.people.iter().any(|p| p.stage == Stage::Unknown) && (0..s.scenario.sectors.len()).all(done);
    s.ops.vain = if vain { s.ops.vain + 1.0 } else { 0.0 };
    if s.ops.vain > AGAIN {
        s.ops.vain = 0.0;
        for k in (0..s.scenario.sectors.len()).filter(|k| s.scenario.sectors[*k].inside).collect::<Vec<_>>() {
            s.twin.doubt(&s.ops.sectors[k]);
            s.note(None, Fact::SearchAgain { sector: k });
        }
    }
    let burning = s.fires.power() > 5.0;
    if s.ops.smouldering && !burning {
        s.note(None, Fact::FireOut);
    }
    s.ops.smouldering = burning;
}

/// The robot that searches indoors.
fn searcher(s: &Sim) -> Option<&Unit> {
    s.units.iter().find(|u| matches!(u.craft, Craft::Ground(_)) && u.harm.is_none())
}

/// Where it should go next to see more of the inside of a building.
fn peek(s: &Sim, k: usize) -> Option<Vec2> {
    let robot = searcher(s)?;
    let sight = s.smoke.as_ref().map_or(f64::INFINITY, |m| {
        let eye = robot.eye.pose(&robot.frame(&s.world)).p;
        let left = (0..8).map(|i| m.clear(eye, eye + Vec2::from_angle(i as f64 * FRAC_PI_4).extend(0.0) * AHEAD, robot.eye.thermal)).sum::<f64>() / 8.0;
        AHEAD / -left.clamp(1e-3, 0.999).ln()
    });
    s.twin.vantage(&s.ops.sectors[k], robot.nav.pos.truncate(), sight, s.water.as_ref(), |p| s.blocked(p))
}

fn finish(s: &mut Sim) {
    if s.scenario.limit > 0.0 && s.time > s.scenario.limit {
        s.close(false);
    }
    let safe = !s.people.is_empty() && s.people.iter().all(|p| p.stage == Stage::Safe);
    if safe && s.crews.iter().all(|c| c.free() || c.work == crate::people::Work::Hurt) {
        s.close(true);
    }
}

/// Watches a skill test, every step.
pub fn examine(s: &mut Sim, trial: &mut Trial) {
    let Some(k) = s.unit(&trial.exam.unit) else { return };
    if trial.verdict.is_some() {
        return;
    }
    let u = &s.units[k];
    let frame = u.frame(&s.world);
    let (before, part) = (trial.faults.len(), trial.part);
    // Heights are judged at the skids, as an examiner standing beside the course would.
    trial.watch(u, frame.p - hd_physics::Vec3::Z * u.stance(), &u.eye.pose(&frame), crate::DT);
    for fault in trial.faults[before..].iter().copied() {
        s.note(Some(k), Fact::Docked { fault, points: fault.points() });
    }
    if trial.part > part {
        s.note(Some(k), Fact::PartDone { title: trial.exam.parts[part].title.clone(), marks: trial.marks });
    }
    if let Some(verdict) = trial.verdict {
        s.note(Some(k), Fact::Judged { verdict, marks: trial.marks });
        s.close(verdict == Verdict::Passed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn news_comes_once_or_once_in_a_while() {
        let mut ops = State::new(0, 0, Vec::new(), None);
        assert_eq!([0.0, 5.0, 50.0].map(|t| ops.fresh("searched", 0, 0, t, f64::INFINITY)), [true, false, false]);
        assert_eq!([0.0, 5.0, 50.0].map(|t| ops.fresh("gas", 0, 0, t, 20.0)), [true, false, true]);
        assert!(ops.fresh("searched", 1, 0, 50.0, f64::INFINITY), "news of another place");
    }
}
