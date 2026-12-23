//! What a fallen house leaves besides its big parts: broken tiles, laths, board, clods of wall. Too small to
//! matter to tracks, and all the difference to the eye.

use crate::detail::{Finish, Fit, PLAIN, Piece};
use hd_sim::physics::{Pose, Quat, Vec2, Vec3};
use hd_sim::site::{Shape, Skin, Standing};
use hd_sim::{Rng, Sim, layer};
use rayon::prelude::*;
use std::f64::consts::TAU;

/// Pieces per square metre of footprint.
const DENSITY: f64 = 26.0;

pub fn around(s: &Sim) -> Vec<Piece> {
    s.site.buildings.par_iter().filter(|b| b.ruin.is_some()).flat_map_iter(|b| scatter(s, b)).collect()
}

fn scatter(s: &Sim, b: &Standing) -> Vec<Piece> {
    let mut rng = Rng::fork(b.spec.seed, "rubble");
    let half = b.spec.size * 0.5;
    let count = (b.spec.size.x * b.spec.size.y * DENSITY) as usize;
    let grey = |r: &mut Rng, lo: f64, hi: f64| [r.range(lo, hi) as f32; 3];
    (0..count)
        .filter_map(|_| {
            // Dense on the heap, thinning out on the ground around it.
            let spread = rng.normal().abs().min(2.5) * 0.9;
            let angle = rng.range(0.0, TAU);
            let inside = Vec2::new(rng.range(-half.x, half.x), rng.range(-half.y, half.y));
            let l = if rng.chance(0.62) { inside } else { inside.signum() * half + Vec2::new(angle.cos(), angle.sin()) * spread };
            let p = b.frame.point(l.extend(0.0));
            let hit = s.world.ray(Vec3::new(p.x, p.y, p.z + 9.0), -Vec3::Z, 12.0, layer::SOLID, None)?;
            if hit.normal.z < 0.25 {
                return None;
            }
            let r = &mut rng;
            let (skin, half, tint) = match (r.unit() * 100.0) as u32 {
                0..34 => (b.spec.skin, Vec3::new(r.range(0.05, 0.14), r.range(0.04, 0.12), 0.010), grey(r, 0.8, 1.15)),
                34..60 => {
                    (if r.chance(0.6) { Skin::Timber } else { Skin::Planks }, Vec3::new(r.range(0.15, 0.95), r.range(0.012, 0.045), r.range(0.008, 0.025)), grey(r, 0.7, 1.2))
                }
                60..74 => (if r.chance(0.5) { Skin::Board } else { Skin::Plywood }, Vec3::new(r.range(0.10, 0.42), r.range(0.08, 0.30), 0.006), grey(r, 0.75, 1.0)),
                74..95 => (b.spec.wall, Vec3::new(r.range(0.03, 0.13), r.range(0.03, 0.10), r.range(0.015, 0.05)), grey(r, 0.75, 1.0)),
                95..98 => (Skin::Fabric, Vec3::new(r.range(0.10, 0.35), r.range(0.08, 0.3), 0.02), PLAIN),
                _ => (Skin::Aluminium, Vec3::new(r.range(0.2, 0.8), 0.018, 0.012), PLAIN),
            };
            // Lie on the surface, slightly askew, now and then on edge.
            let lean = Quat::from_rotation_arc(Vec3::Z, hit.normal);
            let askew = Quat::from_rotation_x(r.normal() * 0.16) * Quat::from_rotation_y(r.normal() * 0.16);
            let edge = if r.chance(0.12) { Quat::from_rotation_x(r.range(0.4, 1.3)) } else { Quat::IDENTITY };
            let q = lean * Quat::from_rotation_z(r.range(0.0, TAU)) * askew * edge;
            Some(Piece::new(Shape::Box, Finish::Skin(skin), tint, half).at(Pose::new(hit.point + hit.normal * half.z * 0.7, q)).fit(Fit::Fallen))
        })
        .collect()
}
