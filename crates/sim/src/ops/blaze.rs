//! A building on fire as far as the vehicles have found out: which of its sides have been looked at, where the heat is,
//! and from where a robot with a hose can fight it.

use crate::env::stream;
use crate::layer;
use crate::log::Fact;
use crate::sim::Sim;
use crate::site::Standing;
use crate::unit::Unit;
use hd_physics::{Pose, RayHit, Vec2, Vec3};
use serde::Serialize;

/// Seconds a side has to be in the picture before it has been looked at, and the farthest it can be judged from, m.
const LOOK: f64 = 3.0;
const FAR: f64 = 45.0;
/// Weakest fire that stands out in a thermal picture, kW.
const FAINT: f64 = 40.0;
/// How much warmer than the air outside the smoke under a roof is when the roof shows where the fire is, K.
const GLOW: f64 = 45.0;
/// Between which distances a robot fights a fire, m; the radiant heat, kW/m2, and air, C, it may stand in meanwhile.
const REACH: [f64; 2] = [3.5, 14.0];
const FLUX: f64 = 2.5;
const HOT: f64 = 100.0;
/// Height of its nozzle above the ground, m.
const MUZZLE: f64 = 0.36;
/// Water that strikes this close to burning goods helps, m.
const CLOSE: f64 = 0.6;
/// Goods are stored about this far above one another, m, and how far off a thermal picture still shows them, m.
const SHELF: f64 = 1.1;
const OFF: f64 = 0.5;
/// Seconds of water after which a fire has to have become weaker, and to what share. Otherwise the stream does not reach
/// it from there.
const PATIENCE: f64 = 12.0;
const WEAKER: f64 = 0.7;
/// Seconds a robot stands where it was sent before it gives up on hitting the fire from there.
const FIND: f64 = 3.0;
/// How far a robot has to move to try again, m, and for how many seconds. By then the smoke has moved on.
const ELSEWHERE: f64 = 1.5;
const FORGET: f64 = 90.0;

/// What is known about the fire.
#[derive(Clone, Debug)]
pub struct SizeUp {
    /// Index of the building.
    house: usize,
    /// Seconds each side has been in a picture.
    sides: [f64; 4],
    /// For every piece of fuel: where it has been found burning.
    found: Vec<Option<Vec3>>,
    tries: Vec<Try>,
    duds: Vec<Dud>,
}

/// A robot at work on one piece of fuel from one place, and how strongly that burnt when it began.
#[derive(Clone, Copy, Debug)]
struct Try {
    unit: usize,
    fuel: usize,
    from: Vec2,
    since: f64,
    power: f64,
}

/// A place from which a piece of fuel is out of reach, and when that was found out.
#[derive(Clone, Copy, Debug)]
struct Dud {
    fuel: usize,
    from: Vec2,
    time: f64,
}

/// Something burning: how large, m, and how strongly, kW.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Hot {
    pub at: Vec3,
    pub radius: f64,
    pub power: f64,
}

/// How a robot with a hose gets at the fire.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Attack {
    /// What to hit.
    pub at: Vec3,
    /// Where to stand for it, and whether it does.
    pub stand: Vec2,
    pub ready: bool,
}

impl SizeUp {
    pub fn new(house: usize, fuels: usize) -> Self {
        Self { house, sides: [0.0; 4], found: vec![None; fuels], tries: Vec::new(), duds: Vec::new() }
    }
    pub fn house(&self) -> usize {
        self.house
    }
    pub fn sides(&self) -> [bool; 4] {
        self.sides.map(|t| t >= LOOK)
    }
    fn complete(&self) -> bool {
        self.sides().iter().all(|s| *s)
    }

    /// Every piece of goods known to burn, strongest first.
    fn burning(&self, s: &Sim) -> Vec<(usize, Hot)> {
        let known = self.found.iter().zip(&s.fires.fuels).enumerate();
        let mut all: Vec<_> = known.filter_map(|(i, (at, f))| at.map(|at| (i, Hot { at, radius: f.radius, power: f.power }))).collect();
        all.sort_by(|a, b| b.1.power.total_cmp(&a.1.power));
        all
    }

    /// Watches what comes of a robot's work on a fire.
    fn judge(&mut self, k: usize, u: &Unit, sent: Option<Attack>, power: &[f64], time: f64) {
        let from = u.nav.pos.truncate();
        let wet = u.nozzle.as_ref().filter(|n| n.open).and_then(|n| n.on);
        // Standing where it was sent, it still finds something in the way.
        let dry = sent.filter(|a| !a.ready && u.helm.route.is_empty() && (a.stand - from).length() < 0.5).map(|a| a.at);
        let fuel = wet.or(dry).and_then(|on| self.found.iter().position(|f| f.is_some_and(|f| (f - on).length() < 0.3)));
        self.duds.retain(|d| time - d.time < FORGET);
        self.tries.retain(|t| t.unit != k || Some(t.fuel) == fuel && (t.from - from).length() < ELSEWHERE);
        let Some(fuel) = fuel else { return };
        let fresh = Try { unit: k, fuel, from, since: time, power: power[fuel] };
        let Some(i) = self.tries.iter().position(|t| t.unit == k) else { return self.tries.push(fresh) };
        let old = self.tries[i];
        if time - old.since < if wet.is_some() { PATIENCE } else { FIND } {
            return;
        }
        self.tries[i] = fresh;
        if fresh.power > old.power * WEAKER {
            self.duds.push(Dud { fuel, from: old.from, time });
        }
    }

    /// Whether a piece of fuel has lately proved to be out of reach from a place.
    fn vain(&self, fuel: usize, from: Vec2) -> bool {
        self.duds.iter().any(|d| d.fuel == fuel && (d.from - from).length() < ELSEWHERE)
    }

    /// The same as people would tell it: goods that burn side by side are one fire.
    pub fn hot(&self, s: &Sim) -> Vec<Hot> {
        let mut out: Vec<Hot> = Vec::new();
        for (_, h) in self.burning(s) {
            match out.iter_mut().find(|o| (o.at - h.at).length() < 2.6) {
                Some(o) => (o.power, o.radius) = (o.power + h.power, o.radius.max((o.at - h.at).length() + h.radius)),
                None => out.push(h),
            }
        }
        out
    }
}

/// Whether a point is in the picture.
fn framed(u: &Unit, pose: &Pose, p: Vec3) -> bool {
    u.eye.project(pose, p).is_some_and(|q| q.x.abs() < 1.7 && q.y.abs() < 0.95)
}

/// Whether a side of a building can be judged from a camera's place.
fn looks_at(s: &Sim, u: &Unit, pose: &Pose, house: &Standing, side: usize) -> bool {
    let corners = house.outline();
    let (a, b) = (corners[side], corners[(side + 1) % 4]);
    let out = -(b - a).normalize().perp();
    let shows = |t: f64| {
        let p = (a.lerp(b, t) + out * 0.4).extend(house.frame.p.z + 2.5);
        let d = pose.p - p;
        d.length() < FAR && d.truncate().dot(out) > 0.25 * d.length() && framed(u, pose, p) && s.world.clear(pose.p, p, layer::OPAQUE, Some(u.body()))
    };
    [0.2, 0.5, 0.8].into_iter().filter(|t| shows(*t)).count() > 1
}

/// What a camera sees when it looks towards a point that is in its picture.
fn towards(s: &Sim, u: &Unit, pose: &Pose, p: Vec3) -> Option<RayHit> {
    let d = p - pose.p;
    framed(u, pose, p).then(|| s.world.ray(pose.p, d.normalize(), d.length() + 0.5, layer::SOLID, Some(u.body())))?
}

/// Whether a thermal picture shows what is at a place, or on the front of goods there.
fn shows(s: &Sim, u: &Unit, pose: &Pose, at: Vec3, radius: f64) -> bool {
    let free = framed(u, pose, at) && towards(s, u, pose, at).is_none_or(|h| (h.point - at).length() < radius + CLOSE);
    free && s.smoke.as_ref().is_some_and(|m| m.clear(pose.p, at, true) > 0.2)
}

/// Whether a thermal picture shows the roof hot over burning goods.
fn glows(s: &Sim, u: &Unit, pose: &Pose, house: &Standing, at: Vec3) -> bool {
    let roof = at.truncate().extend(house.top() - 0.3);
    let hit = towards(s, u, pose, roof).filter(|h| h.normal.z > 0.5 && (h.point - at).truncate().length() < 1.5);
    hit.is_some_and(|h| s.smoke.as_ref().is_some_and(|m| m.at(h.point - Vec3::Z * 0.7).celsius > s.scenario.weather.celsius + GLOW))
}

/// What the cameras tell about the fire, every `dt` seconds.
pub fn look(s: &mut Sim, dt: f64) {
    let Some(mut known) = s.ops.blaze.take() else { return };
    let house = &s.site.buildings[known.house];
    let done = known.complete();
    let mut news = Vec::new();
    for (k, u) in s.units.iter().enumerate().filter(|(_, u)| u.watching()) {
        let pose = u.eye.pose(&u.frame(&s.world));
        for side in (0..4).filter(|i| known.sides[*i] < LOOK).collect::<Vec<_>>() {
            if looks_at(s, u, &pose, house, side) {
                known.sides[side] += dt;
            }
        }
        if !done && known.complete() {
            news.push((k, Fact::SizedUp { unit: u.id.clone() }));
        }
        if u.eye.thermal {
            let floor = house.frame.p.z;
            for (f, found) in s.fires.fuels.iter().zip(&mut known.found).filter(|(f, _)| f.power > FAINT) {
                if shows(s, u, &pose, f.at, f.radius) {
                    *found = Some(f.at);
                } else if let Some(at) = *found {
                    // Under a hot roof but not at this height: then it is higher up.
                    if (at - f.at).length() > OFF && shows(s, u, &pose, at, f.radius) {
                        *found = Some(at + Vec3::Z * SHELF).filter(|p| p.z < house.top());
                    }
                } else if glows(s, u, &pose, house, f.at) {
                    // How far below the roof it burns does not show.
                    *found = Some(f.at.truncate().extend(floor + 0.6));
                }
                if found.is_some() {
                    news.push((k, Fact::FireFound { unit: u.id.clone() }));
                }
            }
        }
    }
    for (f, found) in s.fires.fuels.iter().zip(&mut known.found) {
        *found = found.filter(|_| f.power > 1.0);
    }
    s.ops.blaze = Some(known);
    for (k, fact) in news {
        let what = if matches!(fact, Fact::SizedUp { .. }) { "sized up" } else { "fire" };
        if s.ops.fresh(what, 0, 0, s.time, f64::INFINITY) {
            s.note(Some(k), fact);
        }
    }
}

/// Works out for every robot with a hose what to hit next and from where.
pub fn attack(s: &mut Sim) {
    if let Some(known) = &mut s.ops.blaze {
        let power: Vec<f64> = s.fires.fuels.iter().map(|f| f.power).collect();
        for (k, u) in s.units.iter().enumerate() {
            known.judge(k, u, s.ops.attacks[k], &power, s.time);
        }
    }
    s.ops.attacks = (0..s.units.len()).map(|k| plan(s, k)).collect();
}

fn plan(s: &Sim, k: usize) -> Option<Attack> {
    let u = &s.units[k];
    let nozzle = u.nozzle.as_ref().filter(|_| u.harm.is_none())?;
    let known = s.ops.blaze.as_ref()?;
    let fires = known.burning(s);
    if fires.is_empty() {
        return None;
    }
    let smoke = s.smoke.as_ref()?;
    let bearable = |p: Vec3| s.fires.flux(p) < FLUX && smoke.at(p).celsius < HOT;
    let frame = u.frame(&s.world);
    let (muzzle, eye) = (nozzle.muzzle(&frame).0, u.eye.pose(&frame).p);
    let strikes = |from: Vec3, f: &Hot| {
        let d = f.at - from;
        let flat = d.truncate();
        let hits = |pitch: f64| {
            let way = (flat.normalize() * pitch.cos()).extend(pitch.sin());
            stream::trace(&s.world, from, way, Some(u.body())).1.is_some_and(|p| (p - f.at).length() < f.radius + CLOSE)
        };
        (REACH[0]..REACH[1]).contains(&d.length()) && stream::elevate(flat.length(), d.z).is_some_and(hits)
    };
    // Only what the camera shows is hit for sure: the stream is steered by eye.
    let shows = |from: Vec3, f: &Hot| {
        let d = f.at - from;
        let free = s.world.ray(from, d.normalize(), d.length(), layer::SOLID, Some(u.body())).is_none_or(|h| (h.point - f.at).length() < f.radius + CLOSE);
        free && smoke.clear(from, f.at, true) > 0.2
    };
    let here = u.nav.pos.truncate();
    if bearable(muzzle) {
        // What it is putting out it puts out before it turns to the next.
        let serves = |(i, f): &&(usize, Hot)| !known.vain(*i, here) && shows(eye, f) && strikes(muzzle, f);
        let busy = fires.iter().find(|f| nozzle.open && nozzle.on.is_some_and(|on| (f.1.at - on).length() < 0.3) && serves(f));
        if let Some((_, f)) = busy.or_else(|| fires.iter().find(serves)) {
            return Some(Attack { at: f.at, stand: here, ready: true });
        }
    }
    let stands = s.twin.reachable(here, 120.0, s.water.as_ref(), |p| s.blocked(p));
    fires.iter().take(4).find_map(|(i, f)| {
        let worth = |(p, cost): &(Vec2, f64)| cost + ((*p - f.at.truncate()).length() - 7.0).abs();
        let mut near: Vec<_> = stands.iter().filter(|(p, _)| (*p - f.at.truncate()).length() < REACH[1]).collect();
        near.sort_by(|a, b| worth(a).total_cmp(&worth(b)));
        // Not through a gap that has to be met to the inch.
        let wide = |p: Vec3| {
            let aside = ((f.at - p).truncate().normalize_or_zero().perp() * 0.3).extend(eye.z - muzzle.z);
            [aside, aside * Vec3::new(-1.0, -1.0, 1.0)].into_iter().all(|a| shows(p + a, f)) && strikes(p, f)
        };
        let mut from = near.into_iter().map(|c| c.0.extend(s.footing(c.0) + MUZZLE));
        let stand = from.find(|p| !known.vain(*i, p.truncate()) && bearable(*p) && wide(*p))?.truncate();
        Some(Attack { at: f.at, stand, ready: false })
    })
}
