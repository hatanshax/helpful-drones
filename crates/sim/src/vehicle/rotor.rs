//! One propeller: blade-element thrust closed with momentum-theory inflow.
//!
//! Includes what matters to a pilot: less induced power in forward flight, ground effect, and the vortex
//! ring state when descending into one's own wake. Descent polynomial: Leishman, *Principles of
//! Helicopter Aerodynamics*, section 2.13.

use hd_physics::{Vec2, power};
use std::f64::consts::PI;

const LIFT_SLOPE: f64 = 5.7;

#[derive(Clone, Debug)]
pub struct Blade {
    pub radius: f64,
    /// Blade area over disc area.
    pub solidity: f64,
    /// Pitch at three quarters radius from the zero-lift line, rad.
    pub pitch: f64,
    pub drag: f64,
    /// Induced power over the ideal minimum.
    pub kappa: f64,
}

impl Blade {
    /// The 21 x 7 inch folding propeller of heavy-lift multirotors.
    pub const FOLDING_21: Self = Self { radius: 0.2667, solidity: 0.107, pitch: 0.193, drag: 0.020, kappa: 1.2 };

    pub fn area(&self) -> f64 {
        PI * self.radius * self.radius
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Spin {
    /// rad/s.
    pub speed: f64,
    /// Induced velocity through the disc, m/s.
    pub inflow: f64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Load {
    pub thrust: f64,
    /// Resisting torque on the shaft, N m.
    pub torque: f64,
    /// Force opposing in-plane motion, N.
    pub side: Vec2,
    /// 0 in clean air, 1 deep in the vortex ring state.
    pub ring: f64,
}

/// Air relative to the hub: `climb` along the thrust axis, `slide` across the disc.
#[derive(Clone, Copy, Debug)]
pub struct Stream {
    pub climb: f64,
    pub slide: Vec2,
    pub density: f64,
    /// Hub height above ground, m.
    pub height: f64,
}

impl Spin {
    pub fn step(&mut self, blade: &Blade, air: &Stream, h: f64) -> Load {
        let tip = self.speed * blade.radius;
        if tip < 1.0 {
            self.inflow *= 0.9;
            return Load::default();
        }
        let (rho, area) = (air.density, blade.area());
        let slide = air.slide.length();
        let mu = slide / tip;
        let lambda = (air.climb + self.inflow) / tip;
        let ct = 0.5 * blade.solidity * LIFT_SLOPE * (blade.pitch / 3.0 * (1.0 + 1.5 * mu * mu) - 0.5 * lambda);
        let pressure = rho * area * tip * tip;
        let thrust = ct * pressure;

        let hover = (thrust.abs() / (2.0 * rho * area)).sqrt().max(0.05);
        let (wanted, ring) = inflow(air.climb / hover, slide / hover);
        let ground = 1.0 - power(blade.radius / (4.0 * air.height.max(0.5 * blade.radius)), 2) / (1.0 + power(slide / hover, 2));
        let wanted = wanted * hover * ground * thrust.signum();
        // The wake needs a few rotor radii of travel to rebuild.
        let lag = 0.21 * blade.radius / hover.max(1.0) + 0.02;
        self.inflow += (wanted - self.inflow) * (h / lag).min(1.0);

        let profile = blade.solidity * blade.drag / 8.0 * (1.0 + 4.65 * mu * mu) * pressure * tip;
        let power = thrust * (air.climb + blade.kappa * self.inflow) + profile;
        let side = if slide > 1e-6 { -air.slide / slide * (0.5 * mu * thrust.abs() + blade.solidity * blade.drag / 4.0 * mu * pressure) } else { Vec2::ZERO };
        Load { thrust, torque: (power / self.speed).max(0.0), side, ring }
    }
}

/// Induced velocity and vortex-ring intensity, both relative to hover, from climb and slide in the same unit.
pub fn inflow(climb: f64, slide: f64) -> (f64, f64) {
    let momentum = {
        // v sqrt(slide^2 + (climb + v)^2) = 1, on the branch that contains hover.
        let mut v: f64 = 1.0;
        for _ in 0..12 {
            let through = climb.max(0.0) + v;
            let f = v * (slide * slide + through * through).sqrt() - 1.0;
            let d = (slide * slide + through * through).sqrt() + v * through / (slide * slide + through * through).sqrt();
            v = (v - f / d).max(1e-3);
        }
        v
    };
    if climb >= 0.0 {
        return (momentum, 0.0);
    }
    let x = climb;
    let steep = if x < -2.0 { -0.5 * x - (0.25 * x * x - 1.0).sqrt() } else { 1.0 + x * (-1.125 + x * (-1.372 + x * (-1.718 - 0.655 * x))) };
    // Moving sideways blows the ring away.
    let trapped = (-power(slide / 0.7, 2)).exp();
    let ring = trapped * (((-x - 0.4) / 0.3).clamp(0.0, 1.0) * ((1.9 + x) / 0.4).clamp(0.0, 1.0));
    let skewed = momentum.min(1.0 / slide.max(0.5));
    (steep * trapped + skewed * (1.0 - trapped), ring)
}
