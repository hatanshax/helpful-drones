//! On the water: fetching people and bringing them ashore.

use super::picture::report;
use super::travel::{away, barred};
use super::{Advice, Skip, Step, ready};
use crate::place::{attended, bound_for, eyes, in_water};
use hd_sim::order::Order;
use hd_sim::people::Stage;
use hd_sim::physics::Vec2;
use hd_sim::unit::Model;
use hd_sim::view::{Board, UnitView};

/// People one trip can take besides those already on board.
const SEATS: usize = 3;

pub(super) fn next(b: &Board, u: &UnitView, skip: Skip) -> Option<Advice> {
    let id = &u.id;
    let here = u.at.truncate();
    if let Some(a) = ready(u).or_else(|| report(b, u)) {
        return Some(a);
    }
    if let Some(a) = barred(b, u, 2.5, Order::Hold { unit: id.clone() }) {
        return Some(a);
    }
    let boat = |m| m == Model::Boat;
    let waiting = b
        .people
        .iter()
        .filter(|p| p.boat && (p.posture.is_some() || !eyes(b)) && p.stage < Stage::Extracting && p.responds != Some(false) && !p.open && !attended(b, u, p, boat) && !skip(&p.id))
        .min_by(|a, c| (!in_water(a)).cmp(&!in_water(c)).then((a.at.truncate() - here).length().total_cmp(&(c.at.truncate() - here).length())));
    let next = waiting.filter(|_| u.aboard < SEATS);
    let Some(p) = next else {
        if u.aboard == 0 {
            return None;
        }
        // The nearest landing there is a way to, and to the command post itself only where there is none.
        let name = |i: usize| format!("landing {i}");
        let shores = if b.landings.is_empty() { vec![b.base] } else { b.landings.clone() };
        let far = |shore: &Vec2| (*shore - here).length();
        let (i, shore) = shores.into_iter().enumerate().filter(|(i, _)| !skip(&name(*i))).min_by(|a, c| far(&a.1).total_cmp(&far(&c.1)))?;
        let orders =
            if !u.stuck && bound_for(u, shore, 9.0) { Vec::new() } else { vec![Order::Reach { unit: id.clone(), x: shore.x, y: shore.y, z: None, speed: Some(3.0), near: None }] };
        return Some(Advice { place: Some(name(i)), ..Advice::new(Step::Ashore, orders).at(shore.extend(u.at.z)) });
    };
    let d = (p.at.truncate() - here).length();
    let mut orders = Vec::new();
    if !u.speaker {
        orders.push(Order::Speaker { unit: id.clone(), on: true });
    }
    let bound = |near: f64| !u.stuck && bound_for(u, p.at.truncate(), near);
    // Whoever is in the water needs an arm's length more: the current throws the bow about.
    let beside = if in_water(p) { 2.1 } else { 1.7 };
    let step = if d < beside + 0.4 {
        Step::Aboard
    } else if d > 10.0 {
        let spot = p.at.truncate() + away(u, p.at) * 6.0;
        if !bound(8.5) {
            orders.push(Order::Reach { unit: id.clone(), x: spot.x, y: spot.y, z: None, speed: Some(3.2), near: None });
        }
        Step::Fetch
    } else {
        if !bound(beside + 0.6) {
            orders.push(Order::Reach { unit: id.clone(), x: p.at.x, y: p.at.y, z: None, speed: Some(0.8), near: Some(beside) });
        }
        Step::Alongside
    };
    Some(Advice::new(step, orders).about(p))
}
