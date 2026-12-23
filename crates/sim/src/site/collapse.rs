//! Brings a building down with the physics engine and records where every part came to rest.
//!
//! Voids and the way into them are held open while it falls. Real rescuers look for exactly such spaces
//! (beside furniture, under a leaning floor); here the author decides where one forms, physics decides the rest.

use super::parts::{Hulls, Part, Role, Shape, Skin};
use crate::env::Quake;
use crate::surface::Surface;
use hd_physics::{Aabb, BodyDef, BodyId, Fixed, Hull, Pose, Quat, Terrain, Vec2, Vec3, World};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Clear height kept in voids, m.
pub const CLEAR: f64 = 0.66;
/// Ground-floor boards lie here once they have dropped onto the slab.
pub const DROPPED: f64 = 0.115;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Void {
    /// In the building's frame, from its centre.
    pub at: Vec2,
    #[serde(default)]
    pub yaw: f64,
    /// Half length and half width.
    pub half: Vec2,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Fall {
    /// Peak ground acceleration, m/s2.
    #[serde(default = "strong")]
    pub shake: f64,
    /// Horizontal push that decides which way it goes, m/s2.
    #[serde(default)]
    pub lean: Vec2,
    #[serde(default)]
    pub voids: Vec<Void>,
    /// A crawlway from outside, as a line in the building's frame.
    #[serde(default)]
    pub crawlway: Vec<Vec2>,
    /// How far the upper storey stays in one piece, 0 to 1.
    #[serde(default)]
    pub whole: f64,
    #[serde(default)]
    pub seed: u64,
}

fn strong() -> f64 {
    9.0
}

const CRAWL_HALF: f64 = 0.50;

impl Fall {
    /// Boxes that stay empty.
    fn kept(&self) -> Vec<(Pose, Vec3)> {
        let mid = DROPPED + CLEAR * 0.5;
        let mut out: Vec<(Pose, Vec3)> = self.voids.iter().map(|v| (Pose::new(v.at.extend(mid), Quat::from_rotation_z(v.yaw.to_radians())), v.half.extend(CLEAR * 0.5))).collect();
        for w in self.crawlway.windows(2) {
            let d = w[1] - w[0];
            let pose = Pose::new(((w[0] + w[1]) * 0.5).extend(mid), Quat::from_rotation_z(d.y.atan2(d.x)));
            out.push((pose, Vec3::new(d.length() * 0.5 + CRAWL_HALF * 0.6, CRAWL_HALF, CLEAR * 0.5)));
        }
        out
    }

    /// The building as it is when the shaking starts, opened up where the voids will be.
    pub fn prepare(&self, parts: Vec<Part>) -> Vec<Part> {
        let kept = self.kept();
        let meets = |p: &Part| {
            let hull = Arc::new(p.hull());
            kept.iter().any(|(pose, half)| {
                let k = Hull::cuboid(*half);
                hd_physics::contact::hulls(&hull, &p.pose, &k, pose, 0.0).is_some()
            })
        };
        let mut out = Vec::new();
        for mut p in parts {
            if !meets(&p) {
                out.push(p);
                continue;
            }
            match p.role {
                // The ground-floor boards have dropped flat onto the slab.
                Role::Floor => {
                    p.pose.p.z = DROPPED - p.half.z;
                    p.role = Role::Base;
                    out.push(p);
                }
                Role::Base => out.extend(split(&p, &kept)),
                // The lower part has broken away.
                Role::Wall if p.half.z > 0.6 => {
                    let top = p.pose.p.z + p.half.z;
                    let low = DROPPED + CLEAR + 0.02;
                    p.mass *= (top - low) / (2.0 * p.half.z);
                    p.half.z = (top - low) * 0.5;
                    p.pose.p.z = (top + low) * 0.5;
                    if p.shape == Shape::Box {
                        out.push(p);
                    }
                }
                _ => {}
            }
        }
        out
    }

    /// Shakes the prepared parts and returns their poses at rest.
    pub fn run(&self, parts: &[Part]) -> Vec<Pose> {
        let mut w = World::new();
        w.terrain = Some(Terrain::flat(60.0, 0.0));
        w.ground = vec![Surface::Soil.material()];
        let mut hulls = Hulls::default();
        let mut ids: Vec<Option<BodyId>> = Vec::new();
        for p in parts {
            let hull = hulls.get(p);
            let material = p.skin.surface().material();
            if p.role == Role::Base {
                w.fix(Fixed { hull, pose: p.pose, material, layer: 1, tag: 0 });
                ids.push(None);
            } else {
                let mut b = BodyDef::default().solid(hull, Pose::IDENTITY, hd_physics::Material { bounce: 0.0, ..material }, p.mass).build(p.pose);
                b.damp = (0.05, 0.2);
                ids.push(Some(w.add(b)));
            }
        }
        for (pose, half) in self.kept() {
            w.fix(Fixed { hull: Arc::new(Hull::cuboid(half)), pose, material: Surface::Wood.material(), layer: 1, tag: 0 });
        }
        tie(&mut w, parts, &ids, self.whole);

        let quake = Quake::new(self.shake, 7.0, self.seed);
        let lean = self.lean.extend(0.0);
        let still = w.gravity;
        let mut t = 0.0;
        while t < 13.0 {
            let push = if t < 5.0 { lean } else { Vec3::ZERO };
            w.gravity = still - quake.at(t) + push;
            // Once down, bleed off what motion is left.
            if t > 8.0 {
                for b in &mut w.bodies {
                    b.damp = (1.5, 2.5);
                }
            }
            w.step(0.01, 6, |_, _| {});
            t += 0.01;
        }
        parts.iter().zip(&ids).map(|(p, id)| id.map_or(p.pose, |id| w.body(id).frame())).collect()
    }
}

/// Removes the stretch of a foundation wall that a crawlway passes through.
fn split(p: &Part, kept: &[(Pose, Vec3)]) -> Vec<Part> {
    if p.half.x.min(p.half.y) > 0.5 {
        return vec![*p];
    }
    let along_x = p.half.x > p.half.y;
    let (mid, half) = if along_x { (p.pose.p.x, p.half.x) } else { (p.pose.p.y, p.half.y) };
    let line = if along_x { p.pose.p.y } else { p.pose.p.x };
    // Sample the wall and keep the pieces that no opening touches.
    let n = (half * 2.0 / 0.05).ceil() as usize;
    let mut runs: Vec<(f64, f64)> = Vec::new();
    for i in 0..n {
        let u = mid - half + (i as f64 + 0.5) * 2.0 * half / n as f64;
        let at = if along_x { Vec2::new(u, line) } else { Vec2::new(line, u) };
        let open = kept.iter().any(|(pose, h)| {
            let l = pose.inv_point(at.extend(pose.p.z));
            l.x.abs() < h.x + 0.05 && l.y.abs() < h.y + 0.05
        });
        let step = half / n as f64;
        if !open {
            match runs.last_mut() {
                Some(r) if (r.1 - (u - step)).abs() < 1e-6 => r.1 = u + step,
                _ => runs.push((u - step, u + step)),
            }
        }
    }
    runs.iter()
        .filter(|r| r.1 - r.0 > 0.1)
        .map(|r| {
            let mut q = *p;
            let (c, h) = ((r.0 + r.1) * 0.5, (r.1 - r.0) * 0.5);
            if along_x {
                (q.pose.p.x, q.half.x) = (c, h);
            } else {
                (q.pose.p.y, q.half.y) = (c, h);
            }
            q
        })
        .collect()
}

/// How much a joint between two parts holds: force (N) and torque (N m).
fn strength(a: &Part, b: &Part, whole: f64) -> Option<(f64, f64)> {
    use Role::*;
    let pair = |x: Role, y: Role| (a.role == x && b.role == y) || (a.role == y && b.role == x);
    if a.role == Furniture || b.role == Furniture {
        return None;
    }
    // Older houses fail at the ground-floor joints; the storey above may come down nearly whole.
    let k = if a.pose.p.z.min(b.pose.p.z) > 3.0 { 1.0 + 60.0 * whole } else { 1.0 };
    Some(if pair(Post, Beam) {
        (7000.0 * k, 700.0 * k)
    } else if pair(Post, Floor) || pair(Post, Base) {
        (5000.0 * k, 350.0 * k)
    } else if pair(Roof, Roof) {
        (1600.0 * k, 260.0 * k)
    } else if a.role == Roof || b.role == Roof {
        (4200.0 * k, 420.0 * k)
    } else if pair(Beam, Beam) || pair(Beam, Floor) || pair(Floor, Floor) {
        (6000.0 * k, 500.0 * k)
    } else if pair(Wall, Wall) || pair(Partition, Partition) {
        (1300.0 * k, 130.0 * k)
    } else {
        (2200.0 * k, 160.0 * k)
    })
}

fn tie(w: &mut World, parts: &[Part], ids: &[Option<BodyId>], whole: f64) {
    let boxes: Vec<Aabb> = parts.iter().map(|p| p.hull().aabb(&p.pose).grow(0.012)).collect();
    for i in 0..parts.len() {
        for j in i + 1..parts.len() {
            if (ids[i].is_none() && ids[j].is_none()) || !boxes[i].overlaps(&boxes[j]) {
                continue;
            }
            let Some((force, torque)) = strength(&parts[i], &parts[j], whole) else { continue };
            let lo = boxes[i].min.max(boxes[j].min);
            let hi = boxes[i].max.min(boxes[j].max);
            let at = (lo + hi) * 0.5;
            match (ids[i], ids[j]) {
                (Some(a), b) => w.weld(a, b, at, force, torque),
                (None, Some(b)) => w.weld(b, None, at, force, torque),
                _ => continue,
            };
        }
    }
}

/// Seven floats per part, as stored in a site bundle.
pub fn encode(poses: &[Pose]) -> Vec<u8> {
    poses.iter().flat_map(|p| [p.p.x, p.p.y, p.p.z, p.q.x, p.q.y, p.q.z, p.q.w]).flat_map(|v| (v as f32).to_le_bytes()).collect()
}

pub fn decode(bytes: &[u8]) -> Vec<Pose> {
    let v: Vec<f64> = bytes.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b) as f64).collect();
    v.as_chunks::<7>().0.iter().map(|c| Pose::new(Vec3::new(c[0], c[1], c[2]), Quat::from_xyzw(c[3], c[4], c[5], c[6]).normalize())).collect()
}

/// Panes do not survive a fall.
pub fn shattered(part: &Part, before: &Pose, after: &Pose) -> bool {
    part.skin == Skin::Glass && (before.p - after.p).length() > 0.4
}
