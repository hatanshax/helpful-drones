//! Steering for the ground robot and the boat: by stick, along a route, or back the way they came.

use super::boat::Boat;
use super::coxswain::{Aim, Coxswain, Motion, OUTLOOK, turn};
use super::crawler::Crawler;
use super::pilot::{Nav, Rates};
use crate::env::Water;
use hd_physics::{BodyId, Pose, Vec2, Vec3, World, aside, wrap};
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
    hitch: Hitch,
    /// On which side a robot is passing something: 1 left, -1 right, 0 while nothing is in the way.
    side: i32,
    /// The step it was last led over.
    step: Option<Vec2>,
    /// The boat's eye for current and obstacles.
    pub cox: Coxswain,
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
    /// Seconds a robot has been lying on its back or side.
    over: f64,
}

/// Trouble with getting on.
#[derive(Clone, Copy, Debug, Default)]
struct Hitch {
    /// Last place and heading at which there was progress, and seconds since. A robot sees how far it has moved over the
    /// ground, whatever it believes about where on the map that is.
    mark: (Vec2, f64),
    since: f64,
    /// Seconds left of backing off, and how often that was needed around here.
    back: f64,
    /// Whether it frees itself forwards.
    ahead: bool,
    count: u32,
    first: Vec2,
    /// A boat's attempts to work itself free since it last got on.
    tries: usize,
}

/// How much a boat still minds touching something once it has got nowhere for a while.
const BOLD: f64 = 0.25;

/// Lean at which a boat is riding up on something that it will not get over, rad.
const TIPPING: f64 = 0.30;

/// Jets with which a boat works itself free: astern, ahead, and twisting to either side.
const FREEING: [[f64; 2]; 4] = [[-1.0, -1.0], [1.0, 1.0], [-1.0, 0.8], [0.8, -1.0]];

impl Hitch {
    /// For a boat: gets no nearer to where it is going, however it turns.
    fn stall(&mut self, left: f64, dt: f64) {
        if left < self.mark.1 - 0.5 {
            self.tries = 0;
        }
        if left < self.mark.1 - 0.5 || self.mark.1 == 0.0 {
            (self.mark.1, self.since) = (left, 0.0);
        }
        self.since += dt;
        self.back = (self.back - dt).max(0.0);
        // Close by it is feeling its way along a wall, or has come as near as it gets.
        let patience = if left > 3.5 { 9.0 } else { 30.0 };
        if self.since > if self.tries > 0 { 5.0 } else { patience } {
            // Reported until it gets a new order; meanwhile it frees itself.
            (self.count, self.back, self.mark.1, self.since) = (3, 2.5, 0.0, 0.0);
            self.tries += 1;
        }
    }

    /// Seconds without progress before backing off, and how long that takes.
    const PATIENCE: f64 = 1.8;
    const BACK: f64 = 1.5;

    fn watch(&mut self, at: Vec2, yaw: f64, trying: bool, dt: f64) {
        if (at - self.mark.0).length() > 0.45 || wrap(yaw - self.mark.1).abs() > 0.5 || !trying {
            (self.mark, self.since) = ((at, yaw), 0.0);
        } else {
            self.since += dt;
        }
        if (at - self.first).length() > 3.0 {
            self.count = 0;
        }
        self.back = (self.back - dt).max(0.0);
        if self.since > Self::PATIENCE && self.back == 0.0 {
            if self.count == 0 {
                self.first = at;
            }
            self.count += 1;
            (self.back, self.since) = (Self::BACK, 0.0);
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
            hitch: Hitch::default(),
            side: 0,
            step: None,
            cox: Coxswain::default(),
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
            over: 0.0,
        }
    }
}

impl Helm {
    /// Seconds on its back before a robot begins to right itself.
    const WAIT: f64 = 1.5;
    /// Seconds without a hand on the sticks after which a boat that has come to rest keeps its place instead of drifting off.
    const LEFT: f64 = 2.5;
    /// Metres from one remembered place to the next.
    const CRUMB: f64 = 0.6;

    pub fn set(&mut self, course: Course) {
        self.course = course;
        (self.anchor, self.from, self.face, self.step, self.idle) = (None, None, None, None, None);
        // A new order does not cut short what frees it from the last.
        self.hitch = Hitch { back: self.hitch.back, ahead: self.hitch.ahead, tries: self.hitch.tries, ..Hitch::default() };
        if course != Course::Route {
            self.route.clear();
        }
    }

    pub fn follow(&mut self, route: Vec<Vec2>, speed: f64) {
        self.set(Course::Route);
        self.route = route.into();
        self.speed = speed;
    }

    /// Backing off has not helped: somebody has to find another way.
    pub fn stuck(&self) -> bool {
        self.hitch.count > 2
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
        {
            self.square(world, c.body, &real, at, goal);
        }
        let (mut x, mut r) = (0.0, 0.0);
        match self.course {
            Course::Manual => (x, r) = (self.x * CRAWL.speed, -self.r * CRAWL.turn),
            Course::Hold => r = self.face.map_or(0.0, |yaw| (wrap(yaw - nav.yaw()) * 1.8).clamp(-0.9, 0.9)),
            // Close by, with something in the way, is there as well.
            Course::Route | Course::Retrace => match self.next(at, 0.45, if self.hitch.since > 1.0 { 0.45 } else { 0.15 }) {
                Some(goal) => {
                    let to = goal - at;
                    let ahead = to.y.atan2(to.x);
                    let ahead = self.around(world, c.body, &real, ahead, to.length().min(1.7));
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
                }
                None => self.set(Course::Hold),
            },
        }
        let driven = matches!(self.course, Course::Route | Course::Retrace);
        self.hitch.watch(real.p.truncate(), nav.yaw(), driven && (x.abs() > 0.1 || r.abs() > 0.2), dt);
        if driven && self.hitch.back > 0.0 {
            if self.hitch.back == Hitch::BACK {
                // Just begun: next time it tries the other side.
                self.side = -self.side;
                let [front, rear] = [1.0, -1.0].map(|way| room(world, c.body, &real, way));
                self.hitch.ahead = rear < CLEARANCE && front > rear;
            }
            // Backwards, unless something is right behind it, or it stands on its nose with its tail up: then out is ahead.
            (x, r) = (if self.hitch.ahead || (nav.q * Vec3::X).z < -0.5 { 0.5 } else { -0.5 }, 0.0);
        }
        if self.auto_flip {
            let pace = Self::flip(c, world, x);
            x = x.clamp(-pace, pace);
            // About to go over backwards, or climbing something that has no top: let it down again.
            let nose = (nav.q * Vec3::X).z;
            if nose.abs() > 0.82 || nose > 0.25 && x > 0.0 && walled(world, c.body, &real) {
                x = -0.35 * nose.signum();
            }
        }
        (c.drive, c.turn) = (x, r);
        self.righting(c, world, nav, dt);
    }

    /// Sets the flippers for the ground ahead when driving at `x`, and tells how fast that ground may be taken.
    pub fn flip(c: &mut Crawler, world: &World, x: f64) -> f64 {
        let (lift, pace) = posture(world, c.body, &world.body(c.body).frame(), x);
        c.lift = lift;
        pace
    }

    /// The heading closest to the wanted one along which nothing stands that is too high to climb over. A ramp is a way.
    /// Along a wall it keeps to the side it has chosen until the direct way is free.
    fn around(&mut self, world: &World, body: BodyId, real: &Pose, want: f64, reach: f64) -> f64 {
        const STEP: f64 = 0.21;
        // Close enough together that not even a post goes unnoticed; the last two for the room it would like to have.
        const BEAMS: [f64; 5] = [-0.36, -0.18, 0.0, 0.18, 0.36];
        const ROOM: [f64; 2] = [-0.48, 0.48];
        let up = real.q * Vec3::Z;
        let look = |yaw: f64| {
            let flat = Vec3::new(yaw.cos(), yaw.sin(), 0.0);
            let way = (flat - up * flat.dot(up)).normalize_or(flat);
            let from = |s: f64| real.p + up.cross(way) * s;
            let wall = |s: f64| super::range(world, body, from(s) + up * 0.22, way, reach).filter(|h| h.normal.z < RAMP);
            let far = |beams: &[f64]| beams.iter().flat_map(|s| [wall(*s), super::lying(world, body, from(*s), way, reach)]).flatten().map(|h| h.distance).fold(reach, f64::min);
            (far(&BEAMS), far(&ROOM))
        };
        if look(want) == (reach, reach) {
            self.side = 0;
            return want;
        }
        let worth = |turn: i32| {
            let (far, room) = look(want + turn as f64 * STEP);
            far - 0.25 * (1.0 - room / reach) - 0.10 * turn.abs() as f64 - if turn * self.side < 0 { 0.6 } else { 0.0 }
        };
        // Of two equal ways it takes the left one.
        let turn = (-11..=11).map(|t| (t, worth(t))).max_by(|a, b| a.1.total_cmp(&b.1).then((-a.0.abs()).cmp(&-b.0.abs())).then(a.0.cmp(&b.0))).map_or(0, |t| t.0);
        if turn != 0 {
            self.side = turn.signum();
        }
        want + turn as f64 * STEP
    }

    /// Leads the route square over a straight step that it would cross at a slant or with one track only, by way of a point
    /// in front of it: that track would scrape along the edge and the robot would hang there.
    fn square(&mut self, world: &World, body: BodyId, real: &Pose, at: Vec2, goal: Vec2) {
        const SEES: f64 = 1.5;
        const BEFORE: f64 = 0.8;
        const BEYOND: f64 = 0.7;
        let ray = |from: Vec2, z: f64, way: Vec2, far: f64| world.ray(from.extend(real.p.z + z), way.extend(0.0), far, crate::layer::SOLID, Some(body));
        let here = real.p.truncate();
        let Some(way) = (goal - at).try_normalize() else { return };
        // The face of the step shows below the height of the axles, and nothing above it.
        let meets = |aside: f64| [0.0, -0.05].into_iter().find_map(|z| ray(here + way.perp() * aside, z, way, SEES).filter(|h| h.normal.z.abs() < 0.3));
        let (centre, sides) = (meets(0.0), [meets(0.3), meets(-0.3)]);
        let Some(face) = centre.or(sides[0]).or(sides[1]) else { return };
        let (edge, out) = (face.point.truncate(), face.normal.truncate().normalize());
        let known = |e: Vec2| self.step.is_some_and(|s| (s - e).length() < 1.5);
        let across = (here + goal - at - edge).dot(-out) > 0.2;
        if known(edge) || !across || out.angle_to(-way).abs() < 0.35 && centre.is_some() && sides.iter().all(Option::is_some) {
            return;
        }
        // Where the edge is as wide as the robot, and there is room above.
        let fits = |shift: f64| {
            let foot = edge + out.perp() * shift;
            let from = foot + out * BEFORE;
            let side = |s: f64| {
                let p = from + out.perp() * s;
                ray(p, face.point.z - real.p.z, -out, BEFORE + 0.1).is_some_and(|h| h.normal.truncate().dot(out) > 0.97) && ray(p, 0.42, -out, BEFORE + BEYOND).is_none()
            };
            (side(0.36) && side(-0.36)).then_some(foot + at - here)
        };
        let Some(foot) = [0.0, 0.3, -0.3, 0.6, -0.6].into_iter().find_map(fits) else { return };
        self.step = Some(edge);
        let top = foot - out * BEYOND;
        // What it is passing over anyway need not be visited as well.
        if self.route.len() > 1 && (self.route[0] - top).length() < 1.5 {
            self.route.pop_front();
        }
        self.route.push_front(top);
        self.route.push_front(foot + out * BEFORE);
        self.from = Some(at);
    }

    /// On its back, it pushes itself over with its flippers.
    fn righting(&mut self, c: &mut Crawler, world: &World, nav: &Nav, dt: f64) {
        let up = (nav.q * Vec3::Z).z;
        let begun = self.over > Self::WAIT;
        self.over = if begun && up < 0.75 || up < 0.2 && world.body(c.body).spin.length() < 0.6 { self.over + dt } else { 0.0 };
        c.heave = begun && self.auto_flip;
        if begun {
            (c.drive, c.turn) = (0.0, 0.0);
            if self.auto_flip {
                c.lift = [1.5, -1.5];
            }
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
                    let mut left = self.crumbs.last().filter(|_| self.course == Course::Retrace).map_or(0.0, |c| (*c - at).length() + Self::CRUMB * self.crumbs.len() as f64);
                    self.route.iter().fold(at, |p, q| {
                        left += (*q - p).length();
                        *q
                    });
                    self.hitch.stall(left, dt);
                    // Waiting for more room than there is, it never gets through a gate: rather brush against it.
                    self.bold = if self.hitch.since > 4.0 { 5.0 } else { (self.bold - dt).max(0.0) };
                    // Wedged, it jolts itself free. In open water that would only throw it about.
                    if self.hitch.back > 0.0 && self.clear < 1.0 && vel.length() < 0.6 {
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

/// Upward part of the normal of the steepest ground that tracks hold on to.
const RAMP: f64 = 0.8;

/// Whether what stands right before it goes on upwards: a wall and not a step or stairs.
fn walled(world: &World, body: BodyId, real: &Pose) -> bool {
    let way = (real.q * Vec3::X).truncate().normalize_or(Vec2::X).extend(0.0);
    let hit = |z: f64| world.ray(real.p + Vec3::Z * z, way, 0.95, crate::layer::SOLID, Some(body)).map(|h| h.distance);
    matches!((hit(0.32), hit(0.55)), (Some(low), Some(high)) if (high - low).abs() < 0.15)
}

/// Nearer to its middle than this, a wall behind a robot leaves it no room to back off, m.
const CLEARANCE: f64 = 0.9;

/// How far a robot can see from its middle straight ahead, or straight back with a `way` of -1, m.
fn room(world: &World, body: BodyId, real: &Pose, way: f64) -> f64 {
    const SEES: f64 = 2.0;
    let along = (real.q * Vec3::X).truncate().normalize_or(Vec2::X).extend(0.0) * way;
    let ray = |s: f64| super::range(world, body, real.p + Vec3::Z.cross(along) * s + Vec3::Z * 0.22, along, SEES);
    [-0.3, 0.0, 0.3].into_iter().filter_map(ray).filter(|h| h.normal.z < RAMP).map(|h| h.distance).fold(SEES, f64::min)
}

/// Flipper angles for what lies ahead, and the most speed for it: folded to travel, raised to mount a step, flat to bridge.
fn posture(world: &World, body: BodyId, real: &Pose, drive: f64) -> ([f64; 2], f64) {
    const FOLDED: [f64; 2] = [1.25, 1.25];
    let nose = real.q * Vec3::X;
    let climb = nose.z.asin();
    if climb > 0.20 {
        return if climb > 0.45 { ([-0.15, -0.05], 0.35) } else { ([0.15, -0.10], 0.6) };
    }
    if climb < -0.25 {
        return ([0.30, 0.0], 0.5);
    }
    let back = drive < -0.05;
    let way = nose.truncate().normalize_or(Vec2::X).extend(0.0) * if back { -1.0 } else { 1.0 };
    // From axle height on, above which the tracks no longer climb by themselves.
    let step = [0.0, 0.06, 0.16].iter().any(|z| world.ray(real.p + Vec3::Z * z, way, 0.95, crate::layer::SOLID, Some(body)).is_some_and(|h| h.normal.z < 0.6));
    match (step, back) {
        (true, true) => ([0.0, 0.65], 0.45),
        (true, false) if walled(world, body, real) => (FOLDED, 0.3),
        // As the nose goes up, the flippers come down on top of the step and lever the rest over it.
        (true, false) => ([0.65 - 2.2 * climb.max(0.0), -0.4 * climb.max(0.0)], 0.45),
        _ => (FOLDED, f64::INFINITY),
    }
}
