//! From east-north-up to Godot's axes.

use godot::builtin::{Basis, Transform3D, Vector2, Vector3};
use hd_sim::physics::{Pose, Quat, Vec2, Vec3};

pub fn point(p: Vec3) -> Vector3 {
    Vector3::new(p.x as f32, p.z as f32, -p.y as f32)
}

/// Back from Godot's axes.
pub fn place(p: Vector3) -> Vec3 {
    Vec3::new(p.x as f64, -p.z as f64, p.y as f64)
}

pub fn flat(p: Vec2) -> Vector2 {
    Vector2::new(p.x as f32, p.y as f32)
}

/// Columns of the rotation, for bodies whose own axes went through the same change.
fn columns(q: Quat) -> [Vector3; 3] {
    [point(q * Vec3::X), point(q * Vec3::Z), point(q * -Vec3::Y)]
}

pub fn solid(p: &Pose) -> Transform3D {
    let [a, b, c] = columns(p.q);
    Transform3D { basis: Basis::from_cols(a, b, c), origin: point(p.p) }
}

/// For cameras, which look along their local -z.
pub fn view(p: &Pose) -> Transform3D {
    let basis = Basis::from_cols(point(p.q * -Vec3::Y), point(p.q * Vec3::Z), point(p.q * -Vec3::X));
    Transform3D { basis, origin: point(p.p) }
}

/// Appends a row-major 3x4 matrix as multimeshes store it, scaled by half sizes.
pub fn matrix(out: &mut Vec<f32>, p: &Pose, half: Vec3) {
    let [a, b, c] = columns(p.q);
    let (a, b, c, o) = (a * half.x as f32, b * half.z as f32, c * half.y as f32, point(p.p));
    out.extend([a.x, b.x, c.x, o.x, a.y, b.y, c.y, o.y, a.z, b.z, c.z, o.z]);
}
