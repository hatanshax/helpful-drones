//! Takes a practical test the way a good pupil does: with the sticks and nothing else. What it knows about the course is
//! what the examiner says and shows.

use hd_sim::exam::Task;
use hd_sim::order::Order;
use hd_sim::physics::{Vec2, Vec3, wrap};
use hd_sim::unit::{Hands, Model};
use hd_sim::vehicle::Mode;
use hd_sim::view::{Board, TrialView, UnitView};
use std::f64::consts::{FRAC_PI_2, TAU};

/// Along straight lines and round circles, m/s.
const PACE: f64 = 1.1;
const ROUND: f64 = 0.85;
/// On tracks: on flat ground, where it is steep, and backwards.
const DRIVE: f64 = 0.9;
const CLIMB: f64 = 0.5;
const BACK: f64 = 0.6;
/// On the water.
const SAIL: f64 = 1.9;

/// Seconds of pushing in vain after which a robot backs off, and for how long.
const VAIN: f64 = 2.5;
const RETREAT: f64 = 1.6;

/// A vehicle that is supposed to move and does not.
#[derive(Default)]
pub struct Drill {
    time: f64,
    /// Seconds it has pushed in vain; below zero while backing off.
    vain: f64,
    tries: u32,
}

impl Drill {
    /// What to do next. Ask ten times a second.
    pub fn orders(&mut self, board: &Board) -> Vec<Order> {
        let Some(t) = board.trial.as_ref().filter(|t| t.verdict.is_none()) else { return Vec::new() };
        let Some(u) = board.units.iter().find(|u| u.id == t.unit) else { return Vec::new() };
        if !u.checked {
            return vec![Order::Check { unit: u.id.clone() }];
        }
        let mut out = Vec::new();
        let mut hands = match u.model {
            Model::Hexa | Model::Quad => fly(u, t),
            Model::Crawler => {
                look(u, t, &mut out);
                drive(u, t)
            }
            Model::Boat => sail(u, t),
        };
        if u.model == Model::Crawler {
            self.free(u, board.time, &mut hands);
        }
        out.push(Order::Hands { unit: u.id.clone(), hands });
        out
    }

    /// Wedged: back off, a little to one side, then to the other, and try again.
    fn free(&mut self, u: &UnitView, time: f64, hands: &mut Hands) {
        let dt = time - std::mem::replace(&mut self.time, time);
        let pushing = hands.x.abs() > 0.15 || hands.r.abs() > 0.25;
        self.vain = if self.vain < 0.0 || pushing && u.speed < 0.05 { self.vain + dt } else { 0.0 };
        if self.vain > VAIN {
            (self.vain, self.tries) = (-RETREAT, self.tries + 1);
        }
        if self.vain < 0.0 {
            *hands = Hands { x: -0.35 * hands.x.signum(), r: if self.tries.is_multiple_of(2) { 0.25 } else { -0.25 }, ..Hands::default() };
        }
    }
}

fn nose(u: &UnitView) -> f64 {
    FRAC_PI_2 - u.heading.to_radians()
}

fn fly(u: &UnitView, t: &TrialView) -> Hands {
    let (at, flat) = (u.at, u.at.truncate());
    let from = t.from.unwrap_or(Vec3::new(at.x, at.y, at.z - u.home.z));
    let north = FRAC_PI_2;
    // Where to be, how fast to be moving there, m/s, and how to lean into a bend, m/s2.
    let (mut goal, mut flow, mut bend) = (from, Vec2::ZERO, Vec2::ZERO);
    // Where to look, and how fast that changes, rad/s.
    let (mut face, mut swing) = (nose(u), 0.0);
    match &t.task {
        Task::Hover { at, .. } => (goal, face) = (*at, north),
        Task::Line { to, heading, .. } => {
            let d = *to - from;
            let (long, way) = (d.truncate().length().max(0.01), d.truncate().normalize_or_zero());
            face = heading.map_or(way.to_angle(), |h| FRAC_PI_2 - h.to_radians());
            let done = (flat - from.truncate()).dot(way).clamp(0.0, long);
            goal = from + d * (done / long);
            // First the nose, then the way.
            if wrap(face - nose(u)).abs() < 0.12 || done > 0.5 {
                flow = way * PACE.min(0.25 + 0.9 * (long - done));
                goal = if long - done < 0.35 { *to } else { goal };
            }
        }
        Task::Arc { centre, radius, height, .. } => {
            let out = (flat - *centre).normalize_or(Vec2::X);
            let way = out.perp() * radius.signum();
            goal = (*centre + out * radius.abs()).extend(*height);
            (face, swing) = (way.to_angle(), ROUND / radius);
            // The nose goes round with the circle from the start, and the way begins once it does.
            let set = wrap(face - nose(u)).abs() < 0.35;
            (flow, bend) = if set { (way * ROUND, -out * ROUND * ROUND / radius.abs()) } else { (Vec2::ZERO, Vec2::ZERO) };
        }
        // Whatever way it still has on, it first loses that.
        Task::Halt { .. } if u.speed > 0.35 => goal = flat.extend(from.z),
        Task::Halt { .. } => {}
        Task::Spin { at, turns, seconds } => (goal, swing) = (*at, turns.signum() * TAU / seconds),
        Task::Land { at } => goal = at.extend(-1.0),
        _ => {}
    }
    let rates = &u.rates;
    let climb = match &t.task {
        // The last metre with the stick all the way down: that is what says "land" to the machine.
        Task::Land { .. } if at.z - u.home.z < 0.9 => -rates.sink,
        Task::Land { .. } => -0.6,
        // A push on the stick starts the motors.
        _ if u.mode == Some(Mode::Off) => return Hands { z: 1.0, ..Hands::default() },
        _ => (1.1 * (u.home.z + goal.z - at.z)).clamp(-0.9, 1.1),
    };
    let speed = flow + (0.9 * (goal.truncate() - flat)).clamp_length_max(1.0);
    let push = match u.mode {
        Some(Mode::Attitude) => (1.7 * (speed - u.velocity.truncate()) + bend) / rates.lean,
        _ => (speed + 0.25 * bend) / rates.speed,
    }
    .clamp_length_max(1.0);
    let ahead = Vec2::from_angle(nose(u));
    let turn = swing + (1.3 * wrap(face - nose(u))).clamp(-0.6, 0.6);
    Hands { x: push.dot(ahead), y: push.dot(-ahead.perp()), z: climb / if climb > 0.0 { rates.climb } else { rates.sink }, r: (-turn / rates.turn).clamp(-1.0, 1.0) }
}

/// Lamp and camera, where there is something to read.
fn look(u: &UnitView, t: &TrialView, out: &mut Vec<Order>) {
    let sign = match &t.task {
        Task::Read { at, .. } => Some(*at + Vec3::Z * t.datum),
        _ => None,
    };
    if u.lamp != sign.is_some() {
        out.push(Order::Lamp { unit: u.id.clone(), on: sign.is_some() });
    }
    if u.camera.on.is_some() != sign.is_some() {
        out.push(Order::Track { unit: u.id.clone(), at: sign });
    }
}

fn drive(u: &UnitView, t: &TrialView) -> Hands {
    let (goal, near) = match &t.task {
        Task::Gate { at, .. } => (*at, 0.0),
        Task::Stay { at, radius, .. } => (*at, 0.3 * radius),
        Task::Read { at, within } => (at.truncate(), within - 1.6),
        _ => return Hands::default(),
    };
    let to = goal - u.at.truncate();
    if to.length() < near {
        return Hands::default();
    }
    let mut off = wrap(to.to_angle() - nose(u));
    // Under a roof its position drifts, but not its compass.
    let lost = u.doubt > 0.3;
    let steep = u.pitch.abs().max(u.roll.abs()) > 0.12;
    let mut speed = if steep { CLIMB } else { DRIVE };
    // Out of a dead end backwards.
    if off.abs() > 2.6 {
        (off, speed) = (wrap(off + TAU / 2.0), -BACK);
        if let Some(from) = t.from.filter(|_| lost) {
            off = wrap((from.truncate() - goal).to_angle() - nose(u));
        }
    }
    speed *= (1.0 - off.abs() / 0.6).max(0.0);
    Hands { x: speed / u.rates.speed, r: (-1.8 * off / u.rates.turn).clamp(-0.6, 0.6), ..Hands::default() }
}

fn sail(u: &UnitView, t: &TrialView) -> Hands {
    let at = u.at.truncate();
    let ahead = Vec2::from_angle(nose(u));
    let way = u.velocity.truncate().dot(ahead);
    // Clear of the last gate first: a stern swings out.
    let last = t.from.map_or(Vec2::INFINITY, |f| at - f.truncate());
    let (bow, speed) = match &t.task {
        _ if way > 0.8 && last.length() < 6.0 && last.dot(ahead) < 2.0 => (nose(u), SAIL),
        Task::Gate { at: gate, .. } => {
            // Square through the middle, not just up to it.
            let from = t.from.map_or(at, |f| f.truncate());
            let through = (*gate - from).normalize_or(ahead);
            let to = *gate + through * 4.0 - at;
            (to.to_angle(), SAIL)
        }
        Task::Stay { at: spot, radius, clear, .. } => {
            let to = *spot - at;
            // Beside what is in the middle, if there is anything.
            let to = to - to.normalize_or_zero() * if *clear > 0.0 { 0.5 * (clear + radius) } else { 0.0 };
            if to.length() > 5.0 {
                (to.to_angle(), (0.30 * to.length()).min(SAIL))
            } else {
                // Bow into the wind, which then holds the boat against its own thrust.
                let wind = FRAC_PI_2 - u.from.to_radians();
                let into = Vec2::from_angle(wind);
                (wind + (0.35 * into.perp_dot(to)).clamp(-0.7, 0.7), (0.35 * to.dot(ahead)).clamp(-0.6, 0.8))
            }
        }
        _ => return Hands::default(),
    };
    let off = wrap(bow - nose(u));
    let speed = speed * (1.0 - off.abs() / 1.6).max(0.0);
    let x = 0.22 * speed + 0.35 * (speed - way) + 0.004 * u.wind * u.wind;
    Hands { x: x.clamp(-0.6, 0.8), r: (-0.9 * off).clamp(-0.7, 0.7), ..Hands::default() }
}
