//! What a good commander does all the time: report who is seen, sort by urgency, send crews, pull them out.

use hd_physics::Vec2;
use hd_sim::log::Mark;
use hd_sim::order::Order;
use hd_sim::people::{Stage, Tag, Work};
use hd_sim::physics as hd_physics;
use hd_sim::vehicle::Mode;
use hd_sim::view::Board;
use hd_sim::Refusal;
use std::collections::HashMap;

#[derive(Default)]
pub struct Duty {
    /// Who needs a crew, most urgent first.
    carry: Vec<&'static str>,
    /// Which category fits whom, as judged from talking or looking.
    sort: Vec<(&'static str, Tag)>,
    /// Hazards worth a crew's visit once reported.
    shut: bool,
    asked: HashMap<String, f64>,
    alarm: bool,
    /// Ground somebody needs surveyed.
    pub look: Option<Vec2>,
}

impl Duty {
    pub fn new(carry: &[&'static str], sort: &[(&'static str, Tag)], shut: bool) -> Self {
        Self { carry: carry.to_vec(), sort: sort.to_vec(), shut, ..Default::default() }
    }

    pub fn act(&mut self, b: &Board, out: &mut Vec<Order>) {
        self.report(b, out);
        self.triage(b, out);
        // Shaking announced: everyone out, whatever they are doing.
        let danger = b.shake.is_some_and(|t| t < 20.0);
        if danger && !self.alarm {
            out.push(Order::Withdraw { crew: None });
        }
        self.alarm = danger;
        // Clear the air before a crewed aircraft arrives.
        if b.helicopter.is_some_and(|t| t < 45.0) {
            for u in b.units.iter().filter(|u| u.flying && !matches!(u.mode, Some(Mode::Home | Mode::Land))) {
                out.push(Order::Mode { unit: u.id.clone(), mode: Mode::Home });
            }
        }
        if !danger {
            self.send(b, out);
        }
    }

    fn due(&mut self, what: &str, time: f64, gap: f64) -> bool {
        let last = self.asked.entry(what.into()).or_insert(f64::NEG_INFINITY);
        let due = time - *last > gap;
        if due {
            *last = time;
        }
        due
    }

    fn report(&mut self, b: &Board, out: &mut Vec<Order>) {
        for u in &b.units {
            for s in u.sightings.iter().filter(|s| s.confidence > 0.6) {
                let known = b.people.iter().any(|p| (p.at - s.at).length() < 5.0);
                let key = format!("see {:.0} {:.0}", s.at.x / 6.0, s.at.y / 6.0);
                if !known && self.due(&key, b.time, 8.0) {
                    let at = Vec2::new(s.frame[0] + s.frame[2], s.frame[1] + s.frame[3]) * 0.5;
                    out.push(Order::Mark { unit: u.id.clone(), mark: Mark::Person, at });
                }
            }
            if u.gas > 10.0 && !b.reports.iter().any(|r| r.mark == Mark::Hazard && (r.at - u.at).length() < 14.0) && self.due("gas", b.time, 10.0) {
                out.push(Order::Pin { mark: Mark::Hazard, at: u.at });
            }
        }
    }

    fn triage(&mut self, b: &Board, out: &mut Vec<Order>) {
        for (id, tag) in self.sort.clone() {
            let Some(p) = b.people.iter().find(|p| p.id == id && p.stage >= Stage::Contacted && p.tag.is_none()) else { continue };
            if let Some(report) = p.report
                && self.due(&format!("sort {id}"), b.time, 5.0)
            {
                out.push(Order::Triage { report, tag });
            }
        }
    }

    fn send(&mut self, b: &Board, out: &mut Vec<Order>) {
        let mut free: Vec<&str> = b.crews.iter().filter(|c| c.free).map(|c| c.id.as_str()).collect();
        let going = |report: usize| b.crews.iter().any(|c| matches!(c.work, Work::Going { report: r } if r == report));
        let mut wanted: Vec<usize> = Vec::new();
        if self.shut {
            wanted.extend(b.reports.iter().filter(|r| r.mark == Mark::Hazard).map(|r| r.id));
        }
        for id in &self.carry {
            let needy = b.people.iter().find(|p| p.id == **id && (Stage::Contacted..Stage::Extracting).contains(&p.stage));
            let busy = b.crews.iter().any(|c| matches!(c.work, Work::Freeing { .. })) && needy.is_some_and(|p| b.crews.iter().any(|c| matches!(c.work, Work::Freeing { .. }) && (c.at - p.at.truncate()).length() < 9.0));
            wanted.extend(needy.filter(|_| !busy).and_then(|p| p.report));
        }
        for report in wanted {
            if going(report) {
                continue;
            }
            let Some(crew) = free.first().copied() else { return };
            if self.due(&format!("send {report}"), b.time, 6.0) {
                out.push(Order::Send { crew: crew.into(), report });
                free.remove(0);
            }
        }
    }

    pub fn told(&mut self, order: &Order, answer: &Result<(), Refusal>, _time: f64) {
        if let (Order::Send { .. }, Err(Refusal::NoRoute { look })) = (order, answer) {
            self.look = *look;
        }
    }
}
