//! Steering for the ground robot and the boat: by stick, along a route, or back the way they came.

use super::boat::Boat;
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
    crumbs: Vec<Vec2>,
    anchor: Option<Vec2>,
    push: f64,
}

impl Default for Helm {
    fn default() -> Self {
        Self { course: Course::Manual, route: VecDeque::new(), x: 0.0, r: 0.0, speed: 0.8, auto_flip: true, stuck: 0.0, crumbs: Vec::new(), anchor: None, push: 0.0 }
    }
}

impl Helm {
    pub fn set(&mut self, course: Course) {
        self.course = course;
        self.anchor = None;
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

    /// Next point to make for, or `None` when there.
    fn next(&mut self, at: Vec2, reach: f64) -> Option<Vec2> {
        if self.course == Course::Retrace {
            while self.crumbs.last().is_some_and(|c| (*c - at).length() < 0.5) {
                self.crumbs.pop();
            }
            return self.crumbs.last().copied();
        }
        while self.route.front().is_some_and(|p| (*p - at).length() < reach) {
            self.route.pop_front();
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
            Course::Route | Course::Retrace => match self.next(at, 0.45) {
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

    /// `flow` is the current under the hull.
    pub fn boat(&mut self, b: &mut Boat, nav: &Nav, spin: f64, flow: Vec2, dt: f64) {
        let at = nav.pos.truncate();
        self.remember(at);
        let wish = match self.course {
            Course::Manual => {
                b.throttle = [(self.x + self.r * 0.7).clamp(-1.0, 1.0), (self.x - self.r * 0.7).clamp(-1.0, 1.0)];
                return;
            }
            Course::Hold => {
                let spot = *self.anchor.get_or_insert(at);
                ((spot - at) * 0.6).clamp_length_max(1.5)
            }
            Course::Route | Course::Retrace => match self.next(at, 2.0) {
                Some(goal) => {
                    let to = goal - at;
                    let last = self.route.len() <= 1 && self.course == Course::Route;
                    to.normalize_or_zero() * if last { self.speed.min(0.5 * to.length() + 0.2) } else { self.speed }
                }
                None => {
                    self.set(Course::Hold);
                    Vec2::ZERO
                }
            },
        };
        // Velocity through the water that yields the wanted velocity over ground.
        let through = wish - flow;
        let surge = (nav.vel.truncate() - flow).dot(heading(nav));
        let want = through.length();
        let off = if want > 0.12 { wrap(through.y.atan2(through.x) - nav.yaw()) } else { 0.0 };
        let turn = (off * 1.1 - spin * 0.9).clamp(-0.7, 0.7);
        let ahead = want * off.cos().max(0.0);
        self.push = (self.push + (ahead - surge) * 0.25 * dt).clamp(-0.3, 0.6);
        let drive = ((ahead - surge) * 0.35 + self.push + 0.05 * ahead * ahead).clamp(-0.4, 1.0);
        b.throttle = [(drive - turn).clamp(-1.0, 1.0), (drive + turn).clamp(-1.0, 1.0)];
    }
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
