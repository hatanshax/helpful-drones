//! Hot smoke in and around one building: an incompressible, buoyant flow on a staggered grid.
//!
//! Coarse by engineering standards (half a metre), yet it layers under ceilings, pours through openings and
//! clears from the floor up, which is what decides whether a low camera can see and a person can breathe.

use super::lanes::{LANES, load, store};
use hd_physics::{Vec2, Vec3, power};
use rayon::prelude::*;
use std::ops::Range;
use wide::{f32x8, i32x8};

/// Light lost per metre and gram of soot per cubic metre (Mulholland & Croarkin, flaming fires).
const EXTINCTION: f64 = 8.7;
/// Pressure sweeps per step.
const SWEEPS: usize = 24;
/// Share of the gas's heat lost to walls each second.
const COOLING: f64 = 0.010;
/// Overshoot of the pressure with every sweep, which brings it to rest much sooner.
const RELAX: f32 = 1.72;
/// Momentum kept per step.
const DRAG: f32 = 0.995;

/// Between two values.
#[inline(always)]
fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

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
    /// The sample below a position along one axis, and how far it is on to the next. Beyond the edge it is that at the edge.
    #[inline(always)]
    fn below(&self, k: usize, p: f32) -> (i32, f32) {
        let last = self.n[k] as i32 - 1;
        let c = (p - self.shift[k]).clamp(0.0, last as f32);
        let lo = (c as i32).min((last - 1).max(0));
        (lo, c - lo as f32)
    }
    /// The same for a run of positions, eight at a time.
    fn below_all(&self, k: usize, p: impl Fn(usize) -> f32x8, lo: &mut [i32], to: &mut [f32]) {
        let last = self.n[k] as i32 - 1;
        let (shift, end, most) = (f32x8::splat(self.shift[k]), f32x8::splat(last as f32), i32x8::splat((last - 1).max(0)));
        for (i, run) in lo.chunks_mut(LANES).enumerate() {
            let c = (p(i * LANES) - shift).fast_max(f32x8::ZERO).fast_min(end);
            let at = c.fast_trunc_int().min(most);
            run.copy_from_slice(&at.to_array()[..run.len()]);
            store(to, i * LANES, c - f32x8::from_i32x8(at));
        }
    }
    /// Between the eight samples above `lo`.
    #[inline(always)]
    fn between(&self, lo: [i32; 3], [a, b, c]: [f32; 3]) -> f32 {
        let (at, up) = (self.i(lo[0] as usize, lo[1] as usize, lo[2] as usize), self.n[0] * self.n[1]);
        let row = |o: usize| {
            let pair = &self.v[at + o..at + o + 2];
            mix(pair[0], pair[1], a)
        };
        mix(mix(row(0), row(self.n[0]), b), mix(row(up), row(up + self.n[0]), b), c)
    }
    /// Trilinear, clamped to the edges.
    fn sample(&self, p: [f32; 3]) -> f32 {
        let [x, y, z] = [0, 1, 2].map(|k| self.below(k, p[k]));
        self.between([x.0, y.0, z.0], [x.1, y.1, z.1])
    }
}

/// Where the samples of one field lie among those of another along one axis: the one below each, and how far it is to the next.
struct Lie {
    lo: Vec<usize>,
    to: Vec<f32>,
    /// All of these lie alike, one after the other.
    alike: Range<usize>,
}

impl Lie {
    fn new(of: &Field, among: &Field, k: usize) -> Self {
        let (lo, to): (Vec<usize>, Vec<f32>) = (0..of.n[k]).map(|i| among.below(k, i as f32 + of.shift[k])).map(|(lo, to)| (lo as usize, to)).unzip();
        let from = (lo.len() > 2 && (lo[1] != lo[0] + 1 || to[1] != to[0])) as usize;
        let more = (from..lo.len()).take_while(|i| lo[*i] == lo[from] + i - from && to[*i] == to[from]).count();
        Self { lo, to, alike: from..from + more }
    }

    /// A row of one field at the samples of the other.
    fn along(&self, row: &[f32], out: &mut [f32]) {
        let (at, to, n) = (self.lo[self.alike.start], self.to[self.alike.start], self.alike.len());
        for ((o, a), b) in out[self.alike.clone()].iter_mut().zip(&row[at..at + n]).zip(&row[at + 1..at + 1 + n]) {
            *o = mix(*a, *b, to);
        }
        for i in (0..self.alike.start).chain(self.alike.end..self.lo.len()) {
            out[i] = mix(row[self.lo[i]], row[self.lo[i] + 1], self.to[i]);
        }
    }
}

/// One field at the samples of another, a layer at a time and along one axis after the other: the same as `sample` for each.
struct Onto<'a> {
    from: &'a Field,
    lies: [Lie; 3],
}

impl<'a> Onto<'a> {
    fn new(of: &Field, from: &'a Field) -> Self {
        Self { from, lies: [0, 1, 2].map(|k| Lie::new(of, from, k)) }
    }

    fn layer(&self, z: usize, out: &mut [f32]) {
        let [x, y, up] = &self.lies;
        let ([nx, ny, _], wide) = (self.from.n, x.lo.len());
        let mut rows = vec![0.0; wide * ny];
        let mut flat = |z: usize, out: &mut [f32]| {
            for (row, line) in self.from.v[z * nx * ny..(z + 1) * nx * ny].chunks_exact(nx).zip(rows.chunks_exact_mut(wide)) {
                x.along(row, line);
            }
            for ((out, lo), to) in out.chunks_exact_mut(wide).zip(&y.lo).zip(&y.to) {
                let (a, b) = rows[lo * wide..(lo + 2) * wide].split_at(wide);
                for ((o, a), b) in out.iter_mut().zip(a).zip(b) {
                    *o = mix(*a, *b, *to);
                }
            }
        };
        flat(up.lo[z], out);
        if up.to[z] > 0.0 {
            let mut above = vec![0.0; out.len()];
            flat(up.lo[z] + 1, &mut above);
            for (o, b) in out.iter_mut().zip(&above) {
                *o = mix(*o, *b, up.to[z]);
            }
        }
    }
}

/// What crosses a run of faces, from the speed there, `k` for speed one, and the two cells on either side: upwind, with van Leer's
/// limiter.
fn flux(speed: &[f32], k: f32, cells: [&[f32]; 4], out: &mut [f32]) {
    let (none, one) = (f32x8::ZERO, f32x8::ONE);
    for i in (0..out.len()).step_by(LANES) {
        let q = (load(speed, i) * k).fast_max(-one).fast_min(one);
        let [a, b, c, d] = cells.map(|run| load(run, i));
        let along = q.simd_gt(none);
        let (up, down, far) = (along.select(b, c), along.select(c, b), along.select(a, d));
        let (d0, d1) = (up - far, down - up);
        let slope = (d0 * d1).simd_gt(none).select(d0 * 2.0 * d1 / (d0 + d1), none);
        store(out, i, q * (up + (one - q.abs()) * 0.5 * slope));
    }
}

/// One axis after another. What leaves one cell enters the next, and clean air waits beyond both ends.
fn transport(f: &mut Field, flow: [&Field; 3], k: f32) {
    let [nx, ny, nz] = f.n;
    let count = |vel: &Field| {
        let fastest = vel.v.iter().fold(0.0f32, |a, b| a.max(b.abs()));
        (fastest * k / 0.9).ceil().clamp(1.0, 6.0) as usize
    };
    let gain = |cells: &mut [f32], from: &[f32], to: &[f32]| {
        for ((c, a), b) in cells.iter_mut().zip(from).zip(to) {
            *c = (*c + a - b).max(0.0);
        }
    };

    let steps = count(flow[0]);
    let mut line = vec![0.0f32; nx + 4];
    let mut faces = vec![0.0f32; nx + 1];
    for _ in 0..steps {
        for (row, speed) in f.v.chunks_exact_mut(nx).zip(flow[0].v.chunks_exact(nx + 1)) {
            if row.iter().all(|v| *v == 0.0) {
                continue;
            }
            line[2..nx + 2].copy_from_slice(row);
            flux(speed, k / steps as f32, [&line, &line[1..], &line[2..], &line[3..]], &mut faces);
            gain(row, &faces, &faces[1..]);
        }
    }

    // Across the rows whole rows go at once: along y every layer on its own, along z every slice.
    let clean = vec![0.0f32; nx];
    for (axis, m, stride, slices, apart) in [(1, ny, nx, nz, nx * ny), (2, nz, nx * ny, ny, nx)] {
        let vel = flow[axis];
        let (step, beside) = if axis == 1 { (nx, nx * (ny + 1)) } else { (nx * ny, nx) };
        let steps = count(vel);
        let mut faces = vec![0.0f32; (m + 1) * nx];
        for _ in 0..steps {
            for slice in 0..slices {
                let at = |j: usize| slice * apart + j * stride;
                if (0..m).all(|j| f.v[at(j)..at(j) + nx].iter().all(|v| *v == 0.0)) {
                    continue;
                }
                for (j, out) in faces.chunks_exact_mut(nx).enumerate() {
                    let row = |j: usize| if (2..m + 2).contains(&j) { &f.v[at(j - 2)..at(j - 2) + nx] } else { &clean };
                    let face = slice * beside + j * step;
                    flux(&vel.v[face..face + nx], k / steps as f32, [row(j), row(j + 1), row(j + 2), row(j + 3)], out);
                }
                for j in 0..m {
                    let (from, to) = faces[j * nx..(j + 2) * nx].split_at(nx);
                    gain(&mut f.v[at(j)..at(j) + nx], from, to);
                }
            }
        }
    }
}

/// What leaves the box the smoke is followed in.
#[derive(Clone, Copy, Debug, Default)]
pub struct Vent {
    pub at: Vec3,
    /// How far to the east and north of that it comes out as well: standard deviation, m.
    pub spread: Vec2,
    /// g/s and kW.
    pub soot: f64,
    pub heat: f64,
}

/// Smoke from many places, summed up as one.
#[derive(Default)]
struct Gathered {
    at: Vec3,
    far: Vec3,
    soot: f64,
    heat: f64,
}

impl Gathered {
    fn of(v: &Vent) -> Self {
        Self { at: v.at * v.soot, far: (v.at * v.at + (v.spread * v.spread).extend(0.0)) * v.soot, soot: v.soot, heat: v.heat }
    }
    fn add(&mut self, p: Vec3, soot: f64, heat: f64) {
        self.at += p * soot;
        self.far += p * p * soot;
        self.soot += soot;
        self.heat += heat;
    }
    fn vent(self) -> Vent {
        if self.soot <= 1e-6 {
            return Vent::default();
        }
        let at = self.at / self.soot;
        Vent { at, spread: (self.far / self.soot - at * at).max(Vec3::ZERO).map(f64::sqrt).truncate(), soot: self.soot, heat: self.heat }
    }
}

/// The cells under the ridge of a pitched roof. A flat one has none.
fn ridge(solid: &[bool], [nx, ny, nz]: [usize; 3]) -> Vec<usize> {
    let layer = nx * ny;
    // How high the room under the roof reaches there.
    let top: Vec<Option<usize>> = (0..layer).map(|i| (0..nz).rev().skip_while(|z| !solid[z * layer + i]).find(|z| !solid[z * layer + i])).collect();
    let Some(most) = top.iter().flatten().max().copied() else { return Vec::new() };
    let falls = |i: usize, step: isize, count: usize| (1..=count as isize).map(|k| top[(i as isize + step * k) as usize]).find(|t| *t != Some(most)).flatten().is_some();
    (0..layer)
        .filter(|i| top[*i] == Some(most))
        .filter(|i| {
            let (x, y, row) = (i % nx, i / nx, nx as isize);
            falls(*i, 1, nx - 1 - x) && falls(*i, -1, x) || falls(*i, row, ny - 1 - y) && falls(*i, -row, y)
        })
        .map(|i| most * layer + i)
        .collect()
}

/// What the solid cells do to the flow.
#[derive(Clone, Default)]
struct Walls {
    /// Per face across x, y and z: one where something can pass, and zero.
    open: [Vec<f32>; 3],
    /// Per cell with even and with odd x: `RELAX` over the number of neighbours that push on it, zero if there are none.
    ease: [Vec<f32>; 2],
}

impl Walls {
    fn new(solid: &[bool], [nx, ny, nz]: [usize; 3]) -> Self {
        // Nothing passes below the floor; on all other sides it is open outside.
        let free = |x: isize, y: isize, z: isize| {
            let outside = x < 0 || y < 0 || x >= nx as isize || y >= ny as isize || z >= nz as isize;
            z >= 0 && (outside || !solid[(z as usize * ny + y as usize) * nx + x as usize])
        };
        let cells = |nx: usize, ny: usize, nz: usize| (0..nz as isize).flat_map(move |z| (0..ny as isize).flat_map(move |y| (0..nx as isize).map(move |x| (x, y, z))));
        let faces = |n: [usize; 3], (dx, dy, dz): (isize, isize, isize)| -> Vec<f32> {
            cells(n[0], n[1], n[2]).map(|(x, y, z)| (free(x, y, z) && free(x - dx, y - dy, z - dz)) as u8 as f32).collect()
        };
        let half = nx / 2 + 1;
        let mut ease = [(); 2].map(|_| vec![0.0; half * ny * nz]);
        for (x, y, z) in cells(nx, ny, nz).filter(|(x, y, z)| free(*x, *y, *z)) {
            let beside = [(-1, 0, 0), (1, 0, 0), (0, -1, 0), (0, 1, 0), (0, 0, -1), (0, 0, 1)];
            let count = beside.iter().filter(|(dx, dy, dz)| free(x + dx, y + dy, z + dz)).count();
            if count > 0 {
                ease[x as usize % 2][(z as usize * ny + y as usize) * half + x as usize / 2] = RELAX / count as f32;
            }
        }
        Self { open: [faces([nx + 1, ny, nz], (1, 0, 0)), faces([nx, ny + 1, nz], (0, 1, 0)), faces([nx, ny, nz + 1], (0, 0, 1))], ease }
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
    walls: Walls,
    /// Windows: closed to smoke, open to light.
    glass: Vec<bool>,
    u: Field,
    v: Field,
    w: Field,
    heat: Field,
    soot: Field,
    p: Vec<f32>,
    ambient: f64,
    pending: f64,
    /// Cells under the ridge of a roof, where there is always a gap, and what got out there in the last step.
    ridge: Vec<usize>,
    leaked: Vent,
}

const STEP: f64 = 0.1;
/// Width of the gap along a ridge, m, and the height of hot gas that pushes through it, m.
const GAP: f64 = 0.035;
const HEAD: f64 = 4.0;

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
        let ridge = ridge(&mask, n);
        Self {
            origin,
            cell,
            n,
            ridge,
            leaked: Vent::default(),
            glass: vec![false; mask.len()],
            walls: Walls::new(&mask, n),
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

    /// Says which of the closed cells are windows.
    pub fn glaze(&mut self, glass: impl Fn(Vec3) -> bool) {
        for i in 0..self.solid.len() {
            let c = Vec3::new((i % self.n[0]) as f64 + 0.5, (i / self.n[0] % self.n[1]) as f64 + 0.5, (i / (self.n[0] * self.n[1])) as f64 + 0.5);
            self.glass[i] = self.solid[i] && glass(self.origin + c * self.cell);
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
        self.walls = Walls::new(&self.solid, self.n);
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
        self.leak(STEP);
        true
    }

    /// Hot gas under the ridge pushes out through the gap there.
    fn leak(&mut self, dt: f64) {
        let rows = self.ridge.iter().map(|i| i / self.n[0]).collect::<std::collections::BTreeSet<_>>().len().max(1);
        let area = GAP * self.cell / rows as f64;
        let mut out = Gathered::default();
        for i in &self.ridge {
            let warm = self.heat.v[*i].max(0.0) as f64;
            let speed = 0.6 * (2.0 * 9.81 * HEAD * warm / (self.ambient + 273.15)).sqrt();
            let flow = speed * area;
            let p = self.origin + Vec3::new((i % self.n[0]) as f64 + 0.5, (i / self.n[0] % self.n[1]) as f64 + 0.5, (i / (self.n[0] * self.n[1])) as f64 + 2.0) * self.cell;
            out.add(p, self.soot.v[*i] as f64 * flow, warm * 1.2 * flow);
            let left = (1.0 - flow * dt / power(self.cell, 3)).max(0.0) as f32;
            self.soot.v[*i] *= left;
            self.heat.v[*i] *= left;
        }
        self.leaked = out.vent();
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
            let volume = cells.len() as f64 * power(self.cell, 3);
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
        let layer = nx * ny;
        for (f, open) in [&mut self.u, &mut self.v, &mut self.w].into_iter().zip(&self.walls.open) {
            for (v, open) in f.v.iter_mut().zip(open) {
                *v *= open;
            }
        }
        // Every other cell in each row, those with even x and those with odd x apart: neighbours never have the same colour, so
        // a row of one colour can be brought up to date all at once. A margin holds the zero pressure outside. Solid cells stay
        // at zero.
        let half = nx / 2 + 1;
        let (px, py) = (half + 1, (half + 1) * (ny + 2));
        let (row, pad) = (|y: usize, z: usize| (z * ny + y) * half, |y: usize, z: usize| (z + 1) * py + (y + 1) * px + 1);
        let mut wide = [(); 2].map(|_| vec![0.0f32; py * (nz + 2)]);
        let mut gain = [(); 2].map(|_| vec![0.0f32; half * ny * nz]);
        for (z, y) in (0..nz).flat_map(|z| (0..ny).map(move |y| (z, y))) {
            let c = (z * ny + y) * nx;
            let (u, v, w) = (&self.u.v[(z * ny + y) * (nx + 1)..][..nx + 1], &self.v.v[(z * (ny + 1) + y) * nx..][..2 * nx], [&self.w.v[c..][..nx], &self.w.v[c + layer..][..nx]]);
            for x in 0..nx {
                gain[x % 2][row(y, z) + x / 2] = u[x + 1] - u[x] + v[nx + x] - v[x] + w[1][x] - w[0][x];
                wide[x % 2][pad(y, z) + x / 2] = if self.solid[c + x] { 0.0 } else { self.p[c + x] };
            }
        }
        for sweep in 0..SWEEPS * 2 {
            for (z, y) in (0..nz).flat_map(|z| (0..ny).map(move |y| (z, y))) {
                let colour = (y + z + sweep) % 2;
                let n = (nx + 1 - colour) / 2;
                let [even, odd] = &mut wide;
                let (own, other) = if colour == 0 { (even, odd) } else { (odd, even) };
                let at = pad(y, z);
                let (before, rest) = own.split_at_mut(at);
                let (own, after) = rest.split_at_mut(n);
                let side = &other[at + colour - 1..][..n + 1];
                let beside = [&before[at - px..][..n], &after[px - n..][..n], &before[at - py..][..n], &after[py - n..][..n]];
                let (gain, ease) = (&gain[colour][row(y, z)..][..n], &self.walls.ease[colour][row(y, z)..][..n]);
                for i in (0..n).step_by(LANES) {
                    let sum = beside.iter().fold(load(side, i) + load(&side[1..], i), |sum, row| sum + load(row, i));
                    let (ease, p) = (load(ease, i), load(own, i));
                    // A solid or sealed cell is never eased and holds zero.
                    let held = ease.simd_gt(f32x8::ZERO).select(p * (1.0 - RELAX), f32x8::ZERO);
                    store(own, i, held + ease * (sum - load(gain, i)));
                }
            }
        }
        for (z, y) in (0..nz).flat_map(|z| (0..ny).map(move |y| (z, y))) {
            for (x, p) in self.p[(z * ny + y) * nx..][..nx].iter_mut().enumerate() {
                *p = wide[x % 2][pad(y, z) + x / 2];
            }
        }

        // The pressure pushes whatever may move. At a wall nothing does.
        let push = |v: &mut [f32], open: &[f32], here: &[f32], before: &[f32]| {
            for (((v, open), here), before) in v.iter_mut().zip(open).zip(here).zip(before) {
                *v -= (here - before) * open;
            }
        };
        let none = vec![0.0f32; layer];
        let [ou, ov, ow] = &self.walls.open;
        for ((v, open), p) in self.u.v.chunks_exact_mut(nx + 1).zip(ou.chunks_exact(nx + 1)).zip(self.p.chunks_exact(nx)) {
            push(&mut v[..1], open, p, &none);
            push(&mut v[1..nx], &open[1..], &p[1..], p);
            push(&mut v[nx..], &open[nx..], &none, &p[nx - 1..]);
        }
        for ((v, open), p) in self.v.v.chunks_exact_mut(layer + nx).zip(ov.chunks_exact(layer + nx)).zip(self.p.chunks_exact(layer)) {
            push(&mut v[..nx], open, p, &none);
            push(&mut v[nx..layer], &open[nx..], &p[nx..], p);
            push(&mut v[layer..], &open[layer..], &none, &p[layer - nx..]);
        }
        let (inside, top) = (layer * nz, &self.p[layer * (nz - 1)..]);
        push(&mut self.w.v[layer..inside], &ow[layer..], &self.p[layer..], &self.p);
        push(&mut self.w.v[inside..], &ow[inside..], &none, top);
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
        let flow = [&self.u, &self.v, &self.w];
        let trace = |f: &Field| -> Vec<f32> {
            let ([nx, ny, _], shift) = (f.n, f.shift);
            let speeds = flow.map(|from| Onto::new(f, from));
            let ramp: Vec<f32> = (0..nx).map(|x| x as f32 + shift[0]).collect();
            let mut out = vec![0.0; f.v.len()];
            out.par_chunks_mut(nx * ny).enumerate().for_each(|(z, layer)| {
                let speeds = speeds.each_ref().map(|onto| {
                    let mut here = vec![0.0; nx * ny];
                    onto.layer(z, &mut here);
                    here
                });
                // Where whatever arrives in a row has come from, along each axis.
                let (mut lo, mut to) = ([(); 3].map(|_| vec![0; nx]), [(); 3].map(|_| vec![0.0; nx]));
                for (y, row) in layer.chunks_exact_mut(nx).enumerate() {
                    for (axis, speeds) in speeds.iter().enumerate() {
                        let (speeds, still) = (&speeds[y * nx..][..nx], f32x8::splat([0, y, z][axis] as f32 + shift[axis]));
                        let here = |i: usize| if axis == 0 { load(&ramp, i) } else { still };
                        f.below_all(axis, |i| here(i) - load(speeds, i) * k, &mut lo[axis], &mut to[axis]);
                    }
                    for (x, o) in row.iter_mut().enumerate() {
                        *o = f.between([lo[0][x], lo[1][x], lo[2][x]], [to[0][x], to[1][x], to[2][x]]) * DRAG;
                    }
                }
            });
            out
        };
        let (a, b, c) = (trace(&self.u), trace(&self.v), trace(&self.w));
        (self.u.v, self.v.v, self.w.v) = (a, b, c);
    }

    /// Evaporating spray takes heat out of the gas along a line: kJ in all.
    pub fn cool(&mut self, from: Vec3, to: Vec3, kilojoules: f64) {
        let n = ((to - from).length() / self.cell).ceil().max(1.0) as usize;
        let per_cell = (kilojoules / n as f64 / (1.2 * power(self.cell, 3))) as f32;
        for k in 0..n {
            if let Some(i) = self.index(from.lerp(to, (k as f64 + 0.5) / n as f64)) {
                self.heat.v[i] = (self.heat.v[i] - per_cell).max(self.heat.v[i] * 0.4);
            }
        }
    }

    pub fn at(&self, p: Vec3) -> Gas {
        let warm = self.cells(p).map_or(0.0, |c| self.heat.sample(c).max(0.0) as f64);
        Gas { celsius: self.ambient + warm, soot: self.haze(p) }
    }

    /// The soot alone, g/m3: every line of sight asks for it many times.
    fn haze(&self, p: Vec3) -> f64 {
        self.cells(p).map_or(0.0, |c| self.soot.sample(c).max(0.0) as f64)
    }

    /// A position in cells, if it lies inside the box.
    fn cells(&self, p: Vec3) -> Option<[f32; 3]> {
        self.index(p)?;
        let g = (p - self.origin) / self.cell;
        Some([g.x as f32, g.y as f32, g.z as f32])
    }

    /// Share of light that gets from one point to another. Thermal cameras see through far more.
    pub fn clear(&self, a: Vec3, b: Vec3, thermal: bool) -> f64 {
        let d = b - a;
        let len = d.length();
        let n = (len / (self.cell * 0.5)).ceil().clamp(1.0, 400.0) as usize;
        let mass: f64 = (0..n).map(|i| self.haze(a + d * ((i as f64 + 0.5) / n as f64))).sum::<f64>() * len / n as f64;
        (-EXTINCTION * mass * if thermal { 0.12 } else { 1.0 }).exp()
    }

    /// Soot and warmth per cell for the display: extinction per metre x 32, and degrees above ambient / 4.
    pub fn frame(&self) -> Vec<[u8; 2]> {
        self.soot.v.iter().zip(&self.heat.v).map(|(s, t)| [(s * EXTINCTION as f32 * 32.0).min(255.0) as u8, (t / 4.0).min(255.0) as u8]).collect()
    }

    /// The smoke that gets out at the moment: through the ridge, and out of openings beyond the box.
    pub fn vent(&self) -> Vent {
        let [nx, ny, nz] = self.n;
        let mut out = Gathered::of(&self.leaked);
        let mut face = |x: usize, y: usize, z: usize, speed: f32| {
            let i = self.heat.i(x, y, z);
            let flow = speed.max(0.0) as f64 * self.cell * self.cell;
            let soot = self.soot.v[i] as f64 * flow;
            out.add(self.origin + Vec3::new(x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5) * self.cell, soot, self.heat.v[i] as f64 * 1.2 * flow);
        };
        for y in 0..ny {
            for x in 0..nx {
                face(x, y, nz - 1, self.w.v[self.w.i(x, y, nz)]);
            }
        }
        for z in 0..nz {
            for x in 0..nx {
                face(x, 0, z, -self.v.v[self.v.i(x, 0, z)]);
                face(x, ny - 1, z, self.v.v[self.v.i(x, ny, z)]);
            }
            for y in 0..ny {
                face(0, y, z, -self.u.v[self.u.i(0, y, z)]);
                face(nx - 1, y, z, self.u.v[self.u.i(nx, y, z)]);
            }
        }
        out.vent()
    }

    /// How much of the light of the sky reaches every cell, 0 to 255: all of it outside, and less the farther one has to go
    /// in from an opening.
    pub fn daylight(&self) -> Vec<u8> {
        /// Distance from an opening at which half of it is left, cells.
        const HALF: f32 = 3.0;
        let [nx, ny, nz] = self.n;
        let layer = nx * ny;
        let mut way = vec![f32::INFINITY; self.solid.len()];
        let mut open = std::collections::VecDeque::new();
        for i in 0..layer {
            for z in (0..nz).rev() {
                let c = z * layer + i;
                if self.solid[c] {
                    break;
                }
                way[c] = 0.0;
                open.push_back(c);
            }
        }
        while let Some(c) = open.pop_front() {
            let (x, y, z) = (c % nx, c / nx % ny, c / layer);
            let beside =
                [(x > 0, c.wrapping_sub(1)), (x + 1 < nx, c + 1), (y > 0, c.wrapping_sub(nx)), (y + 1 < ny, c + nx), (z > 0, c.wrapping_sub(layer)), (z + 1 < nz, c + layer)];
            for j in beside.into_iter().filter(|b| b.0).map(|b| b.1) {
                if (!self.solid[j] || self.glass[j]) && way[c] + 1.0 < way[j] {
                    way[j] = way[c] + 1.0;
                    open.push_back(j);
                }
            }
        }
        way.iter().map(|d| (255.0 / (1.0 + (d / HALF) * (d / HALF))) as u8).collect()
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
        self.soot.v.iter().map(|s| *s as f64).sum::<f64>() * power(self.cell, 3)
    }
}
