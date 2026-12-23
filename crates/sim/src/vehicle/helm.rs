//! Steering for the ground robot and the boat: by stick, along a route, or back the way they came.

use super::boat::Boat;
use super::coxswain::{Aim, Coxswain, Motion, OUTLOOK};
use super::crawler::Crawler;
use super::pilot::Nav;
use hd_physics::{BodyId, Vec2, Vec3, World, wrap};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Course {
    Manual,
    /// Keeps its place; a boat works against the current.
    Hold,
    Route,
    /// Back along its own trail until the link returns.
    Retrace,
}

#[derive(Clone, Debug)]
pub struct Helm {
    pub course: Course,
    pub route: VecDeque<Vec2>,
    /// Along x forward, r clockwise, -1 to 1.
    pub x: f64,
    pub r: f64,
    pub speed: f64,
    /// Lets the robot choose its own flipper angles.
    pub auto_flip: bool,
    /// Pinned until it has made no headway for this long, s.
    pub stuck: f64,
    /// The boat's eye for current and obstacles.
    pub cox: Coxswain,
    crumbs: Vec<Vec2>,
    anchor: Option<Vec2>,
    /// Where the present leg began.
    from: Option<Vec2>,
    push: f64,
}

impl Default for Helm {
    fn default() -> Self {
        Self { course: Course::Manual, route: VecDeque::new(), x: 0.0, r: 0.0, speed: 0.8, auto_flip: true, stuck: 0.0, cox: Coxswain::default(), crumbs: Vec::new(), anchor: None, from: None, push: 0.0 }
    }
}

impl Helm {
    pub fn set(&mut self, course: Course) {
        self.course = course;
        (self.anchor, self.from) = (None, None);
        self.stuck = 0.0;
        if course != Course::Route {
            self.route.clear();
        }
    }

    pub fn follow(&mut self, route: Vec<Vec2>, speed: f64) {
        self.set(Course::Route);
        self.route = route.into();
        self.speed = speed;
    }

    fn remember(&mut self, at: Vec2) {
        if self.crumbs.last().is_none_or(|c| (*c - at).length() > 0.6) {
            self.crumbs.push(at);
        }
    }

    /// Next point to make for, or `None` when there: within `reach` of a point on the way, `end` of the last.
    fn next(&mut self, at: Vec2, reach: f64, end: f64) -> Option<Vec2> {
        if self.course == Course::Retrace {
            while self.crumbs.last().is_some_and(|c| (*c - at).length() < 0.5) {
                self.crumbs.pop();
            }
            return self.crumbs.last().copied();
        }
        let from = *self.from.get_or_insert(at);
        while let Some(p) = self.route.front().copied() {
            let there = (p - at).length();
            // Swept past a corner, the leg after it is the one to follow once it is the nearer of the two.
            let past = |q: Vec2| {
                let far = off(at, p, q);
                far < 8.0 && far <= off(at, self.from.unwrap_or(from), p)
            };
            if !(there < end || self.route.get(1).is_some_and(|q| there < reach || past(*q))) {
                break;
            }
            self.from = self.route.pop_front();
        }
        self.route.front().copied()
    }

    pub fn crawler(&mut self, c: &mut Crawler, world: &World, nav: &Nav, dt: f64) {
        let at = nav.pos.truncate();
        if self.course != Course::Retrace {
            self.remember(at);
        }
        let (mut x, mut r) = (0.0, 0.0);
        match self.course {
            Course::Manual => (x, r) = (self.x * 1.5, -self.r * 1.8),
            Course::Hold => {}
            Course::Route | Course::Retrace => match self.next(at, 0.45, 0.45) {
                Some(goal) => {
                    let to = goal - at;
                    let mut off = wrap(to.y.atan2(to.x) - nav.yaw());
                    // Backing out is safer than turning inside a crawlway.
                    let back = self.course == Course::Retrace && off.abs() > 1.9;
                    if back {
                        off = wrap(off + std::f64::consts::PI);
                    }
                    r = (off * 1.8).clamp(-1.1, 1.1);
                    x = self.speed * (1.0 - off.abs() / 0.7).max(0.0) * if back { -0.7 } else { 1.0 };
                }
                None => self.set(Course::Hold),
            },
        }
        let moving = nav.vel.length() > 0.05;
        self.stuck = if x.abs() > 0.15 && !moving { self.stuck + dt } else { 0.0 };
        (c.drive, c.turn) = (x, r);
        if self.auto_flip {
            c.lift = posture(world, c.body, nav, x);
        }
    }

    /// A point some way further along the route or trail and the direction of the way there,
    /// so that corners are rounded and lanes are kept to.
    fn carrot(&self, at: Vec2, reach: f64) -> Option<(Vec2, Option<Vec2>)> {
        let from = self.from.unwrap_or(at);
        let trail = self.crumbs.iter().rev().copied();
        let mut points: Box<dyn Iterator<Item = Vec2>> = if self.course == Course::Retrace { Box::new(trail) } else { Box::new(self.route.iter().copied()) };
        let first = points.next()?;
        let leg = first - from;
        let along = ((at - from).dot(leg) / leg.length_squared().max(1e-6)).clamp(0.0, 1.0);
        let (mut here, mut next, mut left) = (if self.course == Course::Retrace { at } else { from + leg * along }, first, reach);
        loop {
            let step = (next - here).length();
            if step >= left {
                return Some((here + (next - here) * (left / step), Some((next - here) / step)));
            }
            (here, left) = (next, left - step);
            match points.next() {
                Some(p) => next = p,
                None => return Some((here, None)),
            }
        }
    }

    /// `flow` is the current under the hull.
    pub fn boat(&mut self, b: &mut Boat, world: &World, nav: &Nav, spin: f64, flow: Vec2, dt: f64) {
        let at = nav.pos.truncate();
        if self.course != Course::Retrace {
            self.remember(at);
        }
        let aim = match self.course {
            Course::Manual => {
                b.throttle = [(self.x + self.r * 0.7).clamp(-1.0, 1.0), (self.x - self.r * 0.7).clamp(-1.0, 1.0)];
                return;
            }
            Course::Hold => Aim { at: *self.anchor.get_or_insert(at), lane: None, limit: 0.8 },
            Course::Route | Course::Retrace => {
                if self.next(at, 2.5, 0.8).is_none() {
                    // Settle on the mark itself, not wherever it came within reach of it.
                    let mark = self.from.filter(|_| self.course == Course::Route);
                    self.set(Course::Hold);
                    self.anchor = mark;
                }
                let (goal, lane) = self.carrot(at, (self.speed * OUTLOOK).max(1.0)).unwrap_or((self.anchor.unwrap_or(at), None));
                Aim { at: goal, lane, limit: self.speed }
            }
        };
        let vel = nav.vel.truncate();
        let (goal, want) = self.cox.steer(world, b.body, Motion { at, yaw: nav.yaw(), vel, flow }, aim, dt);
        let off = wrap(goal - nav.yaw());
        let ahead = if want < 0.0 { want } else { want * off.cos().max(0.0) };
        let surge = (vel - flow).dot(heading(nav));
        let mass = Boat::MASS + b.aboard();
        self.push = (self.push + (ahead - surge) * 25.0 * dt).clamp(-40.0, 60.0);
        let turn = ((off * 1.4).clamp(-1.2, 1.2) - spin) * mass * 1.6;
        b.thrust((ahead - surge) * mass * 1.2 + b.drag(ahead) + self.push, turn, surge);
    }
}

/// Distance of a point from the stretch between two others.
fn off(p: Vec2, a: Vec2, b: Vec2) -> f64 {
    let leg = b - a;
    let along = ((p - a).dot(leg) / leg.length_squared().max(1e-6)).clamp(0.0, 1.0);
    (a + leg * along - p).length()
}

fn heading(nav: &Nav) -> Vec2 {
    Vec2::new(nav.yaw().cos(), nav.yaw().sin())
}

/// Flipper angles for what lies ahead: folded to travel, raised to mount a step, flat to bridge.
fn posture(world: &World, body: BodyId, nav: &Nav, drive: f64) -> [f64; 2] {
    let nose = nav.q * Vec3::X;
    let climb = nose.z.asin();
    if climb > 0.20 {
        return if climb > 0.45 { [-0.15, -0.05] } else { [0.15, -0.10] };
    }
    if climb < -0.25 {
        return [0.30, 0.0];
    }
    let way = nose.truncate().normalize_or(Vec2::X).extend(0.0) * if drive < -0.05 { -1.0 } else { 1.0 };
    let step = [0.04, 0.16].iter().any(|z| world.ray(nav.pos + Vec3::Z * z, way, 0.95, crate::layer::SOLID, Some(body)).is_some_and(|h| h.normal.z < 0.6));
    match (step, drive < -0.05) {
        (true, false) => [0.65, 0.0],
        (true, true) => [0.0, 0.65],
        _ => [1.25, 1.25],
    }
}
