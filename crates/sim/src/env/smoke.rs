//! Hot smoke in and around one building: an incompressible, buoyant flow on a staggered grid.
//!
//! Coarse by engineering standards (half a metre), yet it layers under ceilings, pours through openings and
//! clears from the floor up, which is what decides whether a low camera can see and a person can breathe.

use hd_physics::Vec3;
use rayon::prelude::*;

/// Light lost per metre and gram of soot per cubic metre (Mulholland & Croarkin, flaming fires).
const EXTINCTION: f64 = 8.7;
/// Pressure sweeps per step.
const SWEEPS: usize = 24;
/// Share of the gas's heat lost to walls each second.
const COOLING: f64 = 0.010;
/// Momentum kept per step.
const DRAG: f32 = 0.995;

#[derive(Clone)]
struct Field {
    n: [usize; 3],
    /// Position of sample (0,0,0) in cells.
    shift: [f32; 3],
    v: Vec<f32>,
}

impl Field {
    fn new(n: [usize; 3], shift: [f32; 3]) -> Self {
        Self { n, shift, v: vec![0.0; n[0] * n[1] * n[2]] }
    }
    fn i(&self, x: usize, y: usize, z: usize) -> usize {
        (z * self.n[1] + y) * self.n[0] + x
    }
    /// Trilinear, clamped to the edges.
    fn sample(&self, p: [f32; 3]) -> f32 {
        let mut lo = [0usize; 3];
        let mut f = [0f32; 3];
        for k in 0..3 {
            let c = (p[k] - self.shift[k]).clamp(0.0, (self.n[k] - 1) as f32);
            lo[k] = (c as usize).min(self.n[k].saturating_sub(2));
            f[k] = c - lo[k] as f32;
        }
        let step = [1, self.n[0], self.n[0] * self.n[1]];
        let at = self.i(lo[0], lo[1], lo[2]);
        let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let row = |o: usize| mix(self.v[at + o], self.v[at + o + step[0]], f[0]);
        mix(mix(row(0), row(step[1]), f[1]), mix(row(step[2]), row(step[1] + step[2]), f[1]), f[2])
    }
}

/// Upwind fluxes with van Leer's limiter, one axis after another. What leaves one cell enters the next.
fn transport(f: &mut Field, flow: [&Field; 3], k: f32) {
    let n = f.n;
    let stride = [1, n[0], n[0] * n[1]];
    for axis in 0..3 {
        let vel = flow[axis];
        let fastest = vel.v.iter().fold(0.0f32, |a, b| a.max(b.abs()));
        let steps = (fastest * k / 0.9).ceil().clamp(1.0, 6.0) as usize;
        let c = k / steps as f32;
        let (m, s) = (n[axis], stride[axis]);
        let (a, b) = ((axis + 1) % 3, (axis + 2) % 3);
        let vs = [1, vel.n[0], vel.n[0] * vel.n[1]];
        let mut line = vec![0.0f32; m + 4];
        let mut flux = vec![0.0f32; m + 1];
        for _ in 0..steps {
            for j in 0..n[b] {
                for i in 0..n[a] {
                    let (cell, face) = (i * stride[a] + j * stride[b], i * vs[a] + j * vs[b]);
                    // Clean air waits beyond both ends.
                    for x in 0..m {
                        line[x + 2] = f.v[cell + x * s];
                    }
                    if line[2..m + 2].iter().all(|v| *v == 0.0) {
                        continue;
                    }
                    for (x, out) in flux.iter_mut().enumerate() {
                        let q = (vel.v[face + x * vs[axis]] * c).clamp(-1.0, 1.0);
                        let (up, down, far) = if q > 0.0 { (line[x + 1], line[x + 2], line[x]) } else { (line[x + 2], line[x + 1], line[(x + 3).min(m + 3)]) };
                        let (d0, d1) = (up - far, down - up);
                        let slope = if d0 * d1 > 0.0 { 2.0 * d0 * d1 / (d0 + d1) } else { 0.0 };
                        *out = q * (up + 0.5 * (1.0 - q.abs()) * slope);
                    }
                    for x in 0..m {
                        f.v[cell + x * s] = (line[x + 2] + flux[x] - flux[x + 1]).max(0.0);
                    }
                }
            }
        }
    }
}

/// Heat and soot released at a point.
#[derive(Clone, Copy, Debug)]
pub struct Source {
    pub at: Vec3,
    pub radius: f64,
    /// kW into the gas.
    pub heat: f64,
    /// g/s.
    pub soot: f64,
}

/// What a sensor or a person meets at a point.
#[derive(Clone, Copy, Debug, Default)]
pub struct Gas {
    pub celsius: f64,
    /// g/m3.
    pub soot: f64,
}

impl Gas {
    /// Distance at which a lit sign fades, m.
    pub fn visibility(&self) -> f64 {
        8.0 / (EXTINCTION * self.soot).max(8.0 / 1000.0)
    }
    /// Carbon monoxide that comes with the soot, ppm.
    pub fn monoxide(&self) -> f64 {
        self.soot * 1450.0
    }
}

#[derive(Clone)]
pub struct Smoke {
    pub origin: Vec3,
    pub cell: f64,
    pub n: [usize; 3],
    solid: Vec<bool>,
    u: Field,
    v: Field,
    w: Field,
    heat: Field,
    soot: Field,
    p: Vec<f32>,
    ambient: f64,
    pending: f64,
}

const STEP: f64 = 0.1;

impl Smoke {
    /// `solid` tells whether a cell centre lies inside a wall, floor or roof.
    pub fn new(origin: Vec3, cell: f64, n: [usize; 3], ambient: f64, solid: impl Fn(Vec3) -> bool) -> Self {
        let mut mask = Vec::with_capacity(n[0] * n[1] * n[2]);
        for z in 0..n[2] {
            for y in 0..n[1] {
                for x in 0..n[0] {
                    mask.push(solid(origin + Vec3::new(x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5) * cell));
                }
            }
        }
        Self {
            origin,
            cell,
            n,
            solid: mask,
            u: Field::new([n[0] + 1, n[1], n[2]], [0.0, 0.5, 0.5]),
            v: Field::new([n[0], n[1] + 1, n[2]], [0.5, 0.0, 0.5]),
            w: Field::new([n[0], n[1], n[2] + 1], [0.5, 0.5, 0.0]),
            heat: Field::new(n, [0.5; 3]),
            soot: Field::new(n, [0.5; 3]),
            p: vec![0.0; n[0] * n[1] * n[2]],
            ambient,
            pending: 0.0,
        }
    }

    fn index(&self, p: Vec3) -> Option<usize> {
        let g = (p - self.origin) / self.cell;
        let c = [g.x, g.y, g.z];
        (0..3).all(|k| c[k] >= 0.0 && c[k] < self.n[k] as f64).then(|| self.heat.i(c[0] as usize, c[1] as usize, c[2] as usize))
    }

    /// Opens a cell that burnt through or was broken.
    pub fn open(&mut self, p: Vec3, radius: f64) {
        for z in 0..self.n[2] {
            for y in 0..self.n[1] {
                for x in 0..self.n[0] {
                    let c = self.origin + Vec3::new(x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5) * self.cell;
                    if (c - p).length() < radius {
                        let i = self.heat.i(x, y, z);
                        self.solid[i] = false;
                    }
                }
            }
        }
    }

    /// Returns whether the grid changed.
    pub fn advance(&mut self, dt: f64, sources: &[Source]) -> bool {
        self.pending += dt;
        if self.pending < STEP {
            return false;
        }
        self.pending -= STEP;
        self.feed(sources, STEP);
        self.lift(STEP as f32);
        self.project();
        self.carry(STEP);
        true
    }

    fn feed(&mut self, sources: &[Source], dt: f64) {
        let cap = 1050.0f32;
        for s in sources {
            let mut cells = Vec::new();
            let r = s.radius.max(self.cell * 0.8);
            let g = (s.at - self.origin) / self.cell;
            let k = (r / self.cell).ceil() as i64;
            for z in g.z as i64 - k..=g.z as i64 + k {
                for y in g.y as i64 - k..=g.y as i64 + k {
                    for x in g.x as i64 - k..=g.x as i64 + k {
                        let c = self.origin + Vec3::new(x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5) * self.cell;
                        if (c - s.at).length() <= r
                            && let Some(i) = self.index(c).filter(|i| !self.solid[*i])
                        {
                            cells.push(i);
                        }
                    }
                }
            }
            if cells.is_empty() {
                continue;
            }
            let volume = cells.len() as f64 * self.cell.powi(3);
            // Air holds about 1.2 kJ per cubic metre and kelvin.
            let (dt_k, ds) = (s.heat * dt / (volume * 1.2), s.soot * dt / volume);
            for i in cells {
                self.heat.v[i] = (self.heat.v[i] + dt_k as f32).min(cap);
                self.soot.v[i] = (self.soot.v[i] + ds as f32).min(12.0);
            }
        }
    }

    fn lift(&mut self, dt: f32) {
        let kelvin = (self.ambient + 273.15) as f32;
        let (nx, ny) = (self.n[0], self.n[1]);
        let heat = &self.heat;
        self.w.v.par_chunks_mut(nx * ny).enumerate().skip(1).take(self.n[2] - 1).for_each(|(z, layer)| {
            for (i, w) in layer.iter_mut().enumerate() {
                let t = 0.5 * (heat.v[(z - 1) * nx * ny + i] + heat.v[z * nx * ny + i]);
                *w += 9.81 * t / (kelvin + t) * dt;
            }
        });
    }

    /// Removes divergence. Outside the box the pressure is zero; the floor is a wall.
    fn project(&mut self) {
        let [nx, ny, nz] = self.n;
        let s = &self.solid;
        let c = |x: usize, y: usize, z: usize| (z * ny + y) * nx + x;
        for z in 0..nz {
            for y in 0..ny {
                for x in 0..nx {
                    if s[c(x, y, z)] {
                        let (a, b) = (self.u.i(x, y, z), self.v.i(x, y, z));
                        let d = self.w.i(x, y, z);
                        for (f, i, step) in [(&mut self.u, a, 1), (&mut self.v, b, nx), (&mut self.w, d, nx * ny)] {
                            f.v[i] = 0.0;
                            f.v[i + step] = 0.0;
                        }
                    }
                }
            }
        }
        for w in &mut self.w.v[..nx * ny] {
            *w = 0.0;
        }
        // One layer of padding holds the zero pressure outside. Solid cells stay at zero and are left out of
        // the neighbour count, so the inner loop needs no branches.
        let (px, py) = (nx + 2, (nx + 2) * (ny + 2));
        let pad = |x: usize, y: usize, z: usize| (z + 1) * py + (y + 1) * px + x + 1;
        let (u, v, w) = (&self.u, &self.v, &self.w);
        let relax = 1.72f32;
        let mut wide = vec![0.0f32; py * (nz + 2)];
        let mut rhs = vec![[0.0f32; 2]; nx * ny * nz];
        for z in 0..nz {
            for y in 0..ny {
                for x in 0..nx {
                    let i = c(x, y, z);
                    if s[i] {
                        continue;
                    }
                    wide[pad(x, y, z)] = self.p[i];
                    let open = |inside: bool, j: usize| !inside || !s[j];
                    let count = [
                        open(x > 0, i.wrapping_sub(1)),
                        open(x + 1 < nx, i + 1),
                        open(y > 0, i.wrapping_sub(nx)),
                        open(y + 1 < ny, i + nx),
                        z > 0 && !s[i - nx * ny],
                        open(z + 1 < nz, i + nx * ny),
                    ]
                    .iter()
                    .filter(|o| **o)
                    .count();
                    let div = u.v[u.i(x + 1, y, z)] - u.v[u.i(x, y, z)] + v.v[v.i(x, y + 1, z)] - v.v[v.i(x, y, z)] + w.v[w.i(x, y, z + 1)] - w.v[w.i(x, y, z)];
                    if count > 0 {
                        rhs[i] = [div, relax / count as f32];
                    }
                }
            }
        }
        for sweep in 0..SWEEPS * 2 {
            for z in 0..nz {
                for y in 0..ny {
                    let first = (y + z + sweep) % 2;
                    let (row, base) = (c(0, y, z), pad(0, y, z));
                    for x in (first..nx).step_by(2) {
                        let [div, k] = rhs[row + x];
                        let i = base + x;
                        let sum = wide[i - 1] + wide[i + 1] + wide[i - px] + wide[i + px] + wide[i - py] + wide[i + py];
                        // k is relax / count; a solid or sealed cell has k = 0 and holds zero.
                        let held = if k > 0.0 { wide[i] * (1.0 - relax) } else { 0.0 };
                        wide[i] = held + k * (sum - div);
                    }
                }
            }
        }
        for z in 0..nz {
            for y in 0..ny {
                let (row, base) = (c(0, y, z), pad(0, y, z));
                self.p[row..row + nx].copy_from_slice(&wide[base..base + nx]);
            }
        }
        let p = &self.p;
        let at = |inside: bool, j: usize| if inside { p[j] } else { 0.0 };
        for z in 0..nz {
            for y in 0..ny {
                for x in 0..=nx {
                    let (a, b) = (x > 0, x < nx);
                    if (a && s[c(x - 1, y, z)]) || (b && s[c(x, y, z)]) {
                        continue;
                    }
                    let i = self.u.i(x, y, z);
                    self.u.v[i] -= at(b, c(x, y, z)) - if a { p[c(x - 1, y, z)] } else { 0.0 };
                }
            }
            for y in 0..=ny {
                for x in 0..nx {
                    let (a, b) = (y > 0, y < ny);
                    if (a && s[c(x, y - 1, z)]) || (b && s[c(x, y, z)]) {
                        continue;
                    }
                    let i = self.v.i(x, y, z);
                    self.v.v[i] -= at(b, c(x, y, z)) - if a { p[c(x, y - 1, z)] } else { 0.0 };
                }
            }
        }
        for z in 1..=nz {
            for y in 0..ny {
                for x in 0..nx {
                    if s[c(x, y, z - 1)] || (z < nz && s[c(x, y, z)]) {
                        continue;
                    }
                    let i = self.w.i(x, y, z);
                    self.w.v[i] -= at(z < nz, c(x, y, z)) - p[c(x, y, z - 1)];
                }
            }
        }
    }

    /// Everything drifts with the flow: momentum by tracing back, heat and soot by conservative fluxes.
    fn carry(&mut self, dt: f64) {
        for f in [&mut self.heat, &mut self.soot] {
            transport(f, [&self.u, &self.v, &self.w], (dt / self.cell) as f32);
        }
        // Walls and radiation cool the layer; soot settles slowly.
        let (cooling, settling) = ((1.0 - COOLING * dt) as f32, (1.0 - 0.0015 * dt) as f32);
        for (i, solid) in self.solid.iter().enumerate() {
            self.heat.v[i] *= if *solid { 0.0 } else { cooling };
            self.soot.v[i] *= if *solid { 0.0 } else { settling };
        }

        let k = (dt / self.cell) as f32;
        let (u, v, w) = (self.u.clone(), self.v.clone(), self.w.clone());
        let trace = |f: &Field| -> Vec<f32> {
            let [nx, ny, _] = f.n;
            let mut out = vec![0.0; f.v.len()];
            out.par_chunks_mut(nx * ny).enumerate().for_each(|(z, layer)| {
                for (y, row) in layer.chunks_mut(nx).enumerate() {
                    for (x, o) in row.iter_mut().enumerate() {
                        let p = [x as f32 + f.shift[0], y as f32 + f.shift[1], z as f32 + f.shift[2]];
                        *o = f.sample([p[0] - k * u.sample(p), p[1] - k * v.sample(p), p[2] - k * w.sample(p)]) * DRAG;
                    }
                }
            });
            out
        };
        let (a, b, c) = (trace(&u), trace(&v), trace(&w));
        (self.u.v, self.v.v, self.w.v) = (a, b, c);
    }

    /// Evaporating spray takes heat out of the gas along a line: kJ in all.
    pub fn cool(&mut self, from: Vec3, to: Vec3, kilojoules: f64) {
        let n = ((to - from).length() / self.cell).ceil().max(1.0) as usize;
        let per_cell = (kilojoules / n as f64 / (1.2 * self.cell.powi(3))) as f32;
        for k in 0..n {
            if let Some(i) = self.index(from.lerp(to, (k as f64 + 0.5) / n as f64)) {
                self.heat.v[i] = (self.heat.v[i] - per_cell).max(self.heat.v[i] * 0.4);
            }
        }
    }

    pub fn at(&self, p: Vec3) -> Gas {
        let g = (p - self.origin) / self.cell;
        if self.index(p).is_none() {
            return Gas { celsius: self.ambient, soot: 0.0 };
        }
        let c = [g.x as f32, g.y as f32, g.z as f32];
        Gas { celsius: self.ambient + self.heat.sample(c).max(0.0) as f64, soot: self.soot.sample(c).max(0.0) as f64 }
    }

    /// Share of light that gets from one point to another. Thermal cameras see through far more.
    pub fn clear(&self, a: Vec3, b: Vec3, thermal: bool) -> f64 {
        let d = b - a;
        let len = d.length();
        let n = (len / (self.cell * 0.5)).ceil().clamp(1.0, 400.0) as usize;
        let mass: f64 = (0..n).map(|i| self.at(a + d * ((i as f64 + 0.5) / n as f64)).soot).sum::<f64>() * len / n as f64;
        (-EXTINCTION * mass * if thermal { 0.12 } else { 1.0 }).exp()
    }

    /// Soot and warmth per cell for the display: extinction per metre x 32, and degrees above ambient / 4.
    pub fn frame(&self) -> Vec<[u8; 2]> {
        self.soot.v.iter().zip(&self.heat.v).map(|(s, t)| [(s * EXTINCTION as f32 * 32.0).min(255.0) as u8, (t / 4.0).min(255.0) as u8]).collect()
    }

    /// Everything that evolves, for saving a developed fire.
    pub fn state(&self) -> Vec<f32> {
        [&self.u.v, &self.v.v, &self.w.v, &self.heat.v, &self.soot.v, &self.p].into_iter().flatten().copied().collect()
    }
    pub fn size(&self) -> usize {
        self.u.v.len() + self.v.v.len() + self.w.v.len() + 3 * self.p.len()
    }
    pub fn restore(&mut self, state: &[f32]) {
        let mut rest = state;
        for f in [&mut self.u.v, &mut self.v.v, &mut self.w.v, &mut self.heat.v, &mut self.soot.v, &mut self.p] {
            let (mine, more) = rest.split_at(f.len());
            f.copy_from_slice(mine);
            rest = more;
        }
    }

    pub fn total_soot(&self) -> f64 {
        self.soot.v.iter().map(|s| *s as f64).sum::<f64>() * self.cell.powi(3)
    }
}
