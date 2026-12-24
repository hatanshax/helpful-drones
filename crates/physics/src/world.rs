//! The simulated world: finds contacts, then solves them with soft constraints over small sub-steps.
//!
//! The scheme is the "soft step" of Box2D v3 (Catto), extended to three dimensions: contacts are found
//! once per step, sub-steps integrate and solve, and a second pass without position bias removes the
//! velocity that the bias added. It is stable for tall stacks and large mass ratios, and deterministic.

use crate::body::*;
use crate::bvh::Bvh;
use crate::contact::{self, Manifold};
use crate::hull::Hull;
use crate::joint::{Joint, Link};
use crate::math::*;
use crate::terrain::Terrain;
use std::collections::HashMap;
use std::sync::Arc;

const SLOP: f64 = 0.0005;
const PUSH_OUT: f64 = 3.0;
const NONE: u32 = u32::MAX;
const GROUND: u64 = u64::MAX;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Soft {
    pub rate: f64,
    pub mass: f64,
    pub impulse: f64,
}

impl Soft {
    fn new(hertz: f64, damping: f64, h: f64) -> Self {
        let w = std::f64::consts::TAU * hertz.min(0.25 / h);
        let a1 = 2.0 * damping + h * w;
        let a2 = h * w * a1;
        let a3 = 1.0 / (1.0 + a2);
        Self { rate: w / a1, mass: a2 * a3, impulse: a3 }
    }
}

#[derive(Clone, Copy, Debug)]
struct Point {
    at: Vec3,
    ra: Vec3,
    rb: Vec3,
    gap: f64,
    mn: f64,
    mt: [f64; 2],
    jn: f64,
    jt: [f64; 2],
    approach: f64,
    peak: f64,
    /// Length of the last sub-step, to turn impulses into forces.
    span: f64,
}

struct Pair {
    key: (u64, u64),
    a: u32,
    b: u32,
    n: Vec3,
    t: [Vec3; 2],
    /// Friction along each tangent.
    grip: [f64; 2],
    /// Wanted slip along the first tangent: the belt speed.
    drive: f64,
    bounce: f64,
    surface: u8,
    points: Vec<Point>,
}

/// What a contact did during the last step.
#[derive(Clone, Copy, Debug)]
pub struct Touch {
    pub body: BodyId,
    pub other: Option<BodyId>,
    /// Which collider of `body`.
    pub collider: usize,
    pub point: Vec3,
    /// From `body` outwards.
    pub normal: Vec3,
    /// Normal force, N.
    pub force: f64,
    /// Friction on `body`, N.
    pub drag: Vec3,
    /// Closing speed when the contact began, m/s.
    pub approach: f64,
    pub surface: u8,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Struck {
    Ground,
    Fixed(usize),
    Body(BodyId),
}

#[derive(Clone, Copy, Debug)]
pub struct RayHit {
    pub distance: f64,
    pub point: Vec3,
    pub normal: Vec3,
    pub struck: Struck,
    pub surface: u8,
}

pub struct World {
    pub gravity: Vec3,
    pub bodies: Vec<Body>,
    pub joints: Vec<Joint>,
    pub terrain: Option<Terrain>,
    /// Friction and bounce per ground surface index.
    pub ground: Vec<Material>,
    fixed: Vec<Fixed>,
    gone: Vec<bool>,
    fixed_bounds: Vec<Aabb>,
    fixed_tree: Bvh,
    stale: bool,
    pairs: Vec<Pair>,
    elapsed: f64,
}

impl Default for World {
    fn default() -> Self {
        Self::new()
    }
}

impl World {
    pub fn new() -> Self {
        Self {
            gravity: Vec3::new(0.0, 0.0, -crate::G),
            bodies: Vec::new(),
            joints: Vec::new(),
            terrain: None,
            ground: vec![Material::default()],
            fixed: Vec::new(),
            gone: Vec::new(),
            fixed_bounds: Vec::new(),
            fixed_tree: Bvh::default(),
            stale: false,
            pairs: Vec::new(),
            elapsed: 0.0,
        }
    }

    pub fn time(&self) -> f64 {
        self.elapsed
    }

    pub fn add(&mut self, body: Body) -> BodyId {
        self.bodies.push(body);
        BodyId(self.bodies.len() as u32 - 1)
    }
    pub fn body(&self, id: BodyId) -> &Body {
        &self.bodies[id.0 as usize]
    }
    pub fn body_mut(&mut self, id: BodyId) -> &mut Body {
        &mut self.bodies[id.0 as usize]
    }
    /// Ids stay valid; the body no longer moves, collides or is hit by rays.
    pub fn retire(&mut self, id: BodyId) {
        self.wake(id);
        self.bodies[id.0 as usize].live = false;
    }

    pub fn fix(&mut self, item: Fixed) -> usize {
        self.fixed_bounds.push(item.hull.aabb(&item.pose));
        self.fixed.push(item);
        self.gone.push(false);
        self.stale = true;
        self.fixed.len() - 1
    }
    pub fn fixed(&self) -> &[Fixed] {
        &self.fixed
    }
    pub fn unfix(&mut self, index: usize) {
        if !self.gone[index] {
            self.gone[index] = true;
            self.fixed_bounds[index] = Aabb::EMPTY;
            self.stale = true;
        }
    }
    pub fn is_fixed(&self, index: usize) -> bool {
        !self.gone[index]
    }

    pub fn weld(&mut self, a: BodyId, b: Option<BodyId>, anchor: Vec3, force: f64, torque: f64) -> usize {
        self.join(a, b, anchor, Vec3::Y, Link::Weld { force, torque })
    }
    /// `axis` in world space; positive angles turn `b` about it.
    pub fn join(&mut self, a: BodyId, b: Option<BodyId>, anchor: Vec3, axis: Vec3, link: Link) -> usize {
        self.joints.push(Joint::new(&self.bodies, a, b, anchor, axis, link));
        self.joints.len() - 1
    }
    pub fn rope(&mut self, a: BodyId, b: Option<BodyId>, at_a: Vec3, at_b: Vec3, length: f64) -> usize {
        self.joints.push(Joint::rope(&self.bodies, a, b, at_a, at_b, length));
        self.joints.len() - 1
    }

    /// Wakes a body and everything that fell asleep with it.
    pub fn wake(&mut self, id: BodyId) {
        let island = self.bodies[id.0 as usize].island;
        if !self.bodies[id.0 as usize].asleep {
            self.bodies[id.0 as usize].still = 0.0;
            return;
        }
        for b in self.bodies.iter_mut().filter(|b| b.asleep && b.island == island) {
            b.asleep = false;
            b.still = 0.0;
        }
    }

    pub fn put_to_sleep(&mut self) {
        for (i, b) in self.bodies.iter_mut().enumerate() {
            if b.sleeps {
                (b.asleep, b.island, b.vel, b.spin) = (true, i as u32, Vec3::ZERO, Vec3::ZERO);
            }
        }
    }

    fn refresh_fixed(&mut self) {
        if self.stale {
            self.fixed_tree = Bvh::build(&self.fixed_bounds);
            self.stale = false;
        }
    }

    /// Call after adding scenery and before querying it, if no step runs in between.
    pub fn prepare(&mut self) {
        self.refresh_fixed();
    }

    /// Advance by `dt`. `forces` runs before every sub-step and applies loads for its duration.
    pub fn step(&mut self, dt: f64, substeps: usize, mut forces: impl FnMut(&mut World, f64)) {
        let h = dt / substeps as f64;
        self.refresh_fixed();
        self.find_contacts(dt);
        for b in &mut self.bodies {
            b.refresh();
        }
        self.prepare_contacts();
        let (contact, joint) = (Soft::new(60.0, 10.0, h), Soft::new(60.0, 2.0, h));
        let mut joints = std::mem::take(&mut self.joints);
        for _ in 0..substeps {
            self.joints = joints;
            forces(self, h);
            joints = std::mem::take(&mut self.joints);
            for b in self.bodies.iter_mut().filter(|b| b.live && !b.asleep) {
                b.vel += (self.gravity + b.force * b.inv_mass) * h;
                b.gyrate(h);
                b.spin += b.world_inv * b.torque * h;
                b.vel /= 1.0 + b.damp.0 * h;
                b.spin /= 1.0 + b.damp.1 * h;
                (b.force, b.torque) = (Vec3::ZERO, Vec3::ZERO);
            }
            for j in &mut joints {
                if j.active(&self.bodies) {
                    j.warm(&mut self.bodies);
                }
            }
            warm(&mut self.bodies, &self.pairs);
            for j in &mut joints {
                if j.active(&self.bodies) {
                    j.solve(&mut self.bodies, h, joint, true);
                }
            }
            solve(&mut self.bodies, &mut self.pairs, h, contact, true);
            for b in self.bodies.iter_mut().filter(|b| b.live && !b.asleep) {
                let (d, r) = (b.vel * h, b.spin * h);
                b.pose.p += d;
                b.pose.q = spin(b.pose.q, r);
                b.dp += d;
                b.dr += r;
            }
            for j in &mut joints {
                if j.active(&self.bodies) {
                    j.solve(&mut self.bodies, h, joint, false);
                }
            }
            solve(&mut self.bodies, &mut self.pairs, h, contact, false);
        }
        for j in joints.iter_mut().filter(|j| j.active(&self.bodies)) {
            j.settle(h);
        }
        self.joints = joints;
        self.bounce();
        self.rest(dt);
        self.elapsed += dt;
    }

    fn find_contacts(&mut self, dt: f64) {
        let bounds: Vec<Aabb> = self
            .bodies
            .iter()
            .map(|b| if b.live { b.colliders.iter().fold(Aabb::EMPTY, |a, c| a.union(&c.hull.aabb(&b.pose.then(&c.local)))).grow(0.02 + b.vel.length() * dt) } else { Aabb::EMPTY })
            .collect();
        let tree = Bvh::build(&bounds);
        let mut pairs: Vec<(u32, u32)> = Vec::new();
        for (i, b) in self.bodies.iter().enumerate().filter(|(_, b)| b.live && !b.asleep) {
            tree.overlaps(&bounds[i], |j| {
                let o = &self.bodies[j as usize];
                let i = i as u32;
                if j != i && (o.asleep || i < j) && o.live && (b.mask & o.layer) != 0 && (o.mask & b.layer) != 0 {
                    pairs.push((i.min(j), i.max(j)));
                }
            });
        }
        pairs.sort_unstable();
        for (a, b) in &pairs {
            // Contact with a sleeping neighbour only matters if one of them moves.
            for (idle, mover) in [(*a, *b), (*b, *a)] {
                let m = &self.bodies[mover as usize];
                if self.bodies[idle as usize].asleep && m.vel.length_squared().max(m.spin.length_squared()) > 1e-3 {
                    self.wake(BodyId(idle));
                }
            }
        }
        let linked: std::collections::HashSet<(u32, u32)> = self.joints.iter().filter(|j| !j.broken).filter_map(|j| j.b.map(|b| (j.a.0.min(b.0), j.a.0.max(b.0)))).collect();

        let mut fresh: Vec<Pair> = Vec::new();
        let place = |b: &Body| b.colliders.iter().map(|c| b.pose.then(&c.local)).collect::<Vec<_>>();
        for (ia, ib) in pairs {
            if linked.contains(&(ia, ib)) {
                continue;
            }
            let (a, b) = (&self.bodies[ia as usize], &self.bodies[ib as usize]);
            let margin = 0.02 + (a.vel - b.vel).length() * dt;
            let (pa, pb) = (place(a), place(b));
            for (ka, ca) in a.colliders.iter().enumerate() {
                let ba = ca.hull.aabb(&pa[ka]).grow(margin);
                for (kb, cb) in b.colliders.iter().enumerate() {
                    if !ba.overlaps(&cb.hull.aabb(&pb[kb])) {
                        continue;
                    }
                    if let Some(m) = contact::hulls(&ca.hull, &pa[ka], &cb.hull, &pb[kb], margin) {
                        let key = ((ia as u64) << 16 | ka as u64, (ib as u64) << 16 | kb as u64);
                        fresh.push(self.pair(key, ia, ib, ca, &cb.material, cb.belt, m));
                    }
                }
            }
        }
        for (ia, a) in self.bodies.iter().enumerate().filter(|(_, b)| b.live && !b.asleep) {
            let margin = 0.02 + a.vel.length() * dt;
            for (ka, ca) in a.colliders.iter().enumerate() {
                let pose = a.pose.then(&ca.local);
                let key = (ia as u64) << 16 | ka as u64;
                let bound = ca.hull.aabb(&pose).grow(margin);
                let mut near = Vec::new();
                self.fixed_tree.overlaps(&bound, |i| {
                    if bound.overlaps(&self.fixed_bounds[i as usize]) {
                        near.push(i);
                    }
                });
                near.sort_unstable();
                for i in near {
                    let f = &self.fixed[i as usize];
                    if self.gone[i as usize] || a.mask & f.layer == 0 {
                        continue;
                    }
                    if let Some(m) = contact::hulls(&ca.hull, &pose, &f.hull, &f.pose, margin) {
                        fresh.push(self.pair((key, 1 << 48 | i as u64), ia as u32, NONE, ca, &f.material, None, m));
                    }
                }
                if let Some(t) = &self.terrain {
                    let mut all = Vec::new();
                    contact::ground(&ca.hull, &pose, t, margin, &mut all);
                    for m in all {
                        let p = m.points[0].point;
                        let s = t.surface_at(p.x, p.y);
                        let mut material = self.ground.get(s as usize).copied().unwrap_or_default();
                        material.surface = s;
                        fresh.push(self.pair((key, GROUND), ia as u32, NONE, ca, &material, None, m));
                    }
                }
            }
        }
        self.carry_over(&mut fresh);
        self.pairs = fresh;
    }

    fn pair(&self, key: (u64, u64), a: u32, b: u32, ca: &Collider, mb: &Material, belt_b: Option<Belt>, m: Manifold) -> Pair {
        let body = &self.bodies[a as usize];
        let mu = (ca.material.friction * mb.friction).sqrt();
        let (mut t, mut grip, mut drive) = (tangents(m.normal), [mu, mu], 0.0);
        // The belt runs perpendicular to its axle and to the contact normal, wherever around the loop.
        let belts = [(ca.belt, body.pose.q, 1.0), (belt_b, if b == NONE { Quat::IDENTITY } else { self.bodies[b as usize].pose.q }, -1.0)];
        for (belt, q, side) in belts {
            let Some(belt) = belt else { continue };
            let along = (q * belt.axis).cross(-m.normal * side);
            if along.length() > 0.3 {
                let along = along.normalize();
                t = (along, m.normal.cross(along));
                grip = [mu, mu * belt.side_grip];
                drive = belt.speed * side;
            }
        }
        let pb = if b == NONE { None } else { Some(self.bodies[b as usize].pose.p) };
        Pair {
            key,
            a,
            b,
            n: m.normal,
            t: [t.0, t.1],
            grip,
            drive,
            bounce: ca.material.bounce.max(mb.bounce),
            surface: mb.surface,
            points: m
                .points
                .iter()
                .map(|c| Point {
                    at: c.point,
                    ra: c.point - body.pose.p,
                    rb: pb.map_or(Vec3::ZERO, |p| c.point - p),
                    gap: c.gap,
                    mn: 0.0,
                    mt: [0.0; 2],
                    jn: 0.0,
                    jt: [0.0; 2],
                    approach: 0.0,
                    peak: 0.0,
                    span: 1.0,
                })
                .collect(),
        }
    }

    /// Start from the impulses of the previous step at points that are still there.
    fn carry_over(&self, fresh: &mut [Pair]) {
        let mut old: HashMap<(u64, u64), Vec<usize>> = HashMap::with_capacity(self.pairs.len());
        for (i, p) in self.pairs.iter().enumerate() {
            old.entry(p.key).or_default().push(i);
        }
        for p in fresh.iter_mut() {
            let Some(before) = old.get(&p.key) else { continue };
            for c in &mut p.points {
                let mut best = (power(0.03, 2), None);
                for i in before {
                    let q = &self.pairs[*i];
                    if q.n.dot(p.n) < 0.9 {
                        continue;
                    }
                    for o in &q.points {
                        let d = (o.at - c.at).length_squared();
                        if d < best.0 {
                            best = (d, Some((q, o)));
                        }
                    }
                }
                if let (_, Some((q, o))) = best {
                    c.jn = o.jn;
                    let j = q.t[0] * o.jt[0] + q.t[1] * o.jt[1];
                    c.jt = [j.dot(p.t[0]), j.dot(p.t[1])];
                }
            }
        }
    }

    fn prepare_contacts(&mut self) {
        let bodies = &self.bodies;
        for p in &mut self.pairs {
            let a = &bodies[p.a as usize];
            let b = (p.b != NONE).then(|| &bodies[p.b as usize]);
            let load = |d: Vec3, ra: Vec3, rb: Vec3| {
                let c = ra.cross(d);
                let mut k = a.inv_mass + c.dot(a.world_inv * c);
                if let Some(b) = b {
                    let c = rb.cross(d);
                    k += b.inv_mass + c.dot(b.world_inv * c);
                }
                1.0 / k
            };
            for c in &mut p.points {
                c.mn = load(p.n, c.ra, c.rb);
                c.mt = [load(p.t[0], c.ra, c.rb), load(p.t[1], c.ra, c.rb)];
                c.approach = -(b.map_or(Vec3::ZERO, |b| b.velocity_at(c.rb)) - a.velocity_at(c.ra)).dot(p.n);
                c.peak = 0.0;
            }
        }
    }

    fn bounce(&mut self) {
        for p in self.pairs.iter_mut().filter(|p| p.bounce > 0.0) {
            // Corners of one face share the rebound, which takes a few rounds to balance.
            for i in (0..p.points.len()).cycle().take(p.points.len() * 8) {
                let c = p.points[i];
                if c.approach < 0.8 || c.peak == 0.0 {
                    continue;
                }
                let speed = slip(&self.bodies, p.a, p.b, c.ra, c.rb).dot(p.n);
                let total = (c.jn - c.mn * (speed - p.bounce * c.approach)).max(0.0);
                p.points[i].jn = total;
                push(&mut self.bodies, p.a, p.b, c.ra, c.rb, p.n * (total - c.jn));
            }
        }
    }

    fn rest(&mut self, dt: f64) {
        for b in self.bodies.iter_mut().filter(|b| b.live && !b.asleep) {
            let still = b.vel.length_squared() < 0.0025 && b.spin.length_squared() < 0.01;
            b.still = if still && b.sleeps { b.still + dt } else { 0.0 };
        }
        // Bodies sleep only as whole groups that touch or are jointed.
        let mut root: Vec<u32> = (0..self.bodies.len() as u32).collect();
        fn find(root: &mut [u32], mut i: u32) -> u32 {
            while root[i as usize] != i {
                root[i as usize] = root[root[i as usize] as usize];
                i = root[i as usize];
            }
            i
        }
        let links = self.pairs.iter().filter(|p| p.b != NONE).map(|p| (p.a, p.b)).chain(self.joints.iter().filter(|j| !j.broken).filter_map(|j| j.b.map(|b| (j.a.0, b.0))));
        for (a, b) in links {
            let (ra, rb) = (find(&mut root, a), find(&mut root, b));
            root[ra.max(rb) as usize] = ra.min(rb);
        }
        let mut quiet = vec![f64::INFINITY; self.bodies.len()];
        for i in 0..self.bodies.len() {
            if self.bodies[i].live && !self.bodies[i].asleep {
                let r = find(&mut root, i as u32) as usize;
                quiet[r] = quiet[r].min(self.bodies[i].still);
            }
        }
        for i in 0..self.bodies.len() {
            let r = find(&mut root, i as u32);
            let b = &mut self.bodies[i];
            if b.live && !b.asleep && quiet[r as usize] > 0.5 {
                (b.asleep, b.island, b.vel, b.spin) = (true, r, Vec3::ZERO, Vec3::ZERO);
            }
        }
    }

    pub fn touches(&self) -> impl Iterator<Item = Touch> + '_ {
        self.pairs.iter().flat_map(move |p| {
            p.points.iter().filter(|c| c.peak > 0.0).flat_map(move |c| {
                let one = Touch {
                    body: BodyId(p.a),
                    other: (p.b != NONE).then_some(BodyId(p.b)),
                    collider: (p.key.0 & 0xffff) as usize,
                    point: c.at,
                    normal: p.n,
                    force: c.peak,
                    drag: -(p.t[0] * c.jt[0] + p.t[1] * c.jt[1]) / c.span,
                    approach: c.approach.max(0.0),
                    surface: p.surface,
                };
                let two = (p.b != NONE).then(|| Touch { body: BodyId(p.b), other: Some(BodyId(p.a)), collider: (p.key.1 & 0xffff) as usize, normal: -p.n, drag: -one.drag, ..one });
                std::iter::once(one).chain(two)
            })
        })
    }

    /// Nearest thing along a ray. `skip` ignores one body and `mask` selects layers.
    pub fn ray(&self, from: Vec3, dir: Vec3, max: f64, mask: u32, skip: Option<BodyId>) -> Option<RayHit> {
        let hit = |(distance, normal): (f64, Vec3), struck: Struck, surface: u8| RayHit { distance, point: from + dir * distance, normal, struck, surface };
        let mut best = self.terrain.as_ref().and_then(|t| {
            let (d, n) = t.ray(from, dir, max)?;
            let p = from + dir * d;
            Some(hit((d, n), Struck::Ground, t.surface_at(p.x, p.y)))
        });
        let far = best.map_or(max, |b| b.distance);
        self.fixed_tree.ray(&self.fixed_bounds, from, dir, far, |i, far| {
            let f = &self.fixed[i as usize];
            match f.hull.ray_at(&f.pose, from, dir, far).filter(|_| f.layer & mask != 0) {
                Some(at) => best.insert(hit(at, Struck::Fixed(i as usize), f.material.surface)).distance,
                None => far,
            }
        });
        let mut far = best.map_or(max, |b| b.distance);
        for (i, b) in self.loose(mask, skip) {
            if !b.near(from, dir, far) {
                continue;
            }
            for c in &b.colliders {
                if let Some(at) = c.hull.ray_at(&b.pose.then(&c.local), from, dir, far) {
                    far = best.insert(hit(at, Struck::Body(i), c.material.surface)).distance;
                }
            }
        }
        best
    }

    /// Whether nothing stands between two points.
    pub fn clear(&self, from: Vec3, to: Vec3, mask: u32, skip: Option<BodyId>) -> bool {
        let d = to - from;
        let len = d.length();
        if len < 1e-6 {
            return true;
        }
        let (dir, far) = (d / len, len - 1e-3);
        let mut free = true;
        self.fixed_tree.ray(&self.fixed_bounds, from, dir, far, |i, far| {
            let f = &self.fixed[i as usize];
            free = f.layer & mask == 0 || f.hull.ray_at(&f.pose, from, dir, far).is_none();
            // One is enough.
            if free { far } else { -1.0 }
        });
        free && self.terrain.as_ref().is_none_or(|t| t.ray(from, dir, far).is_none())
            && !self.loose(mask, skip).any(|(_, b)| b.near(from, dir, far) && b.colliders.iter().any(|c| c.hull.ray_at(&b.pose.then(&c.local), from, dir, far).is_some()))
    }

    /// The bodies on some layers, all but one.
    fn loose(&self, mask: u32, skip: Option<BodyId>) -> impl Iterator<Item = (BodyId, &Body)> {
        self.bodies.iter().enumerate().map(|(i, b)| (BodyId(i as u32), b)).filter(move |(i, b)| b.live && b.layer & mask != 0 && skip != Some(*i))
    }

    /// Walks every solid a segment passes through: `visit(surface, thickness)`. Ground counts as one solid.
    pub fn through(&self, from: Vec3, to: Vec3, mask: u32, mut visit: impl FnMut(u8, f64)) {
        let d = to - from;
        let len = d.length();
        if len < 1e-6 {
            return;
        }
        let dir = d / len;
        self.fixed_tree.ray(&self.fixed_bounds, from, dir, len, |i, far| {
            let f = &self.fixed[i as usize];
            if f.layer & mask != 0 {
                let inv = f.pose.q.inverse();
                let chord = f.hull.chord(inv * (from - f.pose.p), inv * dir, len);
                if chord > 0.0 {
                    visit(f.material.surface, chord);
                }
            }
            far
        });
        if let Some(t) = &self.terrain {
            let steps = (len / t.cell).ceil().clamp(1.0, 400.0) as usize;
            let part = len / steps as f64;
            let buried = (0..steps).filter(|k| {
                let p = from + dir * (part * (*k as f64 + 0.5));
                p.z < t.height(p.x, p.y)
            });
            let depth = buried.count() as f64 * part;
            if depth > 0.0 {
                visit(u8::MAX, depth);
            }
        }
    }

    /// Fixed items whose bounds overlap a box.
    pub fn fixed_near(&self, query: &Aabb) -> Vec<usize> {
        let mut out = Vec::new();
        self.fixed_tree.overlaps(query, |i| {
            if self.fixed_bounds[i as usize].overlaps(query) {
                out.push(i as usize);
            }
        });
        out.sort_unstable();
        out
    }

    /// Whether a hull placed here would overlap scenery.
    pub fn blocked(&self, hull: &Arc<Hull>, pose: &Pose, mask: u32) -> bool {
        self.fixed_near(&hull.aabb(pose)).into_iter().any(|i| {
            let f = &self.fixed[i];
            f.layer & mask != 0 && contact::hulls(hull, pose, &f.hull, &f.pose, 0.0).is_some()
        })
    }
}

fn slip(bodies: &[Body], a: u32, b: u32, ra: Vec3, rb: Vec3) -> Vec3 {
    let vb = if b == NONE { Vec3::ZERO } else { bodies[b as usize].velocity_at(rb) };
    vb - bodies[a as usize].velocity_at(ra)
}

fn push(bodies: &mut [Body], a: u32, b: u32, ra: Vec3, rb: Vec3, j: Vec3) {
    bodies[a as usize].kick(-j, ra);
    if b != NONE {
        bodies[b as usize].kick(j, rb);
    }
}

fn warm(bodies: &mut [Body], pairs: &[Pair]) {
    for p in pairs {
        for c in &p.points {
            let j = p.n * c.jn + p.t[0] * c.jt[0] + p.t[1] * c.jt[1];
            push(bodies, p.a, p.b, c.ra, c.rb, j);
        }
    }
}

fn solve(bodies: &mut [Body], pairs: &mut [Pair], h: f64, soft: Soft, bias: bool) {
    for p in pairs {
        let (da, ra) = (bodies[p.a as usize].dp, bodies[p.a as usize].dr);
        let (db, rb) = if p.b == NONE { (Vec3::ZERO, Vec3::ZERO) } else { (bodies[p.b as usize].dp, bodies[p.b as usize].dr) };
        for c in &mut p.points {
            let moved = (db + rb.cross(c.rb)) - (da + ra.cross(c.ra));
            let gap = c.gap + moved.dot(p.n);
            let (push_back, mass, relax) = if gap > 0.0 {
                (gap / h, 1.0, 0.0)
            } else if bias {
                ((soft.rate * (gap + SLOP).min(0.0)).max(-PUSH_OUT), soft.mass, soft.impulse)
            } else {
                (0.0, 1.0, 0.0)
            };
            let speed = slip(bodies, p.a, p.b, c.ra, c.rb).dot(p.n);
            let j = -c.mn * mass * (speed + push_back) - relax * c.jn;
            let total = (c.jn + j).max(0.0);
            let j = total - c.jn;
            c.jn = total;
            c.peak = c.peak.max(total / h);
            c.span = h;
            push(bodies, p.a, p.b, c.ra, c.rb, p.n * j);
        }
        for c in &mut p.points {
            if c.jn == 0.0 && c.jt == [0.0; 2] {
                continue;
            }
            let v = slip(bodies, p.a, p.b, c.ra, c.rb);
            // `a` moves along the belt at the drive speed relative to `b`.
            let mut j0 = c.jt[0] - c.mt[0] * (v.dot(p.t[0]) + p.drive);
            let mut j1 = c.jt[1] - c.mt[1] * v.dot(p.t[1]);
            let (m0, m1) = (p.grip[0] * c.jn, p.grip[1] * c.jn);
            let over = if m0 > 0.0 && m1 > 0.0 { (power(j0 / m0, 2) + power(j1 / m1, 2)).sqrt() } else { f64::INFINITY };
            if over > 1.0 {
                (j0, j1) = if over.is_finite() { (j0 / over, j1 / over) } else { (0.0, 0.0) };
            }
            let j = p.t[0] * (j0 - c.jt[0]) + p.t[1] * (j1 - c.jt[1]);
            c.jt = [j0, j1];
            push(bodies, p.a, p.b, c.ra, c.rb, j);
        }
    }
}
