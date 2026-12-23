//! The live digital twin: the pre-disaster model, overwritten cell by cell with what the vehicles have seen.
//!
//! The true ground state is kept apart from what is known. Crews are only ever routed over known ground.

use crate::env::Water;
use crate::layer;
use crate::sense::Eye;
use hd_physics::{Hull, Pose, Terrain, Vec2, Vec3, World};
use rayon::prelude::*;
use serde::Serialize;
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::sync::Arc;

pub const CELL: f64 = 2.0;
/// Coarsest picture, in metres per pixel, from which the ground can be judged.
const DETAIL: f64 = 0.055;
/// Deepest water a rescuer may wade, m.
const WADE: f64 = 0.45;

#[derive(Clone, Copy, Debug, Default)]
struct Truth {
    floor: f32,
    /// Of whatever lies or stands there.
    top: f32,
    /// How much effort crossing takes; zero when impossible on foot.
    effort: f32,
    /// Bit per neighbour that can be stepped to.
    links: u8,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Way {
    Unknown,
    /// A car gets through.
    Open,
    /// People and small robots only.
    Foot,
    Blocked,
}

const AROUND: [(i64, i64); 8] = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)];

pub struct Twin {
    pub origin: Vec2,
    pub nx: usize,
    pub ny: usize,
    truth: Vec<Truth>,
    before: Vec<f32>,
    /// When each cell was last seen, or negative.
    seen: Vec<f32>,
    /// Counts changes, so a display knows when to refresh.
    pub version: u64,
}

impl Twin {
    pub fn new(world: &World, before: &Terrain) -> Self {
        let size = (before.nx - 1) as f64 * before.cell;
        let nx = (size / CELL) as usize;
        let ny = ((before.ny - 1) as f64 * before.cell / CELL) as usize;
        let mut twin = Self { origin: before.origin, nx, ny, truth: vec![Truth::default(); nx * ny], before: Vec::new(), seen: vec![-1.0; nx * ny], version: 1 };
        twin.before = (0..nx * ny).map(|i| { let c = twin.centre(i); before.height(c.x, c.y) as f32 }).collect();
        twin.refresh(world, None);
        twin
    }

    pub fn centre(&self, i: usize) -> Vec2 {
        self.origin + Vec2::new((i % self.nx) as f64 + 0.5, (i / self.nx) as f64 + 0.5) * CELL
    }

    pub fn index(&self, p: Vec2) -> Option<usize> {
        let g = (p - self.origin) / CELL;
        (g.x >= 0.0 && g.y >= 0.0 && g.x < self.nx as f64 && g.y < self.ny as f64).then(|| g.y as usize * self.nx + g.x as usize)
    }

    fn beside(&self, i: usize, k: usize) -> Option<usize> {
        let (x, y) = ((i % self.nx) as i64 + AROUND[k].0, (i / self.nx) as i64 + AROUND[k].1);
        (x >= 0 && y >= 0 && x < self.nx as i64 && y < self.ny as i64).then(|| y as usize * self.nx + x as usize)
    }

    /// Re-derives the true state, everywhere or around a point after something moved.
    pub fn refresh(&mut self, world: &World, near: Option<(Vec2, f64)>) {
        let Some(ground) = &world.terrain else { return };
        let body = Arc::new(Hull::cuboid(Vec3::new(0.22, 0.22, 0.62)));
        let me = &*self;
        let wanted = |i: usize| near.is_none_or(|(p, r)| (me.centre(i) - p).length() < r);
        let fresh: Vec<Truth> = (0..me.truth.len())
            .into_par_iter()
            .map(|i| {
                if !wanted(i) {
                    return me.truth[i];
                }
                let c = me.centre(i);
                let floor = ground.height(c.x, c.y);
                let top = world.ray(Vec3::new(c.x, c.y, floor + 40.0), -Vec3::Z, 45.0, layer::SOLID, None).map_or(floor, |h| h.point.z);
                // Try to stand at five spots of the cell, on low debris if need be.
                let (mut good, mut climb) = (0, 0.0_f64);
                for (dx, dy) in [(0.0, 0.0), (0.55, 0.55), (-0.55, 0.55), (0.55, -0.55), (-0.55, -0.55)] {
                    let (x, y) = (c.x + dx, c.y + dy);
                    let g = ground.height(x, y);
                    let foot = world.ray(Vec3::new(x, y, g + 2.0), -Vec3::Z, 2.5, layer::SOLID, None).map_or(g, |h| h.point.z);
                    if foot - g < 0.75 && !world.blocked(&body, &Pose::at(Vec3::new(x, y, foot + 0.95)), layer::SOLID) {
                        good += 1;
                        climb += (foot - g).max(0.0);
                    }
                }
                let effort = if good >= 3 { 1.0 + 3.0 * climb / good as f64 } else { 0.0 };
                Truth { floor: floor as f32, top: top as f32, effort: effort as f32, links: 0 }
            })
            .collect();
        let linked: Vec<u8> = (0..fresh.len())
            .into_par_iter()
            .map(|i| {
                if !wanted(i) {
                    return me.truth[i].links;
                }
                let a = fresh[i];
                let mut bits = 0;
                for k in 0..8 {
                    let Some(j) = me.beside(i, k) else { continue };
                    let b = fresh[j];
                    let step = (a.floor - b.floor).abs() / if k % 2 == 1 { 1.41 } else { 1.0 };
                    if a.effort == 0.0 || b.effort == 0.0 || step > 1.5 {
                        continue;
                    }
                    // Thin walls and fences hide between samples; look across.
                    let (p, q) = (me.centre(i).extend(a.floor as f64 + 0.95), me.centre(j).extend(b.floor as f64 + 0.95));
                    if world.clear(p, q, layer::SOLID, None) {
                        bits |= 1 << k;
                    }
                }
                bits
            })
            .collect();
        for ((t, f), links) in self.truth.iter_mut().zip(fresh).zip(linked) {
            *t = Truth { links, ..f };
        }
        self.version += 1;
    }

    /// Marks what a camera picture covers well enough to judge.
    pub fn observe(&mut self, world: &World, eye: &Eye, pose: &Pose, me: hd_physics::BodyId, time: f64, haze: f64) -> usize {
        let per_metre = 2.0 * (eye.fov * 0.5).tan() / crate::sense::camera::LINES;
        let reach = (DETAIL / per_metre).min(haze);
        let (w, h) = (26, 15);
        let mut hits = Vec::new();
        for j in 0..h {
            for i in 0..w {
                let at = Vec2::new((i as f64 + 0.5) / w as f64 * 2.0 - 1.0, (j as f64 + 0.5) / h as f64 * 2.0 - 1.0) * Vec2::new(16.0 / 9.0, 1.0) * 0.96;
                let way = eye.ray(pose, at);
                if let Some(hit) = world.ray(pose.p, way, reach, layer::SOLID, Some(me))
                    && way.dot(hit.normal).abs() > 0.12
                {
                    hits.push(hit.point.truncate());
                }
            }
        }
        let mut fresh = 0;
        for p in hits {
            // A ray speaks for the pixels around it.
            for d in [Vec2::ZERO, Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
                if let Some(i) = self.index(p + d * CELL * 0.7) {
                    fresh += (self.seen[i] < 0.0) as usize;
                    self.seen[i] = time as f32;
                }
            }
        }
        if fresh > 0 {
            self.version += 1;
        }
        fresh
    }

    pub fn reveal(&mut self, near: Vec2, radius: f64, time: f64) {
        for i in 0..self.seen.len() {
            if (self.centre(i) - near).length() < radius {
                self.seen[i] = time as f32;
            }
        }
        self.version += 1;
    }

    /// What was known around here no longer holds.
    pub fn forget(&mut self, near: Vec2, radius: f64) {
        for i in 0..self.seen.len() {
            if (self.centre(i) - near).length() < radius {
                self.seen[i] = -1.0;
            }
        }
        self.version += 1;
    }

    /// Whether the ground really is in a bad way somewhere near a point. For judging reports, not for display.
    pub fn trouble(&self, p: Vec2, water: Option<&Water>) -> bool {
        (0..9).filter_map(|k| self.index(p + Vec2::new((k % 3) as f64 - 1.0, (k / 3) as f64 - 1.0) * CELL)).any(|i| {
            let t = self.truth[i];
            let deep = water.and_then(|w| w.at(self.centre(i))).map_or(0.0, |h| h.depth);
            t.effort == 0.0 || t.top - t.floor > 0.5 || (t.floor - self.before[i]).abs() > 0.25 || deep > 0.3
        })
    }

    pub fn known(&self, p: Vec2) -> bool {
        self.index(p).is_some_and(|i| self.seen[i] >= 0.0)
    }

    /// Cells within a polygon.
    pub fn inside(&self, outline: &[Vec2]) -> Vec<usize> {
        (0..self.seen.len()).filter(|i| inside(outline, self.centre(*i))).collect()
    }

    /// Share of some cells that has been seen.
    pub fn coverage(&self, cells: &[usize]) -> f64 {
        cells.iter().filter(|i| self.seen[**i] >= 0.0).count() as f64 / cells.len().max(1) as f64
    }

    /// Whether a road stretch is known to be usable, judged over its width.
    pub fn road(&self, a: Vec2, b: Vec2, width: f64, water: Option<&Water>) -> Way {
        let d = b - a;
        let n = (d.length() / 1.0).ceil().max(1.0) as usize;
        let across = d.normalize_or_zero().perp();
        let mut worst = Way::Open;
        let mut last: Option<f32> = None;
        for k in 0..=n {
            let p = a + d * (k as f64 / n as f64);
            let (mut car, mut foot) = (0, 0);
            for s in [-0.36, 0.0, 0.36] {
                let q = p + across * width * s;
                let Some(i) = self.index(q) else { continue };
                if self.seen[i] < 0.0 {
                    return Way::Unknown;
                }
                let t = self.truth[i];
                let deep = water.and_then(|w| w.at(q)).map_or(0.0, |h| h.depth);
                foot += (t.effort > 0.0 && deep < WADE) as u32;
                car += (t.effort > 0.0 && t.effort < 1.2 && t.top - t.floor < 0.15 && deep < 0.25 && (t.floor - self.before[i]).abs() < 0.9) as u32;
            }
            let level = self.index(p).map(|i| self.truth[i].floor);
            let stepped = matches!((last, level), (Some(a), Some(b)) if (a - b).abs() > 0.32);
            last = level;
            let here = if foot == 0 { Way::Blocked } else if car < 2 || stepped { Way::Foot } else { Way::Open };
            worst = match (worst, here) {
                (Way::Blocked, _) | (_, Way::Blocked) => Way::Blocked,
                (Way::Foot, _) | (_, Way::Foot) => Way::Foot,
                _ => Way::Open,
            };
        }
        worst
    }

    /// Shortest safe walk over known ground. On failure, the best place to look next.
    pub fn route(&self, from: Vec2, to: Vec2, reach: f64, water: Option<&Water>, danger: impl Fn(Vec2) -> f64) -> Result<Vec<Vec2>, Option<Vec2>> {
        let (Some(start), Some(_)) = (self.nearest_free(from), self.index(to)) else { return Err(None) };
        let search = |blind: bool| -> Option<Vec<usize>> {
            let mut cost = vec![f64::INFINITY; self.truth.len()];
            let mut from_cell = vec![usize::MAX; self.truth.len()];
            let mut open = BinaryHeap::new();
            let ahead = |i: usize| ((self.centre(i) - to).length() - reach).max(0.0);
            cost[start] = 0.0;
            open.push(Reverse(((ahead(start) * 1000.0) as u64, start)));
            while let Some(Reverse((_, i))) = open.pop() {
                if (self.centre(i) - to).length() <= reach {
                    let mut path = vec![i];
                    let mut at = i;
                    while from_cell[at] != usize::MAX {
                        at = from_cell[at];
                        path.push(at);
                    }
                    path.reverse();
                    return Some(path);
                }
                let t = self.truth[i];
                for k in 0..8 {
                    let Some(j) = self.beside(i, k) else { continue };
                    let unseen = self.seen[j] < 0.0;
                    if (unseen && !blind) || (!unseen && t.links & (1 << k) == 0 && !(blind && self.seen[i] < 0.0)) {
                        continue;
                    }
                    let c = self.centre(j);
                    let deep = water.and_then(|w| w.at(c)).map_or(0.0, |h| if h.depth * h.flow.length() > 0.5 { 9.0 } else { h.depth });
                    let risk = danger(c);
                    if deep > WADE || risk >= 1.0 {
                        continue;
                    }
                    let effort = if unseen { 1.6 } else { self.truth[j].effort as f64 };
                    let climb = (self.truth[j].floor - t.floor).abs() as f64;
                    let step = CELL * if k % 2 == 1 { std::f64::consts::SQRT_2 } else { 1.0 } * effort * (1.0 + climb * 1.5 + deep * 2.0 + risk * 4.0);
                    if cost[i] + step < cost[j] {
                        cost[j] = cost[i] + step;
                        from_cell[j] = i;
                        open.push(Reverse((((cost[j] + ahead(j)) * 1000.0) as u64, j)));
                    }
                }
            }
            None
        };
        if let Some(path) = search(false) {
            return Ok(path.into_iter().map(|i| self.centre(i)).collect());
        }
        // Which unseen ground stands in the way?
        Err(search(true).and_then(|p| p.into_iter().find(|i| self.seen[*i] < 0.0)).map(|i| self.centre(i)))
    }

    fn nearest_free(&self, p: Vec2) -> Option<usize> {
        let at = self.index(p)?;
        if self.truth[at].effort > 0.0 {
            return Some(at);
        }
        (0..self.truth.len()).filter(|i| self.truth[*i].effort > 0.0 && (self.centre(*i) - p).length() < 9.0).min_by(|a, b| (self.centre(*a) - p).length().total_cmp(&(self.centre(*b) - p).length()))
    }

    /// Per cell for the map: seen (0 or 255), change (128 is none, 25 per metre), passability, water depth.
    pub fn picture(&self, water: Option<&Water>) -> Vec<[u8; 4]> {
        (0..self.truth.len())
            .map(|i| {
                if self.seen[i] < 0.0 {
                    return [0, 128, 0, 0];
                }
                let t = self.truth[i];
                let change = ((t.floor - self.before[i]) * 25.0 + 128.0).clamp(0.0, 255.0) as u8;
                let pass = if t.effort == 0.0 { 0 } else { (255.0 / t.effort).clamp(40.0, 255.0) as u8 };
                let deep = water.and_then(|w| w.at(self.centre(i))).map_or(0.0, |h| h.depth);
                [255, change, pass, (deep * 80.0).clamp(0.0, 255.0) as u8]
            })
            .collect()
    }
}

pub fn inside(outline: &[Vec2], p: Vec2) -> bool {
    let mut odd = false;
    let mut j = outline.len().wrapping_sub(1);
    for i in 0..outline.len() {
        let (a, b) = (outline[i], outline[j]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            odd = !odd;
        }
        j = i;
    }
    odd
}
