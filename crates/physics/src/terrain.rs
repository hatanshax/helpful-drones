//! Height-field ground on a regular grid.

use crate::math::*;

#[derive(Clone, Debug)]
pub struct Terrain {
    /// World position of sample (0, 0).
    pub origin: Vec2,
    pub cell: f64,
    pub nx: usize,
    pub ny: usize,
    /// Row-major, `y * nx + x`.
    pub heights: Vec<f32>,
    /// Material index per sample.
    pub surface: Vec<u8>,
    peak: f64,
}

/// How closely a ray meets the ground, m.
const NEAR: f64 = 1e-6;

impl Terrain {
    pub fn new(origin: Vec2, cell: f64, nx: usize, ny: usize, heights: Vec<f32>, surface: Vec<u8>) -> Self {
        assert_eq!(heights.len(), nx * ny);
        assert_eq!(surface.len(), nx * ny);
        let peak = heights.iter().copied().fold(f32::NEG_INFINITY, f32::max) as f64;
        Self { origin, cell, nx, ny, heights, surface, peak }
    }

    pub fn flat(half: f64, height: f64) -> Self {
        let n = 3;
        Self::new(Vec2::splat(-half), half, n, n, vec![height as f32; n * n], vec![0; n * n])
    }

    fn at(&self, x: usize, y: usize) -> f64 {
        self.heights[y * self.nx + x] as f64
    }

    fn locate(&self, x: f64, y: f64) -> (usize, usize, f64, f64) {
        let gx = ((x - self.origin.x) / self.cell).clamp(0.0, (self.nx - 1) as f64);
        let gy = ((y - self.origin.y) / self.cell).clamp(0.0, (self.ny - 1) as f64);
        let (ix, iy) = ((gx as usize).min(self.nx - 2), (gy as usize).min(self.ny - 2));
        (ix, iy, gx - ix as f64, gy - iy as f64)
    }

    /// Height of the triangle under a point, and how much it rises over a cell in x and in y. Beyond the edge the border extends.
    #[inline]
    fn facet(&self, x: f64, y: f64) -> (f64, f64, f64) {
        let (ix, iy, fx, fy) = self.locate(x, y);
        let (a, b, c, d) = (self.at(ix, iy), self.at(ix + 1, iy), self.at(ix, iy + 1), self.at(ix + 1, iy + 1));
        // The diagonal runs from (0,0) to (1,1).
        if fx >= fy { (a + (b - a) * fx + (d - b) * fy, b - a, d - b) } else { (a + (d - c) * fx + (c - a) * fy, d - c, c - a) }
    }

    /// Height of the ground at a point, and which way it faces.
    pub fn sample(&self, x: f64, y: f64) -> (f64, Vec3) {
        let (h, dx, dy) = self.facet(x, y);
        (h, Vec3::new(-dx / self.cell, -dy / self.cell, 1.0).normalize())
    }

    pub fn height(&self, x: f64, y: f64) -> f64 {
        self.facet(x, y).0
    }

    pub fn surface_at(&self, x: f64, y: f64) -> u8 {
        let (ix, iy, fx, fy) = self.locate(x, y);
        self.surface[(iy + (fy > 0.5) as usize) * self.nx + ix + (fx > 0.5) as usize]
    }

    /// First crossing of a ray with the surface, marching cell by cell. Several times as far as the ground is wide, there is
    /// nothing left to hit.
    pub fn ray(&self, from: Vec3, dir: Vec3, max: f64) -> Option<(f64, Vec3)> {
        let flat = dir.truncate().length();
        if flat < 1e-9 {
            let (h, normal) = self.sample(from.x, from.y);
            let d = (h - from.z) / dir.z;
            return (from.z >= h && dir.z < 0.0 && d <= max).then_some((d, normal));
        }
        let max = max.min(4.0 * self.cell * (self.nx + self.ny) as f64);
        let mut t0 = 0.0;
        if from.z > self.peak {
            if dir.z >= -1e-9 {
                return None;
            }
            t0 = (self.peak - from.z) / dir.z;
        }
        let gap = |t: f64| {
            let p = from + dir * t;
            p.z - self.height(p.x, p.y)
        };
        let step = self.cell * 0.5 / flat;
        let mut before = gap(t0);
        if before < 0.0 {
            return None;
        }
        while t0 < max {
            // Height above ground bounds how far a shallow ray can safely jump.
            let reach = (before / (dir.z.abs() + 1.5 * flat)).max(step);
            let t1 = (t0 + reach).min(max);
            let after = gap(t1);
            if after <= 0.0 {
                // The ground is made of flat pieces: with both ends over the same one, a straight line between them meets it exactly.
                // An end that stays where it is counts for less every time (the Illinois method).
                let ((mut lo, mut above), (mut hi, mut below)) = ((t0, before), (t1, after));
                for _ in 0..24 {
                    let t = lo + (hi - lo) * above / (above - below);
                    match gap(t) {
                        g if g.abs() < NEAR => {
                            hi = t;
                            break;
                        }
                        g if g > 0.0 => (lo, above, below) = (t, g, 0.5 * below),
                        g => (hi, below, above) = (t, g, 0.5 * above),
                    }
                }
                let p = from + dir * hi;
                return Some((hi, self.sample(p.x, p.y).1));
            }
            if t1 >= max {
                return None;
            }
            (t0, before) = (t1, after);
        }
        None
    }
}
