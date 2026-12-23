//! One explicit step of the shallow-water equations over runs of cells, eight cells at a time.
//!
//! HLL fluxes with hydrostatic reconstruction (Audusse et al. 2004) and Manning friction, in `f32`.
//! Rows and columns share the same flux routine; only what counts as "across" the face differs.

use rayon::prelude::*;
use std::ops::Range;
use wide::{f32x8, i32x8};

const G: f32 = 9.80665;
/// Thinner films count as dry ground, m.
pub const DRY: f32 = 1e-3;
const FASTEST: f32 = 9.0;
/// Cells worked on together.
pub const LANES: usize = 8;

/// Depth and momentum of every cell, each in its own array.
#[derive(Clone, Default)]
pub struct State {
    pub h: Vec<f32>,
    pub hu: Vec<f32>,
    pub hv: Vec<f32>,
}

impl State {
    pub fn dry(n: usize) -> Self {
        Self { h: vec![0.0; n], hu: vec![0.0; n], hv: vec![0.0; n] }
    }

    /// Leaves a share of the water. What goes takes its momentum along, or it would pull at what follows.
    pub fn keep(&mut self, i: usize, share: f32) {
        self.h[i] *= share;
        self.hu[i] *= share;
        self.hv[i] *= share;
    }

    pub fn velocity(&self, i: usize) -> (f32, f32) {
        let one = |v: &[f32]| f32x8::splat(v[i]);
        let (u, v) = velocity(one(&self.h), one(&self.hu), one(&self.hv));
        (u.to_array()[0], v.to_array()[0])
    }
}

/// What crosses the faces between cells.
#[derive(Clone, Default)]
pub struct Flux {
    pub mass: Vec<f32>,
    /// Normal momentum, already corrected for the bed step, as felt by the lower and the upper cell.
    pub low: Vec<f32>,
    pub high: Vec<f32>,
    /// Momentum along the face, carried by the mass.
    pub side: Vec<f32>,
}

impl Flux {
    pub fn still(n: usize) -> Self {
        Self { mass: vec![0.0; n], low: vec![0.0; n], high: vec![0.0; n], side: vec![0.0; n] }
    }

    pub fn stop(&mut self, faces: Range<usize>) {
        for part in [&mut self.mass, &mut self.low, &mut self.high, &mut self.side] {
            part[faces.clone()].fill(0.0);
        }
    }

    /// Rows of the four arrays together.
    pub fn rows(&mut self, width: usize) -> impl IndexedParallelIterator<Item = [&mut [f32]; 4]> {
        let pair = self.mass.par_chunks_mut(width).zip(self.low.par_chunks_mut(width));
        pair.zip(self.high.par_chunks_mut(width).zip(self.side.par_chunks_mut(width))).map(|((m, l), (h, s))| [m, l, h, s])
    }
}

/// Cells on one side of a run of faces: depth, velocity across and along the face, bed.
#[derive(Clone, Copy)]
pub struct Bank<'a> {
    pub h: &'a [f32],
    pub u: &'a [f32],
    pub v: &'a [f32],
    pub z: &'a [f32],
}

/// Mass, push and side momentum through the four faces of a run of cells.
pub struct Gain<'a> {
    pub west: [&'a [f32]; 3],
    pub east: [&'a [f32]; 3],
    pub south: [&'a [f32]; 3],
    pub north: [&'a [f32]; 3],
}

#[inline(always)]
fn load(s: &[f32], i: usize) -> f32x8 {
    if let Some(run) = s.get(i..i + LANES) {
        return f32x8::from_array(run.try_into().expect("eight lanes"));
    }
    let mut run = [0.0; LANES];
    run[..s.len() - i].copy_from_slice(&s[i..]);
    f32x8::from_array(run)
}

#[inline(always)]
fn store(s: &mut [f32], i: usize, w: f32x8) {
    if let Some(run) = s.get_mut(i..i + LANES) {
        run.copy_from_slice(w.as_array());
    } else {
        let rest = s.len() - i;
        s[i..].copy_from_slice(&w.as_array()[..rest]);
    }
}

#[inline(always)]
fn velocity(h: f32x8, hu: f32x8, hv: f32x8) -> (f32x8, f32x8) {
    // Keeps thin films from racing (Kurganov & Petrova 2007).
    let h2 = h * h;
    let h4 = h2 * h2;
    let k = h * std::f32::consts::SQRT_2 / (h4 + h4.fast_max(f32x8::splat(1e-6))).sqrt();
    let k = h.simd_ge(f32x8::splat(DRY)) & k;
    let most = f32x8::splat(FASTEST);
    ((k * hu).fast_max(-most).fast_min(most), (k * hv).fast_max(-most).fast_min(most))
}

/// Cube root to about one part in ten thousand.
#[inline(always)]
fn cbrt(x: f32x8) -> f32x8 {
    let third = f32x8::splat(1.0 / 3.0);
    let bits: i32x8 = wide::bytemuck::cast(x);
    let y: f32x8 = wide::bytemuck::cast((f32x8::from_i32x8(bits) * third).fast_trunc_int() + i32x8::splat(709_921_077));
    let y = (y + y + x / (y * y)) * third;
    (y + y + x / (y * y)) * third
}

/// Velocities of a run of cells. Returns the speed of the fastest wave.
pub fn quicken(h: &[f32], hu: &[f32], hv: &[f32], u: &mut [f32], v: &mut [f32]) -> f32 {
    let mut most = f32x8::ZERO;
    for i in (0..h.len()).step_by(LANES) {
        let h = load(h, i);
        let (a, b) = velocity(h, load(hu, i), load(hv, i));
        store(u, i, a);
        store(v, i, b);
        most = most.fast_max(a.abs().fast_max(b.abs()) + (h * G).sqrt());
    }
    most.reduce_max()
}

/// Fluxes over a run of faces between the cells `a` below and `b` above.
pub fn cross(a: Bank, b: Bank, out: [&mut [f32]; 4]) {
    let [mass, low, high, side] = out;
    let none = f32x8::ZERO;
    for i in (0..mass.len()).step_by(LANES) {
        let (za, zb, ua, ub) = (load(a.z, i), load(b.z, i), load(a.u, i), load(b.u, i));
        let z = za.fast_max(zb);
        let (ha, hb) = ((load(a.h, i) + za - z).fast_max(none), (load(b.h, i) + zb - z).fast_max(none));
        let (pa, pb) = (ha * ha * (0.5 * G), hb * hb * (0.5 * G));
        let (ca, cb) = ((ha * G).sqrt(), (hb * G).sqrt());
        let slow = ha.simd_le(none).select(ub - cb - cb, (ua - ca).fast_min(ub - cb));
        let fast = hb.simd_le(none).select(ua + ca + ca, (ua + ca).fast_max(ub + cb));
        // With the slower wave held at or below zero and the faster at or above, one formula serves every case.
        let (slow, fast) = (slow.fast_min(none), fast.fast_max(none));
        let w = f32x8::ONE / (fast - slow).fast_max(f32x8::splat(1e-6));
        let (ma, mb, both) = (ha * ua, hb * ub, slow * fast);
        let m = (fast * ma - slow * mb + both * (hb - ha)) * w;
        let push = (fast * (ma * ua + pa) - slow * (mb * ub + pb) + both * (mb - ma)) * w;
        store(mass, i, m);
        store(low, i, push - pa);
        store(high, i, push - pb);
        store(side, i, m * m.simd_gt(none).select(load(a.v, i), load(b.v, i)));
    }
}

/// Adds up what crossed the faces, then rain and bed friction. `k` is the time step over the cell size.
pub fn settle(cells: [&mut [f32]; 3], gain: &Gain, rough: &[f32], k: f32, rain: f32, dt: f32) {
    let [h, hu, hv] = cells;
    let (dry, k) = (f32x8::splat(DRY), f32x8::splat(k));
    for i in (0..h.len()).step_by(LANES) {
        let [w, e, s, n] = [&gain.west, &gain.east, &gain.south, &gain.north].map(|face| face.map(|part| load(part, i)));
        let depth = (load(h, i) - k * (e[0] - w[0] + n[0] - s[0])).fast_max(f32x8::ZERO);
        let mu = load(hu, i) - k * (e[1] - w[1] + n[2] - s[2]);
        let mv = load(hv, i) - k * (n[1] - s[1] + e[2] - w[2]);
        let wet = depth.simd_ge(dry);
        // Rain on open ground drains away; only standing water collects it.
        let d = depth + (wet & f32x8::splat(rain));
        let (u, v) = velocity(d, mu, mv);
        let (deep, m) = (d.fast_max(dry), load(rough, i));
        let drag = m * m * G * (u * u + v * v).sqrt() / (deep * cbrt(deep));
        let q = wet & (d / (f32x8::ONE + drag * dt));
        store(h, i, d);
        store(hu, i, q * u);
        store(hv, i, q * v);
    }
}
