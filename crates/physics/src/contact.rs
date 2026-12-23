//! Narrow phase: separating-axis test and face clipping between convex hulls, and hull against ground.

use crate::hull::Hull;
use crate::math::*;
use crate::terrain::Terrain;

#[derive(Clone, Copy, Debug)]
pub struct Contact {
    pub point: Vec3,
    /// Negative when overlapping.
    pub gap: f64,
}

/// Up to four points sharing one normal, which points from the first shape to the second.
#[derive(Clone, Debug)]
pub struct Manifold {
    pub normal: Vec3,
    pub points: Vec<Contact>,
}

struct Placed {
    verts: Vec<Vec3>,
    turn: Mat3,
    at: Vec3,
}

impl Placed {
    fn new(h: &Hull, pose: &Pose) -> Self {
        let turn = Mat3::from_quat(pose.q);
        Self { verts: h.verts.iter().map(|v| pose.p + turn * *v).collect(), turn, at: pose.p }
    }
    fn face(&self, h: &Hull, i: usize) -> (Vec3, f64) {
        let n = self.turn * h.faces[i].normal;
        (n, h.faces[i].offset + n.dot(self.at))
    }
    fn max(&self, d: Vec3) -> f64 {
        self.verts.iter().map(|v| v.dot(d)).fold(f64::NEG_INFINITY, f64::max)
    }
    fn min(&self, d: Vec3) -> f64 {
        self.verts.iter().map(|v| v.dot(d)).fold(f64::INFINITY, f64::min)
    }
}

/// Contact between two placed hulls when they are closer than `margin`.
pub fn hulls(a: &Hull, pa: &Pose, b: &Hull, pb: &Pose, margin: f64) -> Option<Manifold> {
    // Work near the origin of `a` to keep precision far from the world origin.
    let shift = pa.p;
    let (la, lb) = (Placed::new(a, &Pose::new(Vec3::ZERO, pa.q)), Placed::new(b, &Pose::new(pb.p - shift, pb.q)));
    let deepest_face = |h: &Hull, p: &Placed, other: &Placed| {
        let mut best = (f64::NEG_INFINITY, 0);
        for i in 0..h.faces.len() {
            let (n, d) = p.face(h, i);
            let gap = other.min(n) - d;
            if gap > best.0 {
                best = (gap, i);
                if gap > margin {
                    break;
                }
            }
        }
        best
    };
    let fa = deepest_face(a, &la, &lb);
    if fa.0 > margin {
        return None;
    }
    let fb = deepest_face(b, &lb, &la);
    if fb.0 > margin {
        return None;
    }
    let between = (lb.at + lb.turn * b.bound.centre()) - (la.at + la.turn * a.bound.centre());
    let mut edge = (f64::NEG_INFINITY, Vec3::ZERO, Vec3::ZERO, Vec3::ZERO);
    for da in &a.dirs {
        let da = la.turn * *da;
        for db in &b.dirs {
            let db = lb.turn * *db;
            let axis = da.cross(db);
            let len = axis.length();
            if len < 1e-4 {
                continue;
            }
            let axis = if axis.dot(between) < 0.0 { -axis / len } else { axis / len };
            let gap = lb.min(axis) - la.max(axis);
            if gap > margin {
                return None;
            }
            if gap > edge.0 {
                edge = (gap, axis, da, db);
            }
        }
    }
    let face = fa.0.max(fb.0);
    let mut manifold = if edge.0 > face + 0.002 + 0.1 * face.abs() {
        edge_contact(a, &la, b, &lb, edge.1, edge.2, edge.3)
    } else if fb.0 > fa.0 + 0.001 {
        let mut m = clip(b, &lb, fb.1, a, &la, margin);
        m.normal = -m.normal;
        m
    } else {
        clip(a, &la, fa.1, b, &lb, margin)
    };
    for c in &mut manifold.points {
        c.point += shift;
    }
    (!manifold.points.is_empty()).then_some(manifold)
}

fn edge_contact(a: &Hull, la: &Placed, b: &Hull, lb: &Placed, axis: Vec3, da: Vec3, db: Vec3) -> Manifold {
    let pick = |h: &Hull, p: &Placed, dir: Vec3, sign: f64| {
        let mut best = (f64::NEG_INFINITY, Vec3::ZERO, Vec3::ZERO);
        for (i, j) in &h.edges {
            let (s, e) = (p.verts[*i as usize], p.verts[*j as usize]);
            if (e - s).normalize().dot(dir).abs() < 0.9999 {
                continue;
            }
            let reach = sign * (s + e).dot(axis);
            if reach > best.0 {
                best = (reach, s, e);
            }
        }
        (best.1, best.2)
    };
    let (p1, q1) = pick(a, la, da, 1.0);
    let (p2, q2) = pick(b, lb, db, -1.0);
    let (ca, cb) = nearest(p1, q1, p2, q2);
    Manifold { normal: axis, points: vec![Contact { point: (ca + cb) * 0.5, gap: (cb - ca).dot(axis) }] }
}

/// Closest points between two segments.
pub fn nearest(p1: Vec3, q1: Vec3, p2: Vec3, q2: Vec3) -> (Vec3, Vec3) {
    let (d1, d2, r) = (q1 - p1, q2 - p2, p1 - p2);
    let (a, e, f) = (d1.length_squared(), d2.length_squared(), d2.dot(r));
    if a < 1e-12 && e < 1e-12 {
        return (p1, p2);
    }
    let (s, t);
    if a < 1e-12 {
        (s, t) = (0.0, (f / e).clamp(0.0, 1.0));
    } else {
        let c = d1.dot(r);
        if e < 1e-12 {
            (s, t) = ((-c / a).clamp(0.0, 1.0), 0.0);
        } else {
            let b = d1.dot(d2);
            let den = a * e - b * b;
            let s0 = if den > 1e-12 { ((b * f - c * e) / den).clamp(0.0, 1.0) } else { 0.0 };
            let t0 = (b * s0 + f) / e;
            if t0 < 0.0 {
                (s, t) = ((-c / a).clamp(0.0, 1.0), 0.0);
            } else if t0 > 1.0 {
                (s, t) = (((b - c) / a).clamp(0.0, 1.0), 1.0);
            } else {
                (s, t) = (s0, t0);
            }
        }
    }
    (p1 + d1 * s, p2 + d2 * t)
}

fn clip(r: &Hull, lr: &Placed, face: usize, i: &Hull, li: &Placed, margin: f64) -> Manifold {
    let (n, d) = lr.face(r, face);
    let incident = (0..i.faces.len()).min_by(|a, b| (li.turn * i.faces[*a].normal).dot(n).total_cmp(&(li.turn * i.faces[*b].normal).dot(n))).unwrap();
    let mut poly: Vec<Vec3> = i.face_loop(incident).iter().map(|k| li.verts[*k as usize]).collect();
    let side = r.face_loop(face);
    for k in 0..side.len() {
        let (s, e) = (lr.verts[side[k] as usize], lr.verts[side[(k + 1) % side.len()] as usize]);
        let out = (e - s).cross(n);
        let len = out.length();
        if len < 1e-9 {
            continue;
        }
        let out = out / len;
        let edge = out.dot(s);
        let mut next = Vec::with_capacity(poly.len() + 1);
        for m in 0..poly.len() {
            let (p, q) = (poly[m], poly[(m + 1) % poly.len()]);
            let (dp, dq) = (out.dot(p) - edge, out.dot(q) - edge);
            if dp <= 0.0 {
                next.push(p);
            }
            if (dp < 0.0 && dq > 0.0) || (dp > 0.0 && dq < 0.0) {
                next.push(p + (q - p) * (dp / (dp - dq)));
            }
        }
        poly = next;
        if poly.is_empty() {
            break;
        }
    }
    let points: Vec<Contact> = poly
        .into_iter()
        .filter_map(|p| {
            let gap = n.dot(p) - d;
            (gap <= margin).then(|| Contact { point: p - n * (gap * 0.5), gap })
        })
        .collect();
    Manifold { normal: n, points: reduce(points, n) }
}

/// Keep the deepest point and the three that span the largest patch.
pub fn reduce(mut points: Vec<Contact>, n: Vec3) -> Vec<Contact> {
    if points.len() <= 4 {
        return points;
    }
    // Points that touch matter more than wider ones that merely come close.
    let near = points.iter().map(|c| c.gap).fold(f64::INFINITY, f64::min) + 0.004;
    if points.iter().filter(|c| c.gap <= near).count() >= 4 {
        points.retain(|c| c.gap <= near);
        if points.len() == 4 {
            return points;
        }
    }
    let mut keep = Vec::with_capacity(4);
    let take = |points: &mut Vec<Contact>, keep: &mut Vec<Contact>, score: &dyn Fn(&Contact) -> f64| {
        let i = (0..points.len()).max_by(|a, b| score(&points[*a]).total_cmp(&score(&points[*b]))).unwrap();
        keep.push(points.swap_remove(i));
    };
    take(&mut points, &mut keep, &|c| -c.gap);
    let a = keep[0].point;
    take(&mut points, &mut keep, &|c| (c.point - a).length_squared());
    let b = keep[1].point;
    let area = |p: Vec3| (b - a).cross(p - a).dot(n);
    take(&mut points, &mut keep, &|c| area(c.point).abs());
    let sign = area(keep[2].point).signum();
    take(&mut points, &mut keep, &|c| -sign * area(c.point));
    keep
}

/// Contacts of a hull with the ground. Each point carries its own normal, from hull to ground.
pub fn ground(h: &Hull, pose: &Pose, t: &Terrain, margin: f64, out: &mut Vec<Manifold>) {
    let turn = Mat3::from_quat(pose.q);
    let first = out.len();
    for v in &h.verts {
        let p = pose.p + turn * *v;
        let (z, n) = t.sample(p.x, p.y);
        let gap = (p.z - z) * n.z;
        if gap < margin {
            out.push(Manifold { normal: -n, points: vec![Contact { point: p - n * (gap * 0.5), gap }] });
        }
    }
    // A crest can poke into the underside between two corners.
    let b = h.aabb(pose);
    let size = b.max - b.min;
    if size.x > t.cell || size.y > t.cell {
        let lo = ((b.min.truncate() - t.origin) / t.cell).ceil();
        let hi = ((b.max.truncate() - t.origin) / t.cell).floor();
        if hi.x >= lo.x && hi.y >= lo.y && (hi.x - lo.x + 1.0) * (hi.y - lo.y + 1.0) <= 256.0 {
            for gy in lo.y as i64..=hi.y as i64 {
                for gx in lo.x as i64..=hi.x as i64 {
                    if gx < 0 || gy < 0 || gx >= t.nx as i64 || gy >= t.ny as i64 {
                        continue;
                    }
                    let z = t.heights[gy as usize * t.nx + gx as usize] as f64;
                    let p = Vec3::new(t.origin.x + gx as f64 * t.cell, t.origin.y + gy as f64 * t.cell, z);
                    let depth = h.depth_at(pose.inv_point(p));
                    if depth < 0.0 && depth > -0.3 {
                        out.push(Manifold { normal: -t.sample(p.x, p.y).1, points: vec![Contact { point: p, gap: depth }] });
                    }
                }
            }
        }
    }
    // Level patches need only four supports.
    if out.len() - first > 4 {
        let n = out[first].normal;
        if out[first..].iter().all(|m| m.normal.dot(n) > 0.999) {
            let points = reduce(out[first..].iter().map(|m| m.points[0]).collect(), n);
            out.truncate(first);
            out.push(Manifold { normal: n, points });
        }
    }
}
