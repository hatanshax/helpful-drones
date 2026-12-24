//! The command post's standing duties: sort by urgency, send crews, pull them out in time.

use crate::Operator;
use crate::place::speaks;
use hd_sim::ops::GAS;
use hd_sim::order::Order;
use hd_sim::people::{Stage, Tag, Work};
use hd_sim::physics::Vec2;
use hd_sim::view::{Board, CrewView, PersonView};
use std::collections::HashMap;

/// Seconds before strong shaking by which everybody has to be out.
pub const ALARM: f64 = 20.0;

/// START in short: who does not answer or is failing comes first, who can walk goes last.
pub fn sort(p: &PersonView) -> Option<Tag> {
    match (p.responds?, p.weak?, p.walks) {
        (false, ..) | (_, true, _) => Some(Tag::Immediate),
        (_, _, Some(true)) => Some(Tag::Minor),
        (_, _, Some(false)) => Some(Tag::Delayed),
        _ => None,
    }
}

/// Who waits for a crew that could go now, most urgent first: whoever has been met, and whoever no vehicle that is left could
/// speak to.
pub fn waiting(b: &Board) -> Vec<&PersonView> {
    let met = |p: &PersonView| p.stage >= Stage::Contacted || p.stage == Stage::Located && !b.units.iter().any(|u| speaks(b, u, p));
    let mut all: Vec<_> = b.people.iter().filter(|p| p.stage < Stage::Extracting && met(p) && p.open && p.crew.is_none() && p.walks != Some(true) && p.report.is_some()).collect();
    all.sort_by_key(|p| (p.weak != Some(true) && p.responds != Some(false), p.report));
    all
}

/// Leaks reported and left to nobody.
pub fn leaking(b: &Board) -> impl Iterator<Item = usize> + '_ {
    let busy = b.crews.iter().any(|c| matches!(c.work, Work::Closing { .. }));
    b.reports.iter().filter(move |r| r.gas && r.crew.is_none() && !busy).map(|r| r.id)
}

/// Crews on their way through ground where gas has been found since they left.
pub fn exposed(b: &Board) -> impl Iterator<Item = &CrewView> {
    b.crews.iter().filter(|c| {
        let Work::Going { report } = c.work else { return false };
        let near = |p: &Vec2| b.reports.iter().any(|r| r.gas && r.id != report && (r.at.truncate() - *p).length() < GAS);
        c.path.iter().any(near)
    })
}

pub struct Post {
    /// Seconds it leaves the sorting to whoever is at the controls.
    patience: f64,
    met: HashMap<String, f64>,
    asked: HashMap<usize, f64>,
    alarm: bool,
}

impl Post {
    pub fn new(patience: f64) -> Self {
        Self { patience, met: HashMap::new(), asked: HashMap::new(), alarm: false }
    }

    /// What is due now.
    pub fn duties(&mut self, b: &Board, out: &mut Vec<Order>) {
        for p in b.people.iter().filter(|p| p.stage >= Stage::Contacted && p.stage < Stage::Safe && p.tag.is_none()) {
            let since = *self.met.entry(p.id.clone()).or_insert(b.time);
            if let (Some(tag), Some(report)) = (sort(p), p.report)
                && b.time - since >= self.patience
            {
                out.push(Order::Triage { report, tag });
            }
        }
        let danger = b.shake.is_some_and(|t| t < ALARM);
        if danger && !self.alarm {
            out.push(Order::Withdraw { crew: None });
        }
        self.alarm = danger;
        if !danger {
            out.extend(exposed(b).map(|c| Order::Withdraw { crew: Some(c.id.clone()) }));
            self.send(b, out);
        }
    }

    fn send(&mut self, b: &Board, out: &mut Vec<Order>) {
        let mut free: Vec<&CrewView> = b.crews.iter().filter(|c| c.free).collect();
        for report in leaking(b).chain(waiting(b).into_iter().filter_map(|p| p.report)) {
            // A refused order is not repeated every second.
            if self.asked.get(&report).is_some_and(|t| b.time - t < 8.0) {
                continue;
            }
            let Some(place) = b.reports.iter().find(|r| r.id == report).map(|r| r.at.truncate()) else { continue };
            let Some(i) = (0..free.len()).min_by(|a, c| (free[*a].at - place).length().total_cmp(&(free[*c].at - place).length())) else { return };
            let crew = free.swap_remove(i);
            self.asked.insert(report, b.time);
            out.push(Order::Send { crew: crew.id.clone(), report });
        }
    }
}

impl Operator for Post {
    fn act(&mut self, board: &Board) -> Vec<Order> {
        let mut out = Vec::new();
        self.duties(board, &mut out);
        out
    }
}
