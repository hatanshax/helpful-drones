//! Searching from below: what no aircraft can see, or everything where there is none.

use super::{Advice, Skip, Step};
use crate::place::{bound_for, complete, eyes};
use hd_sim::order::Order;
use hd_sim::physics::Vec2;
use hd_sim::twin::inside;
use hd_sim::unit::Model;
use hd_sim::view::{Board, UnitView};

/// Share of an area at which an aircraft has seen what it can.
const DONE: f64 = 0.9;
/// How near a robot goes to what has been missed, and a boat, which may not get closer, m.
const BESIDE: f64 = 3.0;
const ABREAST: f64 = 10.0;
/// Wide open, a little down, and turning all the way round: rad, rad/s.
const ROUND: [f64; 3] = [1.1, -0.15, 0.6];

/// What one gap among many in an area goes by.
pub(super) fn name(at: Vec2) -> String {
    format!("gap {:.0} {:.0}", at.x, at.y)
}

/// To the nearest place that has been missed, and a look round there. With an aircraft at work only where that has done what it
/// can, and somebody is known to be still missing.
pub(super) fn gaps(b: &Board, u: &UnitView, skip: Skip) -> Option<Advice> {
    let below = b.missing.is_some() && !complete(b);
    let open = || b.sectors.iter().filter(|s| !s.inside && (!eyes(b) || below && s.seen >= DONE));
    let (near, speed) = if u.model == Model::Boat { (ABREAST, 3.0) } else { (BESIDE, 1.4) };
    let look = Order::Look { unit: u.id.clone(), yaw: u.camera.yaw, pitch: ROUND[1], fov: Some(ROUND[0]), pan: ROUND[2] };
    let mut orders: Vec<Order> = (u.camera.pan == 0.0).then_some(look).into_iter().collect();
    // What it has begun it finishes, though more has shown on the way.
    let goal = u.route.last().map(|r| r.truncate()).filter(|_| !u.stuck);
    if let Some((s, at)) = goal.and_then(|at| Some((open().find(|s| inside(&s.outline, at))?, at))) {
        return Some(Advice { place: Some(s.name.en.clone()), ..Advice::new(Step::Gap, orders).at(at.extend(u.at.z)) });
    }
    let far = |at: Vec2| (at - u.at.truncate()).length();
    let all = open().flat_map(|s| s.gaps.iter().map(move |at| (s, *at))).filter(|(_, at)| !skip(&name(*at)));
    let (s, at) = all.min_by(|a, c| far(a.1).total_cmp(&far(c.1)))?;
    if far(at) > near + 1.0 && (u.stuck || !bound_for(u, at, near + 1.0)) {
        orders.push(Order::Reach { unit: u.id.clone(), x: at.x, y: at.y, z: None, speed: Some(speed), near: Some(near) });
    }
    Some(Advice { place: Some(s.name.en.clone()), ..Advice::new(Step::Gap, orders).at(at.extend(u.at.z)) })
}
