//! The boat's judgement a few seconds ahead: pictures where each heading and throttle would take it in this
//! current, past everything in range, and picks the one that ends nearest to where it wants to be.

use super::boat::{BEAM, LENGTH};
use crate::env::Water;
use crate::layer::SOLID;
use hd_physics::{BodyId, Hull, Pose, Quat, Vec2, Vec3, World, aside, wrap};
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

const BEAMS: usize = 80;
/// Where its rangefinders look along: just below the keel and over the waterline, then at the height of what stands on deck, people
/// and the mast, m.
const MARKS: [&[f64]; 2] = [&[-0.30, 0.18], &[0.55, 0.75, 0.95, 1.15, 1.35, 1.55, 1.65]];
/// Farthest it ranges, m beyond the hull.
const RANGE: f64 = 9.0;
/// How far ahead it looks, s, and in how many steps.
pub const OUTLOOK: f64 = 3.6;
const STEPS: usize = 9;
/// Seconds for which a plan keeps its heading. From then on it makes for the aim again: round something and back into the lane.
const SWERVE: f64 = 1.5;
/// Seconds between two looks around.
const BLINK: f64 = 0.2;
const HEADINGS: usize = 24;
/// The boat as two discs along the keel: their offset, and their radius for the hull and for what stands on it, m.
const DISC: (f64, [f64; 2]) = (0.62, [0.74, 0.60]);
/// The farthest from the middle of the boat that somebody can climb in, whichever way it points, m.
const REACH: f64 = 2.35;
/// Room it wants to either side on its way round a corner, m.
const ASIDE: f64 = 0.25;
/// How fast it goes backwards, m/s.
const ASTERN: f64 = 0.9;
/// Near enough to a place to rest there, m, and the current in which it has to point upstream for that, m/s.
const REST: (f64, f64) = (0.7, 0.4);

/// Where to go: a point, and the direction of the lane that leads through it unless it is the end.
#[derive(Clone, Copy, Debug)]
pub struct Aim {
    pub at: Vec2,
    pub lane: Option<Vec2>,
    /// Most speed over ground, m/s.
    pub limit: f64,
    /// How much it matters whether anything is touched on the way, from 0 to 1.
    pub care: f64,
}

impl Aim {
    /// How far off a place is. Leaving the lane weighs more than falling behind in it.
    fn miss(&self, p: Vec2) -> f64 {
        let to = self.at - p;
        match self.lane {
            Some(lane) => 0.7 * to.dot(lane).abs() + 1.8 * to.perp_dot(lane).abs(),
            None => to.length(),
        }
    }
}

/// How the boat moves right now.
#[derive(Clone, Copy, Debug)]
pub struct Motion {
    pub at: Vec2,
    pub yaw: f64,
    /// Over ground, m/s.
    pub vel: Vec2,
    /// Current under the hull.
    pub flow: Vec2,
    /// The most it makes through the water, m/s.
    pub pace: f64,
    /// How fast it turns, rad/s, and how quickly that changes, rad/s².
    pub spin: f64,
    pub swing: f64,
    /// Seconds in which it loses most of its way sideways through the water.
    pub skid: f64,
}

/// How fast to turn towards a heading that is `off`, so that the turn also ends there.
pub fn turn(off: f64, swing: f64) -> f64 {
    (2.0 * off.abs()).min((1.2 * swing * off.abs()).sqrt()).min(1.2).copysign(off)
}

#[derive(Clone, Debug, Default)]
pub struct Coxswain {
    /// What the last scan hit, and the least distance from it to the discs' centres.
    marks: Vec<(Vec2, f64)>,
    /// Where the boat expects to be over the next seconds.
    pub wake: Vec<Vec2>,
    /// Heading to turn to and speed to make through the water.
    choice: (f64, f64),
    due: f64,
}

/// Where to lie within reach of a place, the best first: clear, deep water under the open sky for the whole boat and a way
/// out of it, rather below it in the stream, where nothing is pressed against anything. As near as `near`, or a little
/// farther out.
pub fn berths(world: &World, water: &Water, to: Vec2, near: f64, from: Vec2) -> Vec<Vec2> {
    // The hull, and what stands on it: eaves hang low over a flood, and balconies.
    let hull = Arc::new(Hull::cuboid(Vec3::new(0.5 * LENGTH + 0.1, 0.5 * BEAM + 0.1, 0.45)));
    let deck = Arc::new(Hull::cuboid(Vec3::new(1.0, DISC.1[1] + 0.05, 0.35)));
    let mast = Arc::new(Hull::cuboid(Vec3::new(0.35, 0.35, 0.30)));
    let clear = |at: Vec2, yaw: f64| {
        let fits = |shape: &Arc<Hull>, z: f64| !world.blocked(shape, &Pose { p: at.extend(z), q: Quat::from_rotation_z(yaw) }, SOLID);
        water.at(at).is_some_and(|w| w.depth > 0.6 && fits(&hull, w.level) && fits(&deck, w.level + 0.75) && fits(&mast, w.level + 1.40))
    };
    // A flooded room is no berth, however roomy.
    let sky = |at: Vec2| water.at(at).is_some_and(|w| world.clear(at.extend(w.level + 0.5), at.extend(w.level + 60.0), SOLID, None));
    let flow = water.at(to).map_or(Vec2::ZERO, |w| w.flow);
    let mut spots: Vec<(Vec2, f64)> = (0..16)
        .flat_map(|k| [0.0, 0.6, 1.0].map(|s| (way(TAU * k as f64 / 16.0), near + (REACH - near).max(0.0) * s)))
        .filter(|(out, r)| {
            let yaw = if flow.length() > REST.1 { (-flow).to_angle() } else { out.to_angle() + FRAC_PI_2 };
            sky(to + *out * *r) && [0.0, 1.2, 2.4].iter().all(|on| clear(to + *out * (r + on), yaw))
        })
        .map(|(out, r)| (to + out * r, 0.5 * (to + out * r - from).length() - 1.5 * flow.clamp_length_max(1.5).dot(out) + 2.0 * (r - near)))
        .collect();
    spots.sort_by(|a, b| a.1.total_cmp(&b.1));
    spots.into_iter().map(|(at, _)| at).collect()
}

/// Whether the boat passes straight from one place to another.
pub fn lane(world: &World, water: &Water, from: Vec2, to: Vec2) -> bool {
    let side = (to - from).normalize_or(Vec2::X).perp();
    let level = water.at(from).map_or(0.0, |w| w.level);
    let free = |z: f64, aside: f64| world.clear((from + side * aside).extend(level + z), (to + side * aside).extend(level + z), SOLID, None);
    MARKS.iter().zip([0.5 * BEAM + 0.1, DISC.1[1]]).all(|(marks, wide)| marks.iter().all(|z| [-wide, 0.0, wide].iter().all(|s| free(*z, *s))))
}

fn way(yaw: f64) -> Vec2 {
    Vec2::new(yaw.cos(), yaw.sin())
}

impl Coxswain {
    /// Heading and speed through the water that serve the aim best. `chart` is the flood model on the shared map: it tells
    /// how the current ahead differs from the one felt under the hull.
    pub fn steer(&mut self, world: &World, body: BodyId, now: Motion, chart: Option<&Water>, aim: Aim, dt: f64) -> (f64, f64) {
        self.due -= dt;
        if self.due <= 0.0 {
            self.due = BLINK;
            self.scan(world, body, now.at);
            let model = |p: Vec2| chart.and_then(|w| w.at(p)).map(|h| h.flow);
            let off = model(now.at).map_or(Vec2::ZERO, |f| now.flow - f);
            self.decide(now, &|p| model(p).map_or(now.flow, |f| f + off), aim);
        }
        self.choice
    }

    /// Ranges for walls, eaves, cars, poles and people. The marks are kept relative to where the boat believes it is.
    fn scan(&mut self, world: &World, body: BodyId, at: Vec2) {
        let from = world.body(body).frame().p;
        self.marks.clear();
        for k in 0..BEAMS {
            let way = way(TAU * k as f64 / BEAMS as f64);
            let nearest = |z: f64| super::range(world, body, from + Vec3::Z * z, way.extend(0.0), RANGE).map_or(f64::INFINITY, |h| h.distance);
            let [low, high] = MARKS.map(|marks| marks.iter().map(|z| nearest(*z)).fold(f64::INFINITY, f64::min));
            // What overhangs counts where it reaches out beyond what stands below it.
            let seen = [(low, DISC.1[0]), (if high < low { high } else { f64::INFINITY }, DISC.1[1])];
            self.marks.extend(seen.into_iter().filter(|(d, _)| d.is_finite()).map(|(d, r)| (at + way * d, r)));
        }
    }

    fn decide(&mut self, now: Motion, stream: &dyn Fn(Vec2) -> Vec2, aim: Aim) {
        let to = aim.at - now.at;
        let ahead = to.y.atan2(to.x);
        let turns = (0..HEADINGS).map(|k| ahead + TAU * k as f64 / HEADINGS as f64);
        let mut plans: Vec<(f64, f64)> = turns.flat_map(|yaw| [0.3, 0.65, 1.0].map(|s| (yaw, s * now.pace))).collect();
        plans.extend([(now.yaw, 0.0), (now.yaw, -ASTERN), (now.yaw + 0.4, -ASTERN), (now.yaw - 0.4, -ASTERN), self.choice]);
        // Straight there at a steady pace, allowing for the current: what serves when nothing is in the way.
        for pace in [OUTLOOK, 0.6 * OUTLOOK] {
            let through = (to / pace).clamp_length_max(aim.limit) - now.flow;
            let (yaw, speed) = (if through.length() > 0.22 { through.y.atan2(through.x) } else { now.yaw }, through.length().min(now.pace));
            // And a little to either side of that, past a corner.
            plans.extend([0.0, 0.08, -0.08, 0.16, -0.16].map(|aside| (yaw + aside, speed)));
            // Or stern first, where there is no room to turn.
            plans.push((yaw + PI, -speed.min(ASTERN)));
        }
        // Once there it lies still rather than chase every half metre: bow into the current if there is one, and so far
        // aside that the stream itself carries it onto the spot.
        let rest = (aim.lane.is_none() && to.length() < REST.0).then(|| {
            let through = to * (2.0 / OUTLOOK) - now.flow;
            let yaw = if now.flow.length() > REST.1 { through.to_angle() } else { now.yaw };
            (yaw, through.dot(way(yaw)).clamp(-0.6, now.pace))
        });
        plans.extend(rest);
        let mut best = f64::INFINITY;
        let mut path = [Vec2::ZERO; STEPS];
        for plan in plans {
            let cost = self.weigh(now, stream, plan, aim, &mut path);
            // Changing one's mind has to pay.
            let cost = cost + if rest == Some(plan) { -0.8 } else { 0.25 * wrap(plan.0 - self.choice.0).abs().min(1.0) };
            if cost < best {
                best = cost;
                self.wake.clear();
                self.wake.extend(path);
                self.choice = plan;
            }
        }
    }

    /// Plays one plan forward and says how badly it ends.
    fn weigh(&self, now: Motion, stream: &dyn Fn(Vec2) -> Vec2, (mut heading, speed): (f64, f64), aim: Aim, path: &mut [Vec2; STEPS]) -> f64 {
        let dt = OUTLOOK / STEPS as f64;
        let swerves = aim.lane.is_some() && speed > 0.0;
        let (mut at, mut yaw, mut spin) = (now.at, now.yaw, now.spin);
        let (mut through, mut flow) = (now.vel - now.flow, now.flow);
        // Already touching something, only pressing on into it counts as a new collision.
        let touching = self.room(at, yaw).min(0.0) - 0.03;
        // Coming alongside is done slowly and close; at speed it wants more room.
        let there = aim.lane.is_none() && (aim.at - now.at).length() < REST.0;
        let (mut worst, mut sum, mut fast) = (0.0_f64, 0.0, 0.0_f64);
        for (k, spot) in path.iter_mut().enumerate() {
            let t = dt * (k + 1) as f64;
            // The hull lags behind a stream that changes, and skids on in a turn.
            let felt = std::mem::replace(&mut flow, stream(at));
            through -= flow - felt;
            let to = aim.at - at;
            if swerves && t > SWERVE && to.length() > 1.5 {
                heading = to.to_angle() - (to.normalize().perp().dot(flow) / speed.max(0.3)).clamp(-1.0, 1.0).asin();
            }
            let off = wrap(heading - yaw);
            spin += ((turn(off, now.swing) - spin) * 0.85).clamp(-now.swing * dt, now.swing * dt);
            yaw += spin * dt;
            let bow = way(yaw);
            let pull = if speed < 0.0 { speed } else { speed * off.cos().max(0.0) };
            let (along, aside) = (through.dot(bow), through.dot(bow.perp()));
            through = bow * (along + (pull - along) * 0.32) + bow.perp() * aside * (-dt / now.skid).exp();
            let vel = flow + through;
            at += vel * dt;
            *spot = at;
            let pace = vel.length();
            fast = fast.max(pace);
            let room = self.room(at, yaw);
            let (berth, close) = if there { (0.1, 0.0) } else { (0.2 + 0.16 * pace, 0.9 * pace) };
            // Touching is bad, touching soon is worse, and shaving past is not nice either.
            let harm = if room < touching { 12.0 - 5.0 * t / OUTLOOK } else { 1.6 * (1.0 - room / berth).clamp(0.0, 1.5) + close * (1.0 - room / ASIDE).clamp(0.0, 1.0) };
            worst = worst.max(harm);
            sum += harm;
        }
        aim.miss(at) + aim.care * (0.6 * worst + sum / STEPS as f64) + 1.5 * (fast - aim.limit - 0.3).max(0.0) + 0.05 * speed.abs()
    }

    /// Whether nothing it has seen stands too near the straight way to a place. What it already lies beside does not count,
    /// nor does the rest of the same wall.
    pub fn open(&self, from: Vec2, to: Vec2) -> bool {
        let beside = self.marks.iter().map(|(m, _)| (*m - from).length()).fold(f64::INFINITY, f64::min).max(0.5 * BEAM);
        self.marks.iter().all(|(m, r)| {
            let gap = aside(*m, from, to);
            gap > (r + ASIDE).min(beside - 0.1) || gap > (*m - from).length() - 0.1
        })
    }

    /// Clear water around the hull, m.
    fn room(&self, at: Vec2, yaw: f64) -> f64 {
        let (bow, stern) = (at + way(yaw) * DISC.0, at - way(yaw) * DISC.0);
        self.marks.iter().map(|(m, r)| (*m - bow).length_squared().min((*m - stern).length_squared()).sqrt() - r).fold(f64::INFINITY, f64::min)
    }
}
