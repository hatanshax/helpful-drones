//! Flood water: the shallow-water equations on a grid, solved while the mission runs.
//!
//! Still water stays still over any bed, and fronts wet and dry the ground. Ripples ride on top as a shared
//! formula, so that the display and the buoyancy agree.

use super::lanes::LANES as TILE;
use super::shallow::{Bank, DRY, Flux, Gain, State, cross, quicken, settle};
use hd_physics::{G, Vec2, Vec3, power};
use rayon::prelude::*;
use std::collections::VecDeque;
use std::f64::consts::TAU;

/// Cells worth handing to another thread.
const BATCH: usize = 16000;
/// Seconds between looks at which tiles are wet: less than any front needs to cross one.
const MUSTER: f64 = 0.4;

/// Water entering at a set rate: a river upstream, a burst main.
#[derive(Clone, Debug)]
pub struct Inflow {
    pub cells: Vec<usize>,
    /// m3/s.
    pub rate: f64,
    /// Velocity it arrives with.
    pub flow: Vec2,
}

/// A dyke wearing away: its crest sinks to `sill` over `duration` seconds.
#[derive(Clone, Debug)]
pub struct Breach {
    pub start: f64,
    pub duration: f64,
    pub sill: f64,
    pub cells: Vec<(usize, f32)>,
}

/// What ripples do to the surface at a place.
#[derive(Clone, Copy, Debug, Default)]
pub struct Swell {
    /// Above the solved level, m.
    pub height: f64,
    pub slope: Vec2,
    /// Velocity of the water itself, on top of the current.
    pub motion: Vec3,
}

#[derive(Clone, Copy, Debug)]
pub struct Ripple {
    pub k: Vec2,
    pub omega: f64,
    pub amp: f64,
    pub phase: f64,
}

/// Water at one place.
#[derive(Clone, Copy, Debug)]
pub struct Here {
    pub level: f64,
    pub depth: f64,
    pub flow: Vec2,
}

#[derive(Clone)]
pub struct Water {
    pub origin: Vec2,
    pub cell: f64,
    pub nx: usize,
    pub ny: usize,
    /// Bed elevation.
    pub bed: Vec<f32>,
    /// Manning's n.
    pub rough: Vec<f32>,
    pub inflows: Vec<Inflow>,
    /// Cells held at sea level.
    pub sea: Vec<usize>,
    pub tide: f64,
    /// Cells from which water runs off the map, over land that goes on falling this steeply.
    pub edge: Vec<usize>,
    pub fall: f64,
    pub breaches: Vec<Breach>,
    pub ripples: Vec<Ripple>,
    /// mm/h of rain falling on the grid.
    pub rain: f64,
    pub time: f64,
    /// Nothing disturbs the flow, so it stays as it is and only the ripples move.
    pub steady: bool,
    now: State,
    before: State,
    /// Length of the solver step from `before` to `now`, and how far into it we are.
    span: f64,
    pending: f64,
    mustered: f64,
    fx: Flux,
    fy: Flux,
    u: Vec<f32>,
    v: Vec<f32>,
    /// Tiles with water in or next to them; the others are skipped.
    active: Vec<bool>,
    /// Runs of active cells, row by row.
    spans: Vec<Vec<(usize, usize)>>,
    /// Rows per thread.
    share: usize,
}

impl Water {
    pub fn new(origin: Vec2, cell: f64, nx: usize, ny: usize, bed: Vec<f32>) -> Self {
        assert_eq!(bed.len(), nx * ny);
        let dry = State::dry(nx * ny);
        Self {
            origin,
            cell,
            nx,
            ny,
            rough: vec![0.03; nx * ny],
            bed,
            inflows: Vec::new(),
            sea: Vec::new(),
            tide: 0.0,
            edge: Vec::new(),
            fall: 0.0,
            breaches: Vec::new(),
            ripples: Vec::new(),
            rain: 0.0,
            time: 0.0,
            steady: false,
            before: dry.clone(),
            now: dry,
            span: 0.0,
            pending: 0.0,
            mustered: f64::NEG_INFINITY,
            fx: Flux::still((nx + 1) * ny),
            fy: Flux::still(nx * (ny + 1)),
            u: vec![0.0; nx * ny],
            v: vec![0.0; nx * ny],
            active: vec![false; nx.div_ceil(TILE) * ny.div_ceil(TILE)],
            spans: vec![Vec::new(); ny],
            share: ny,
        }
    }

    /// Finds the tiles where water is, or may arrive before the next call.
    fn muster(&mut self) {
        let (nx, ny) = (self.nx, self.ny);
        let (tx, ty) = (nx.div_ceil(TILE), ny.div_ceil(TILE));
        let mut wet = vec![false; tx * ty];
        for (y, row) in self.now.h.chunks_exact(nx).enumerate() {
            for (x, cells) in row.chunks(TILE).enumerate() {
                wet[y / TILE * tx + x] |= cells.iter().any(|h| *h > DRY);
            }
        }
        for i in self.inflows.iter().flat_map(|q| &q.cells) {
            wet[i / nx / TILE * tx + i % nx / TILE] = true;
        }
        for t in 0..tx * ty {
            let (x, y) = (t % tx, t / tx);
            let near = (y.saturating_sub(1)..(y + 2).min(ty)).any(|v| (x.saturating_sub(1)..(x + 2).min(tx)).any(|u| wet[v * tx + u]));
            if self.active[t] && !near {
                // Whatever last crossed these faces must not go on flowing.
                for v in y * TILE..((y + 1) * TILE).min(ny) {
                    let (a, b) = (x * TILE, ((x + 1) * TILE).min(nx));
                    self.fx.stop(v * (nx + 1) + a..v * (nx + 1) + b + 1);
                    self.fy.stop(v * nx + a..v * nx + b);
                    self.fy.stop((v + 1) * nx + a..(v + 1) * nx + b);
                    self.u[v * nx + a..v * nx + b].fill(0.0);
                    self.v[v * nx + a..v * nx + b].fill(0.0);
                }
            }
            self.active[t] = near;
        }
        let mut cells = 0;
        for y in 0..ny {
            let row = &mut self.spans[y];
            row.clear();
            for x in (0..tx).filter(|x| self.active[y / TILE * tx + x]) {
                let (a, b) = (x * TILE, ((x + 1) * TILE).min(nx));
                cells += b - a;
                match row.last_mut() {
                    Some(r) if r.1 == a => r.1 = b,
                    _ => row.push((a, b)),
                }
            }
        }
        self.share = (BATCH * ny / cells.max(1)).clamp(1, ny);
    }

    /// Wind waves over a few hundred metres of open water: height after the shore protection manuals (SMB), as steep as
    /// waves get before they break at most.
    pub fn ruffle(&mut self, wind: f64, way: Vec2, seed: u64) {
        const FETCH: f64 = 600.0;
        let mut rng = crate::rng::Rng::fork(seed, "ripples");
        let height = 0.0016 * (G * FETCH).sqrt() * wind / G;
        // Eight trains that together have this significant height, four times the root mean square.
        let share = |i: i32| power(0.86, i);
        let first = height / 4.0 / (0.5 * (0..8).map(|i| power(share(i), 2)).sum::<f64>()).sqrt();
        self.ripples = (0..8)
            .map(|i| {
                let length = 4.0 * power(0.74, i) * rng.range(0.9, 1.1);
                let k = TAU / length;
                let a = way.y.atan2(way.x) + rng.range(-0.9, 0.9);
                Ripple { k: Vec2::new(a.cos(), a.sin()) * k, omega: (G * k).sqrt(), amp: (first * share(i)).min(0.03 * length), phase: rng.range(0.0, TAU) }
            })
            .collect();
    }

    /// Fill to a level wherever the bed is below it inside the given cells.
    pub fn fill(&mut self, level: f64, cells: impl Iterator<Item = usize>) {
        self.pour(cells.map(|i| (i, level)));
    }

    /// The same with a level for each cell.
    pub fn pour(&mut self, cells: impl Iterator<Item = (usize, f64)>) {
        for (i, level) in cells {
            self.now.h[i] = (level as f32 - self.bed[i]).max(0.0);
        }
        self.before.clone_from(&self.now);
    }

    /// Lets water run off the grid, over land that goes on falling this steeply, everywhere but where the river comes from.
    pub fn drain(&mut self, fall: f64, course: Vec2) {
        let (nx, ny) = (self.nx, self.ny);
        let side = |at: usize, last: usize| (at == last) as i32 as f64 - (at == 0) as i32 as f64;
        let outward = |i: usize| Vec2::new(side(i % nx, nx - 1), side(i / nx, ny - 1)).normalize();
        self.fall = fall;
        self.edge = self.rim().filter(|i| outward(*i).dot(course) > -0.5).collect();
    }

    /// The cells along the outside of the grid.
    pub fn rim(&self) -> impl Iterator<Item = usize> + use<> {
        let (nx, ny) = (self.nx, self.ny);
        (0..nx * ny).filter(move |i| i % nx == 0 || i % nx == nx - 1 || i / nx == 0 || i / nx == ny - 1)
    }

    /// Where water at a level gets to from outside the grid.
    pub fn reached(&self, level: f64) -> Vec<usize> {
        let (nx, ny, low) = (self.nx, self.ny, |i: usize| (self.bed[i] as f64) < level);
        let mut open: Vec<usize> = self.rim().filter(|i| low(*i)).collect();
        let mut known = vec![false; nx * ny];
        open.iter().for_each(|i| known[*i] = true);
        let mut out = Vec::new();
        while let Some(i) = open.pop() {
            out.push(i);
            let (x, y) = (i % nx, i / nx);
            for (there, j) in [(x > 0, i.wrapping_sub(1)), (x + 1 < nx, i + 1), (y > 0, i.wrapping_sub(nx)), (y + 1 < ny, i + nx)] {
                if there && !known[j] && low(j) {
                    known[j] = true;
                    open.push(j);
                }
            }
        }
        out
    }

    pub fn index(&self, p: Vec2) -> Option<usize> {
        let g = (p - self.origin) / self.cell;
        (g.x >= 0.0 && g.y >= 0.0 && g.x < self.nx as f64 && g.y < self.ny as f64).then(|| g.y as usize * self.nx + g.x as usize)
    }

    pub fn centre(&self, i: usize) -> Vec2 {
        self.origin + Vec2::new((i % self.nx) as f64 + 0.5, (i / self.nx) as f64 + 0.5) * self.cell
    }

    pub fn volume(&self) -> f64 {
        self.now.h.iter().map(|h| *h as f64).sum::<f64>() * self.cell * self.cell
    }

    /// Moves time forward. Each solver step is as long as is stable and is worked out as soon as the last one is
    /// used up, so there is always a later state to blend towards. Returns whether the grid changed.
    pub fn advance(&mut self, dt: f64) -> bool {
        if self.steady {
            return false;
        }
        self.pending += dt;
        let due = self.pending >= self.span;
        while self.pending >= self.span {
            self.pending -= self.span;
            self.before.clone_from(&self.now);
            if self.time >= self.mustered + MUSTER {
                self.mustered = self.time;
                self.muster();
            }
            self.span = 0.45 * self.cell / self.quicken() as f64;
            self.solve(self.span);
            self.time += self.span;
        }
        due
    }

    /// Works out all velocities. Returns the speed of the fastest wave, m/s.
    fn quicken(&mut self) -> f32 {
        let nx = self.nx;
        let (now, spans) = (&self.now, &self.spans);
        let rows = self.u.par_chunks_mut(nx).zip(self.v.par_chunks_mut(nx)).with_min_len(self.share).enumerate();
        let fastest = rows.map(|(y, (u, v))| {
            let run = |(a, b): (usize, usize)| {
                let (i, j) = (y * nx + a, y * nx + b);
                quicken(&now.h[i..j], &now.hu[i..j], &now.hv[i..j], &mut u[a..b], &mut v[a..b])
            };
            spans[y].iter().copied().map(run).fold(0.0, f32::max)
        });
        // Even still or missing water is looked at again five times a second.
        fastest.reduce(|| 0.0, f32::max).max(0.45 * self.cell as f32 / 0.2)
    }

    /// One stable step, from the speeds just worked out.
    fn solve(&mut self, dt: f64) {
        let (nx, ny) = (self.nx, self.ny);
        let (now, bed, u, v, spans, share) = (&self.now, &self.bed, &self.u, &self.v, &self.spans, self.share);
        let bank = |i: usize, j: usize| Bank { h: &now.h[i..j], u: &u[i..j], v: &v[i..j], z: &bed[i..j] };
        let turned = |i: usize, j: usize| Bank { h: &now.h[i..j], u: &v[i..j], v: &u[i..j], z: &bed[i..j] };
        self.fx.rows(nx + 1).with_min_len(share).enumerate().for_each(|(y, row)| {
            let mut row = row;
            for (a, b) in spans[y].iter().map(|r| (r.0.max(1), (r.1 + 1).min(nx))) {
                let (i, j) = (y * nx + a, y * nx + b);
                cross(bank(i - 1, j - 1), bank(i, j), row.each_mut().map(|part| &mut part[a..b]));
            }
        });
        self.fy.rows(nx).with_min_len(share).enumerate().filter(|(y, _)| *y > 0 && *y < ny).for_each(|(y, row)| {
            let mut row = row;
            for (a, b) in spans[y].iter().copied() {
                let (i, j) = (y * nx + a, y * nx + b);
                cross(turned(i - nx, j - nx), turned(i, j), row.each_mut().map(|part| &mut part[a..b]));
            }
        });
        let k = (dt / self.cell) as f32;
        let rain = (self.rain / 3.6e6 * dt) as f32;
        let (fx, fy, rough, dt32) = (&self.fx, &self.fy, &self.rough, dt as f32);
        let State { h, hu, hv } = &mut self.now;
        let rows = h.par_chunks_mut(nx).zip(hu.par_chunks_mut(nx).zip(hv.par_chunks_mut(nx))).with_min_len(share).enumerate();
        rows.for_each(|(y, (h, (hu, hv)))| {
            for (a, b) in spans[y].iter().copied() {
                let n = b - a;
                // Outer faces stay zero: the push is relative to the cell's own pressure, so that is a wall.
                let (w, s, t) = (y * (nx + 1) + a, y * nx + a, (y + 1) * nx + a);
                let gain = Gain {
                    west: [&fx.mass[w..w + n], &fx.high[w..w + n], &fx.side[w..w + n]],
                    east: [&fx.mass[w + 1..w + 1 + n], &fx.low[w + 1..w + 1 + n], &fx.side[w + 1..w + 1 + n]],
                    south: [&fy.mass[s..s + n], &fy.high[s..s + n], &fy.side[s..s + n]],
                    north: [&fy.mass[t..t + n], &fy.low[t..t + n], &fy.side[t..t + n]],
                };
                settle([&mut h[a..b], &mut hu[a..b], &mut hv[a..b]], &gain, &rough[s..s + n], k, rain, dt32);
            }
        });
        for q in &self.inflows {
            let add = (q.rate * dt / (q.cells.len() as f64 * self.cell * self.cell)) as f32;
            for i in q.cells.iter().copied() {
                self.now.h[i] += add;
                self.now.hu[i] += add * q.flow.x as f32;
                self.now.hv[i] += add * q.flow.y as f32;
            }
        }
        // Past the edge it goes on as fast as Manning's formula has it for what stays behind.
        let steep = (self.fall as f32).sqrt();
        for i in self.edge.iter().copied() {
            let share = |h: f32| 1.0 / (1.0 + k * h.powf(2.0 / 3.0) * steep / self.rough[i]);
            let h = self.now.h[i];
            self.now.keep(i, share(h * share(h)));
        }
        for i in self.sea.iter().copied() {
            let held = (self.tide as f32 - self.bed[i]).max(0.0);
            if self.now.h[i] > held {
                self.now.keep(i, held / self.now.h[i]);
            }
            self.now.h[i] = held;
        }
        self.erode();
    }

    /// Lowers failing dykes to where they are at the present time.
    pub fn erode(&mut self) {
        for b in &self.breaches {
            let worn = ((self.time - b.start) / b.duration).clamp(0.0, 1.0) as f32;
            for (i, crest) in &b.cells {
                self.bed[*i] = crest + (b.sill as f32 - crest).min(0.0) * worn;
            }
        }
    }

    /// Bilinear over wet neighbours, blended between solver steps.
    pub fn at(&self, p: Vec2) -> Option<Here> {
        let g = (p - self.origin) / self.cell - 0.5;
        let (x0, y0) = (g.x.floor(), g.y.floor());
        let (fx, fy) = (g.x - x0, g.y - y0);
        let blend = if self.span > 0.0 { (self.pending / self.span).clamp(0.0, 1.0) } else { 1.0 };
        let (mut level, mut flow, mut sum) = (0.0, Vec2::ZERO, 0.0);
        let mut bed = 0.0;
        for (dx, dy, w) in [(0, 0, (1.0 - fx) * (1.0 - fy)), (1, 0, fx * (1.0 - fy)), (0, 1, (1.0 - fx) * fy), (1, 1, fx * fy)] {
            let (x, y) = (x0 as i64 + dx, y0 as i64 + dy);
            if x < 0 || y < 0 || x >= self.nx as i64 || y >= self.ny as i64 {
                continue;
            }
            let i = y as usize * self.nx + x as usize;
            let (a, b) = (self.before.h[i], self.now.h[i]);
            let h = a as f64 + (b - a) as f64 * blend;
            if h < 0.01 {
                continue;
            }
            let (u, v) = self.now.velocity(i);
            level += w * (h + self.bed[i] as f64);
            bed += w * self.bed[i] as f64;
            flow += Vec2::new(u as f64, v as f64) * w;
            sum += w;
        }
        (sum > 0.05).then(|| Here { level: level / sum, depth: (level - bed) / sum, flow: flow / sum })
    }

    /// The ripples at a place.
    pub fn swell(&self, p: Vec2, time: f64, depth: f64) -> Swell {
        let calm = (depth / 0.8).clamp(0.0, 1.0);
        let mut out = Swell::default();
        for r in &self.ripples {
            let (sin, cos) = (r.k.dot(p) - r.omega * time + r.phase).sin_cos();
            let amp = calm * r.amp;
            out.height += amp * sin;
            out.slope += r.k * (amp * cos);
            // Water goes round in circles: forward on the crest, up before it.
            out.motion += (r.k.normalize_or_zero() * sin).extend(-cos) * (amp * r.omega);
        }
        out
    }

    /// Per cell: depth, level, flow east, flow north. A dry cell has the level of the nearest water.
    pub fn frame(&self) -> Vec<[f32; 4]> {
        let (nx, ny) = (self.nx, self.ny);
        let cell = |(i, z): (usize, &f32)| {
            let (u, v) = self.now.velocity(i);
            [self.now.h[i], self.now.h[i] + z, u, v]
        };
        let mut out: Vec<[f32; 4]> = self.bed.iter().enumerate().map(cell).collect();
        let mut known: Vec<bool> = out.iter().map(|c| c[0] > 0.01).collect();
        let mut open: VecDeque<usize> = (0..out.len()).filter(|i| known[*i]).collect();
        while let Some(i) = open.pop_front() {
            let (x, y) = (i % nx, i / nx);
            for (there, j) in [(x > 0, i.wrapping_sub(1)), (x + 1 < nx, i + 1), (y > 0, i.wrapping_sub(nx)), (y + 1 < ny, i + nx)] {
                if there && !known[j] {
                    known[j] = true;
                    out[j][1] = out[i][1];
                    open.push_back(j);
                }
            }
        }
        out
    }

    pub fn depth_of(&self, i: usize) -> f64 {
        self.now.h[i] as f64
    }

    pub fn save(&self) -> Vec<f32> {
        let now = &self.now;
        now.h.iter().zip(&now.hu).zip(&now.hv).flat_map(|((h, hu), hv)| [*h, *hu, *hv]).collect()
    }

    pub fn load(&mut self, state: &[f32]) {
        for (i, c) in state.chunks_exact(3).enumerate().take(self.bed.len()) {
            (self.now.h[i], self.now.hu[i], self.now.hv[i]) = (c[0], c[1], c[2]);
        }
        self.before.clone_from(&self.now);
    }
}
