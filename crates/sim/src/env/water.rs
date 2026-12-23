//! Flood water: the shallow-water equations on a grid, solved while the mission runs.
//!
//! HLL fluxes with hydrostatic reconstruction (Audusse et al. 2004) keep still water still over any bed
//! and let fronts wet and dry the ground. Friction is Manning's. Ripples ride on top as a shared formula,
//! so that the display and the buoyancy agree.

use hd_physics::Vec2;
use rayon::prelude::*;
use std::f64::consts::TAU;

const G: f32 = 9.80665;
const DRY: f32 = 1e-3;
const FASTEST: f32 = 9.0;
const BATCH: usize = 8192;

#[derive(Clone, Copy, Debug, Default)]
struct Cell {
    h: f32,
    hu: f32,
    hv: f32,
}

#[derive(Clone, Copy, Default)]
struct Face {
    mass: f32,
    /// Normal momentum, already corrected for the bed step, as felt by the lower and upper cell.
    push: [f32; 2],
    side: f32,
}

/// Water entering at a set rate: a river upstream, a burst main.
#[derive(Clone, Debug)]
pub struct Inflow {
    pub cells: Vec<usize>,
    /// m3/s.
    pub rate: f64,
}

/// A dyke wearing away: its crest sinks to `sill` over `duration` seconds.
#[derive(Clone, Debug)]
pub struct Breach {
    pub start: f64,
    pub duration: f64,
    pub sill: f64,
    pub cells: Vec<(usize, f32)>,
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
    pub breaches: Vec<Breach>,
    pub ripples: Vec<Ripple>,
    /// mm/h of rain falling on the grid.
    pub rain: f64,
    pub time: f64,
    now: Vec<Cell>,
    before: Vec<Cell>,
    span: f64,
    pending: f64,
    fx: Vec<Face>,
    fy: Vec<Face>,
}

fn speed_of(c: &Cell) -> (f32, f32) {
    if c.h < DRY {
        return (0.0, 0.0);
    }
    // Keeps thin films from racing (Kurganov & Petrova 2007).
    let h4 = c.h.powi(4);
    let k = std::f32::consts::SQRT_2 * c.h / (h4 + h4.max(1e-6)).sqrt();
    ((k * c.hu).clamp(-FASTEST, FASTEST), (k * c.hv).clamp(-FASTEST, FASTEST))
}

/// `u` is the velocity across the face, `v` along it.
fn face(a: &Cell, ua: f32, va: f32, za: f32, b: &Cell, ub: f32, vb: f32, zb: f32) -> Face {
    if a.h < DRY && b.h < DRY {
        return Face::default();
    }
    let z = za.max(zb);
    let (ha, hb) = ((a.h + za - z).max(0.0), (b.h + zb - z).max(0.0));
    let (pa, pb) = (0.5 * G * ha * ha, 0.5 * G * hb * hb);
    if ha <= 0.0 && hb <= 0.0 {
        return Face::default();
    }
    let (ca, cb) = ((G * ha).sqrt(), (G * hb).sqrt());
    let slow = if ha <= 0.0 { ub - 2.0 * cb } else { (ua - ca).min(ub - cb) };
    let fast = if hb <= 0.0 { ua + 2.0 * ca } else { (ua + ca).max(ub + cb) };
    let (ma, mb) = (ha * ua, hb * ub);
    let (mass, push) = if slow >= 0.0 {
        (ma, ma * ua + pa)
    } else if fast <= 0.0 {
        (mb, mb * ub + pb)
    } else {
        let w = 1.0 / (fast - slow);
        ((fast * ma - slow * mb + slow * fast * (hb - ha)) * w, (fast * (ma * ua + pa) - slow * (mb * ub + pb) + slow * fast * (mb - ma)) * w)
    };
    Face { mass, push: [push - pa, push - pb], side: mass * if mass > 0.0 { va } else { vb } }
}

impl Water {
    pub fn new(origin: Vec2, cell: f64, nx: usize, ny: usize, bed: Vec<f32>) -> Self {
        assert_eq!(bed.len(), nx * ny);
        let dry = vec![Cell::default(); nx * ny];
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
            breaches: Vec::new(),
            ripples: Vec::new(),
            rain: 0.0,
            time: 0.0,
            before: dry.clone(),
            now: dry,
            span: 0.1,
            pending: 0.0,
            fx: vec![Face::default(); (nx + 1) * ny],
            fy: vec![Face::default(); nx * (ny + 1)],
        }
    }

    /// Wind waves limited by a short fetch.
    pub fn ruffle(&mut self, wind: f64, way: Vec2, seed: u64) {
        let mut rng = crate::rng::Rng::fork(seed, "ripples");
        let height = (0.004 * wind * wind).min(0.10);
        self.ripples = (0..8)
            .map(|i| {
                let length = 5.0 * 0.72_f64.powi(i) * rng.range(0.9, 1.1);
                let k = TAU / length;
                let a = way.y.atan2(way.x) + rng.range(-0.9, 0.9);
                Ripple { k: Vec2::new(a.cos(), a.sin()) * k, omega: (9.81 * k).sqrt(), amp: height * 0.5 * 0.8_f64.powi(i), phase: rng.range(0.0, TAU) }
            })
            .collect();
    }

    /// Fill to a level wherever the bed is below it inside the given cells.
    pub fn fill(&mut self, level: f64, cells: impl Iterator<Item = usize>) {
        for i in cells {
            self.now[i].h = (level as f32 - self.bed[i]).max(0.0);
        }
        self.before.clone_from(&self.now);
    }

    pub fn index(&self, p: Vec2) -> Option<usize> {
        let g = (p - self.origin) / self.cell;
        (g.x >= 0.0 && g.y >= 0.0 && g.x < self.nx as f64 && g.y < self.ny as f64).then(|| g.y as usize * self.nx + g.x as usize)
    }

    pub fn centre(&self, i: usize) -> Vec2 {
        self.origin + Vec2::new((i % self.nx) as f64 + 0.5, (i / self.nx) as f64 + 0.5) * self.cell
    }

    pub fn volume(&self) -> f64 {
        self.now.iter().map(|c| c.h as f64).sum::<f64>() * self.cell * self.cell
    }

    /// Moves time forward, solving in as many stable steps as needed. Returns whether the grid changed.
    pub fn advance(&mut self, dt: f64) -> bool {
        self.pending += dt;
        if self.pending < self.span {
            return false;
        }
        self.pending -= self.span;
        self.before.clone_from(&self.now);
        let mut left = self.span;
        while left > 1e-9 {
            let fastest = self
                .now
                .par_iter()
                .with_min_len(BATCH)
                .map(|c| {
                    if c.h > DRY {
                        let (u, v) = speed_of(c);
                        u.abs().max(v.abs()) + (G * c.h).sqrt()
                    } else {
                        0.0
                    }
                })
                .reduce(|| 0.1, f32::max);
            let h = (0.45 * self.cell / fastest as f64).min(left);
            self.solve(h);
            self.time += h;
            left -= h;
        }
        true
    }

    fn solve(&mut self, dt: f64) {
        let (nx, ny) = (self.nx, self.ny);
        let (now, bed) = (&self.now, &self.bed);
        // Small grids run on one thread: handing out work would cost more than doing it.
        let rows = BATCH.div_ceil(nx);
        let speeds: Vec<(f32, f32)> = now.par_iter().with_min_len(BATCH).map(speed_of).collect();
        self.fx.par_chunks_mut(nx + 1).with_min_len(rows).enumerate().for_each(|(y, row)| {
            for x in 1..nx {
                let (a, b) = (y * nx + x - 1, y * nx + x);
                row[x] = face(&now[a], speeds[a].0, speeds[a].1, bed[a], &now[b], speeds[b].0, speeds[b].1, bed[b]);
            }
        });
        self.fy.par_chunks_mut(nx).with_min_len(rows).enumerate().for_each(|(y, row)| {
            if y > 0 && y < ny {
                for x in 0..nx {
                    let (a, b) = ((y - 1) * nx + x, y * nx + x);
                    row[x] = face(&now[a], speeds[a].1, speeds[a].0, bed[a], &now[b], speeds[b].1, speeds[b].0, bed[b]);
                }
            }
        });
        let k = (dt / self.cell) as f32;
        let rain = (self.rain / 3.6e6 * dt) as f32;
        let (fx, fy, rough, dt32) = (&self.fx, &self.fy, &self.rough, dt as f32);
        self.now.par_chunks_mut(nx).with_min_len(rows).enumerate().for_each(|(y, row)| {
            for (x, c) in row.iter_mut().enumerate() {
                let (w, e) = (&fx[y * (nx + 1) + x], &fx[y * (nx + 1) + x + 1]);
                let (s, n) = (&fy[y * nx + x], &fy[(y + 1) * nx + x]);
                // Outer faces stay zero: `push` is relative to the cell's own pressure, so that is a wall.
                c.h = (c.h - k * (e.mass - w.mass + n.mass - s.mass) + rain).max(0.0);
                c.hu -= k * (e.push[0] - w.push[1] + n.side - s.side);
                c.hv -= k * (n.push[0] - s.push[1] + e.side - w.side);
                if c.h < DRY {
                    (c.hu, c.hv) = (0.0, 0.0);
                } else {
                    let (u, v) = speed_of(c);
                    let m = rough[y * nx + x];
                    let drag = G * m * m * (u * u + v * v).sqrt() / c.h.powf(4.0 / 3.0);
                    (c.hu, c.hv) = (c.h * u / (1.0 + dt32 * drag), c.h * v / (1.0 + dt32 * drag));
                }
            }
        });
        for q in &self.inflows {
            let add = (q.rate * dt / (q.cells.len() as f64 * self.cell * self.cell)) as f32;
            for i in &q.cells {
                self.now[*i].h += add;
            }
        }
        for i in &self.sea {
            let c = &mut self.now[*i];
            c.h = (self.tide as f32 - self.bed[*i]).max(0.0);
        }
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
        let blend = (self.pending / self.span).clamp(0.0, 1.0);
        let (mut level, mut flow, mut sum) = (0.0, Vec2::ZERO, 0.0);
        let mut bed = 0.0;
        for (dx, dy, w) in [(0, 0, (1.0 - fx) * (1.0 - fy)), (1, 0, fx * (1.0 - fy)), (0, 1, (1.0 - fx) * fy), (1, 1, fx * fy)] {
            let (x, y) = (x0 as i64 + dx, y0 as i64 + dy);
            if x < 0 || y < 0 || x >= self.nx as i64 || y >= self.ny as i64 {
                continue;
            }
            let i = y as usize * self.nx + x as usize;
            let (a, b) = (&self.before[i], &self.now[i]);
            let h = a.h as f64 + (b.h - a.h) as f64 * blend;
            if h < 0.01 {
                continue;
            }
            let (u, v) = speed_of(b);
            level += w * (h + self.bed[i] as f64);
            bed += w * self.bed[i] as f64;
            flow += Vec2::new(u as f64, v as f64) * w;
            sum += w;
        }
        (sum > 0.05).then(|| Here { level: level / sum, depth: (level - bed) / sum, flow: flow / sum })
    }

    /// Height of the ripples above the solved level.
    pub fn ripple(&self, p: Vec2, time: f64, depth: f64) -> f64 {
        let calm = (depth / 0.8).clamp(0.0, 1.0);
        calm * self.ripples.iter().map(|r| r.amp * (r.k.dot(p) - r.omega * time + r.phase).sin()).sum::<f64>()
    }

    /// Per cell: depth, level, flow east, flow north.
    pub fn frame(&self) -> impl Iterator<Item = [f32; 4]> + '_ {
        self.now.iter().zip(&self.bed).map(|(c, z)| {
            let (u, v) = speed_of(c);
            [c.h, c.h + z, u, v]
        })
    }

    pub fn depth_of(&self, i: usize) -> f64 {
        self.now[i].h as f64
    }

    pub fn save(&self) -> Vec<f32> {
        self.now.iter().flat_map(|c| [c.h, c.hu, c.hv]).collect()
    }

    pub fn load(&mut self, state: &[f32]) {
        for (c, s) in self.now.iter_mut().zip(state.chunks_exact(3)) {
            *c = Cell { h: s[0], hu: s[1], hv: s[2] };
        }
        self.before.clone_from(&self.now);
    }
}
