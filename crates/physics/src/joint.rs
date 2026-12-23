//! Links between bodies, or between a body and the world.

use crate::body::{Body, BodyId};
use crate::math::*;
use crate::world::Soft;

#[derive(Clone, Copy, Debug)]
pub struct Servo {
    pub angle: f64,
    pub speed: f64,
    pub torque: f64,
}

#[derive(Clone, Copy, Debug)]
pub enum Link {
    /// Rigid until the load exceeds these limits (N, N m).
    Weld { force: f64, torque: f64 },
    /// Free about one axis, driven towards an angle by a torque-limited motor.
    Hinge { servo: Servo },
    /// Slack below its length.
    Rope { length: f64 },
}

#[derive(Clone, Debug)]
pub struct Joint {
    pub a: BodyId,
    /// `None` ties to the world.
    pub b: Option<BodyId>,
    pub link: Link,
    pub broken: bool,
    /// Load carried in the last step: force and torque.
    pub load: (f64, f64),
    at: [Vec3; 2],
    /// Orientation of `b` seen from `a` when made.
    rest: Quat,
    axis: Vec3,
    pull: Vec3,
    turn: Vec3,
    drive: f64,
    arms: [Vec3; 2],
}

impl Joint {
    pub(crate) fn new(bodies: &[Body], a: BodyId, b: Option<BodyId>, anchor: Vec3, axis: Vec3, link: Link) -> Self {
        let pa = bodies[a.0 as usize].pose;
        let pb = b.map_or(Pose::IDENTITY, |b| bodies[b.0 as usize].pose);
        Self {
            a,
            b,
            link,
            broken: false,
            load: (0.0, 0.0),
            at: [pa.inv_point(anchor), pb.inv_point(anchor)],
            rest: pa.q.inverse() * pb.q,
            axis: pa.q.inverse() * axis.normalize_or(Vec3::Y),
            pull: Vec3::ZERO,
            turn: Vec3::ZERO,
            drive: 0.0,
            arms: [Vec3::ZERO; 2],
        }
    }

    /// A rope between two separate points.
    pub(crate) fn rope(bodies: &[Body], a: BodyId, b: Option<BodyId>, at_a: Vec3, at_b: Vec3, length: f64) -> Self {
        let mut j = Self::new(bodies, a, b, at_a, Vec3::Z, Link::Rope { length });
        j.at[1] = b.map_or(Pose::IDENTITY, |b| bodies[b.0 as usize].pose).inv_point(at_b);
        j
    }

    /// Moves the hold on `a` to another point of that body, given in world space.
    pub fn grip_at(&mut self, bodies: &[Body], anchor: Vec3) {
        self.at[0] = bodies[self.a.0 as usize].pose.inv_point(anchor);
    }

    pub fn angle(&self, bodies: &[Body]) -> f64 {
        let qa = bodies[self.a.0 as usize].pose.q;
        let qb = self.b.map_or(Quat::IDENTITY, |b| bodies[b.0 as usize].pose.q);
        let d = (qa * self.rest).inverse() * qb;
        let axis = self.rest.inverse() * self.axis;
        wrap(2.0 * Vec3::new(d.x, d.y, d.z).dot(axis).atan2(d.w))
    }

    pub(crate) fn active(&self, bodies: &[Body]) -> bool {
        let awake = |id: BodyId| bodies[id.0 as usize].live && !bodies[id.0 as usize].asleep;
        !self.broken && (awake(self.a) || self.b.is_some_and(awake))
    }

    pub(crate) fn warm(&mut self, bodies: &mut [Body]) {
        let (pa, pb) = self.poses(bodies);
        self.arms = [pa.q * self.at[0], pb.q * self.at[1]];
        let axis = pa.q * self.axis;
        self.apply(bodies, self.pull, self.turn + axis * self.drive);
    }

    pub(crate) fn solve(&mut self, bodies: &mut [Body], h: f64, soft: Soft, bias: bool) {
        let (pa, pb) = self.poses(bodies);
        let (ma, mb) = (bodies[self.a.0 as usize].inv_mass, self.b.map_or(0.0, |b| bodies[b.0 as usize].inv_mass));
        let (ia, ib) = (bodies[self.a.0 as usize].world_inv, self.b.map_or(Mat3::ZERO, |b| bodies[b.0 as usize].world_inv));
        let gap = pb.point(self.at[1]) - pa.point(self.at[0]);
        let (rate, mass, relax) = if bias { (soft.rate, soft.mass, soft.impulse) } else { (0.0, 1.0, 0.0) };

        if let Link::Rope { length } = self.link {
            let now = gap.length();
            if now < 1e-9 {
                return;
            }
            let n = gap / now;
            let slack = now - length;
            let k = ma + mb + n.dot((ia * self.arms[0].cross(n)).cross(self.arms[0])) + n.dot((ib * self.arms[1].cross(n)).cross(self.arms[1]));
            let speed = n.dot(self.slip(bodies));
            let had = self.pull.dot(n);
            let j = if slack < 0.0 { -(speed + slack / h) / k } else { -mass / k * (speed + rate * slack) - relax * had };
            let total = (had + j).min(0.0);
            self.pull = n * total;
            self.apply(bodies, n * (total - had), Vec3::ZERO);
            return;
        }

        // Orientation first, position last: position errors are the visible ones.
        let error = {
            let d = pb.q * (pa.q * self.rest).inverse();
            Vec3::new(d.x, d.y, d.z) * (2.0 * d.w.signum())
        };
        let twist = ia + ib;
        let rel = |bodies: &[Body]| self.b.map_or(Vec3::ZERO, |b| bodies[b.0 as usize].spin) - bodies[self.a.0 as usize].spin;
        match self.link {
            Link::Weld { .. } => {
                let j = twist.inverse() * (rel(bodies) + error * rate) * -mass - self.turn * relax;
                self.turn += j;
                self.apply(bodies, Vec3::ZERO, j);
            }
            Link::Hinge { servo } => {
                let axis = pa.q * self.axis;
                let off = servo.angle - self.angle(bodies);
                let want = (off * 12.0).clamp(-servo.speed, servo.speed);
                let k = axis.dot(twist * axis);
                let had = self.drive;
                self.drive = (had - (rel(bodies).dot(axis) - want) / k).clamp(-servo.torque * h, servo.torque * h);
                self.apply(bodies, Vec3::ZERO, axis * (self.drive - had));
                let (u, v) = tangents(axis);
                for t in [u, v] {
                    let k = t.dot(twist * t);
                    let had = self.turn.dot(t);
                    let j = -mass / k * (rel(bodies).dot(t) + rate * error.dot(t)) - relax * had;
                    self.turn += t * j;
                    self.apply(bodies, Vec3::ZERO, t * j);
                }
                self.turn -= axis * self.turn.dot(axis);
            }
            Link::Rope { .. } => {}
        }
        let skew = |v: Vec3| Mat3::from_cols(Vec3::new(0.0, v.z, -v.y), Vec3::new(-v.z, 0.0, v.x), Vec3::new(v.y, -v.x, 0.0));
        let (sa, sb) = (skew(self.arms[0]), skew(self.arms[1]));
        let k = Mat3::from_diagonal(Vec3::splat(ma + mb)) - sa * ia * sa - sb * ib * sb;
        let j = k.inverse() * (self.slip(bodies) + gap * rate) * -mass - self.pull * relax;
        self.pull += j;
        self.apply(bodies, j, Vec3::ZERO);
    }

    pub(crate) fn settle(&mut self, h: f64) {
        self.load = (self.pull.length() / h, (self.turn.length_squared() + self.drive * self.drive).sqrt() / h);
        if let Link::Weld { force, torque } = self.link {
            self.broken = self.load.0 > force || self.load.1 > torque;
        }
    }

    fn poses(&self, bodies: &[Body]) -> (Pose, Pose) {
        (bodies[self.a.0 as usize].pose, self.b.map_or(Pose::IDENTITY, |b| bodies[b.0 as usize].pose))
    }

    fn slip(&self, bodies: &[Body]) -> Vec3 {
        self.b.map_or(Vec3::ZERO, |b| bodies[b.0 as usize].velocity_at(self.arms[1])) - bodies[self.a.0 as usize].velocity_at(self.arms[0])
    }

    fn apply(&self, bodies: &mut [Body], pull: Vec3, turn: Vec3) {
        let a = &mut bodies[self.a.0 as usize];
        a.kick(-pull, self.arms[0]);
        a.spin -= a.world_inv * turn;
        if let Some(b) = self.b {
            let b = &mut bodies[b.0 as usize];
            b.kick(pull, self.arms[1]);
            b.spin += b.world_inv * turn;
        }
    }
}
