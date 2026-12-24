//! The live digital twin: the pre-disaster model, overwritten cell by cell with what the vehicles have seen.
//!
//! The true ground state is kept apart from what is known. Crews are only ever routed over known ground.

use crate::env::{Here, Water};
use crate::layer;
use crate::sense::Eye;
use crate::sense::camera::{FAINT, Target, notice, recognise};
use crate::vehicle::crawler::STEP;
use hd_physics::{Aabb, Hull, Pose, Terrain, Vec2, Vec3, World, aside, power};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::f64::consts::FRAC_PI_4;
use std::sync::Arc;

pub const CELL: f64 = 2.0;
/// Coarsest picture, in metres per pixel, from which the ground can be judged.
const DETAIL: f64 = 0.055;
/// A step that is no trouble to anybody: a kerb, or the floor of a hall, m.
const KERB: f64 = 0.15;
/// Contrast below which it judges nothing any more.
const DIM: f64 = 0.15;
/// Share of what a boat makes at best with which its way is planned: it also has to steer.
const CRUISE: f64 = 0.85;
/// Seconds between two looks.
const LOOK: f64 = 0.2;
/// Deepest water a rescuer may wade, m.
const WADE: f64 = 0.45;
/// Headroom of what counts as seen from indoors: higher up are only the roof and what hangs from it, m.
const HEADROOM: f64 = 2.2;
/// How far around itself a robot searches from one place indoors, m.
const GLANCE: f64 = 8.0;
/// Length of somebody lying on the floor and height of their middle, m.
const TALL: f64 = 1.7;
const THICK: f64 = 0.12;
/// How surely what ought to show indoors counts as seen at best when something in the way hides it that is not on the map.
const HIDDEN: f64 = 0.45;
/// Seconds after which a robot has seen from a place whatever it gets to see from there.
const STAY: f64 = 14.0;
/// Seconds for which a robot that looks all round has any one spot in its picture before it asks where to go next.
const GLIMPSE: f64 = 1.8;
/// Room a tracked robot needs to either side of its middle, m.
const BESIDE: f64 = 0.36;
/// Where in each quarter of a cell it is tried whether somebody can stand there, from the middle of the cell, m.
const QUARTERS: [Vec2; 4] = [Vec2::new(0.55, 0.55), Vec2::new(-0.55, 0.55), Vec2::new(0.55, -0.55), Vec2::new(-0.55, -0.55)];
/// How far beside and above a place an aircraft hovers to look at it or talk to somebody, m, and how many sides of it are
/// told apart.
pub const PERCH: [f64; 2] = [9.0, 22.0];
pub const SIDES: usize = 16;
/// Under a roof somebody may lie in each quarter one way or the other: so many people are looked for in every cell.
const WAYS: usize = 8;

/// Where such a person lies, from the middle of the cell, and which way.
fn lies(who: usize) -> (Vec2, Vec3) {
    (QUARTERS[who % 4], if who < 4 { Vec3::X } else { Vec3::Y })
}

/// Chance that seconds of looking miss somebody whom one look recognises that surely. Whoever is too faint for a detector
/// stays so however long it looks.
fn missed(found: f64, seconds: f64) -> f64 {
    if found < FAINT { 1.0 } else { (-2.4 * power(found, 4) * seconds).exp() }
}

/// Degrees that one side of a place takes up.
const SECTOR: f64 = 360.0 / SIDES as f64;

/// Which way one side lies, clockwise from the north.
fn side(k: usize) -> Vec2 {
    Vec2::from_angle((90.0 - k as f64 * SECTOR).to_radians())
}

/// The side a way out from a place leads to.
pub fn toward(way: Vec2) -> usize {
    (way.x.atan2(way.y).to_degrees() / SECTOR).round().rem_euclid(SIDES as f64) as usize
}

/// The compass bearings of sides given as a bit each.
pub fn bearings(sides: u32) -> impl Iterator<Item = f64> {
    (0..SIDES).filter(move |k| sides & (1 << k) != 0).map(|k| k as f64 * SECTOR)
}

/// The way out from a place that nothing blocks and that is nearest to a given one. `hidden` holds the bearings of its blind
/// sides.
pub fn beside(way: Vec2, hidden: &[f64]) -> Vec2 {
    let free = (0..SIDES).filter(|k| !hidden.contains(&(*k as f64 * SECTOR))).map(side).max_by(|a, b| a.dot(way).total_cmp(&b.dot(way)));
    free.filter(|d| d.dot(way) < (SECTOR * 0.5).to_radians().cos()).unwrap_or(way)
}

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
    /// Under a roof, bit per person who fits there lying.
    lying: u8,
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

/// What the map shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Layer {
    /// The ground as it was before, m.
    Ground,
    /// When it was last looked at, s.
    Seen,
    /// How much higher it lies now, m.
    Change,
    /// How easily it can be crossed on foot: 1 like a road, 0 not at all.
    Passage,
    /// How deep the water stands, m.
    Water,
}

/// What can be driven into: its outline, and whether the old map shows a road through it.
pub struct Hall {
    pub outline: [Vec2; 4],
    pub road: bool,
}

const AROUND: [(i64, i64); 8] = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)];

pub struct Twin {
    pub origin: Vec2,
    pub nx: usize,
    pub ny: usize,
    truth: Vec<Truth>,
    before: Vec<f32>,
    /// The old map: how high the building over a cell reached, if there was one, and trees, masts and frames; walls and
    /// fences, the neighbours they cut a cell off from (a bit each), and metres to the nearest of them and to the nearest house.
    roof: Vec<Option<f32>>,
    canopy: Vec<f32>,
    fences: Vec<[Vec2; 2]>,
    fenced: Vec<u8>,
    berth: Vec<f32>,
    eaves: Vec<f32>,
    /// What can be driven into, the cells under its roof, and those with a road under a roof.
    halls: Vec<Hall>,
    indoors: Vec<bool>,
    through: Vec<bool>,
    /// When each cell was last seen, or negative.
    seen: Vec<f32>,
    /// Chance that somebody sitting there would have been noticed by now.
    searched: Vec<f32>,
    /// The same for each of those who might lie in a cell under a roof: between racks and goods one shows while the next
    /// stays hidden however long one looks.
    noticed: Vec<[f32; WAYS]>,
    /// Seconds for which a robot has looked round from each cell since the search began.
    stood: Vec<f32>,
    /// Counts changes, so a display knows when to refresh.
    pub version: u64,
}

/// Whether a search has come to a cell, what it costs to get there, and from which neighbour. All zeros at first, so that a search
/// touches no more of a large map than it has to.
struct Costs(Vec<(bool, f64, usize)>);

impl Costs {
    fn new(cells: usize, start: usize) -> Self {
        let mut all = Self(vec![(false, 0.0, 0); cells]);
        all.set(start, 0.0, start);
        all
    }
    fn of(&self, i: usize) -> f64 {
        let (reached, cost, _) = self.0[i];
        if reached { cost } else { f64::INFINITY }
    }
    fn set(&mut self, i: usize, cost: f64, from: usize) {
        self.0[i] = (true, cost, from);
    }
    /// The way to a cell from the start, which came from itself.
    fn path(&self, to: usize) -> Vec<usize> {
        let mut path: Vec<usize> = std::iter::successors(Some(to), |i| Some(self.0[*i].2).filter(|from| from != i)).collect();
        path.reverse();
        path
    }
}

impl Twin {
    /// `roof` tells where buildings stood before the disaster and up to what height, `halls` which of them can be entered,
    /// `fences` lists stretches of wall and fence, `houses` the outer walls of buildings, `works` the room that whatever else
    /// was built there takes up.
    pub fn new(
        world: &World,
        before: &Terrain,
        roof: impl Fn(Vec2) -> Option<f64>,
        halls: Vec<Hall>,
        fences: impl Iterator<Item = [Vec2; 2]>,
        houses: impl Iterator<Item = [Vec2; 2]>,
        works: impl Iterator<Item = Aabb>,
    ) -> Self {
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
            canopy: vec![f32::NEG_INFINITY; nx * ny],
            fences: Vec::new(),
            fenced: vec![0; nx * ny],
            berth: vec![9.0; nx * ny],
            eaves: vec![9.0; nx * ny],
            halls,
            indoors: Vec::new(),
            through: Vec::new(),
            seen: vec![-1.0; nx * ny],
            searched: vec![0.0; nx * ny],
            noticed: vec![[0.0; WAYS]; nx * ny],
            stood: vec![0.0; nx * ny],
            version: 1,
        };
        twin.before = (0..nx * ny)
            .map(|i| {
                let c = twin.centre(i);
                before.height(c.x, c.y) as f32
            })
            .collect();
        twin.roof = (0..nx * ny).map(|i| roof(twin.centre(i)).map(|z| z as f32)).collect();
        twin.indoors = (0..nx * ny).map(|i| twin.enclosed(twin.centre(i))).collect();
        twin.through = (0..nx * ny).map(|i| twin.halls.iter().any(|h| h.road && inside(&h.outline, twin.centre(i)))).collect();
        fences.for_each(|f| twin.fence(f));
        for (i, away) in houses.flat_map(|w| twin.along(w)).collect::<Vec<_>>() {
            twin.eaves[i] = twin.eaves[i].min(away as f32);
        }
        let trees = world.fixed().iter().filter(|f| f.layer & layer::FOLIAGE != 0).map(|f| f.hull.aabb(&f.pose));
        trees.chain(works).for_each(|a| twin.grow(&a));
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

    /// Whether a place lies under the roof of a building that can be entered.
    pub fn enclosed(&self, p: Vec2) -> bool {
        self.halls.iter().any(|h| inside(&h.outline, p))
    }

    /// Notes how high something reaches that an aircraft has to stay above.
    fn grow(&mut self, by: &Aabb) {
        let cells = |k: usize| ((by.min[k] - self.origin[k]) / CELL).floor() as i64..=((by.max[k] - self.origin[k]) / CELL).floor() as i64;
        for p in cells(1).flat_map(|y| cells(0).map(move |x| Vec2::new(x as f64 + 0.5, y as f64 + 0.5) * CELL)) {
            if let Some(i) = self.index(self.origin + p) {
                self.canopy[i] = self.canopy[i].max(by.max.z as f32);
            }
        }
    }

    /// The cells along a stretch of wall, and how far their middles are from it.
    fn along(&self, [p, q]: [Vec2; 2]) -> Vec<(usize, f64)> {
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
        near.into_iter().map(|i| (i, aside(self.centre(i), p, q))).collect()
    }

    /// Cuts the links between cells on either side of a fence.
    fn fence(&mut self, fence: [Vec2; 2]) {
        for (i, away) in self.along(fence) {
            self.berth[i] = self.berth[i].min(away as f32);
            for k in 0..8 {
                let Some(j) = self.beside(i, k) else { continue };
                if cross([self.centre(i), self.centre(j)], fence) {
                    self.fenced[i] |= 1 << k;
                }
            }
        }
        self.fences.push(fence);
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
        // How high somebody climbs to stand at a spot, on low debris if need be.
        let climb_at = |p: Vec2| {
            let g = ground.height(p.x, p.y);
            let foot = world.ray(p.extend(g + 2.0), -Vec3::Z, 2.5, layer::SOLID, None).map_or(g, |h| h.point.z);
            (foot - g < 0.75 && !world.blocked(&body, &Pose::at(p.extend(foot + 0.95)), layer::SOLID)).then_some((foot - g - KERB).max(0.0))
        };
        // Each cell, and whether there is room for somebody right in its middle.
        let (fresh, free): (Vec<Truth>, Vec<bool>) = (0..me.truth.len())
            .into_par_iter()
            .map(|i| {
                if !wanted(i) {
                    return (me.truth[i], false);
                }
                let c = me.centre(i);
                let floor = ground.height(c.x, c.y);
                let sky = me.roof[i].map_or(floor, |z| floor.max(z as f64)) + 40.0;
                let top = world.ray(c.extend(sky), -Vec3::Z, sky - floor + 5.0, layer::SOLID, None).map_or(floor, |h| h.point.z);
                // Try to stand at five spots of the cell.
                let (corners, middle) = (QUARTERS.map(|q| climb_at(c + q)), climb_at(c));
                let climbs: Vec<f64> = corners.into_iter().chain([middle]).flatten().collect();
                let good = climbs.len();
                let fits = |who: usize| {
                    let (spot, axis) = lies(who);
                    let half = axis * TALL * 0.5;
                    me.indoors[i]
                        && corners[who % 4].is_some_and(|up| {
                            let p = (c + spot).extend(floor + up + 0.3);
                            world.clear(p - half, p + half, layer::SOLID, None)
                        })
                };
                let lying = (0..WAYS).fold(0, |bits, who| bits | (fits(who) as u8) << who);
                // Squeezing past something takes longer than an open lane.
                let effort = if good >= 3 { 1.0 + 3.0 * climbs.iter().sum::<f64>() / good as f64 + 0.5 * (5 - good) as f64 } else { 0.0 };
                (Truth { floor: floor as f32, top: top as f32, effort: effort as f32, links: 0, rolls: 0, lying }, middle.is_some())
            })
            .unzip();
        // Every pair of neighbours once, from the one that has the other ahead of it: there and back, to step and to roll.
        let ahead: Vec<[[u8; 2]; 2]> = (0..fresh.len())
            .into_par_iter()
            .map(|i| {
                let mut bits = [[0; 2]; 2];
                for k in 0..4 {
                    let Some(j) = me.beside(i, k) else { continue };
                    let ways = if wanted(i) || wanted(j) {
                        let there = me.passes(world, [i, j], [fresh[i], fresh[j]], k, climb_at);
                        // Only from outside a thing does it show in the way.
                        let alike = free[i] && free[j] && !(me.indoors[i] && me.indoors[j]);
                        [there, if alike { there } else { me.passes(world, [j, i], [fresh[j], fresh[i]], opposite(k), climb_at) }]
                    } else {
                        [(i, k), (j, opposite(k))].map(|(i, k)| [me.truth[i].links, me.truth[i].rolls].map(|b| b & (1 << k) != 0))
                    };
                    for (bits, way) in bits.iter_mut().zip(ways) {
                        for (bits, open) in bits.iter_mut().zip(way) {
                            *bits |= (open as u8) << k;
                        }
                    }
                }
                bits
            })
            .collect();
        let whole = |i: usize, part: usize| {
            let behind = (0..4).filter(|k| me.beside(i, opposite(*k)).is_some_and(|j| ahead[j][1][part] & (1 << k) != 0));
            behind.fold(ahead[i][0][part], |bits, k| bits | 1 << opposite(k))
        };
        self.truth = fresh.iter().enumerate().map(|(i, f)| Truth { links: whole(i, 0), rolls: whole(i, 1), ..*f }).collect();
        self.version += 1;
    }

    /// Whether somebody can step from one cell to its neighbour in a direction, and tracks roll there.
    fn passes(&self, world: &World, [i, j]: [usize; 2], [a, b]: [Truth; 2], k: usize, climb_at: impl Fn(Vec2) -> Option<f64>) -> [bool; 2] {
        let step = (a.floor - b.floor).abs() / if k % 2 == 1 { 1.41 } else { 1.0 };
        if a.effort == 0.0 || b.effort == 0.0 || step > 1.5 {
            return [false; 2];
        }
        // Thin walls and fences hide between samples; look across. People climb over the lowest, tracks do not.
        // A little beyond both ends: a wall may stand right on the middle of a cell.
        let clear = |z: f64, aside: f64| {
            let (p, q) = (self.centre(i).extend(a.floor as f64 + z), self.centre(j).extend(b.floor as f64 + z));
            let (more, aside) = ((q - p) * 0.02, (q - p).truncate().normalize().perp().extend(0.0) * aside);
            world.clear(p + aside - more, q + aside + more, layer::SOLID, None)
        };
        let indoors = self.indoors[i] && self.indoors[j];
        // Between the boards of a rack there is a view, but no way through.
        let steps = clear(0.95, 0.0) && !(indoors && climb_at(self.centre(i).lerp(self.centre(j), 0.5)).is_none());
        // Between racks and goods the tracks need their width.
        [steps, steps && step < 0.6 && clear(STEP, 0.0) && (!indoors || clear(STEP, BESIDE) && clear(STEP, -BESIDE))]
    }

    /// Marks what a camera picture covers well enough to judge. `clear` tells how much of the contrast between two points
    /// the air between them leaves.
    pub fn observe(&mut self, world: &World, eye: &Eye, pose: &Pose, me: hd_physics::BodyId, time: f64, clear: impl Fn(Vec3, Vec3) -> f64) -> usize {
        let per_metre = 2.0 * (eye.fov * 0.5).tan() / crate::sense::camera::LINES;
        let reach = DETAIL / per_metre;
        let (w, h) = (26, 15);
        let mut hits = Vec::new();
        for j in 0..h {
            for i in 0..w {
                let at = Vec2::new((i as f64 + 0.5) / w as f64 * 2.0 - 1.0, (j as f64 + 0.5) / h as f64 * 2.0 - 1.0) * Vec2::new(16.0 / 9.0, 1.0) * 0.96;
                let way = eye.ray(pose, at);
                if let Some(hit) = world.ray(pose.p, way, reach, layer::SOLID, Some(me))
                    && way.dot(hit.normal).abs() > 0.12
                {
                    let left = clear(pose.p, hit.point);
                    if left > DIM {
                        // Halfway to where the next ray strikes: far apart on ground that is looked at from low down.
                        let around = hit.distance * (eye.fov * 0.5).tan() / h as f64 / way.dot(hit.normal).abs();
                        // A wall shows only the side it is looked at from.
                        hits.push((hit.point, hit.distance, around.min(CELL * 0.7), left, self.enclosed((hit.point - way * 0.3).truncate())));
                    }
                }
            }
        }
        let mut looks: Vec<(usize, f64)> = Vec::with_capacity(hits.len() * 5);
        // From close by many rays speak for the same cell.
        let mut shows = HashMap::new();
        for (p, far, around, left, indoors) in hits {
            let found = notice(1.0 / (far * per_metre), eye.thermal, false) * left;
            // A ray speaks for the pixels around it, but not for what a house hides just beside it.
            for d in [Vec2::ZERO, Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
                if let Some(i) = self.index(p.truncate() + d * around)
                    && self.indoors[i] == indoors
                    && (!indoors || p.z < self.truth[i].floor as f64 + HEADROOM)
                    && (indoors || d == Vec2::ZERO || *shows.entry(i).or_insert_with(|| self.overlooks(pose.p, self.centre(i).extend(self.truth[i].floor as f64 + 0.5))))
                {
                    looks.push((i, found));
                }
            }
        }
        let mut fresh = 0;
        for (i, _) in &looks {
            fresh += (self.seen[*i] < 0.0) as usize;
            self.seen[*i] = time as f32;
        }
        // Indoors people lie behind what stands there: only floor that shows counts, whatever else the picture is full of.
        looks.retain(|(i, _)| self.truth[*i].lying == 0);
        // Every look adds to the chance of having found somebody, once per cell however many rays fell on it.
        looks.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)));
        looks.dedup_by_key(|l| l.0);
        for (i, found) in looks {
            self.searched[i] = 1.0 - (1.0 - self.searched[i]) * missed(found, LOOK) as f32;
        }
        // One after the other, with every look.
        let who = (time / LOOK).round() as usize % WAYS;
        for (i, found) in self.floors(world, eye, pose, me, who, &clear) {
            let (noticed, lying) = (&mut self.noticed[i], self.truth[i].lying);
            noticed[who] = 1.0 - (1.0 - noticed[who]) * missed(found, WAYS as f64 * LOOK) as f32;
            self.searched[i] = (0..WAYS).filter(|k| lying & (1 << k) != 0).map(|k| noticed[k]).sum::<f32>() / lying.count_ones() as f32;
        }
        if fresh > 0 {
            self.version += 1;
        }
        fresh
    }

    /// Cells with free floor under a roof, and how surely a detector would recognise the `who`-th person who might lie there.
    fn floors(&self, world: &World, eye: &Eye, pose: &Pose, me: hd_physics::BodyId, who: usize, clear: &impl Fn(Vec3, Vec3) -> f64) -> Vec<(usize, f64)> {
        let per_metre = 2.0 * (eye.fov * 0.5).tan() / crate::sense::camera::LINES;
        let (spot, axis) = lies(who);
        let (here, wide) = (pose.p.truncate(), (GLANCE / CELL).ceil() as i64 + 1);
        let around = (-wide..=wide).flat_map(|y| (-wide..=wide).map(move |x| Vec2::new(x as f64, y as f64) * CELL)).filter_map(|d| self.index(here + d));
        around
            .filter(|i| self.truth[*i].lying & (1 << who) != 0)
            .filter_map(|i| {
                let (at, floor) = (self.centre(i) + spot, self.truth[i].floor as f64);
                let foot = world.ray(at.extend(floor + 1.4), -Vec3::Z, 1.5, layer::SOLID, Some(me)).map_or(floor, |h| h.point.z);
                let p = at.extend(foot + THICK);
                eye.project(pose, p).filter(|q| q.x.abs() < 16.0 / 9.0 && q.y.abs() < 1.0)?;
                let body = Target { at: p - axis * TALL * 0.5, axis, length: TALL, lively: false };
                let shown = recognise(world, eye, pose, me, &body, clear).map_or(0.0, |r| r.0);
                let open = || notice(1.0 / ((p - pose.p).length() * per_metre), eye.thermal, false) * clear(pose.p, p);
                let ought = shown < HIDDEN && self.truth[i].effort > 0.0 && self.index(here).is_some_and(|h| self.shows(h, i, true));
                Some((i, if ought { shown.max(open().min(HIDDEN)) } else { shown }))
            })
            .collect()
    }

    /// Somebody is still missing where everything has been looked at: that look was not good enough.
    pub fn doubt(&mut self, cells: &[usize]) {
        for i in cells {
            self.searched[*i] *= 0.3;
            self.noticed[*i].iter_mut().for_each(|c| *c *= 0.3);
            self.stood[*i] = 0.0;
        }
        self.version += 1;
    }

    pub fn reveal(&mut self, near: Vec2, radius: f64, time: f64) {
        for i in 0..self.seen.len() {
            if (self.centre(i) - near).length() < radius && !self.indoors[i] {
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

    /// What has been missed among some cells: a few places well apart, first where most is still to be found around.
    pub fn gaps(&self, cells: &[usize]) -> Vec<Vec2> {
        const APART: f64 = 24.0;
        const MOST: usize = 8;
        let left = |p: Vec2| self.index(p).map_or(0.0, |i| 1.0 - self.searched[i]);
        let around = |i: usize| (-3..=3_i64).flat_map(|y| (-3..=3_i64).map(move |x| Vec2::new(x as f64, y as f64))).map(|d| left(self.centre(i) + d * CELL * 1.5)).sum::<f32>();
        let mut left: Vec<(Vec2, f32)> = cells.iter().copied().filter(|i| self.searched[*i] < 0.7).step_by(3).map(|i| (self.centre(i), around(i))).collect();
        left.sort_by(|a, b| b.1.total_cmp(&a.1));
        let mut out: Vec<Vec2> = Vec::new();
        for (at, _) in left {
            if out.len() < MOST && out.iter().all(|p| (*p - at).length() > APART) {
                out.push(at);
            }
        }
        out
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
        // What wading there takes, and what else threatens there.
        let toll = self.once(|c| {
            let deep = water.and_then(|w| w.at(c)).map_or(0.0, |h| if h.depth * h.flow.length() > 0.5 { 9.0 } else { h.depth });
            (deep, if deep > WADE { 1.0 } else { danger(c) })
        });
        let step = |blind: bool| {
            let toll = &toll;
            move |i: usize, j: usize, k: usize| {
                let unseen = self.seen[j] < 0.0;
                if unseen && !blind || !unseen && self.truth[i].links & (1 << k) == 0 && !(blind && self.seen[i] < 0.0) {
                    return None;
                }
                let (deep, risk) = toll(j);
                if risk >= 1.0 {
                    return None;
                }
                // Through what the old map calls a house or a fence only as a last resort: it may have fallen.
                let shut = !self.passage(j) || self.fenced[i] & (1 << k) != 0;
                let effort = if unseen { if shut { 14.0 } else { 1.6 } } else { self.truth[j].effort as f64 };
                let climb = (self.truth[j].floor - self.truth[i].floor).abs() as f64;
                Some(effort * (1.0 + climb * 1.5 + deep * 2.0 + risk * 4.0))
            }
        };
        let there = |i: usize| (self.centre(i) - to).length() <= reach;
        if let Some(path) = self.search(start, to, reach, there, step(false)) {
            return Ok(path.into_iter().map(|i| self.centre(i)).collect());
        }
        // Which unseen ground stands in the way?
        Err(self.search(start, to, reach, there, step(true)).and_then(|p| p.into_iter().find(|i| self.seen[*i] < 0.0)).map(|i| self.centre(i)))
    }

    /// A way for a small tracked robot. Where nobody has looked yet it trusts the old map. Ground reported as
    /// `blocked` is only crossed when there is no other way at all, for then the report has locked the robot in.
    pub fn drive(&self, from: Vec2, to: Vec2, near: Option<f64>, water: Option<&Water>, blocked: impl Fn(Vec2) -> bool) -> Option<Vec<Vec2>> {
        self.lead(self.nearest_free(from)?, to, near, self.rolling(water, blocked))
    }

    /// A question about places, asked only once per cell: a search comes to every cell from up to eight sides.
    fn once<'a, T: Copy + Default + 'a>(&'a self, ask: impl Fn(Vec2) -> T + 'a) -> impl Fn(usize) -> T + 'a {
        // All zeros at first, which takes no time however large the map.
        let known = RefCell::new(vec![(false, T::default()); self.truth.len()]);
        move |i: usize| {
            let (asked, answer) = &mut known.borrow_mut()[i];
            if !*asked {
                (*asked, *answer) = (true, ask(self.centre(i)));
            }
            *answer
        }
    }

    /// What it costs a tracked robot to go from one cell to its neighbour.
    fn rolling<'a>(&'a self, water: Option<&'a Water>, blocked: impl Fn(Vec2) -> bool + 'a) -> impl Fn(usize, usize, usize) -> Option<f64> + 'a {
        let blocked = self.once(blocked);
        move |i: usize, j: usize, k: usize| {
            if self.berth[j] < 0.5 || self.cuts_corner(i, k) || water.and_then(|w| w.at(self.centre(j))).is_some_and(|h| h.depth > 0.25) {
                return None;
            }
            // Room between the tracks and the nearest wall is worth a small detour.
            let toll = (1.0 + 0.4 * (1.5 - self.berth[j] as f64).max(0.0)) * if blocked(j) { 40.0 } else { 1.0 };
            // Tracks take a kerb, not a heap of debris that a person would climb over.
            let rough = |j: usize| Some(self.truth[j].effort as f64).filter(|e| (1.0..2.2).contains(e)).map(|e| 1.0 + 2.5 * (e - 1.0));
            match (self.seen[j] >= 0.0, self.seen[i] >= 0.0) {
                (true, true) => rough(j).filter(|_| self.truth[i].rolls & (1 << k) != 0),
                // A little way into the dark through a doorway that shows from outside, and out again.
                (false, true) if self.indoors[j] => (self.truth[i].rolls & (1 << k) != 0).then_some(1.5),
                (true, false) if self.indoors[i] => rough(j).filter(|_| self.truth[j].rolls & (1 << opposite(k)) != 0),
                (true, false) => rough(j).filter(|_| self.fenced[i] & (1 << k) == 0),
                _ => (self.passage(j) && self.fenced[i] & (1 << k) == 0).then_some(1.15),
            }
            .map(|effort| effort * toll)
        }
    }

    /// A robot has stood somewhere for some seconds and looked round.
    pub fn stand(&mut self, at: Vec2, seconds: f64) {
        if let Some(i) = self.index(at) {
            self.stood[i] += seconds as f32;
        }
    }

    /// The place for a robot from which most of what is left to be found among some cells indoors shows, weighed against
    /// the way there. Smoke leaves a third of all contrast after `sight` metres: the thicker it is, the closer it has to go.
    /// Where it has stood for a while already it does not return to, so every search comes to an end.
    pub fn vantage(&self, cells: &[usize], from: Vec2, sight: f64, water: Option<&Water>, blocked: impl Fn(Vec2) -> bool) -> Option<Vec2> {
        let left: Vec<usize> = cells.iter().copied().filter(|i| self.searched[*i] < 0.7).collect();
        let away = left.iter().map(|j| (self.centre(*j) - from).length()).min_by(f64::total_cmp)?;
        let step = self.rolling(water, blocked);
        let gain = |c: usize| {
            let near = left.iter().map(|j| (*j, (self.centre(*j) - self.centre(c)).length())).filter(|(j, d)| *d < GLANCE && self.shows(c, *j, true));
            near.map(|(j, d)| (1.0 - self.searched[j] as f64) * (1.0 - missed((-d / sight).exp(), GLIMPSE))).sum::<f64>()
        };
        let worth = |(c, cost): (usize, f64)| Some((c, gain(c))).filter(|(c, g)| *g > 0.6 && (self.stood[*c] as f64) < STAY).map(|(c, g)| (c, g / (12.0 + cost)));
        self.reached(self.nearest_free(from)?, 120.0 + 2.5 * away, step).into_iter().filter_map(worth).max_by(|a, b| a.1.total_cmp(&b.1)).map(|(c, _)| self.centre(c))
    }

    /// Whether one cell shows from another as far as is known, or at least the `front` of what stands in it. What has not
    /// been seen yet is taken for empty, except for the walls of buildings.
    fn shows(&self, from: usize, to: usize, front: bool) -> bool {
        let (p, q) = (self.centre(from), self.centre(to));
        let n = ((q - p).length() / (CELL * 0.45)).ceil().max(1.0) as usize;
        let mut at = from;
        for i in 1..=n {
            let Some(next) = self.index(p.lerp(q, i as f64 / n as f64)) else { return false };
            if next == at {
                continue;
            }
            let Some(k) = self.toward(at, next) else { return false };
            let wall = self.indoors[at] != self.indoors[next];
            let free = match (self.seen[at] >= 0.0, self.seen[next] >= 0.0) {
                (true, _) => self.truth[at].links & (1 << k) != 0,
                (_, true) => self.truth[next].links & (1 << opposite(k)) != 0,
                _ => !wall,
            };
            if !free && (next != to || wall || !front) {
                return false;
            }
            at = next;
        }
        true
    }

    /// Whether a robot has a place in sight as far as is known: under a roof walls and racks hide it, in the open little does.
    pub fn faces(&self, from: Vec2, to: Vec2) -> bool {
        match (self.index(from), self.index(to)) {
            (Some(a), Some(b)) => !self.indoors[b] || self.shows(a, b, false),
            _ => true,
        }
    }

    /// Places a tracked robot can get to, and what it costs.
    pub fn reachable(&self, from: Vec2, limit: f64, water: Option<&Water>, blocked: impl Fn(Vec2) -> bool) -> Vec<(Vec2, f64)> {
        let Some(start) = self.nearest_free(from) else { return Vec::new() };
        self.reached(start, limit, self.rolling(water, blocked)).into_iter().map(|(i, cost)| (self.centre(i), cost)).collect()
    }

    /// Every cell within some cost of a start.
    fn reached(&self, start: usize, limit: f64, step: impl Fn(usize, usize, usize) -> Option<f64>) -> Vec<(usize, f64)> {
        let mut costs = Costs::new(self.truth.len(), start);
        let mut open = BinaryHeap::from([Reverse((0_u64, start))]);
        let mut out = Vec::new();
        while let Some(Reverse((guess, i))) = open.pop() {
            let so_far = costs.of(i);
            if guess > (so_far * 1000.0) as u64 {
                continue;
            }
            out.push((i, so_far));
            for k in 0..8 {
                let Some(j) = self.beside(i, k).filter(|j| costs.of(*j) > so_far) else { continue };
                let Some(toll) = step(i, j, k) else { continue };
                let sum = so_far + stride(k) * toll;
                if sum < costs.of(j) && sum < limit {
                    costs.set(j, sum, i);
                    open.push(Reverse(((sum * 1000.0) as u64, j)));
                }
            }
        }
        out
    }

    /// Whether the old map shows open ground at a place, or a road under a roof.
    fn passage(&self, i: usize) -> bool {
        self.roof[i].is_none() || self.through[i]
    }

    /// How high a cell is known to be built up: something has been seen, or stood there when the place was last surveyed.
    fn built(&self, i: usize) -> f32 {
        if self.seen[i] >= 0.0 { self.truth[i].top } else { self.roof[i].unwrap_or(self.before[i]) }
    }

    /// The same with trees, masts and frames.
    fn filled(&self, i: usize) -> f64 {
        self.built(i).max(self.canopy[i]) as f64
    }

    /// Whether nothing is known to stand between a camera in the air and a place. What is right beside that does not count.
    pub fn overlooks(&self, from: Vec3, to: Vec3) -> bool {
        let way = to - from;
        let flat = way.truncate().length();
        let steps = ((flat - CELL * 0.75) / (CELL * 0.4)).ceil().max(0.0) as usize;
        (0..steps).map(|k| from + way * (k as f64 * CELL * 0.4 / flat)).all(|p| self.index(p.truncate()).is_none_or(|i| p.z > self.built(i) as f64))
    }

    /// The sides, a bit each, from which something that is known to stand there hides a place from an aircraft close by.
    pub fn hidden(&self, at: Vec3) -> u32 {
        (0..SIDES).filter(|k| !self.overlooks(at + (side(*k) * PERCH[0]).extend(PERCH[1]), at)).fold(0, |bits, k| bits | 1 << k)
    }

    /// The highest of what is known to stand at a place and close by.
    pub fn top(&self, p: Vec2) -> f64 {
        let near = (-2..=2).flat_map(|y| (-2..=2).map(move |x| Vec2::new(x as f64, y as f64) * CELL));
        near.filter_map(|d| self.index(p + d)).map(|i| self.filled(i)).fold(f64::NEG_INFINITY, f64::max)
    }

    /// Height below which something may stand along a straight line, with room to either side: what is known, and `wires` as
    /// high as that above the ground anywhere.
    pub fn skyline(&self, from: Vec2, to: Vec2, wires: f64) -> f64 {
        let steps = ((to - from).length() / CELL).ceil().max(1.0) as usize;
        let beside = (to - from).normalize_or(Vec2::X).perp() * 2.0 * CELL;
        let line = (0..=steps).flat_map(|k| [-1.0, 0.0, 1.0].map(|s| from.lerp(to, k as f64 / steps as f64) + beside * s));
        line.filter_map(|p| self.index(p)).map(|i| self.filled(i).max(self.before[i] as f64 + wires)).fold(f64::NEG_INFINITY, f64::max)
    }

    /// A way for a small boat that makes `pace` through the water: deep water between the walls, and out of the strongest
    /// current. Through what has been reported as `blocked` only when there is no other way at all.
    pub fn sail(&self, from: Vec2, to: Vec2, near: Option<f64>, water: &Water, pace: f64, blocked: impl Fn(Vec2) -> bool) -> Option<Vec<Vec2>> {
        let step = self.sailing(water, pace, blocked);
        let mut tried = Vec::new();
        let (start, mut way) = self.launch(from, water).into_iter().find_map(|(start, walled)| {
            if tried.contains(&start) {
                return None;
            }
            // Only when it is shut in, as on top of a wall, it has to get over that to where there is more water.
            let more = || self.reached(start, f64::INFINITY, &step).len() > tried.len();
            let way = (!walled || more()).then(|| self.lead(start, to, near, &step)).flatten();
            if way.is_none() {
                tried.extend(self.reached(start, f64::INFINITY, &step).into_iter().map(|(i, _)| i));
            }
            way.map(|w| (start, w))
        })?;
        // What lies straight ahead of there need not do so from here.
        if way.first().and_then(|p| self.straight(self.index(from)?, self.index(*p)?, &step)).is_none() {
            way.insert(0, self.centre(start));
        }
        if near.is_none() && way.last().is_none_or(|p| (*p - to).length() > 0.5) {
            // The last metres, to a roof edge or a car, are the coxswain's to judge.
            way.push(to);
        }
        Some(way)
    }

    /// Places such a boat can get to, and what it costs.
    pub fn afloat(&self, from: Vec2, limit: f64, water: &Water, pace: f64) -> Vec<(Vec2, f64)> {
        let Some((start, _)) = self.launch(from, water).into_iter().next() else { return Vec::new() };
        self.reached(start, limit, self.sailing(water, pace, |_| false)).into_iter().map(|(i, cost)| (self.centre(i), cost)).collect()
    }

    /// The water in a cell, where it is deep and nothing is known to stand in it.
    fn open(&self, j: usize, water: &Water) -> Option<Here> {
        let h = water.at(self.centre(j)).filter(|h| h.depth > 0.5 && self.roof[j].is_none())?;
        let t = self.truth[j];
        (self.seen[j] < 0.0 || t.top - t.floor < 0.3 || (t.top as f64) < h.level - 0.4).then_some(h)
    }

    /// Open water close by to start from, and whether a wall stands before it: what lies on this side first, and the nearest
    /// first of all.
    fn launch(&self, from: Vec2, water: &Water) -> Vec<(usize, bool)> {
        let off = |i: usize| (self.centre(i) - from).length();
        let mut close: Vec<(usize, bool)> =
            (0..self.truth.len()).filter(|i| off(*i) < 7.0 && self.open(*i, water).is_some()).map(|i| (i, self.walled(from, self.centre(i)))).collect();
        close.sort_by(|a, b| a.1.cmp(&b.1).then(off(a.0).total_cmp(&off(b.0))));
        close
    }

    /// What it costs a boat that makes `pace` to go from one cell to its neighbour.
    fn sailing<'a>(&'a self, water: &'a Water, pace: f64, blocked: impl Fn(Vec2) -> bool + 'a) -> impl Fn(usize, usize, usize) -> Option<f64> + 'a {
        let cruise = CRUISE * pace;
        let blocked = self.once(blocked);
        let open = |j: usize| self.open(j, water);
        move |i: usize, j: usize, k: usize| {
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
            let left = cruise * cruise - power(h.flow.perp_dot(way), 2);
            let headway = h.flow.dot(way) + left.max(0.0).sqrt();
            let toll = if blocked(j) { 40.0 } else { 1.0 };
            // It does not go scraping along houses where there is room to do without.
            let scrape = ((1.2 - self.eaves[j] as f64) / 0.8).clamp(0.0, 1.0);
            (left > 0.0 && headway > 0.5)
                .then(|| toll * ((cruise / headway).max(1.0) + 1.5 * scrape + 0.12 * tight as f64 + 0.25 * power(h.flow.length() / 1.3, 2) + 0.6 * lee * h.flow.length()))
        }
    }

    /// Whether a wall or fence stands between two places, above water or below.
    pub fn walled(&self, from: Vec2, to: Vec2) -> bool {
        self.fences.iter().any(|f| cross([from, to], *f))
    }

    fn cuts_corner(&self, i: usize, k: usize) -> bool {
        k % 2 == 1 && [k - 1, (k + 1) % 8].iter().any(|s| self.beside(i, *s).is_none_or(|n| self.roof[n].is_some()))
    }

    /// As close to a place as a vehicle gets, along as few corners as possible: what is only to be approached may show from
    /// the wrong side of a house as well, but nearer from the right one. If it lies under a roof, it has to be in sight from there.
    fn lead(&self, start: usize, to: Vec2, near: Option<f64>, step: impl Fn(usize, usize, usize) -> Option<f64>) -> Option<Vec<Vec2>> {
        let tries = near.map_or(vec![CELL * 0.75, 4.0, 7.0], |r| (0..=4).map(|k| r.max(CELL * 0.75) + k as f64).collect());
        let hidden = self.index(to).filter(|i| near.is_some() && self.indoors[*i]);
        let find = |r: f64| {
            let there = |i: usize| (self.centre(i) - to).length() <= r && hidden.is_none_or(|goal| self.shows(i, goal, false));
            // Where nothing close to it can be entered at all, there is no need to go through everything else first.
            let enters = |j: usize| j == start || (0..8).any(|k| self.beside(j, opposite(k)).is_some_and(|i| step(i, j, k).is_some()));
            let around = (r / CELL).ceil() as i64;
            let near = (-around..=around).flat_map(|y| (-around..=around).map(move |x| Vec2::new(x as f64, y as f64) * CELL)).filter_map(|d| self.index(to + d));
            near.into_iter().any(|j| there(j) && enters(j)).then(|| self.search(start, to, r, there, &step)).flatten()
        };
        let (path, exact) = find(tries[0]).map(|p| (p, near.is_none())).or_else(|| {
            // No way even with the widest: none with those in between.
            let widest = find(tries[tries.len() - 1])?;
            Some((tries[1..tries.len() - 1].iter().find_map(|r| find(*r)).unwrap_or(widest), false))
        })?;
        if near.is_some() && path.len() == 1 {
            return Some(vec![self.centre(path[0])]);
        }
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

    /// Cheapest way from a cell to one that is `there`, which has to be within `reach` of a point. `step` weighs going from
    /// one cell to its neighbour in a direction, per metre: 1 for easy going, more for effort, nothing where there is no way.
    fn search(&self, start: usize, to: Vec2, reach: f64, there: impl Fn(usize) -> bool, step: impl Fn(usize, usize, usize) -> Option<f64>) -> Option<Vec<usize>> {
        let mut costs = Costs::new(self.truth.len(), start);
        let mut open = BinaryHeap::new();
        let ahead = |i: usize| ((self.centre(i) - to).length() - reach).max(0.0);
        open.push(Reverse(((ahead(start) * 1000.0) as u64, start)));
        while let Some(Reverse((guess, i))) = open.pop() {
            let so_far = costs.of(i);
            if guess > ((so_far + ahead(i)) * 1000.0) as u64 + 1 {
                continue;
            }
            if there(i) {
                return Some(costs.path(i));
            }
            for k in 0..8 {
                let Some(j) = self.beside(i, k).filter(|j| costs.of(*j) > so_far) else { continue };
                let Some(toll) = step(i, j, k) else { continue };
                let sum = so_far + stride(k) * toll;
                if sum < costs.of(j) {
                    costs.set(j, sum, i);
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

    /// One value per cell, row by row from the south-west; nothing where nobody has looked yet.
    pub fn layer(&self, layer: Layer, water: Option<&Water>) -> Vec<Option<f32>> {
        (0..self.truth.len())
            .map(|i| {
                let t = self.truth[i];
                (layer == Layer::Ground || self.seen[i] >= 0.0).then(|| match layer {
                    Layer::Ground => self.before[i],
                    Layer::Seen => self.seen[i],
                    Layer::Change => t.floor - self.before[i],
                    Layer::Passage => {
                        if t.effort > 0.0 {
                            1.0 / t.effort
                        } else {
                            0.0
                        }
                    }
                    Layer::Water => water.and_then(|w| w.at(self.centre(i))).map_or(0.0, |h| h.depth as f32),
                })
            })
            .collect()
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

/// Whether two stretches cross or touch: between two walls that meet at a corner nothing slips through.
fn cross([a, b]: [Vec2; 2], [p, q]: [Vec2; 2]) -> bool {
    const TOUCH: f64 = 0.01;
    let side = |a: Vec2, b: Vec2, c: Vec2| (b - a).perp_dot(c - a);
    let ends = || [aside(a, p, q), aside(b, p, q), aside(p, a, b), aside(q, a, b)];
    side(a, b, p) * side(a, b, q) < 0.0 && side(p, q, a) * side(p, q, b) < 0.0 || ends().iter().any(|d| *d < TOUCH)
}

fn opposite(k: usize) -> usize {
    (k + 4) % 8
}

/// Metres between the centres of neighbours in a direction.
fn stride(k: usize) -> f64 {
    CELL * if k % 2 == 1 { std::f64::consts::SQRT_2 } else { 1.0 }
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
