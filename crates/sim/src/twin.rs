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
use std::f64::consts::FRAC_PI_4;
use std::sync::Arc;

pub const CELL: f64 = 2.0;
/// Coarsest picture, in metres per pixel, from which the ground can be judged.
const DETAIL: f64 = 0.055;
/// Speed a boat keeps in reserve of its best when a way is planned for it, m/s.
const CRUISE: f64 = 0.85 * crate::vehicle::Boat::SPEED;
/// Seconds between two looks.
const LOOK: f64 = 0.2;
/// Deepest water a rescuer may wade, m.
const WADE: f64 = 0.45;

#[derive(Clone, Copy, Debug, Default)]
struct Truth {
    floor: f32,
    /// Of whatever lies or stands there.
    top: f32,
    /// How much effort crossing takes; zero when impossible on foot.
    effort: f32,
    /// Bit per neighbour that can be stepped to, and that tracks can roll to.
    links: u8,
    rolls: u8,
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
    /// The old map: how high the building over a cell reached, if there was one, neighbours a fence cuts off (a bit each),
    /// and metres to the nearest fence.
    roof: Vec<Option<f32>>,
    fenced: Vec<u8>,
    berth: Vec<f32>,
    /// When each cell was last seen, or negative.
    seen: Vec<f32>,
    /// Chance that somebody sitting there would have been noticed by now.
    searched: Vec<f32>,
    /// Counts changes, so a display knows when to refresh.
    pub version: u64,
}

impl Twin {
    /// `roof` tells where buildings stood before the disaster and up to what height, `fences` lists stretches of wall
    /// and fence.
    pub fn new(world: &World, before: &Terrain, roof: impl Fn(Vec2) -> Option<f64>, fences: impl Iterator<Item = [Vec2; 2]>) -> Self {
        let size = (before.nx - 1) as f64 * before.cell;
        let nx = (size / CELL) as usize;
        let ny = ((before.ny - 1) as f64 * before.cell / CELL) as usize;
        let mut twin = Self {
            origin: before.origin,
            nx,
            ny,
            truth: vec![Truth::default(); nx * ny],
            before: Vec::new(),
            roof: Vec::new(),
            fenced: vec![0; nx * ny],
            berth: vec![9.0; nx * ny],
            seen: vec![-1.0; nx * ny],
            searched: vec![0.0; nx * ny],
            version: 1,
        };
        twin.before = (0..nx * ny)
            .map(|i| {
                let c = twin.centre(i);
                before.height(c.x, c.y) as f32
            })
            .collect();
        twin.roof = (0..nx * ny).map(|i| roof(twin.centre(i)).map(|z| z as f32)).collect();
        fences.for_each(|f| twin.fence(f));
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

    /// Cuts the links between cells on either side of a fence.
    fn fence(&mut self, [p, q]: [Vec2; 2]) {
        let side = |a: Vec2, b: Vec2, c: Vec2| (b - a).perp_dot(c - a);
        let steps = ((q - p).length() / CELL).ceil().max(1.0) as usize;
        let mut near: Vec<usize> = (0..=steps)
            .flat_map(|s| {
                let m = p.lerp(q, s as f64 / steps as f64);
                (0..25).map(move |k| m + Vec2::new((k % 5) as f64 - 2.0, (k / 5) as f64 - 2.0) * CELL)
            })
            .filter_map(|m| self.index(m))
            .collect();
        near.sort_unstable();
        near.dedup();
        for i in near {
            let c = self.centre(i);
            let along = ((c - p).dot(q - p) / (q - p).length_squared().max(1e-6)).clamp(0.0, 1.0);
            self.berth[i] = self.berth[i].min((p.lerp(q, along) - c).length() as f32);
            for k in 0..8 {
                let Some(j) = self.beside(i, k) else { continue };
                let (a, b) = (self.centre(i), self.centre(j));
                if side(a, b, p) * side(a, b, q) < 0.0 && side(p, q, a) * side(p, q, b) < 0.0 {
                    self.fenced[i] |= 1 << k;
                }
            }
        }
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
                // Squeezing past something takes longer than an open lane.
                let effort = if good >= 3 { 1.0 + 3.0 * climb / good as f64 + 0.5 * (5 - good) as f64 } else { 0.0 };
                Truth { floor: floor as f32, top: top as f32, effort: effort as f32, links: 0, rolls: 0 }
            })
            .collect();
        let linked: Vec<(u8, u8)> = (0..fresh.len())
            .into_par_iter()
            .map(|i| {
                if !wanted(i) {
                    return (me.truth[i].links, me.truth[i].rolls);
                }
                let a = fresh[i];
                let (mut bits, mut rolls) = (0, 0);
                for k in 0..8 {
                    let Some(j) = me.beside(i, k) else { continue };
                    let b = fresh[j];
                    let step = (a.floor - b.floor).abs() / if k % 2 == 1 { 1.41 } else { 1.0 };
                    if a.effort == 0.0 || b.effort == 0.0 || step > 1.5 {
                        continue;
                    }
                    // Thin walls and fences hide between samples; look across. People climb over the lowest, tracks do not.
                    let clear = |z: f64| world.clear(me.centre(i).extend(a.floor as f64 + z), me.centre(j).extend(b.floor as f64 + z), layer::SOLID, None);
                    if clear(0.95) {
                        bits |= 1 << k;
                        rolls |= ((step < 0.6 && clear(0.40)) as u8) << k;
                    }
                }
                (bits, rolls)
            })
            .collect();
        for ((t, f), (links, rolls)) in self.truth.iter_mut().zip(fresh).zip(linked) {
            *t = Truth { links, rolls, ..f };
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
                    hits.push((hit.point.truncate(), hit.distance));
                }
            }
        }
        let mut fresh = 0;
        let mut looks: Vec<(usize, f64)> = Vec::with_capacity(hits.len() * 5);
        for (p, far) in hits {
            let found = crate::sense::camera::notice(1.0 / (far * per_metre), eye.thermal, false);
            // A ray speaks for the pixels around it.
            for d in [Vec2::ZERO, Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
                if let Some(i) = self.index(p + d * CELL * 0.7) {
                    fresh += (self.seen[i] < 0.0) as usize;
                    self.seen[i] = time as f32;
                    looks.push((i, found));
                }
            }
        }
        // Every look adds to the chance of having found somebody, once per cell however many rays fell on it.
        looks.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)));
        looks.dedup_by_key(|l| l.0);
        for (i, found) in looks {
            let miss = (-2.4 * found.powi(4) * LOOK).exp() as f32;
            self.searched[i] = 1.0 - (1.0 - self.searched[i]) * miss;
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
                self.searched[i] = 1.0;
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

    /// Chance that somebody sitting anywhere among some cells would have been noticed.
    pub fn coverage(&self, cells: &[usize]) -> f64 {
        cells.iter().map(|i| self.searched[*i] as f64).sum::<f64>() / cells.len().max(1) as f64
    }

    /// Where to look next among some cells: where most is still to be found around.
    pub fn gap(&self, cells: &[usize]) -> Option<Vec2> {
        let left = |p: Vec2| self.index(p).map_or(0.0, |i| 1.0 - self.searched[i]);
        let around = |i: usize| (-3..=3_i64).flat_map(|y| (-3..=3_i64).map(move |x| Vec2::new(x as f64, y as f64))).map(|d| left(self.centre(i) + d * CELL * 1.5)).sum::<f32>();
        cells.iter().copied().filter(|i| self.searched[*i] < 0.7).step_by(3).map(|i| (i, around(i))).max_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| self.centre(i))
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
                car += (t.effort > 0.0 && t.effort < 1.7 && t.top - t.floor < 0.15 && deep < 0.25 && (t.floor - self.before[i]).abs() < 0.9) as u32;
            }
            let level = self.index(p).map(|i| self.truth[i].floor);
            let stepped = matches!((last, level), (Some(a), Some(b)) if (a - b).abs() > 0.32);
            last = level;
            let here = if foot == 0 {
                Way::Blocked
            } else if car < 2 || stepped {
                Way::Foot
            } else {
                Way::Open
            };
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
        let step = |blind: bool| {
            let danger = &danger;
            move |i: usize, j: usize, k: usize| {
                let unseen = self.seen[j] < 0.0;
                if unseen && !blind || !unseen && self.truth[i].links & (1 << k) == 0 && !(blind && self.seen[i] < 0.0) {
                    return None;
                }
                let c = self.centre(j);
                let deep = water.and_then(|w| w.at(c)).map_or(0.0, |h| if h.depth * h.flow.length() > 0.5 { 9.0 } else { h.depth });
                let risk = danger(c);
                if deep > WADE || risk >= 1.0 {
                    return None;
                }
                // Through what the old map calls a house or a fence only as a last resort: it may have fallen.
                let shut = self.roof[j].is_some() || self.fenced[i] & (1 << k) != 0;
                let effort = if unseen { if shut { 14.0 } else { 1.6 } } else { self.truth[j].effort as f64 };
                let climb = (self.truth[j].floor - self.truth[i].floor).abs() as f64;
                Some(effort * (1.0 + climb * 1.5 + deep * 2.0 + risk * 4.0))
            }
        };
        if let Some(path) = self.search(start, to, reach, step(false)) {
            return Ok(path.into_iter().map(|i| self.centre(i)).collect());
        }
        // Which unseen ground stands in the way?
        Err(self.search(start, to, reach, step(true)).and_then(|p| p.into_iter().find(|i| self.seen[*i] < 0.0)).map(|i| self.centre(i)))
    }

    /// A way for a small tracked robot. Where nobody has looked yet it trusts the old map. Ground reported as
    /// `blocked` is only crossed when there is no other way at all, for then the report has locked the robot in.
    pub fn drive(&self, from: Vec2, to: Vec2, near: Option<f64>, water: Option<&Water>, blocked: impl Fn(Vec2) -> bool) -> Option<Vec<Vec2>> {
        let step = |i: usize, j: usize, k: usize| {
            let c = self.centre(j);
            if water.and_then(|w| w.at(c)).is_some_and(|h| h.depth > 0.25) || self.berth[j] < 0.5 || self.cuts_corner(i, k) {
                return None;
            }
            // Room between the tracks and the nearest wall is worth a small detour.
            let toll = (1.0 + 0.4 * (1.5 - self.berth[j] as f64).max(0.0)) * if blocked(c) { 40.0 } else { 1.0 };
            // Tracks take a kerb, not a heap of debris that a person would climb over.
            let rough = |j: usize| Some(self.truth[j].effort as f64).filter(|e| (1.0..2.2).contains(e)).map(|e| 1.0 + 2.5 * (e - 1.0));
            match (self.seen[j] >= 0.0, self.seen[i] >= 0.0) {
                (true, true) => rough(j).filter(|_| self.truth[i].rolls & (1 << k) != 0),
                (true, false) => rough(j).filter(|_| self.fenced[i] & (1 << k) == 0),
                _ => (self.roof[j].is_none() && self.fenced[i] & (1 << k) == 0).then_some(1.15),
            }
            .map(|effort| effort * toll)
        };
        self.lead(self.nearest_free(from)?, to, near, step)
    }

    /// Height below which something may stand along a straight line, with room to either side: whatever has been seen, or
    /// stood there on the old map, and trees and wires anywhere.
    pub fn skyline(&self, from: Vec2, to: Vec2) -> f64 {
        const TREES: f64 = 12.0;
        let steps = ((to - from).length() / CELL).ceil().max(1.0) as usize;
        let beside = (to - from).normalize_or(Vec2::X).perp() * 2.0 * CELL;
        let known = |p: Vec2| {
            let i = self.index(p)?;
            let floor = self.before[i];
            let stands = if self.seen[i] >= 0.0 { self.truth[i].top } else { self.roof[i].unwrap_or(floor) };
            Some((floor as f64 + TREES).max(stands as f64))
        };
        (0..=steps).flat_map(|k| [-1.0, 0.0, 1.0].map(|s| from.lerp(to, k as f64 / steps as f64) + beside * s)).filter_map(known).fold(f64::NEG_INFINITY, f64::max)
    }

    /// A way for a small boat: deep water between the walls, and out of the strongest current.
    pub fn sail(&self, from: Vec2, to: Vec2, near: Option<f64>, water: &Water) -> Option<Vec<Vec2>> {
        let open = |j: usize| {
            let h = water.at(self.centre(j)).filter(|h| h.depth > 0.5 && self.roof[j].is_none())?;
            let t = self.truth[j];
            (self.seen[j] < 0.0 || t.top - t.floor < 0.3 || (t.top as f64) < h.level - 0.4).then_some(h)
        };
        let step = |i: usize, j: usize, k: usize| {
            // Garden walls lie just below the surface of a flood.
            let h = open(j).filter(|_| !self.cuts_corner(i, k) && self.fenced[i] & (1 << k) == 0 && self.berth[j] > 0.85)?;
            let shut = |j: usize, k: usize| self.fenced[j] & (1 << k) != 0 || self.beside(j, k).is_none_or(|n| open(n).is_none());
            let tight = (0..8).filter(|k| shut(j, *k)).count();
            // What the current would press it against is a lee shore, to be kept away from.
            let down = (h.flow.to_angle() / FRAC_PI_4).round().rem_euclid(8.0) as usize;
            let lee = if shut(j, down) {
                1.0
            } else if self.beside(j, down).is_some_and(|n| shut(n, down)) {
                0.5
            } else {
                0.0
            };
            // Pointing up into the stream far enough not to be carried off, what headway is left?
            let way = (self.centre(j) - self.centre(i)).normalize();
            let left = CRUISE * CRUISE - h.flow.perp_dot(way).powi(2);
            let headway = h.flow.dot(way) + left.max(0.0).sqrt();
            (left > 0.0 && headway > 0.5).then(|| (CRUISE / headway).max(1.0) + 0.12 * tight as f64 + 0.25 * (h.flow.length() / 1.3).powi(2) + 0.6 * lee * h.flow.length())
        };
        let start = (0..self.truth.len())
            .filter(|i| (self.centre(*i) - from).length() < 7.0 && open(*i).is_some())
            .min_by(|a, b| (self.centre(*a) - from).length().total_cmp(&(self.centre(*b) - from).length()))?;
        let mut way = self.lead(start, to, near, step)?;
        if near.is_none() && way.last().is_none_or(|p| (*p - to).length() > 0.5) {
            // The last metres, to a roof edge or a car, are the coxswain's to judge.
            way.push(to);
        }
        Some(way)
    }

    /// Whether a wall or fence stands between two places, above water or below.
    pub fn walled(&self, from: Vec2, to: Vec2) -> bool {
        let n = ((to - from).length() / (CELL * 0.45)).ceil().max(1.0) as usize;
        let cells: Vec<usize> = (0..=n).filter_map(|i| self.index(from.lerp(to, i as f64 / n as f64))).collect();
        cells.windows(2).any(|w| w[0] != w[1] && self.toward(w[0], w[1]).is_some_and(|k| self.fenced[w[0]] & (1 << k) != 0))
    }

    fn cuts_corner(&self, i: usize, k: usize) -> bool {
        k % 2 == 1 && [k - 1, (k + 1) % 8].iter().any(|s| self.beside(i, *s).is_none_or(|n| self.roof[n].is_some()))
    }

    /// As close to a place as a vehicle gets, along as few corners as possible.
    fn lead(&self, start: usize, to: Vec2, near: Option<f64>, step: impl Fn(usize, usize, usize) -> Option<f64>) -> Option<Vec<Vec2>> {
        let tries = near.map_or(vec![CELL * 0.75, 4.0, 7.0], |r| vec![r.max(CELL * 0.75), r + 4.0]);
        let (path, exact) = tries.iter().find_map(|r| self.search(start, to, *r, &step).map(|p| (p, near.is_none() && *r < CELL)))?;
        let mut out = Vec::new();
        let mut at = 0;
        while at + 1 < path.len() {
            // Cost along the path, to compare a short cut with.
            let mut sum = vec![0.0];
            for w in path[at..].windows(2).take(60) {
                let toll = self.toward(w[0], w[1]).and_then(|k| step(w[0], w[1], k)).unwrap_or(f64::INFINITY);
                sum.push(sum[sum.len() - 1] + toll * (self.centre(w[1]) - self.centre(w[0])).length());
            }
            let next = (2..sum.len()).rev().find(|n| self.straight(path[at], path[at + n], &step).is_some_and(|c| c <= sum[*n] * 1.02)).unwrap_or(1);
            at += next;
            out.push(self.centre(path[at]));
        }
        if exact {
            out.pop();
            out.push(to);
        }
        Some(out)
    }

    fn toward(&self, i: usize, j: usize) -> Option<usize> {
        (0..8).find(|k| self.beside(i, *k) == Some(j))
    }

    /// What the direct line between two cells costs, if it is free.
    fn straight(&self, a: usize, b: usize, step: &impl Fn(usize, usize, usize) -> Option<f64>) -> Option<f64> {
        let (p, q) = (self.centre(a), self.centre(b));
        let n = ((q - p).length() / (CELL * 0.45)).ceil() as usize;
        let (mut at, mut cost) = (a, 0.0);
        for i in 1..=n {
            let next = self.index(p.lerp(q, i as f64 / n as f64))?;
            if next != at {
                cost += step(at, next, self.toward(at, next)?)? * (self.centre(next) - self.centre(at)).length();
                at = next;
            }
        }
        Some(cost)
    }

    /// Cheapest way from a cell to within `reach` of a point. `step` weighs going from one cell to its neighbour in a
    /// direction, per metre: 1 for easy going, more for effort, nothing where there is no way.
    fn search(&self, start: usize, to: Vec2, reach: f64, step: impl Fn(usize, usize, usize) -> Option<f64>) -> Option<Vec<usize>> {
        let mut cost = vec![f64::INFINITY; self.truth.len()];
        let mut came = vec![usize::MAX; self.truth.len()];
        let mut open = BinaryHeap::new();
        let ahead = |i: usize| ((self.centre(i) - to).length() - reach).max(0.0);
        cost[start] = 0.0;
        open.push(Reverse(((ahead(start) * 1000.0) as u64, start)));
        while let Some(Reverse((guess, i))) = open.pop() {
            if guess > ((cost[i] + ahead(i)) * 1000.0) as u64 + 1 {
                continue;
            }
            if (self.centre(i) - to).length() <= reach {
                let mut path = vec![i];
                while came[path[path.len() - 1]] != usize::MAX {
                    path.push(came[path[path.len() - 1]]);
                }
                path.reverse();
                return Some(path);
            }
            for k in 0..8 {
                let Some(j) = self.beside(i, k) else { continue };
                let Some(toll) = step(i, j, k) else { continue };
                let sum = cost[i] + CELL * if k % 2 == 1 { std::f64::consts::SQRT_2 } else { 1.0 } * toll;
                if sum < cost[j] {
                    (cost[j], came[j]) = (sum, i);
                    open.push(Reverse((((sum + ahead(j)) * 1000.0) as u64, j)));
                }
            }
        }
        None
    }

    fn nearest_free(&self, p: Vec2) -> Option<usize> {
        let at = self.index(p)?;
        if self.truth[at].effort > 0.0 {
            return Some(at);
        }
        (0..self.truth.len())
            .filter(|i| self.truth[*i].effort > 0.0 && (self.centre(*i) - p).length() < 9.0)
            .min_by(|a, b| (self.centre(*a) - p).length().total_cmp(&(self.centre(*b) - p).length()))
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
