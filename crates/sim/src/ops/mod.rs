//! The operation itself, ten times a second: what the vehicles sense, and what comes of it for people.

pub mod blaze;
pub mod crews;
mod events;
mod help;
mod watch;

pub use crews::GAS;
pub use help::{CLIMB, seat_of};
pub use watch::LISTEN;

use crate::exam::{Trial, Verdict};
use crate::log::Fact;
use crate::people::Stage;
use crate::sim::Sim;
use crate::unit::Craft;
use std::collections::HashMap;

/// What has to be remembered between ticks.
#[derive(Default)]
pub struct State {
    pub(crate) before: Vec<watch::Before>,
    /// How much of each sector counts as searched, and the most that ever did.
    pub coverage: Vec<f64>,
    pub searched: Vec<f64>,
    /// The best place to look next in each sector.
    pub gaps: Vec<Option<hd_physics::Vec2>>,
    /// Places people have called about.
    pub calls: Vec<(f64, hd_physics::Vec2)>,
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
            gaps: vec![None; n],
            listened: vec![0.0; buildings],
            attacks: vec![None; units],
            blaze,
            sectors,
            ..Default::default()
        }
    }

    /// True once per `gap` seconds for the same matter.
    fn fresh(&mut self, what: &'static str, a: usize, b: usize, time: f64, gap: f64) -> bool {
        let last = self.told.entry((what, a, b)).or_insert(f64::NEG_INFINITY);
        let due = time - *last > gap;
        if due {
            *last = time;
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
        blaze::attack(s);
    }
    finish(s);
}

/// Share of a sector that has to be looked at before it counts as searched.
const DONE: f64 = 0.9;
/// Seconds after which a building that was searched in vain is searched once more.
const AGAIN: f64 = 45.0;

/// How much of each sector has been looked at, once a second.
fn survey(s: &mut Sim) {
    for k in 0..s.scenario.sectors.len() {
        let now = s.twin.coverage(&s.ops.sectors[k]);
        s.ops.coverage[k] = now;
        s.ops.searched[k] = now.max(s.ops.searched[k]);
        s.ops.gaps[k] = if s.scenario.sectors[k].inside { peek(s, k) } else { s.twin.gap(&s.ops.sectors[k]) };
        if now >= DONE && s.ops.fresh("sector", k, 0, s.time, f64::INFINITY) {
            s.note(None, Fact::Searched { sector: k });
        }
    }
    let vain = s.people.iter().any(|p| p.stage == Stage::Unknown) && s.ops.coverage.iter().all(|c| *c >= DONE);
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

/// Where a robot should go next to see more of the inside of a building.
fn peek(s: &Sim, k: usize) -> Option<hd_physics::Vec2> {
    let robot = s.units.iter().find(|u| matches!(u.craft, Craft::Ground(_)) && u.harm.is_none())?;
    s.twin.vantage(&s.ops.sectors[k], robot.nav.pos.truncate(), s.water.as_ref(), |p| s.blocked(p))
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
    let u = &s.units[k];
    let frame = u.frame(&s.world);
    let faults = trial.faults.len();
    let open = trial.verdict.is_none();
    // Heights are judged at the skids, as an examiner standing beside the course would.
    let truth = frame.p - hd_physics::Vec3::Z * u.stance();
    trial.watch(u, truth, &u.eye.pose(&frame), s.time, crate::DT);
    for (_, fault) in trial.faults[faults..].iter().copied() {
        s.note(Some(k), Fact::Docked { fault, points: fault.points() });
    }
    let late = s.scenario.limit > 0.0 && s.time > s.scenario.limit;
    if late && trial.verdict.is_none() {
        trial.verdict = Some(Verdict::Failed);
        s.note(Some(k), Fact::Docked { fault: crate::exam::Fault::Overtime, points: 100.0 });
    }
    if open && let Some(verdict) = trial.verdict {
        s.note(Some(k), Fact::Judged { verdict, marks: trial.marks });
        s.close(verdict == Verdict::Passed);
    }
}
