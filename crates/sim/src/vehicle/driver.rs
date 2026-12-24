//! The robot's judgement of the ground: which line it takes past what is too high for it, how it holds its flippers for the
//! rest, and how it works itself free where it hangs.

use super::crawler::{Crawler, FLIPPER, FLIPPER_TIP, STEP, TRACK_RADIUS, WHEELBASE};
use super::pilot::Nav;
use crate::layer::{PERSON, SOLID};
use hd_physics::{Aabb, BodyId, Fixed, Pose, Vec2, Vec3, World, wrap};

/// Height over its middle from which on something is a wall to it and not a step, m.
const WALL: f64 = STEP - TRACK_RADIUS + 0.03;
/// Upward part of the normal of the steepest ground that tracks hold on to.
const RAMP: f64 = 0.8;
/// How far ahead it looks for a line, m, and seconds between two looks.
const REACH: f64 = 1.7;
const LOOKS: f64 = 0.1;
/// How far before its middle it hangs on something, how near to that place it does not go again, m, and how many of them it
/// remembers.
const NOSE: f64 = 0.42;
const BERTH: f64 = 0.10;
const SNAGS: usize = 4;
/// Nearer to its middle than this, a wall behind it leaves it no room to back off, m.
const CLEARANCE: f64 = 0.9;
/// Room it leaves people, m, and how far ahead it looks whether it will, s.
const RESPECT: f64 = 0.14;
const FORESIGHT: f64 = 0.5;
/// Seconds on its back before it begins to right itself, and for which it tries that before it lets itself down again.
const WAIT: f64 = 1.5;
const HEAVE: f64 = 6.0;

/// How it works itself free, one way after the other: its speed the likeliest way out and its turn, m/s and rad/s, and its
/// flippers, front and rear, rad.
const WAYS: [([f64; 2], [f64; 2]); 6] = [
    ([0.5, 0.0], [-0.5, -0.5]),
    ([-0.5, 0.0], [-0.95, -0.95]),
    ([0.5, 0.0], [1.25, 1.25]),
    ([0.5, 0.0], [-0.95, -0.95]),
    ([-0.5, 1.0], [-0.5, -0.5]),
    ([0.5, -1.0], [-0.95, -0.95]),
];

/// What holds it up.
#[derive(Clone, Copy, Debug)]
struct Jam {
    /// Last place and heading at which there was progress, and seconds since. It sees how far it has moved over the ground,
    /// whatever it believes about where on the map that is.
    mark: (Vec2, f64),
    since: f64,
    /// Seconds left of the way out it is trying, which one that is, how many have not helped, and whether out is ahead.
    free: f64,
    way: usize,
    vain: usize,
    ahead: bool,
    /// How often it has hung around here.
    count: u32,
    first: Vec2,
    /// The shortest that the rest of its way has been, m, and seconds since.
    least: f64,
    idle: f64,
}

impl Default for Jam {
    fn default() -> Self {
        Self { mark: (Vec2::ZERO, 0.0), since: 0.0, free: 0.0, way: 0, vain: 0, ahead: false, count: 0, first: Vec2::ZERO, least: f64::INFINITY, idle: 0.0 }
    }
}

impl Jam {
    /// Seconds without progress before it works itself free, and for which it tries one way out.
    const PATIENCE: f64 = 2.4;
    const TRY: f64 = 1.4;
    /// Seconds without coming any nearer after which it is going round in circles.
    const CIRCLING: f64 = 20.0;

    /// Notices that it gets nowhere, and then has it try one way out after the other until one helps. Tells when one begins.
    fn watch(&mut self, at: Vec2, yaw: f64, trying: bool, dt: f64) -> bool {
        let (from, facing) = self.mark;
        let gone = |far: f64| (at - from).length() > far || wrap(yaw - facing).abs() > 0.5;
        if (at - self.first).length() > 3.0 {
            self.count = 0;
        }
        if self.free > 0.0 {
            self.free = (self.free - dt).max(0.0);
            if self.free > 0.0 {
                return false;
            }
            if gone(0.25) || !trying {
                (self.mark, self.since, self.way, self.vain) = ((at, yaw), 0.0, 0, 0);
                return false;
            }
            (self.way, self.vain) = (self.way + 1, self.vain + 1);
        } else {
            self.since += dt;
            if gone(0.45) || !trying {
                (self.mark, self.since) = ((at, yaw), 0.0);
            }
            if self.since < Self::PATIENCE {
                return false;
            }
            if self.count == 0 {
                self.first = at;
            }
            self.count += 1;
        }
        (self.mark, self.since, self.free) = ((at, yaw), 0.0, Self::TRY);
        true
    }

    /// Notices that the way does not get any shorter, however much it moves about.
    fn pace(&mut self, left: f64, dt: f64) {
        self.idle += dt;
        if left < self.least - 0.5 {
            (self.least, self.idle) = (left, 0.0);
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Driver {
    /// On which side it is passing something: 1 left, -1 right, 0 while nothing is in the way.
    side: i32,
    /// The heading it has chosen, for which wanted one, and seconds until it looks again.
    lane: f64,
    asked: f64,
    due: f64,
    /// The step it was last led over.
    step: Option<Vec2>,
    /// Where it has hung on something.
    snags: Vec<Vec2>,
    jam: Jam,
    /// It is letting itself down from where it stood on end.
    steep: bool,
    /// Seconds it has been lying on its back or side, and for which somebody has kept it from going on.
    over: f64,
    kept: f64,
}

impl Driver {
    /// A new order does not cut short what frees it from the last.
    pub fn begin(&mut self) {
        self.step = None;
        self.jam = Jam { free: self.jam.free, way: self.jam.way, ahead: self.jam.ahead, ..Jam::default() };
    }

    /// It does not get any further by itself: somebody has to find another way.
    pub fn stuck(&self) -> bool {
        self.jam.count > 2 || self.jam.vain >= WAYS.len() || self.jam.idle > Jam::CIRCLING
    }

    /// How near it has to come to be there, m. Close by with something in the way is there as well, and so is in front of
    /// somebody who lies there.
    pub fn leeway(&self) -> f64 {
        if self.kept > 0.6 {
            1.5
        } else if self.jam.since > 1.0 {
            0.45
        } else {
            0.15
        }
    }

    /// Drives at `x`, m/s, and turns at `r`, rad/s, as far as the ground allows. `left` is the rest of the way, m, if it drives by
    /// itself: then it also works itself free. With `flips` it sets its own flippers.
    pub fn drive(&mut self, c: &mut Crawler, world: &World, nav: &Nav, [mut x, mut r]: [f64; 2], left: Option<f64>, flips: bool, dt: f64) {
        let real = world.body(c.body).frame();
        let nose = (nav.q * Vec3::X).z;
        let begun = self.jam.watch(real.p.truncate(), nav.yaw(), left.is_some() && (x.abs() > 0.1 || r.abs() > 0.2), dt);
        if let Some(left) = left {
            self.jam.pace(left, dt);
        }
        if begun {
            self.hang(world, c.body, &real, x > 0.05);
        }
        let mut lift = None;
        if left.is_some() && self.jam.free > 0.0 {
            // Backwards, unless something is right behind it, or it stands on its nose with its tail up: then out is ahead.
            let out = if self.jam.ahead || nose < -0.5 { 1.0 } else { -1.0 };
            let ([go, swing], hold) = WAYS[self.jam.way % WAYS.len()];
            (x, r, lift) = (out * go, swing, Some(hold));
        }
        if flips {
            let pace = Self::flip(c, world, x);
            x = x.clamp(-pace, pace);
            c.lift = lift.unwrap_or(c.lift);
            // About to go over backwards, or climbing something that has no top: it lets itself down again.
            self.steep = nose.abs() > if self.steep { 0.35 } else { 0.82 };
            if self.steep || nose > 0.25 && x > 0.0 && walled(world, c.body, &real) {
                x = -0.35 * nose.signum();
            }
        }
        if left.is_some() {
            let may = Self::spare(c, world, &real, [x, r]);
            self.kept = if x != 0.0 && may[0] == 0.0 { self.kept + dt } else { 0.0 };
            [x, r] = may;
        }
        (c.drive, c.turn) = (x, r);
        self.righting(c, world, nav, left.is_some(), flips, dt);
    }

    /// What it may do of what it is about to, a speed in m/s and a turn in rad/s, without coming too close to anybody: all of
    /// it, less of it, only the turn, only the way, or nothing. Away from them it may always go.
    pub fn spare(c: &Crawler, world: &World, real: &Pose, [x, r]: [f64; 2]) -> [f64; 2] {
        let about = Aabb { min: real.p - Vec3::new(1.6, 1.6, 0.3), max: real.p + Vec3::new(1.6, 1.6, 0.5) };
        let people: Vec<&Fixed> = world.fixed_near(&about).into_iter().map(|i| &world.fixed()[i]).filter(|f| f.layer == PERSON).collect();
        if people.is_empty() {
            return [x, r];
        }
        let ends = c.lift.map(|a| WHEELBASE * 0.5 + (FLIPPER * a.cos() + FLIPPER_TIP).max(TRACK_RADIUS));
        let yaw = (real.q * Vec3::X).truncate().to_angle();
        let room = |[x, r]: [f64; 2]| {
            let (half, at) = (0.5 * r * FORESIGHT, real.p.truncate());
            let then = at + Vec2::from_angle(yaw + half) * x * FORESIGHT;
            people.iter().map(|f| gap(then, Vec2::from_angle(yaw + 2.0 * half), ends, f)).fold(f64::INFINITY, f64::min)
        };
        let least = room([0.0; 2]).min(RESPECT) - 0.005;
        let less = [[1.0, 1.0], [0.4, 1.0], [0.0, 1.0], [1.0, 0.0], [0.4, 0.0]].map(|[go, swing]| [x * go, r * swing]);
        less.into_iter().find(|way| room(*way) > least).unwrap_or_default()
    }

    /// Remembers where it hangs, and looks for the way out.
    fn hang(&mut self, world: &World, body: BodyId, real: &Pose, forwards: bool) {
        // Next time it tries the other side.
        (self.side, self.due) = (-self.side, 0.0);
        if forwards {
            if self.snags.len() == SNAGS {
                self.snags.remove(0);
            }
            self.snags.push((real.p + real.q * Vec3::X * NOSE).truncate());
        }
        let [front, rear] = [1.0, -1.0].map(|way| room(world, body, real, way));
        self.jam.ahead = rear < CLEARANCE && front > rear;
    }

    /// Sets the flippers for the ground ahead when driving at `x`, and tells how fast that ground may be taken.
    pub fn flip(c: &mut Crawler, world: &World, x: f64) -> f64 {
        let (lift, pace) = posture(world, c.body, &world.body(c.body).frame(), x);
        c.lift = lift;
        pace
    }

    /// The heading closest to the wanted one along which nothing stands that is too high to climb over, as far as the goal. A
    /// ramp is a way. Along a wall it keeps to the side it has chosen until the direct way is free.
    pub fn around(&mut self, world: &World, body: BodyId, real: &Pose, want: f64, far: f64, dt: f64) -> f64 {
        const TURN: f64 = 0.21;
        // Close enough together that not even a post goes unnoticed; the last two for the room it would like to have.
        const BEAMS: [f64; 5] = [-0.36, -0.18, 0.0, 0.18, 0.36];
        const ROOM: [f64; 2] = [-0.48, 0.48];
        self.due -= dt;
        if self.due > 0.0 && wrap(want - self.asked).abs() < 0.1 {
            return self.lane;
        }
        (self.due, self.asked) = (LOOKS, want);
        let reach = far.min(REACH);
        let (up, here) = (real.q * Vec3::Z, real.p.truncate());
        let look = |yaw: f64| {
            let ahead = Vec2::from_angle(yaw);
            let flat = ahead.extend(0.0);
            let way = (flat - up * flat.dot(up)).normalize_or(flat);
            let wall = |s: f64| {
                let from = |s: f64| real.p + up.cross(way) * s;
                let stands = super::range(world, body, from(s) + up * WALL, way, reach).filter(|h| h.normal.z < RAMP);
                // People want more room than walls do.
                stands.into_iter().chain(super::lying(world, body, from(1.4 * s), way, reach)).map(|h| h.distance).fold(reach, f64::min)
            };
            // Where it has hung before it does not go again.
            let snag = |s: f64| {
                let ways = self.snags.iter().map(|p| *p - here).filter(|to| (to.perp_dot(ahead) + s).abs() < BERTH);
                ways.map(|to| to.dot(ahead)).filter(|along| *along > 0.0).fold(reach, f64::min)
            };
            (BEAMS.iter().map(|s| wall(*s).min(snag(*s))).fold(reach, f64::min), ROOM.iter().map(|s| wall(*s)).fold(reach, f64::min))
        };
        if look(want) == (reach, reach) {
            (self.side, self.lane) = (0, want);
            return want;
        }
        let worth = |turn: i32| {
            let (far, room) = look(want + turn as f64 * TURN);
            far - 0.25 * (1.0 - room.min(far) / reach) - 0.10 * turn.abs() as f64 - if turn * self.side < 0 { 0.6 } else { 0.0 }
        };
        // Of two equal ways it takes the left one.
        let turn = (-11..=11).map(|t| (t, worth(t))).max_by(|a, b| a.1.total_cmp(&b.1).then((-a.0.abs()).cmp(&-b.0.abs())).then(a.0.cmp(&b.0))).map_or(0, |t| t.0);
        if turn != 0 {
            self.side = turn.signum();
        }
        self.lane = want + turn as f64 * TURN;
        self.lane
    }

    /// Where to cross a straight step that the way from `at` to `goal` would meet at a slant or with one track only: a point
    /// in front of it and one behind. That track would scrape along the edge and the robot would hang there.
    pub fn square(&mut self, world: &World, body: BodyId, real: &Pose, at: Vec2, goal: Vec2) -> Option<[Vec2; 2]> {
        const SEES: f64 = 1.5;
        const BEFORE: f64 = 0.8;
        const BEYOND: f64 = 0.7;
        let ray = |from: Vec2, z: f64, way: Vec2, far: f64| world.ray(from.extend(real.p.z + z), way.extend(0.0), far, SOLID, Some(body));
        let here = real.p.truncate();
        let way = (goal - at).try_normalize()?;
        // The face of the step shows below the height of the axles, and nothing above it.
        let meets = |aside: f64| [0.0, -0.05].into_iter().find_map(|z| ray(here + way.perp() * aside, z, way, SEES).filter(|h| h.normal.z.abs() < 0.3));
        let (centre, sides) = (meets(0.0), [meets(0.3), meets(-0.3)]);
        let face = centre.or(sides[0]).or(sides[1])?;
        let (edge, out) = (face.point.truncate(), face.normal.truncate().normalize());
        let known = self.step.is_some_and(|s| (s - edge).length() < 1.5);
        let across = (here + goal - at - edge).dot(-out) > 0.2;
        if known || !across || out.angle_to(-way).abs() < 0.35 && centre.is_some() && sides.iter().all(Option::is_some) {
            return None;
        }
        // Where the edge is as wide as the robot, low enough, and there is room above.
        let fits = |shift: f64| {
            let foot = edge + out.perp() * shift;
            let from = foot + out * BEFORE;
            let side = |s: f64| {
                let p = from + out.perp() * s;
                let straight = ray(p, face.point.z - real.p.z, -out, BEFORE + 0.1).is_some_and(|h| h.normal.truncate().dot(out) > 0.97);
                straight && ray(p, WALL, -out, BEFORE + 0.1).is_none() && ray(p, 0.42, -out, BEFORE + BEYOND).is_none()
            };
            (side(0.36) && side(-0.36)).then_some(foot + at - here)
        };
        let foot = [0.0, 0.3, -0.3, 0.6, -0.6].into_iter().find_map(fits)?;
        self.step = Some(edge);
        Some([foot + out * BEFORE, foot - out * BEYOND])
    }

    /// On its back, it pushes itself over with its flippers. Where it drives by itself it stays there until then: on its back it
    /// would run on into whatever it has just fallen from.
    fn righting(&mut self, c: &mut Crawler, world: &World, nav: &Nav, alone: bool, flips: bool, dt: f64) {
        let (up, nose) = ((nav.q * Vec3::Z).z, (nav.q * Vec3::X).z);
        let begun = self.over > WAIT;
        self.over = if begun && up < 0.75 || up < 0.2 && world.body(c.body).spin.length() < 0.6 { self.over + dt } else { 0.0 };
        // Standing on end against a wall, that only presses it on: then its tracks have to take it down.
        if self.over > WAIT + HEAVE {
            self.over = 0.0;
        }
        c.heave = begun && flips;
        if begun || alone && up < 0.2 && nose.abs() < 0.8 {
            (c.drive, c.turn) = (0.0, 0.0);
        }
        if begun {
            if flips {
                c.lift = [1.5, -1.5];
            }
        }
    }
}

/// Room between somebody and the robot's outline, seen from above, m: at `at`, facing `along`, and reaching as far to its front
/// and to its rear as `ends` tells. Below zero it is upon them.
fn gap(at: Vec2, along: Vec2, ends: [f64; 2], somebody: &Fixed) -> f64 {
    let Fixed { hull, pose, .. } = somebody;
    let lies = (pose.q * Vec3::X).truncate().normalize_or(Vec2::X);
    let between = |n: Vec2| {
        let own = (n.dot(along) * ends[0]).max(-n.dot(along) * ends[1]) + n.dot(along.perp()).abs() * Crawler::WIDTH * 0.5;
        let theirs = (pose.q * hull.support(pose.q.inverse() * -n.extend(0.0))).truncate().dot(n);
        (pose.p.truncate() - at).dot(n) + theirs - own
    };
    [along, along.perp(), lies, lies.perp()].into_iter().flat_map(|n| [between(n), between(-n)]).fold(f64::NEG_INFINITY, f64::max)
}

/// Whether what stands right before it goes on upwards: a wall and not a step or stairs.
fn walled(world: &World, body: BodyId, real: &Pose) -> bool {
    let way = (real.q * Vec3::X).truncate().normalize_or(Vec2::X).extend(0.0);
    let hit = |z: f64| world.ray(real.p + Vec3::Z * z, way, 0.95, SOLID, Some(body)).map(|h| h.distance);
    matches!((hit(0.32), hit(0.55)), (Some(low), Some(high)) if (high - low).abs() < 0.15)
}

/// How far it can see from its middle straight ahead, or straight back with a `way` of -1, m.
fn room(world: &World, body: BodyId, real: &Pose, way: f64) -> f64 {
    const SEES: f64 = 2.0;
    let along = (real.q * Vec3::X).truncate().normalize_or(Vec2::X).extend(0.0) * way;
    let ray = |s: f64| super::range(world, body, real.p + Vec3::Z.cross(along) * s + Vec3::Z * WALL, along, SEES);
    [-0.3, 0.0, 0.3].into_iter().filter_map(ray).filter(|h| h.normal.z < RAMP).map(|h| h.distance).fold(SEES, f64::min)
}

/// Height over its middle up to which something stands in its way that it can climb, or nothing where there is no such thing.
fn rise(world: &World, body: BodyId, real: &Pose, way: Vec3) -> Option<f64> {
    const LEVELS: [f64; 8] = [-0.03, 0.02, 0.07, 0.12, 0.17, 0.22, 0.27, 0.32];
    let side = Vec3::Z.cross(way);
    let up = |s: f64| {
        let stands = |z: &&f64| world.ray(real.p + side * s + Vec3::Z * **z, way, 0.95, SOLID, Some(body)).is_some_and(|h| h.normal.z < 0.6);
        LEVELS.iter().take_while(stands).last().copied()
    };
    [0.0, 0.24, -0.24].into_iter().filter_map(up).filter(|h| *h < WALL).max_by(f64::total_cmp)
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
    if !back && walled(world, body, real) {
        return (FOLDED, 0.3);
    }
    let Some(height) = rise(world, body, real, way) else { return (FOLDED, f64::INFINITY) };
    // The tips come in just above it.
    let over = ((height + FLIPPER_TIP + 0.04) / FLIPPER).clamp(0.2, 0.92).asin();
    // As the nose goes up, the flippers come down on top of the step and lever the rest over it.
    let up = climb.max(0.0);
    (if back { [0.0, over] } else { [over - 2.2 * up, -0.4 * up] }, 0.45)
}
