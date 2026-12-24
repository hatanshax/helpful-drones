//! Cameras on gimbals, and what can be recognised through them.

use crate::rng::Rng;
use hd_physics::{BodyId, Mat3, Pose, Quat, Vec2, Vec3, World, power, wrap};
use serde::Serialize;

/// Lines in the transmitted picture.
pub const LINES: f64 = 1080.0;

#[derive(Clone, Debug)]
pub struct Eye {
    /// In the vehicle's frame.
    pub mount: Vec3,
    /// Relative to the vehicle's nose, left positive.
    pub yaw: f64,
    /// Relative to the horizon (stabilised) or to the vehicle.
    pub pitch: f64,
    /// Vertical field of view.
    pub fov: f64,
    pub stable: bool,
    pub thermal: bool,
    /// Where the operator wants it.
    pub want: (f64, f64, f64),
    /// Keeps turning at this rate, rad/s, to look all round.
    pub pan: f64,
    pub fov_range: (f64, f64),
    pub pitch_range: (f64, f64),
    turn: f64,
}

impl Eye {
    pub fn new(mount: Vec3, stable: bool, fov_range: (f64, f64), pitch_range: (f64, f64)) -> Self {
        let fov = fov_range.1;
        Self { mount, yaw: 0.0, pitch: -0.2, fov, stable, thermal: false, want: (0.0, -0.2, fov), pan: 0.0, fov_range, pitch_range, turn: 1.6 }
    }

    pub fn aim(&mut self, yaw: f64, pitch: f64, fov: f64) {
        self.want = (wrap(yaw), pitch.clamp(self.pitch_range.0, self.pitch_range.1), fov.clamp(self.fov_range.0, self.fov_range.1));
    }

    /// Aims at a place, as seen from where the vehicle believes to be.
    pub fn face(&mut self, body: &Pose, goal: Vec3) {
        let d = goal - body.point(self.mount);
        let nose = body.q * Vec3::X;
        let d = if self.stable { Quat::from_rotation_z(-nose.y.atan2(nose.x)) * d } else { body.q.inverse() * d };
        self.aim(d.y.atan2(d.x), d.z.atan2(d.truncate().length()), self.want.2);
    }

    pub fn step(&mut self, dt: f64) {
        let step = self.turn * dt;
        if self.pan != 0.0 {
            self.want.0 = wrap(self.yaw + self.pan.clamp(-self.turn, self.turn) * dt);
        }
        self.yaw = wrap(self.yaw + wrap(self.want.0 - self.yaw).clamp(-step, step));
        self.pitch += (self.want.1 - self.pitch).clamp(-step, step);
        self.fov *= (self.want.2 / self.fov).clamp(1.0 - 2.0 * dt, 1.0 + 2.0 * dt);
    }

    /// Whether it has turned and zoomed to where it was sent.
    pub fn settled(&self) -> bool {
        wrap(self.want.0 - self.yaw).abs() < 0.05 && (self.want.1 - self.pitch).abs() < 0.05 && (self.want.2 / self.fov - 1.0).abs() < 0.1
    }

    /// Optical centre and axes: x forward, y left, z up.
    pub fn pose(&self, body: &Pose) -> Pose {
        let at = body.point(self.mount);
        let look = Quat::from_rotation_z(self.yaw) * Quat::from_rotation_y(-self.pitch);
        if !self.stable {
            return Pose::new(at, body.q * look);
        }
        let nose = body.q * Vec3::X;
        let heading = nose.y.atan2(nose.x);
        Pose::new(at, Quat::from_rotation_z(heading) * look)
    }

    pub fn zoom(&self) -> f64 {
        (self.fov_range.1 * 0.5).tan() / (self.fov * 0.5).tan()
    }

    /// Picture coordinates of a point: right and up, one at the upper edge. `None` behind the camera.
    pub fn project(&self, eye: &Pose, p: Vec3) -> Option<Vec2> {
        let l = eye.inv_point(p);
        let k = (self.fov * 0.5).tan();
        (l.x > 0.05).then(|| Vec2::new(-l.y, l.z) / (l.x * k))
    }

    /// Direction through a picture coordinate.
    pub fn ray(&self, eye: &Pose, at: Vec2) -> Vec3 {
        let k = (self.fov * 0.5).tan();
        eye.q * Vec3::new(1.0, -at.x * k, at.y * k).normalize()
    }
}

/// Something the picture shows, or seems to.
#[derive(Clone, Debug, Serialize)]
pub struct Sighting {
    /// Index of the person, or `None` for a false alarm.
    #[serde(skip)]
    pub person: Option<usize>,
    pub at: Vec3,
    /// Left, bottom, right, top in picture coordinates.
    pub frame: [f64; 4],
    pub confidence: f64,
    /// Whether it is somebody who has been found already, as far as the map tells.
    pub known: bool,
}

/// A body to look for.
#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub at: Vec3,
    /// Long axis of the body.
    pub axis: Vec3,
    pub length: f64,
    /// Moving arms draw the eye.
    pub lively: bool,
}

/// How sure a detector has to be before it shows anything at all.
pub const FAINT: f64 = 0.28;

/// How surely a detector recognises a person this many lines long in the picture. Johnson's criterion: about a dozen
/// lines to recognise somebody, fewer by heat or movement.
pub fn notice(pixels: f64, thermal: bool, lively: bool) -> f64 {
    let need = if thermal {
        9.0
    } else if lively {
        14.0
    } else {
        20.0
    };
    1.0 - (-power(pixels / need, 2) * 0.7).exp()
}

/// Chance per second-long look that a detector recognises a target, from its size in the picture,
/// how much of it is uncovered, and how much the air dims it.
pub fn recognise(world: &World, eye: &Eye, pose: &Pose, me: BodyId, target: &Target, clear: impl Fn(Vec3, Vec3) -> f64) -> Option<(f64, [f64; 4])> {
    let middle = target.at + target.axis * target.length * 0.5;
    let far = (middle - pose.p).length();
    if far > 400.0 {
        return None;
    }
    let (mut lo, mut hi) = (Vec2::INFINITY, Vec2::NEG_INFINITY);
    let (mut seen, mut total) = (0, 0);
    let side = hd_physics::tangents(target.axis);
    let walls = if eye.thermal { crate::layer::SOLID } else { crate::layer::OPAQUE } | crate::layer::FOLIAGE;
    for i in 0..5 {
        let p = target.at + target.axis * target.length * (0.08 + 0.21 * i as f64) + Vec3::Z * 0.12;
        for (way, r) in [(side.0, 0.18), (side.0, -0.18), (side.1, 0.18)] {
            let q = eye.project(pose, p + way * r)?;
            lo = lo.min(q);
            hi = hi.max(q);
        }
        total += 1;
        seen += world.clear(pose.p, p, walls, Some(me)) as u32;
    }
    let wide = 16.0 / 9.0;
    if hi.x < -wide || lo.x > wide || hi.y < -1.0 || lo.y > 1.0 || seen == 0 {
        return None;
    }
    let size = notice((hi - lo).max_element() * 0.5 * LINES, eye.thermal, target.lively);
    let open = seen as f64 / total as f64;
    let score = size * open.powf(0.6) * clear(pose.p, middle);
    Some((score, [lo.x, lo.y, hi.x, hi.y]))
}

/// Keeps detections steady over time and adds the odd mistake.
#[derive(Clone, Debug)]
pub struct Watch {
    pub sightings: Vec<Sighting>,
    /// Evidence per person, 0 to 1.
    evidence: Vec<f64>,
    ghost: Option<(Vec3, f64)>,
    rng: Rng,
}

impl Watch {
    pub fn new(seed: u64, who: &str) -> Self {
        Self { sightings: Vec::new(), evidence: Vec::new(), ghost: None, rng: Rng::fork(seed, &format!("watch {who}")) }
    }

    pub fn look(&mut self, world: &World, eye: &Eye, body: &Pose, me: BodyId, targets: &[Option<Target>], dt: f64, clear: impl Fn(Vec3, Vec3) -> f64) {
        let pose = eye.pose(body);
        self.evidence.resize(targets.len(), 0.0);
        self.sightings.clear();
        for (i, t) in targets.iter().enumerate() {
            let found = t.as_ref().and_then(|t| recognise(world, eye, &pose, me, t, &clear));
            let score = found.map_or(0.0, |f| f.0);
            let pace = if score > self.evidence[i] { 1.6 } else { 0.9 };
            self.evidence[i] += (score - self.evidence[i]) * (pace * dt).min(1.0);
            if let (Some((_, frame)), Some(t)) = (found, t)
                && self.evidence[i] > FAINT
            {
                let c = (self.evidence[i] * 0.97 + 0.02 * self.rng.normal()).clamp(0.05, 0.99);
                // Whoever lies there is where their middle is.
                let at = t.at + (t.axis * t.length * 0.5).with_z(0.0);
                self.sightings.push(Sighting { person: Some(i), at, frame, confidence: c, known: false });
            }
        }
        // Laundry, statues and warm stones sometimes look like people from afar.
        if self.ghost.is_none() && self.rng.chance(dt / 45.0) {
            let way = eye.ray(&pose, Vec2::new(self.rng.range(-1.2, 1.2), self.rng.range(-0.8, 0.3)));
            if let Some(hit) = world.ray(pose.p, way, 150.0, crate::layer::SOLID, Some(me)).filter(|h| h.distance > 18.0) {
                self.ghost = Some((hit.point, self.rng.range(2.5, 6.0)));
            }
        }
        if let Some((at, left)) = &mut self.ghost {
            *left -= dt;
            if let Some(p) = eye.project(&pose, *at + Vec3::Z * 0.6)
                && p.x.abs() < 1.7
                && p.y.abs() < 0.95
            {
                let size = 0.9 / ((*at - pose.p).length() * (eye.fov * 0.5).tan());
                let frame = [p.x - size * 0.45, p.y - size, p.x + size * 0.45, p.y + size];
                self.sightings.push(Sighting { person: None, at: *at, frame, confidence: self.rng.range(0.30, 0.52), known: false });
            }
            if *left <= 0.0 {
                self.ghost = None;
            }
        }
    }
}

/// Camera axes as a matrix, for exporters that need extrinsics.
pub fn axes(pose: &Pose) -> Mat3 {
    Mat3::from_quat(pose.q)
}
