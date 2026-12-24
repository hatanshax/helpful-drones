//! Vector types and small geometric helpers. Everything is `f64`, SI units, right-handed, Z up.

pub use glam::{DMat3 as Mat3, DQuat as Quat, DVec2 as Vec2, DVec3 as Vec3};

/// A rigid transform: rotate, then translate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub p: Vec3,
    pub q: Quat,
}

impl Pose {
    pub const IDENTITY: Self = Self { p: Vec3::ZERO, q: Quat::IDENTITY };

    pub fn new(p: Vec3, q: Quat) -> Self {
        Self { p, q }
    }
    pub fn at(p: Vec3) -> Self {
        Self { p, q: Quat::IDENTITY }
    }
    pub fn point(&self, v: Vec3) -> Vec3 {
        self.p + self.q * v
    }
    pub fn inv_point(&self, v: Vec3) -> Vec3 {
        self.q.inverse() * (v - self.p)
    }
    /// `self * child`: a pose given in this frame, expressed in the parent frame.
    pub fn then(&self, child: &Pose) -> Pose {
        Pose { p: self.point(child.p), q: (self.q * child.q).normalize() }
    }
    /// The other pose as seen from this one.
    pub fn inv_then(&self, other: &Pose) -> Pose {
        let inv = self.q.inverse();
        Pose { p: inv * (other.p - self.p), q: (inv * other.q).normalize() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

impl Aabb {
    pub const EMPTY: Self = Self { min: Vec3::INFINITY, max: Vec3::NEG_INFINITY };

    pub fn of(points: impl IntoIterator<Item = Vec3>) -> Self {
        points.into_iter().fold(Self::EMPTY, |a, p| Self { min: a.min.min(p), max: a.max.max(p) })
    }
    pub fn union(&self, o: &Self) -> Self {
        Self { min: self.min.min(o.min), max: self.max.max(o.max) }
    }
    pub fn grow(&self, by: f64) -> Self {
        Self { min: self.min - by, max: self.max + by }
    }
    pub fn overlaps(&self, o: &Self) -> bool {
        self.min.cmple(o.max).all() && o.min.cmple(self.max).all()
    }
    pub fn contains(&self, p: Vec3) -> bool {
        self.min.cmple(p).all() && p.cmple(self.max).all()
    }
    pub fn centre(&self) -> Vec3 {
        (self.min + self.max) * 0.5
    }
    pub fn half_area(&self) -> f64 {
        let d = (self.max - self.min).max(Vec3::ZERO);
        d.x * d.y + d.y * d.z + d.z * d.x
    }
    /// Entry distance of a ray, or `None`. `inv` is the reciprocal direction.
    pub fn ray(&self, from: Vec3, inv: Vec3, max: f64) -> Option<f64> {
        let a = (self.min - from) * inv;
        let b = (self.max - from) * inv;
        let near = a.min(b).max_element().max(0.0);
        let far = a.max(b).min_element().min(max);
        (near <= far).then_some(near)
    }
}

/// A whole power, one multiplication after the other. What the compiler works out ahead for `powi` has more correct digits than
/// what the program gets when it runs, so that a mission would depend on how it was built.
pub fn power(x: f64, n: i32) -> f64 {
    (0..n).fold(1.0, |p, _| p * x)
}

/// Two unit vectors that complete `n` to an orthonormal basis.
pub fn tangents(n: Vec3) -> (Vec3, Vec3) {
    let t = if n.x.abs() < 0.57735 { Vec3::X } else { Vec3::Y };
    let u = n.cross(t).normalize();
    (u, n.cross(u))
}

/// Rotate a quaternion by an angular displacement given in world axes.
pub fn spin(q: Quat, w: Vec3) -> Quat {
    let d = Quat::from_xyzw(w.x * 0.5, w.y * 0.5, w.z * 0.5, 0.0) * q;
    Quat::from_xyzw(q.x + d.x, q.y + d.y, q.z + d.z, q.w + d.w).normalize()
}

/// How far aside a point lies of the stretch between two others.
pub fn aside(p: Vec2, a: Vec2, b: Vec2) -> f64 {
    let leg = b - a;
    let along = ((p - a).dot(leg) / leg.length_squared().max(1e-9)).clamp(0.0, 1.0);
    (a + leg * along - p).length()
}

/// Angle folded into (-pi, pi].
pub fn wrap(a: f64) -> f64 {
    let t = std::f64::consts::TAU;
    let r = a.rem_euclid(t);
    if r > t / 2.0 { r - t } else { r }
}
