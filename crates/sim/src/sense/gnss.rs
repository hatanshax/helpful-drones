//! Satellite positioning: an error that wanders, and a sky that buildings and rubble cover.

use crate::rng::{Rng, Wander};
use crate::vehicle::Fix;
use hd_physics::{BodyId, Vec3, World};
use std::f64::consts::TAU;

#[derive(Clone, Debug)]
pub struct Gnss {
    /// Corrections from a reference station are reaching the vehicle.
    pub corrected: bool,
    pub fix: Fix,
    pub error: Vec3,
    /// Share of the sky in view.
    pub sky: f64,
    drift: [Wander; 3],
    rng: Rng,
    due: f64,
}

impl Gnss {
    pub fn new(corrected: bool, seed: u64, who: &str) -> Self {
        let mut rng = Rng::fork(seed, who);
        // Typical single-frequency code positioning: about a metre across, twice that in height.
        let drift = [Wander::new(0.8, 90.0, &mut rng), Wander::new(0.8, 90.0, &mut rng), Wander::new(1.4, 120.0, &mut rng)];
        Self { corrected, fix: Fix::Single, error: Vec3::ZERO, sky: 1.0, drift, rng, due: 0.0 }
    }

    pub fn step(&mut self, world: &World, at: Vec3, me: BodyId, dt: f64) {
        self.due -= dt;
        if self.due <= 0.0 {
            self.due = 0.5;
            let mut open = 0;
            for i in 0..12 {
                let a = TAU * i as f64 / 12.0;
                let rise: f64 = if i % 3 == 0 { 1.2 } else { 0.6 };
                let way = Vec3::new(a.cos() * rise.cos(), a.sin() * rise.cos(), rise.sin());
                open += world.ray(at + way * 0.3, way, 80.0, crate::layer::SOLID, Some(me)).is_none() as u32;
            }
            self.sky += (open as f64 / 12.0 - self.sky) * 0.5;
            self.fix = if self.sky < 0.3 {
                Fix::None
            } else if self.corrected && self.sky > 0.7 {
                Fix::Rtk
            } else {
                Fix::Single
            };
        }
        let wander = Vec3::new(self.drift[0].step(dt, &mut self.rng), self.drift[1].step(dt, &mut self.rng), self.drift[2].step(dt, &mut self.rng));
        let goal = match self.fix {
            Fix::Rtk => wander * 0.015,
            // Reflections off walls add to the error where half the sky is hidden.
            _ => wander * (1.0 + 2.5 * (1.0 - self.sky)),
        };
        // Filters smooth the jump when corrections come and go.
        self.error += (goal - self.error) * (dt / 2.0).min(1.0);
    }
}
