//! The command post's standing duties: sort by urgency, send crews, pull them out in time.


use hd_sim::log::Mark;
use hd_sim::order::Order;
use hd_sim::people::{Stage, Tag, Work};
use hd_sim::physics::Vec2;
use hd_sim::view::{Board, PersonView};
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

/// Who waits for a crew that could go now, most urgent first.
pub fn waiting(b: &Board) -> Vec<&PersonView> {
    let mut all: Vec<_> = b.people.iter().filter(|p| (Stage::Contacted..Stage::Extracting).contains(&p.stage) && p.open && p.crew.is_none() && p.walks != Some(true) && p.report.is_some()).collect();
    all.sort_by_key(|p| (p.weak != Some(true) && p.responds != Some(false), p.report));
    all
}

/// Leaks reported and left to nobody.
pub fn leaking<'a>(b: &'a Board, smelt: &'a [Vec2]) -> impl Iterator<Item = usize> + 'a {
    b.reports.iter().filter(|r| r.mark == Mark::Hazard && r.crew.is_none() && smelt.iter().any(|g| (*g - r.at.truncate()).length() < 16.0)).filter(|_| !b.crews.iter().any(|c| matches!(c.work, Work::Closing { .. }))).map(|r| r.id)
}

pub struct Post {
    /// Seconds it leaves the sorting to whoever is at the controls.
    patience: f64,
    met: HashMap<String, f64>,
    asked: HashMap<usize, f64>,
    /// Where a robot has smelled gas.
    smelt: Vec<Vec2>,
    alarm: bool,
}

impl Post {
    pub fn new(patience: f64) -> Self {
        Self { patience, met: HashMap::new(), asked: HashMap::new(), smelt: Vec::new(), alarm: false }
    }

    pub fn act(&mut self, b: &Board, out: &mut Vec<Order>) {
        for u in b.units.iter().filter(|u| u.gas > 10.0) {
            if self.smelt.iter().all(|g| (*g - u.at.truncate()).length() > 6.0) {
                self.smelt.push(u.at.truncate());
            }
        }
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
            self.send(b, out);
        }
    }

    fn send(&mut self, b: &Board, out: &mut Vec<Order>) {
        let mut free = b.crews.iter().filter(|c| c.free);
        let smelt = self.smelt.clone();
        for report in leaking(b, &smelt).chain(waiting(b).into_iter().filter_map(|p| p.report)) {
            // A refused order is not repeated every second.
            if self.asked.get(&report).is_some_and(|t| b.time - t < 8.0) {
                continue;
            }
            let Some(crew) = free.next() else { return };
            self.asked.insert(report, b.time);
            out.push(Order::Send { crew: crew.id.clone(), report });
        }
    }

}
