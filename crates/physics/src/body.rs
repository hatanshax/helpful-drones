//! Moving solids and fixed scenery.

use crate::hull::{Hull, MassProps};
use crate::math::*;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BodyId(pub u32);

#[derive(Clone, Copy, Debug)]
pub struct Material {
    pub friction: f64,
    pub bounce: f64,
    /// Free index for the caller: asphalt, mud, timber...
    pub surface: u8,
}

impl Default for Material {
    fn default() -> Self {
        Self { friction: 0.6, bounce: 0.0, surface: 0 }
    }
}

/// A driven surface wrapped around a collider, such as a crawler track.
/// Its direction at a contact follows from the contact normal, so a track nose climbs a step.
#[derive(Clone, Copy, Debug)]
pub struct Belt {
    /// Lateral axis in body space; positive speed drives the body towards `axis x up`.
    pub axis: Vec3,
    pub speed: f64,
    /// Friction across the belt relative to friction along it.
    pub side_grip: f64,
}

#[derive(Clone, Debug)]
pub struct Collider {
    pub hull: Arc<Hull>,
    pub local: Pose,
    pub material: Material,
    pub belt: Option<Belt>,
}

/// Builds a body from solids given in one reference frame.
#[derive(Clone, Debug)]
pub struct BodyDef {
    colliders: Vec<Collider>,
    mass: f64,
    moment: Vec3,
    /// About the reference origin.
    inertia: Mat3,
}

impl Default for BodyDef {
    fn default() -> Self {
        // `Mat3::default()` is the identity, which would be a phantom inertia.
        Self { colliders: Vec::new(), mass: 0.0, moment: Vec3::ZERO, inertia: Mat3::ZERO }
    }
}

fn shifted(m: f64, d: Vec3) -> Mat3 {
    (Mat3::from_diagonal(Vec3::splat(d.length_squared())) - Mat3::from_cols(d * d.x, d * d.y, d * d.z)) * m
}

impl BodyDef {
    pub fn solid(mut self, hull: Arc<Hull>, local: Pose, material: Material, mass: f64) -> Self {
        let unit = hull.mass_props(1.0);
        let props = MassProps { mass, com: unit.com, inertia: unit.inertia * (mass / unit.mass) };
        self.add_mass(&props, &local);
        self.colliders.push(Collider { hull, local, material, belt: None });
        self
    }

    /// Weight that is not a collider: batteries, a payload, an arm.
    pub fn ballast(mut self, at: Vec3, half: Vec3, mass: f64) -> Self {
        let i = Vec3::new(half.y * half.y + half.z * half.z, half.z * half.z + half.x * half.x, half.x * half.x + half.y * half.y) * (mass / 3.0);
        self.add_mass(&MassProps { mass, com: Vec3::ZERO, inertia: Mat3::from_diagonal(i) }, &Pose::at(at));
        self
    }

    pub fn shell(mut self, hull: Arc<Hull>, local: Pose, material: Material) -> Self {
        self.colliders.push(Collider { hull, local, material, belt: None });
        self
    }

    fn add_mass(&mut self, m: &MassProps, local: &Pose) {
        let r = Mat3::from_quat(local.q);
        let com = local.point(m.com);
        self.mass += m.mass;
        self.moment += com * m.mass;
        self.inertia += r * m.inertia * r.transpose() + shifted(m.mass, com);
    }

    pub fn build(self, frame: Pose) -> Body {
        assert!(self.mass > 0.0, "a body needs mass");
        let com = self.moment / self.mass;
        let inertia = self.inertia - shifted(self.mass, com);
        let colliders = self.colliders.into_iter().map(|c| Collider { local: Pose::new(c.local.p - com, c.local.q), ..c }).collect();
        let mut body = Body {
            pose: Pose::new(frame.point(com), frame.q),
            vel: Vec3::ZERO,
            spin: Vec3::ZERO,
            force: Vec3::ZERO,
            torque: Vec3::ZERO,
            colliders,
            com,
            mass: self.mass,
            inertia,
            ease: 1.0 / self.mass,
            inv_mass: 1.0 / self.mass,
            inv_inertia: inertia.inverse(),
            damp: (0.0, 0.0),
            layer: 1,
            mask: u32::MAX,
            tag: 0,
            sleeps: true,
            asleep: false,
            still: 0.0,
            island: u32::MAX,
            live: true,
            radius: 0.0,
            world_inv: Mat3::ZERO,
            dp: Vec3::ZERO,
            dr: Vec3::ZERO,
        };
        body.radius = body.colliders.iter().map(|c| c.local.p.length() + (c.hull.bound.max.abs().max(c.hull.bound.min.abs())).length()).fold(1e-3, f64::max);
        body
    }
}

#[derive(Clone, Debug)]
pub struct Body {
    /// Position of the centre of mass and orientation.
    pub pose: Pose,
    pub vel: Vec3,
    /// Angular velocity, world axes.
    pub spin: Vec3,
    /// Applied during the current sub-step only.
    pub force: Vec3,
    pub torque: Vec3,
    pub colliders: Vec<Collider>,
    com: Vec3,
    mass: f64,
    inertia: Mat3,
    ease: f64,
    /// Zero while asleep, so that a sleeping body acts as scenery.
    pub(crate) inv_mass: f64,
    pub(crate) inv_inertia: Mat3,
    /// Linear and angular damping, 1/s.
    pub damp: (f64, f64),
    pub layer: u32,
    pub mask: u32,
    pub tag: u64,
    pub sleeps: bool,
    pub(crate) asleep: bool,
    pub(crate) still: f64,
    pub(crate) island: u32,
    pub(crate) live: bool,
    pub(crate) radius: f64,
    pub(crate) world_inv: Mat3,
    pub(crate) dp: Vec3,
    pub(crate) dr: Vec3,
}

impl Body {
    pub fn mass(&self) -> f64 {
        self.mass
    }
    /// Whether a ray comes close enough to touch it.
    pub fn near(&self, from: Vec3, dir: Vec3, max: f64) -> bool {
        let to = self.pose.p - from;
        let along = to.dot(dir).clamp(0.0, max);
        (to - dir * along).length_squared() <= self.radius * self.radius
    }
    pub fn inertia(&self) -> Mat3 {
        self.inertia
    }
    pub fn asleep(&self) -> bool {
        self.asleep
    }
    pub fn live(&self) -> bool {
        self.live
    }
    /// The frame the body was defined in, as opposed to its centre of mass.
    pub fn frame(&self) -> Pose {
        Pose::new(self.pose.point(-self.com), self.pose.q)
    }
    pub fn set_frame(&mut self, frame: Pose) {
        self.pose = Pose::new(frame.point(self.com), frame.q);
    }
    /// Swaps mass, balance and shape in place: a payload released, a passenger aboard.
    pub fn refit(&mut self, def: BodyDef) {
        let new = def.build(self.frame());
        let vel = self.velocity_at(new.pose.p - self.pose.p);
        let belts = std::mem::take(&mut self.colliders);
        *self = Body {
            vel,
            spin: self.spin,
            damp: self.damp,
            layer: self.layer,
            mask: self.mask,
            tag: self.tag,
            sleeps: self.sleeps,
            asleep: self.asleep,
            live: self.live,
            island: self.island,
            ..new
        };
        for (c, old) in self.colliders.iter_mut().zip(belts) {
            c.belt = old.belt;
        }
    }
    /// A definition-frame point, relative to the centre of mass, in world axes.
    pub fn arm(&self, at: Vec3) -> Vec3 {
        self.pose.q * (at - self.com)
    }
    pub fn velocity_at(&self, arm: Vec3) -> Vec3 {
        self.vel + self.spin.cross(arm)
    }
    pub fn push(&mut self, force: Vec3, arm: Vec3) {
        self.force += force;
        self.torque += arm.cross(force);
    }
    pub fn twist(&mut self, torque: Vec3) {
        self.torque += torque;
    }
    pub fn energy(&self) -> f64 {
        let w = self.pose.q.inverse() * self.spin;
        0.5 * self.mass * self.vel.length_squared() + 0.5 * w.dot(self.inertia * w)
    }
    pub(crate) fn kick(&mut self, impulse: Vec3, arm: Vec3) {
        self.vel += impulse * self.inv_mass;
        self.spin += self.world_inv * arm.cross(impulse);
    }
    pub(crate) fn refresh(&mut self) {
        if self.asleep || !self.live {
            (self.inv_mass, self.world_inv) = (0.0, Mat3::ZERO);
        } else {
            let r = Mat3::from_quat(self.pose.q);
            (self.inv_mass, self.world_inv) = (self.ease, r * self.inv_inertia * r.transpose());
        }
        self.dp = Vec3::ZERO;
        self.dr = Vec3::ZERO;
    }
    /// Gyroscopic torque, solved implicitly so that long thin debris cannot gain energy.
    pub(crate) fn gyrate(&mut self, h: f64) {
        let w = self.pose.q.inverse() * self.spin;
        if w.length_squared() < 1e-4 {
            return;
        }
        let l = self.inertia * w;
        let skew = |v: Vec3| Mat3::from_cols(Vec3::new(0.0, v.z, -v.y), Vec3::new(-v.z, 0.0, v.x), Vec3::new(v.y, -v.x, 0.0));
        let j = self.inertia + (skew(w) * self.inertia - skew(l)) * h;
        self.spin = self.pose.q * (w - j.inverse() * (w.cross(l) * h));
    }
}

/// Scenery: never moves, but can be removed.
#[derive(Clone, Debug)]
pub struct Fixed {
    pub hull: Arc<Hull>,
    pub pose: Pose,
    pub material: Material,
    pub layer: u32,
    pub tag: u64,
}
