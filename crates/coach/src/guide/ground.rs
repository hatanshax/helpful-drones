//! On tracks: to whoever has been found, against the fire, under roofs, and beside every ruin to listen.

use super::picture::{CLOSE_UP, inspect, narrow, own, recheck, report, thermal, watch};
use super::travel::barred;
use super::{Advice, Skip, Step, ready};
use crate::place::{bound_for, buried, complete, eyes, in_water, low, marked, rubble, wall};
use hd_sim::log::Mark;
use hd_sim::order::Order;
use hd_sim::people::Stage;
use hd_sim::physics::{Vec2, Vec3};
use hd_sim::twin::inside;
use hd_sim::unit::{LOOKOUT, Model};
use hd_sim::vehicle::{Course, Mode};
use hd_sim::view::{Board, PersonView, RuinView, UnitView};

/// How close to the middle of a ruin a robot stops to listen, and how far it drives to somebody before it goes on searching, m.
const EARSHOT: f64 = 13.0;
const NEARBY: f64 = 60.0;
/// How close a robot has been to a mark, looking at it, when it is clear that nobody is there, m.
const VACANT: f64 = 3.0;
/// As wide as a robot's camera goes, rad, and how fast it turns to look all round indoors, rad/s.
const NEAR: f64 = 1.18;
const PAN: f64 = 0.6;

pub(super) fn next(b: &Board, u: &UnitView, skip: Skip) -> Option<Advice> {
    let id = &u.id;
    let here = u.at.truncate();
    if let Some(a) = ready(u).or_else(|| report(b, u)) {
        return Some(a);
    }
    if let Some(a) = barred(b, u, 1.6, Order::Mode { unit: id.clone(), mode: Mode::Home }) {
        return Some(a);
    }
    if u.course == Some(Course::Retrace) && !u.stuck && marked(b, u.at, 5.0) {
        return Some(Advice::new(Step::Blocked, Vec::new()));
    }
    let bound = |at: Vec2, near: f64| !u.stuck && bound_for(u, at, near);
    // Whoever has been found is looked after first, then the fire, then everything else. Only deep inside a burning building
    // it is the other way round: a robot that does not fight its way in does not come back.
    let burning = u.nozzle.is_some_and(|n| n.attack.is_some()) || unscouted(b);
    let skip: Skip = &|what| skip(what) || burning && b.people.iter().any(|p| p.id == what && buried(b, p.at));
    if let Some(p) = company(b, u, NEARBY, skip).filter(|p| p.stage == Stage::Located) {
        return Some(meet(b, u, p));
    }
    if let Some(a) = fight(u) {
        return Some(a);
    }
    if let Some(c) = b.clues.iter().find(|c| c.heard && own(b, u, c)) {
        return Some(Advice::new(Step::ReportSound, vec![Order::Pin { mark: Mark::Person, at: c.at }]).at(c.at));
    }
    if let Some(p) = company(b, u, NEARBY, skip) {
        return Some(meet(b, u, p));
    }
    if let Some(a) = verify(b, u, skip).or_else(|| indoors(b, u, skip)) {
        return Some(a);
    }
    // Without anybody in the air it looks for itself.
    if let Some(a) = recheck(b, u, skip, |_| true).filter(|_| !eyes(b)) {
        return Some(a);
    }
    // Where somebody is missed first, then the nearest; but not turning back halfway.
    let ruins = || b.ruins.iter().filter(|r| !r.listened && !complete(b) && !skip(&r.id));
    let called = |r: &RuinView| b.calls.iter().any(|c| (c.at - r.at).length() < 12.0);
    let next = || ruins().min_by(|a, c| called(c).cmp(&called(a)).then((a.at - here).length().total_cmp(&(c.at - here).length())));
    let Some(ruin) = ruins().find(|r| bound(r.at, EARSHOT)).or_else(next) else {
        // Nothing left to look for: then to whoever still waits, however far it is.
        return company(b, u, f64::INFINITY, skip).filter(|p| p.stage == Stage::Located).map(|p| meet(b, u, p));
    };
    let place = Some(ruin.id.clone());
    let at = Some(ruin.at.extend(u.at.z));
    let d = (ruin.at - here).length();
    let nearer = |near: f64| vec![Order::Reach { unit: id.clone(), x: ruin.at.x, y: ruin.at.y, z: None, speed: Some(1.4), near: Some(near) }];
    if d < EARSHOT && u.route.is_empty() {
        // Next to a helicopter there is nothing to hear.
        let orders = if b.quiet <= 0.0 && b.visitor.is_none() {
            vec![Order::Hold { unit: id.clone() }, Order::Speaker { unit: id.clone(), on: false }, Order::Quiet { seconds: 14.0 }]
        } else if u.earshot > 6.0 && u.earshot < d && d > 6.0 {
            nearer((d - 4.0).max(4.0))
        } else {
            Vec::new()
        };
        return Some(Advice { place, at, ..Advice::new(Step::Listen, orders) });
    }
    let orders = if bound(ruin.at, EARSHOT) { Vec::new() } else { nearer(EARSHOT - 4.0) };
    Some(Advice { place, at, ..Advice::new(Step::Visit, orders) })
}

/// Out by the shortest way, and wait there.
pub(super) fn cool(b: &Board, u: &UnitView) -> Advice {
    let (unit, home) = (u.id.clone(), u.home.truncate());
    if let Some(a) = barred(b, u, 1.6, Order::Hold { unit: unit.clone() }) {
        return a;
    }
    let mut orders: Vec<Order> = shut(u).into_iter().collect();
    if (u.at.truncate() - home).length() > 4.0 && (u.stuck || !bound_for(u, home, 3.0)) {
        orders.push(Order::Reach { unit, x: home.x, y: home.y, z: None, speed: Some(1.4), near: Some(2.0) });
    }
    Advice::new(Step::CoolOff, orders).at(u.home)
}

/// Somebody within a robot's earshot, or not `far` to drive. Who stands at a window of a burning house is spoken to from
/// the air, and so is, much sooner than a robot could be there, whoever lies in the open.
fn company<'a>(b: &'a Board, u: &UnitView, far: f64, skip: Skip) -> Option<&'a PersonView> {
    let window = |p: &PersonView| eyes(b) && wall(b, p.at.truncate()).is_some() && !buried(b, p.at);
    let above = b.units.iter().any(|o| o.flying && o.harm.is_none() && !matches!(o.mode, Some(Mode::Home | Mode::Land)));
    let open = |p: &PersonView| above && wall(b, p.at.truncate()).is_none() && !rubble(b, p) && (p.at - u.at).length() > 14.0;
    b.people
        .iter()
        .filter(|p| (p.stage == Stage::Located || p.talking) && !skip(&p.id) && !window(p) && !open(p))
        .filter(|p| (p.at.truncate() - u.at.truncate()).length() < far && !in_water(p) && low(b, u, p))
        .min_by(|a, c| (a.at - u.at).length().total_cmp(&(c.at - u.at).length()))
}

/// Whether a robot stands where somebody was marked, looks for them there, and nothing of them shows.
fn hidden(u: &UnitView, p: &PersonView) -> bool {
    u.route.is_empty() && u.camera.settled && u.camera.on.is_some_and(|c| (c - p.at).length() < 1.5) && !u.sightings.iter().any(|s| (s.at - p.at).length() < 3.0)
}

/// Whether nobody is where they were marked: a robot has looked from right beside it.
pub(super) fn vacant(u: &UnitView, p: &PersonView) -> bool {
    u.model == Model::Crawler && p.hail <= 0.0 && (p.at - u.at).length() < VACANT && hidden(u, p)
}

/// Nobody gets to somebody, and there is a hazard on the map that no detector has noticed: with its own the robot finds out
/// whether there is anything. If not, the mark comes off once it is there.
fn verify(b: &Board, u: &UnitView, skip: Skip) -> Option<Advice> {
    let cut_off = |p: &PersonView| (Stage::Located..Stage::Extracting).contains(&p.stage) && p.crew.is_none() && !p.open && p.wants.is_none() && !p.boat && !p.air;
    let name = |id: usize| format!("mark {id}");
    let far = |at: Vec3| (at - u.at).length();
    let marks = b.reports.iter().filter(|r| r.mark == Mark::Hazard && !r.gas && !skip(&name(r.id)));
    let r = marks.min_by(|a, c| far(a.at).total_cmp(&far(c.at))).filter(|_| b.people.iter().any(cut_off))?;
    let orders = if !u.stuck && bound_for(u, r.at.truncate(), 4.0) {
        Vec::new()
    } else {
        vec![Order::Reach { unit: u.id.clone(), x: r.at.x, y: r.at.y, z: None, speed: Some(1.4), near: Some(3.0) }]
    };
    Some(Advice { place: Some(name(r.id)), ..Advice::new(Step::Verify, orders).at(r.at) })
}

/// Drives up to somebody and talks to them.
fn meet(b: &Board, u: &UnitView, p: &PersonView) -> Advice {
    let id = &u.id;
    if (p.at - u.at).length() < 14.0 && !u.speaker {
        return Advice::new(Step::Talk, vec![Order::Speaker { unit: id.clone(), on: true }]).about(p);
    }
    if p.hail > 0.0 {
        // They can hear it: stay and listen to them.
        return Advice::new(Step::Talk, if u.route.is_empty() { Vec::new() } else { vec![Order::Hold { unit: id.clone() }] }).about(p);
    }
    // Who does not answer may still be seen to breathe, if they fill enough of the picture.
    let far = (p.at - u.at).length();
    let fov = (2.0 * (1.5 / far.max(1.0)).atan()).clamp(CLOSE_UP, NEAR);
    let watched = u.camera.on.is_some_and(|c| (c - p.at).length() < 1.5) && u.camera.fov < 1.3 * fov;
    let there = u.route.is_empty();
    // Nothing shows of them from here: closer, round whatever is in the way.
    let hidden = watched && hidden(u, p);
    let mut orders: Vec<Order> = shut(u).into_iter().collect();
    if buried(b, p.at) {
        // Only heat shows through the smoke.
        orders.extend(thermal(u, true));
    }
    if u.stuck || hidden || !bound_for(u, p.at.truncate(), 10.5) {
        let near = if hidden { (far - 2.0).clamp(1.5, 6.0) } else { 6.0 };
        orders.push(Order::Reach { unit: id.clone(), x: p.at.x, y: p.at.y, z: None, speed: Some(1.2), near: Some(near) });
    }
    // On the way there is only something to look at if they have been seen before.
    if !watched && (there || p.posture.is_some()) {
        orders.extend(watch(u, p.at + Vec3::Z * 0.2, fov));
    }
    Advice::new(Step::Meet, orders).about(p)
}

/// Nobody goes into a burning building before all sides of it have been looked at and the seat of the fire is known, as long as
/// there is somebody to do that.
fn unscouted(b: &Board) -> bool {
    eyes(b) && b.blaze.as_ref().is_some_and(|f| f.sides.contains(&false) || f.burning && f.hot.is_empty())
}

/// The water off, if it runs or may start to.
fn shut(u: &UnitView) -> Option<Order> {
    u.nozzle.is_some_and(|n| n.open || n.auto).then(|| Order::Hose { unit: u.id.clone(), on: false, at: None, auto: false })
}

/// With the hose: water on whatever burns, from a place where the robot can stand it.
fn fight(u: &UnitView) -> Option<Advice> {
    let id = &u.id;
    let n = u.nozzle?;
    // Left to itself, the nozzle has shut already.
    let Some(a) = n.attack else { return shut(u).filter(|_| n.open).map(|off| Advice::new(Step::Shut, vec![off])) };
    let mut orders: Vec<Order> = thermal(u, true).into_iter().collect();
    // The stream goes from one place to the next by itself, and all of that fits into one picture.
    if u.camera.on.is_none_or(|c| (c - u.at).angle_between(a.at - u.at) > NEAR * 0.3) || narrow(u, NEAR) {
        orders.extend(watch(u, a.at, NEAR));
    }
    let step = if a.ready {
        if !u.route.is_empty() {
            orders.push(Order::Hold { unit: id.clone() });
        }
        if !n.auto {
            orders.push(Order::Hose { unit: id.clone(), on: true, at: None, auto: true });
        }
        Step::Douse
    } else {
        if u.stuck || !bound_for(u, a.stand, 0.8) {
            orders.push(Order::Reach { unit: id.clone(), x: a.stand.x, y: a.stand.y, z: None, speed: Some(1.2), near: None });
        }
        Step::Advance
    };
    Some(Advice::new(step, orders).at(a.at))
}

/// Searching under a roof: from one place to the next where most of what is left can be seen, looking all round, for as long as
/// there is such a place. An aisle nobody has looked into is only a small part of a hall.
fn indoors(b: &Board, u: &UnitView, skip: Skip) -> Option<Advice> {
    let id = &u.id;
    let (s, gap) = b.sectors.iter().filter(|s| s.inside && !skip(&s.name.en)).find_map(|s| Some((s, *s.gaps.first()?)))?;
    let place = Some(s.name.en.clone());
    let at = Some(gap.extend(u.at.z));
    if unscouted(b) && inside(&s.outline, gap) {
        return Some(Advice { place, at, ..Advice::new(Step::Stage, if u.route.is_empty() { Vec::new() } else { vec![Order::Hold { unit: id.clone() }] }) });
    }
    if let Some(a) = inspect(b, u, skip).or_else(|| recheck(b, u, skip, |c| own(b, u, c) && inside(&s.outline, c.at.truncate()))) {
        return Some(a);
    }
    // The smoke stays long after the fire is out, and only heat shows through it.
    let smoky = b.blaze.is_some();
    let mut orders: Vec<Order> = thermal(u, smoky).into_iter().collect();
    if !u.lamp {
        orders.push(Order::Lamp { unit: id.clone(), on: true });
    }
    // Smoke gathers under the roof: the camera stays below it.
    if smoky && u.mast > LOOKOUT + 0.1 {
        orders.push(Order::Mast { unit: id.clone(), up: LOOKOUT });
    }
    if u.camera.pan == 0.0 {
        orders.push(Order::Look { unit: id.clone(), yaw: u.camera.yaw, pitch: -0.1, fov: Some(NEAR), pan: PAN });
    }
    if u.stuck || (gap - u.at.truncate()).length() > 1.2 && !bound_for(u, gap, 1.0) {
        orders.push(Order::Reach { unit: id.clone(), x: gap.x, y: gap.y, z: None, speed: Some(1.0), near: None });
    }
    Some(Advice { place, at, ..Advice::new(Step::Search, orders) })
}
