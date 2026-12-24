//! Convex polyhedra: the one solid shape. Boxes, track loops, flippers, hulls and debris are all this.

use crate::math::*;

#[derive(Clone, Debug)]
pub struct Face {
    pub normal: Vec3,
    pub offset: f64,
    first: u16,
    count: u16,
}

#[derive(Clone, Debug)]
pub struct Hull {
    pub verts: Vec<Vec3>,
    pub faces: Vec<Face>,
    loops: Vec<u16>,
    pub edges: Vec<(u16, u16)>,
    /// Edge directions without parallels; the separating-axis test needs no more.
    pub dirs: Vec<Vec3>,
    pub bound: Aabb,
}

/// Mass, centre and inertia of a uniform solid.
#[derive(Clone, Copy, Debug)]
pub struct MassProps {
    pub mass: f64,
    pub com: Vec3,
    /// About the centre of mass, body axes.
    pub inertia: Mat3,
}

impl Hull {
    pub fn cuboid(half: Vec3) -> Self {
        let h = half;
        let verts = (0..8).map(|i| Vec3::new(if i & 1 == 0 { -h.x } else { h.x }, if i & 2 == 0 { -h.y } else { h.y }, if i & 4 == 0 { -h.z } else { h.z }));
        let loops: [[u16; 4]; 6] = [[0, 4, 6, 2], [1, 3, 7, 5], [0, 1, 5, 4], [2, 6, 7, 3], [0, 2, 3, 1], [4, 5, 7, 6]];
        Self::from_loops(verts.collect(), loops.iter().map(|l| l.to_vec()).collect())
    }

    /// A profile in the XZ plane (counter-clockwise seen from -Y) swept along Y.
    pub fn prism(profile: &[Vec2], half_width: f64) -> Self {
        let n = profile.len() as u16;
        let mut verts: Vec<Vec3> = profile.iter().map(|p| Vec3::new(p.x, -half_width, p.y)).collect();
        verts.extend(profile.iter().map(|p| Vec3::new(p.x, half_width, p.y)));
        let mut loops = vec![(0..n).collect::<Vec<_>>(), (n..2 * n).rev().collect()];
        for i in 0..n {
            let j = (i + 1) % n;
            loops.push(vec![j, i, i + n, j + n]);
        }
        Self::from_loops(verts, loops)
    }

    /// Hull of a small point cloud (up to about 32 points), by exhaustive plane search.
    pub fn around(points: &[Vec3]) -> Self {
        let scale = Aabb::of(points.iter().copied());
        let eps = (scale.max - scale.min).length() * 1e-7;
        let mut planes: Vec<(Vec3, f64)> = Vec::new();
        let n = points.len();
        for i in 0..n {
            for j in i + 1..n {
                for k in j + 1..n {
                    let normal = (points[j] - points[i]).cross(points[k] - points[i]);
                    if normal.length() < eps * eps {
                        continue;
                    }
                    for normal in [normal.normalize(), -normal.normalize()] {
                        let d = normal.dot(points[i]);
                        let outside = points.iter().all(|p| normal.dot(*p) <= d + eps);
                        if outside && !planes.iter().any(|(m, e)| m.dot(normal) > 1.0 - 1e-9 && (e - d).abs() < eps * 10.0) {
                            planes.push((normal, d));
                        }
                    }
                }
            }
        }
        let mut loops = Vec::new();
        for (normal, d) in planes {
            let mut on: Vec<u16> = (0..n as u16).filter(|i| (normal.dot(points[*i as usize]) - d).abs() <= eps * 10.0).collect();
            let c = on.iter().map(|i| points[*i as usize]).sum::<Vec3>() / on.len() as f64;
            let (u, v) = tangents(normal);
            let angle = |i: &u16| {
                let r = points[*i as usize] - c;
                r.dot(v).atan2(r.dot(u))
            };
            on.sort_by(|a, b| angle(a).total_cmp(&angle(b)));
            loops.push(on);
        }
        Self::from_loops(points.to_vec(), loops)
    }

    fn from_loops(verts: Vec<Vec3>, faces_in: Vec<Vec<u16>>) -> Self {
        let (mut faces, mut loops, mut edges, mut dirs) = (Vec::new(), Vec::new(), Vec::new(), Vec::<Vec3>::new());
        for l in &faces_in {
            // Newell's method tolerates nearly collinear corners.
            let mut normal = Vec3::ZERO;
            for i in 0..l.len() {
                normal += verts[l[i] as usize].cross(verts[l[(i + 1) % l.len()] as usize]);
                let (a, b) = (l[i], l[(i + 1) % l.len()]);
                let key = (a.min(b), a.max(b));
                if !edges.contains(&key) {
                    edges.push(key);
                }
            }
            let normal = normal.normalize();
            faces.push(Face { normal, offset: normal.dot(verts[l[0] as usize]), first: loops.len() as u16, count: l.len() as u16 });
            loops.extend_from_slice(l);
        }
        for (a, b) in &edges {
            let d = (verts[*b as usize] - verts[*a as usize]).normalize();
            if !dirs.iter().any(|e| e.dot(d).abs() > 0.99999) {
                dirs.push(d);
            }
        }
        let bound = Aabb::of(verts.iter().copied());
        Self { verts, faces, loops, edges, dirs, bound }
    }

    pub fn face_loop(&self, i: usize) -> &[u16] {
        let f = &self.faces[i];
        &self.loops[f.first as usize..(f.first + f.count) as usize]
    }

    pub fn support(&self, dir: Vec3) -> Vec3 {
        let mut best = (f64::NEG_INFINITY, Vec3::ZERO);
        for v in &self.verts {
            let d = v.dot(dir);
            if d > best.0 {
                best = (d, *v);
            }
        }
        best.1
    }

    /// Largest signed plane distance: negative inside.
    pub fn depth_at(&self, p: Vec3) -> f64 {
        self.faces.iter().map(|f| f.normal.dot(p) - f.offset).fold(f64::NEG_INFINITY, f64::max)
    }

    pub fn aabb(&self, pose: &Pose) -> Aabb {
        let m = Mat3::from_quat(pose.q);
        let c = pose.p + m * self.bound.centre();
        let e = (self.bound.max - self.bound.min) * 0.5;
        let r = m.x_axis.abs() * e.x + m.y_axis.abs() * e.y + m.z_axis.abs() * e.z;
        Aabb { min: c - r, max: c + r }
    }

    /// Entry point of a ray given in hull space.
    pub fn ray(&self, from: Vec3, dir: Vec3, max: f64) -> Option<(f64, Vec3)> {
        let (mut enter, mut exit, mut normal) = (0.0, max, None);
        for f in &self.faces {
            let speed = f.normal.dot(dir);
            let gap = f.offset - f.normal.dot(from);
            if speed.abs() < 1e-12 {
                if gap < 0.0 {
                    return None;
                }
                continue;
            }
            let t = gap / speed;
            if speed < 0.0 {
                if t > enter {
                    enter = t;
                    normal = Some(f.normal);
                }
            } else {
                exit = f64::min(exit, t);
            }
            if enter > exit {
                return None;
            }
        }
        normal.map(|n| (enter, n))
    }

    /// The same for a hull that is placed somewhere, all in world space.
    pub fn ray_at(&self, pose: &Pose, from: Vec3, dir: Vec3, max: f64) -> Option<(f64, Vec3)> {
        let inv = pose.q.inverse();
        self.ray(inv * (from - pose.p), inv * dir, max).map(|(d, n)| (d, pose.q * n))
    }

    /// Path length of a segment inside the solid, for radio and sound losses.
    pub fn chord(&self, from: Vec3, dir: Vec3, max: f64) -> f64 {
        let (mut enter, mut exit) = (0.0_f64, max);
        for f in &self.faces {
            let speed = f.normal.dot(dir);
            let gap = f.offset - f.normal.dot(from);
            if speed.abs() < 1e-12 {
                if gap < 0.0 {
                    return 0.0;
                }
            } else if speed < 0.0 {
                enter = enter.max(gap / speed);
            } else {
                exit = exit.min(gap / speed);
            }
        }
        (exit - enter).max(0.0)
    }

    pub fn mass_props(&self, density: f64) -> MassProps {
        let (mut volume, mut moment, mut second) = (0.0, Vec3::ZERO, Mat3::ZERO);
        for i in 0..self.faces.len() {
            let l = self.face_loop(i);
            let a = self.verts[l[0] as usize];
            for w in l[1..].windows(2) {
                let (b, c) = (self.verts[w[0] as usize], self.verts[w[1] as usize]);
                let v = a.dot(b.cross(c)) / 6.0;
                volume += v;
                moment += (a + b + c) * (v / 4.0);
                let s = a + b + c;
                for (p, k) in [(a, 1.0), (b, 1.0), (c, 1.0), (s, 1.0)] {
                    second += Mat3::from_cols(p * p.x, p * p.y, p * p.z) * (k * v / 20.0);
                }
            }
        }
        let com = moment / volume;
        let c = second - Mat3::from_cols(com * com.x, com * com.y, com * com.z) * volume;
        let trace = c.x_axis.x + c.y_axis.y + c.z_axis.z;
        MassProps { mass: volume * density, com, inertia: (Mat3::from_diagonal(Vec3::splat(trace)) - c) * density }
    }
}
