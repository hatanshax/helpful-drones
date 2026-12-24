//! Steering for the ground robot and the boat: by stick, along a route, or back the way they came.

use super::boat::Boat;
use super::coxswain::{Aim, Coxswain, Motion, OUTLOOK, turn};
use super::crawler::Crawler;
use super::driver::Driver;
use super::pilot::{Nav, Rates};
use crate::env::Water;
use hd_physics::{Vec2, Vec3, World, aside, wrap};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// What full sticks ask for on the ground, and about what comes of them on the water.
pub const CRAWL: Rates = Rates { speed: 1.5, climb: 0.0, sink: 0.0, turn: 1.8, lean: 0.0 };
pub const SAIL: Rates = Rates { speed: 4.5, climb: 0.0, sink: 0.0, turn: 1.0, lean: 0.0 };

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
    /// Heading it turns to while it holds its place.
    pub face: Option<f64>,
    /// The robot's eye for the ground, and the boat's for current and obstacles.
    driver: Driver,
    pub cox: Coxswain,
    hitch: Hitch,
    /// Its way so far: a robot's as its tracks have measured it, a boat's as the satellites have. Then how far it has moved
    /// since the last of these places.
    crumbs: Vec<Vec2>,
    run: Vec2,
    /// Seconds since a boat's sticks were let go, once they have been used.
    idle: Option<f64>,
    anchor: Option<Vec2>,
    /// Where the present leg began.
    from: Option<Vec2>,
    push: f64,
    /// What a boat keeps up against waves and wind that push its bow aside all the time, rad/s².
    trim: f64,
    /// Seconds for which a tipping boat still comes off what it rode up on, and the jets for that.
    ease: f64,
    retreat: f64,
    /// Seconds since a boat last bumped into something.
    clear: f64,
    /// Seconds for which it still goes on although it may touch something.
    bold: f64,
}

/// A boat's trouble with getting on.
#[derive(Clone, Copy, Debug)]
struct Hitch {
    /// The shortest that the rest of its way has been, m, and seconds since.
    least: f64,
    since: f64,
    /// Seconds left of working itself free, and how often it has tried that since it last got on.
    free: f64,
    tries: usize,
    /// It has been getting nowhere since its last order.
    stuck: bool,
}

impl Default for Hitch {
    fn default() -> Self {
        Self { least: f64::INFINITY, since: 0.0, free: 0.0, tries: 0, stuck: false }
    }
}

/// How much a boat still minds touching something once it has got nowhere for a while.
const BOLD: f64 = 0.25;

/// Lean at which a boat is riding up on something that it will not get over, rad.
const TIPPING: f64 = 0.30;

/// Jets with which a boat works itself free: astern, ahead, and twisting to either side.
const FREEING: [[f64; 2]; 4] = [[-1.0, -1.0], [1.0, 1.0], [-1.0, 0.8], [0.8, -1.0]];

impl Hitch {
    /// Gets no nearer to where it is going, however it turns.
    fn stall(&mut self, left: f64, dt: f64) {
        self.since += dt;
        self.free = (self.free - dt).max(0.0);
        if left < self.least - 0.5 {
            // Where it starts from is no progress yet.
            self.tries = if self.least.is_finite() { 0 } else { self.tries };
            (self.least, self.since) = (left, dt);
        }
        // Close by it is feeling its way along a wall, or has come as near as it gets.
        let patience = if left > 3.5 { 9.0 } else { 30.0 };
        if self.since > if self.tries > 0 { 5.0 } else { patience } {
            // Reported until it gets a new order; meanwhile it frees itself.
            *self = Self { free: 2.5, tries: self.tries + 1, stuck: true, ..Self::default() };
        }
    }
}

impl Default for Helm {
    fn default() -> Self {
        Self {
            course: Course::Manual,
            route: VecDeque::new(),
            x: 0.0,
            r: 0.0,
            speed: 0.8,
            auto_flip: true,
            face: None,
            driver: Driver::default(),
            cox: Coxswain::default(),
            hitch: Hitch::default(),
            crumbs: Vec::new(),
            run: Vec2::ZERO,
            idle: None,
            anchor: None,
            from: None,
            push: 0.0,
            trim: 0.0,
            ease: 0.0,
            retreat: 0.0,
            clear: f64::INFINITY,
            bold: 0.0,
        }
    }
}

impl Helm {
    /// Seconds without a hand on the sticks after which a boat that has come to rest keeps its place instead of drifting off.
    const LEFT: f64 = 2.5;
    /// Metres from one remembered place to the next.
    const CRUMB: f64 = 0.6;

    pub fn set(&mut self, course: Course) {
        self.course = course;
        (self.anchor, self.from, self.face, self.idle) = (None, None, None, None);
        // A new order does not cut short what frees it from the last.
        self.hitch = Hitch { free: self.hitch.free, tries: self.hitch.tries, ..Hitch::default() };
        self.driver.begin();
        if course != Course::Route {
            self.route.clear();
        }
    }

    pub fn follow(&mut self, route: Vec<Vec2>, speed: f64) {
        self.set(Course::Route);
        self.route = route.into();
        self.speed = speed;
    }

    /// It does not get any further by itself: somebody has to find another way.
    pub fn stuck(&self) -> bool {
        self.hitch.stuck || self.driver.stuck()
    }

    /// Whether there is any way to go back.
    pub fn been_elsewhere(&self) -> bool {
        self.crumbs.len() > 1
    }

    /// Only what it has really moved counts: while it lies still, the satellites' error wanders about.
    fn remember(&mut self, at: Vec2, vel: Vec2, dt: f64) {
        self.run += vel * dt;
        if self.crumbs.is_empty() || self.run.length() > Self::CRUMB {
            self.crumbs.push(at);
            self.run = Vec2::ZERO;
        }
    }

    /// Next point to make for, or `None` when there: within `reach` of a point on the way, `end` of the last.
    fn next(&mut self, at: Vec2, reach: f64, end: f64) -> Option<Vec2> {
        if self.course == Course::Retrace {
            // Where it has been before, it leaves out the round it has made since.
            if let Some(k) = self.crumbs.iter().position(|c| (*c - at).length() < (0.5 * reach).max(0.5)) {
                self.crumbs.truncate(k);
            }
            while self.crumbs.last().is_some_and(|c| (*c - at).length() < if self.crumbs.len() > 1 { reach } else { end }.max(0.5)) {
                self.crumbs.pop();
            }
            return self.crumbs.last().copied();
        }
        let from = *self.from.get_or_insert(at);
        while let Some(p) = self.route.front().copied() {
            let there = (p - at).length();
            // Swept past a corner, the leg after it is the one to follow once it is the nearer of the two.
            let past = |q: Vec2| {
                let far = aside(at, p, q);
                far < 8.0 && far <= aside(at, self.from.unwrap_or(from), p)
            };
            if !(there < end || self.route.get(1).is_some_and(|q| there < reach || past(*q))) {
                break;
            }
            self.from = self.route.pop_front();
        }
        self.route.front().copied()
    }

    /// Leaves out a loop that comes back to where the boat is already, if it ends within some distance along the route: aiming
    /// that far ahead, the boat would aim at itself and wait there for ever.
    fn unwind(&mut self, at: Vec2, ahead: f64) {
        const NEAR: f64 = 1.2;
        let (mut here, mut left, mut back) = (at, ahead, None);
        for (k, leg) in self.route.iter().zip(self.route.iter().skip(1)).enumerate() {
            left -= (*leg.0 - here).length();
            if left < 0.0 {
                break;
            }
            if aside(at, *leg.0, *leg.1) < NEAR {
                back = Some((k, *leg.0));
            }
            here = *leg.0;
        }
        if let Some((k, corner)) = back {
            self.route.drain(..=k);
            self.from = Some(corner);
        }
    }

    /// The rest of the way, m.
    fn left(&self, at: Vec2) -> f64 {
        let back = self.crumbs.last().filter(|_| self.course == Course::Retrace).map_or(0.0, |c| (*c - at).length() + Self::CRUMB * self.crumbs.len() as f64);
        back + self.route.iter().scan(at, |p, q| Some((*q - std::mem::replace(p, *q)).length())).sum::<f64>()
    }

    pub fn crawler(&mut self, c: &mut Crawler, world: &World, nav: &Nav, dt: f64) {
        // Its rangefinders sit on the robot itself, wherever it believes to be.
        let real = world.body(c.body).frame();
        // The way back leads over the ground it has covered, and not to where the satellites saw it at the time.
        let at = if self.course == Course::Retrace { real.p.truncate() } else { nav.pos.truncate() };
        if self.course != Course::Retrace {
            self.remember(real.p.truncate(), nav.vel.truncate(), dt);
        }
        if self.course == Course::Route
            && let Some(goal) = self.route.front().copied()
            && let Some([before, beyond]) = self.driver.square(world, c.body, &real, at, goal)
        {
            // What it is passing over anyway need not be visited as well.
            if self.route.len() > 1 && (goal - beyond).length() < 1.5 {
                self.route.pop_front();
            }
            self.route.push_front(beyond);
            self.route.push_front(before);
            self.from = Some(at);
        }
        let (mut x, mut r, mut left) = (0.0, 0.0, None);
        match self.course {
            Course::Manual => (x, r) = (self.x * CRAWL.speed, -self.r * CRAWL.turn),
            Course::Hold => {
                let swing = self.face.map_or(0.0, |yaw| (wrap(yaw - nav.yaw()) * 1.8).clamp(-0.9, 0.9));
                [x, r] = Driver::spare(c, world, &real, [0.0, swing]);
            }
            Course::Route | Course::Retrace => match self.next(at, 0.45, self.driver.leeway()) {
                Some(goal) => {
                    let to = goal - at;
                    let ahead = self.driver.around(world, c.body, &real, to.to_angle(), to.length(), dt);
                    let mut off = wrap(ahead - nav.yaw());
                    // Backing out is safer than turning inside a crawlway.
                    let back = self.course == Course::Retrace && off.abs() > 1.9;
                    if back {
                        off = wrap(off + std::f64::consts::PI);
                    }
                    r = (off * 1.8).clamp(-1.1, 1.1);
                    // It comes to rest at the last point, not beyond.
                    let pace = if self.course == Course::Route && self.route.len() == 1 { self.speed.min(0.1 + 1.2 * to.length()) } else { self.speed };
                    x = pace * (1.0 - off.abs() / 0.7).max(0.0) * if back { -0.7 } else { 1.0 };
                    left = Some(self.left(at));
                }
                None => self.set(Course::Hold),
            },
        }
        self.driver.drive(c, world, nav, [x, r], left, self.auto_flip, dt);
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

    /// `flow` is the current under the hull, `chart` the flood model on the shared map.
    pub fn boat(&mut self, b: &mut Boat, world: &World, nav: &Nav, spin: f64, flow: Vec2, chart: Option<&Water>, dt: f64) {
        let (at, vel) = (nav.pos.truncate(), nav.vel.truncate());
        self.clear = if world.touches().any(|t| t.body == b.body) { 0.0 } else { self.clear + dt };
        b.aground = self.clear < 0.5 && vel.length() < 0.5;
        // Whoever pushes on now goes over: the way it came, until it lies flat again.
        self.ease = (self.ease - dt).max(0.0);
        if self.ease == 0.0 && b.aboard() > 0.0 && (nav.q * Vec3::Z).angle_between(Vec3::Z) > TIPPING {
            self.ease = 1.5;
            self.retreat = if b.jets[0] + b.jets[1] >= 0.0 { -0.9 } else { 0.7 };
        }
        if self.ease > 0.0 {
            b.throttle = [self.retreat; 2];
            return;
        }
        if self.course != Course::Retrace {
            self.remember(at, vel, dt);
        }
        if self.course == Course::Manual {
            self.idle = if (self.x, self.r) == (0.0, 0.0) { self.idle.map(|t| t + dt) } else { Some(0.0) };
            let glides = (vel - flow).length() > 0.7;
            if self.idle.is_some_and(|t| t > Self::LEFT) && !glides {
                self.set(Course::Hold);
            }
        }
        let aim = match self.course {
            Course::Manual => {
                b.throttle = [(self.x + self.r * 0.7).clamp(-1.0, 1.0), (self.x - self.r * 0.7).clamp(-1.0, 1.0)];
                return;
            }
            Course::Hold => Aim { at: *self.anchor.get_or_insert(at), lane: None, limit: 0.8, care: 1.0 },
            Course::Route | Course::Retrace => {
                // Getting nowhere, it feels its way from one point to the next.
                let ahead = if self.hitch.tries > 0 { 3.0 } else { (self.speed * OUTLOOK).max(1.0) };
                if self.course == Course::Route {
                    self.unwind(at, ahead);
                }
                if self.next(at, 2.5, 0.8).is_none() {
                    // Settle on the mark itself, not wherever it came within reach of it.
                    let mark = self.from.filter(|_| self.course == Course::Route);
                    self.set(Course::Hold);
                    self.anchor = mark;
                } else {
                    self.hitch.stall(self.left(at), dt);
                    // Waiting for more room than there is, it never gets through a gate: rather brush against it.
                    self.bold = if self.hitch.since > 4.0 { 5.0 } else { (self.bold - dt).max(0.0) };
                    // Wedged, it jolts itself free. In open water that would only throw it about.
                    if self.hitch.free > 0.0 && self.clear < 1.0 && vel.length() < 0.6 {
                        b.throttle = FREEING[self.hitch.tries.saturating_sub(1) % FREEING.len()];
                        return;
                    }
                }
                // Aiming at what lies round a corner, it would cut that corner.
                let seen = |r: &f64| self.carrot(at, *r).is_none_or(|(goal, _)| self.cox.open(at, goal));
                let ahead = [1.0, 0.7, 0.5].map(|s| s * ahead).into_iter().find(seen).unwrap_or(0.35 * ahead);
                let (goal, lane) = self.carrot(at, ahead).unwrap_or((self.anchor.unwrap_or(at), None));
                Aim { at: goal, lane, limit: self.speed, care: if self.bold > 0.0 { BOLD } else { 1.0 } }
            }
        };
        let surge = (vel - flow).dot(heading(nav));
        let swing = b.swing(world, surge);
        let (goal, want) = self.cox.steer(world, b.body, Motion { at, yaw: nav.yaw(), vel, flow, pace: b.pace(), spin, swing, skid: b.skid() }, chart, aim, dt);
        let off = wrap(goal - nav.yaw());
        let ahead = if want < 0.0 { want } else { want * off.cos().max(0.0) };
        // What is still missing once it has got up speed, or into the turn, is what wind and waves take.
        let (slow, late) = (ahead - surge, turn(off, swing) - spin);
        self.push = if slow.abs() < 0.5 { (self.push + slow * 25.0 * dt).clamp(-60.0, 160.0) } else { self.push * (1.0 - dt) };
        self.trim = if late.abs() < 0.3 { (self.trim + late * 8.0 * dt).clamp(-1.5, 1.5) } else { self.trim * (1.0 - dt) };
        let mass = Boat::MASS + b.aboard();
        b.thrust(slow * mass * 1.2 + b.drag(ahead) + self.push, (late * 6.0 + self.trim) * b.heft(world), surge);
    }
}

fn heading(nav: &Nav) -> Vec2 {
    Vec2::new(nav.yaw().cos(), nav.yaw().sin())
}
