//! Small steps that follow one another in a lane.

use hd_sim::order::{Order, Stop};
use hd_sim::unit::{Hands, Item};
use hd_sim::vehicle::Mode;
use hd_sim::view::{Board, UnitView};
use std::collections::VecDeque;

/// Called until it returns true. Gets the seconds since it began.
pub type Step = Box<dyn FnMut(&Board, f64, &mut Vec<Order>) -> bool + Send>;

#[derive(Default)]
pub struct Lane {
    steps: VecDeque<Step>,
    began: Option<f64>,
}

impl Lane {
    pub fn new(steps: Vec<Step>) -> Self {
        Self { steps: steps.into(), began: None }
    }

    pub fn act(&mut self, board: &Board, out: &mut Vec<Order>) {
        // Several short steps may finish at once.
        for _ in 0..8 {
            let Some(step) = self.steps.front_mut() else { return };
            let began = *self.began.get_or_insert(board.time);
            if !step(board, board.time - began, out) {
                return;
            }
            self.steps.pop_front();
            self.began = None;
        }
    }
}

pub fn unit<'a>(b: &'a Board, id: &str) -> Option<&'a UnitView> {
    b.units.iter().find(|u| u.id == id)
}

pub fn give(order: Order) -> Step {
    let mut order = Some(order);
    Box::new(move |_, _, out| {
        out.extend(order.take());
        true
    })
}

pub fn wait(seconds: f64) -> Step {
    Box::new(move |_, t, _| t >= seconds)
}

pub fn until(limit: f64, done: impl Fn(&Board) -> bool + Send + 'static) -> Step {
    Box::new(move |b, t, _| t > limit || done(b))
}

/// Checks, climbs, and waits until there.
pub fn launch(id: &'static str, height: f64) -> Vec<Step> {
    vec![
        give(Order::Check { unit: id.into() }),
        give(Order::TakeOff { unit: id.into(), height }),
        until(40.0, move |b| unit(b, id).is_some_and(|u| u.height > height - 1.0)),
    ]
}

/// Along points; `z` counts from the take-off place. Done when the last one is reached.
pub fn go(id: &'static str, points: &[(f64, f64, f64)], speed: f64) -> Step {
    let route: Vec<Stop> = points.iter().map(|p| Stop { x: p.0, y: p.1, z: Some(p.2), speed: Some(speed), heading: None, pause: 0.0 }).collect();
    travel(id, route, speed)
}

/// As [`go`], with the nose held on a compass bearing.
pub fn go_facing(id: &'static str, point: (f64, f64, f64), speed: f64, heading: f64) -> Step {
    travel(id, vec![Stop { x: point.0, y: point.1, z: Some(point.2), speed: Some(speed), heading: Some(heading), pause: 0.0 }], speed)
}

fn travel(id: &'static str, route: Vec<Stop>, speed: f64) -> Step {
    let length: f64 = route.windows(2).map(|w| (w[1].x - w[0].x).hypot(w[1].y - w[0].y)).sum();
    let mut asked = f64::NEG_INFINITY;
    // Points still ahead when the vehicle was last seen on its way.
    let mut left = route.len();
    Box::new(move |b, t, out| {
        let Some(u) = unit(b, id) else { return true };
        let Some(end) = route.last() else { return true };
        let far = (u.at.x - end.x).hypot(u.at.y - end.y);
        let up = if u.mode.is_some() { (u.at.z - u.home.z - end.z.unwrap_or(0.0)).abs() } else { 0.0 };
        if far < 2.0 && up < 2.0 && u.speed < 1.5 {
            return true;
        }
        if asked.is_infinite() || (u.route.is_empty() && t - asked > 3.0) {
            // Start, or carry on if something else took over.
            asked = t;
            out.push(Order::Go { unit: id.into(), route: route[route.len() - left..].to_vec() });
        } else if !u.route.is_empty() {
            left = u.route.len().clamp(1, route.len());
        }
        t > 60.0 + (length + 400.0) / speed.max(0.3) * 1.5 || u.harm.is_some()
    })
}

pub fn look(id: &'static str, yaw: f64, pitch: f64, fov: f64) -> Step {
    give(Order::Look { unit: id.into(), yaw: yaw.to_radians(), pitch: pitch.to_radians(), fov: Some(fov.to_radians()) })
}

pub fn speaker(id: &'static str, on: bool) -> Step {
    give(Order::Speaker { unit: id.into(), on })
}

pub fn mode(id: &'static str, mode: Mode) -> Step {
    give(Order::Mode { unit: id.into(), mode })
}

pub fn drop(id: &'static str, item: Item) -> Step {
    give(Order::Release { unit: id.into(), item })
}

pub fn sticks(id: &'static str, x: f64, y: f64, z: f64, r: f64) -> Step {
    give(Order::Hands { unit: id.into(), hands: Hands { x, y, z, r } })
}

/// Waits until a person has been talked to or looked at closely.
pub fn met(person: &'static str, limit: f64) -> Step {
    until(limit, move |b| b.people.iter().any(|p| p.id == person && p.stage >= hd_sim::people::Stage::Contacted))
}
