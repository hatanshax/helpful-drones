//! What shows in the picture and has to be reported, or looked at more closely.

use super::air::TALK;
use super::travel::{away, stop};
use super::{Advice, Skip, Step};
use crate::place::{bound_for, roofed};
use hd_sim::log::Mark;
use hd_sim::order::Order;
use hd_sim::people::Stage;
use hd_sim::physics::Vec3;
use hd_sim::twin::{PERCH, beside};
use hd_sim::unit::Model;
use hd_sim::view::{Board, ClueView, UnitView};

/// How sure a detector has to be of a person before their place is reported without a closer look.
const SURE: f64 = 0.6;
/// Narrow enough to judge someone's condition from the talking height, rad.
pub(super) const CLOSE_UP: f64 = 0.30;
/// The same for a swimmer, of whom no more than head and shoulders show, rad.
pub(super) const SWIMMER: f64 = 0.13;
pub(super) const WIDE: f64 = 0.96;

/// Somebody or something in the picture that is not on the map yet.
pub(super) fn report(b: &Board, u: &UnitView) -> Option<Advice> {
    if u.gas > 10.0 && !b.reports.iter().any(|r| r.mark == Mark::Hazard && (r.at - u.at).length() < 20.0) {
        return Some(Advice::new(Step::ReportGas, vec![Order::Pin { mark: Mark::Hazard, at: u.at }]).at(u.at));
    }
    // Struck off the map by mistake: no crew can be sent to them any more.
    if let Some(p) = b.people.iter().find(|p| p.report.is_none() && p.crew.is_none() && p.stage < Stage::Extracting) {
        return Some(Advice::new(Step::Report, vec![Order::Pin { mark: Mark::Person, at: p.at }]).about(p));
    }
    // Reported just as the valve was being shut: the detector on the spot says so.
    if u.model == Model::Crawler
        && u.gas < 1.0
        && let Some(r) = b.reports.iter().find(|r| r.mark == Mark::Hazard && !r.gas && (r.at - u.at).length() < 5.0)
    {
        return Some(Advice::new(Step::AllClear, vec![Order::Unmark { report: r.id }]).at(r.at));
    }
    if let Some(s) = u.sightings.iter().filter(|s| s.confidence > SURE && !s.known).max_by(|a, b| a.confidence.total_cmp(&b.confidence)) {
        // Where on the map and not where in the picture: that has moved on by the time somebody presses a key.
        return Some(Advice::new(Step::Report, vec![Order::Pin { mark: Mark::Person, at: s.at }]).at(s.at));
    }
    // Out of the picture by now, but the recording has them.
    let c = b.clues.iter().find(|c| !c.heard && c.confidence > SURE && own(b, u, c))?;
    Some(Advice::new(Step::Report, vec![Order::Pin { mark: Mark::Person, at: c.at }]).at(c.at))
}

/// Whether it is for this vehicle to deal with a clue: it came across it, or whichever did is out of action.
pub(super) fn own(b: &Board, u: &UnitView, c: &ClueView) -> bool {
    c.unit == u.id || b.units.iter().any(|o| o.id == c.unit && o.harm.is_some())
}

/// A faint shape: worth a closer look before anybody is sent there.
pub(super) fn inspect(b: &Board, u: &UnitView, skip: Skip) -> Option<Advice> {
    let place = |at: Vec3| b.clues.iter().find(|c| !c.heard && (c.at - at).length() < 4.0).map(name);
    let (s, place) = u
        .sightings
        .iter()
        .filter(|s| s.confidence <= SURE && s.at.z > -50.0 && !s.known)
        .map(|s| (s, place(s.at)))
        .filter(|(_, place)| !place.as_ref().is_some_and(|n| skip(n)))
        .max_by(|a, b| a.0.confidence.total_cmp(&b.0.confidence))?;
    Some(Advice { place, ..Advice::new(Step::Inspect, approach(b, u, s.at)).at(s.at) })
}

/// What a clue goes by among the places.
fn name(c: &ClueView) -> String {
    format!("clue {}", c.id)
}

/// The camera close on something, and a robot near enough to it: under a roof also on that side of a rack from which it shows.
fn approach(b: &Board, u: &UnitView, at: Vec3) -> Vec<Order> {
    let on = u.camera.on.is_some_and(|p| (p - at).length() < 2.0) && u.camera.fov < CLOSE_UP * 1.4;
    let mut orders = if on { Vec::new() } else { watch(u, at, CLOSE_UP) };
    let far = !bound_for(u, at.truncate(), 5.5) && (u.at - at).length() > 5.5;
    if u.model == Model::Crawler && (far || !on && roofed(b, at.truncate())) {
        orders.push(Order::Reach { unit: u.id.clone(), x: at.x, y: at.y, z: None, speed: Some(1.0), near: Some(4.0) });
    }
    orders
}

/// Back to a faint shape that showed in passing: the nearest that no other vehicle is on its way to.
pub(super) fn recheck(b: &Board, u: &UnitView, skip: Skip, here: impl Fn(&ClueView) -> bool) -> Option<Advice> {
    let looks = |o: &UnitView, at: Vec3| o.camera.ward.is_none() && o.camera.on.is_some_and(|p| (p - at).length() < 2.0);
    let taken = |c: &ClueView| b.units.iter().any(|o| o.id != u.id && o.harm.is_none() && looks(o, c.at));
    let far = |c: &ClueView| (c.at.truncate() - u.at.truncate()).length();
    let c = b.clues.iter().filter(|c| !c.heard && c.confidence <= SURE && here(c) && !taken(c) && !skip(&name(c))).min_by(|a, c| far(a).total_cmp(&far(c)))?;
    let mut orders = approach(b, u, c.at);
    if u.flying {
        let here = away(u, c.at);
        let side = beside(here, &c.hidden);
        if !bound_for(u, c.at.truncate(), 11.0) && !(u.route.is_empty() && far(c) < 13.0 && side == here) {
            orders.extend(thermal(u, false));
            orders.push(Order::Go { unit: u.id.clone(), route: vec![stop(u, c.at.truncate() + side * PERCH[0], c.at.z + TALK, 9.0)], over: true });
        }
    }
    Some(Advice { place: Some(name(c)), ..Advice::new(Step::Inspect, orders).at(c.at) })
}

/// Whether the lens shows much less than a look round at such a width: somebody has zoomed in on something.
pub(super) fn narrow(u: &UnitView, fov: f64) -> bool {
    u.camera.settled && u.camera.fov < fov * 0.8
}

/// The camera on a place, wide open or close up.
pub(super) fn watch(u: &UnitView, at: Vec3, fov: f64) -> Vec<Order> {
    vec![Order::Look { unit: u.id.clone(), yaw: u.camera.yaw, pitch: u.camera.pitch, fov: Some(fov), pan: 0.0 }, Order::Track { unit: u.id.clone(), at: Some(at) }]
}

/// The other kind of picture, if it does not show already.
pub(super) fn thermal(u: &UnitView, on: bool) -> Option<Order> {
    (u.camera.thermal != on).then(|| Order::Thermal { unit: u.id.clone(), on })
}
