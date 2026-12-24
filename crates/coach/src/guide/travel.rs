//! Getting somewhere, or no further.

use super::place::marked;
use super::{Advice, Step};
use hd_sim::log::Mark;
use hd_sim::order::{Order, Stop};
use hd_sim::physics::{Vec2, Vec3};
use hd_sim::unit::Model;
use hd_sim::vehicle::Course;
use hd_sim::view::{Board, UnitView};

pub(super) fn bound_for(u: &UnitView, at: Vec2, near: f64) -> bool {
    u.route.last().is_some_and(|r| (r.truncate() - at).length() < near)
}

pub(super) fn away(u: &UnitView, p: Vec3) -> Vec2 {
    (u.at.truncate() - p.truncate()).normalize_or(Vec2::NEG_Y)
}

pub(super) fn stop(u: &UnitView, at: Vec2, z: f64, speed: f64) -> Stop {
    Stop { x: at.x, y: at.y, z: Some(z - u.home.z), speed: Some(speed), heading: None, pause: 0.0 }
}

/// A vehicle that gets no further: what is in its way goes on the map, `reach` metres ahead, and it backs out. Told once,
/// the map keeps every plan away from there. Stuck again beside the mark, it goes back out once more, and stuck on the way
/// back, only a new plan helps.
pub(super) fn barred(b: &Board, u: &UnitView, reach: f64, back: Order) -> Option<Advice> {
    let nose = Vec2::from_angle((90.0 - u.heading).to_radians());
    // A boat works its way across a stream sideways: what counts is where it wants to go.
    let way = u.route.first().filter(|_| u.model == Model::Boat).map_or(nose, |p| (p.truncate() - u.at.truncate()).normalize_or(nose));
    let ahead = (u.at.truncate() + way * reach).extend(u.at.z);
    let new = !marked(b, ahead, 3.0);
    let pin = new.then_some(Order::Pin { mark: Mark::Blocked, at: ahead });
    (u.stuck && (new || u.course == Some(Course::Route))).then(|| Advice::new(Step::Blocked, pin.into_iter().chain([back]).collect()).at(ahead))
}

/// With something left undone and no way to it, the marks that shut every way are lifted: better to try again than to wait.
pub(super) fn reopen(b: &Board, u: &UnitView) -> Option<Advice> {
    let shut: Vec<_> = b.reports.iter().filter(|r| r.mark == Mark::Blocked).collect();
    let last = shut.last().filter(|_| u.route.is_empty())?;
    Some(Advice::new(Step::Reopen, shut.iter().map(|r| Order::Unmark { report: r.id }).collect()).at(last.at))
}
