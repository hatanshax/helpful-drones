//! Moving air: a boundary-layer wind, gusts that travel with it, and hot plumes above fires.

use crate::rng::Rng;
use hd_physics::{Vec2, Vec3, power};
use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Weather {
    /// Ten-minute mean at 10 m height, m/s.
    pub wind: f64,
    /// Highest three-second gust, m/s.
    pub gust: f64,
    /// Compass bearing the wind blows from, degrees.
    pub from: f64,
    /// mm/h.
    pub rain: f64,
    pub celsius: f64,
    /// Meteorological visibility, m.
    pub visibility: f64,
    /// Local time of day, h.
    pub hour: f64,
    /// What the display shows above: `fair`, `morning`, `overcast`, `misty` or `dusk`.
    pub sky: String,
}

impl Default for Weather {
    fn default() -> Self {
        Self { wind: 3.0, gust: 5.0, from: 270.0, rain: 0.0, celsius: 15.0, visibility: 10_000.0, hour: 10.0, sky: "fair".into() }
    }
}

#[derive(Clone, Debug)]
pub struct Plume {
    pub at: Vec3,
    /// Convective heat release, kW.
    pub power: f64,
}

#[derive(Clone, Debug)]
struct Mode {
    k: Vec3,
    push: Vec3,
    phase: f64,
    churn: f64,
}

/// A frozen field of eddies carried by the mean wind, so nearby aircraft feel the same gust.
#[derive(Clone, Debug)]
pub struct Air {
    pub weather: Weather,
    /// kg/m3.
    pub density: f64,
    pub plumes: Vec<Plume>,
    way: Vec2,
    sigma: f64,
    modes: Vec<Mode>,
    clock: f64,
}

/// Aerodynamic roughness of suburban terrain, m.
const ROUGH: f64 = 0.25;
const EDDY: f64 = 60.0;

impl Air {
    pub fn new(weather: Weather, seed: u64) -> Self {
        let mut rng = Rng::fork(seed, "gusts");
        let from = weather.from.to_radians();
        let n = 48;
        let (low, high) = (TAU / 600.0, TAU / 3.0_f64);
        let ratio = (high / low).powf(1.0 / n as f64);
        let mut modes: Vec<Mode> = (0..n)
            .map(|i| {
                let k = low * ratio.powf(i as f64 + 0.5);
                let width = k * (ratio - 1.0) / ratio.sqrt();
                // Dryden longitudinal spectrum.
                let power = EDDY / (1.0 + power(EDDY * k, 2)) * width;
                let (z, a) = (rng.range(-1.0, 1.0), rng.range(0.0, TAU));
                let r = (1.0 - z * z).sqrt();
                let dir = Vec3::new(r * a.cos(), r * a.sin(), z);
                // Transverse to k, hence divergence-free.
                let (u, v) = hd_physics::tangents(dir);
                let b = rng.range(0.0, TAU);
                Mode { k: dir * k, push: (u * b.cos() + v * b.sin()) * power.sqrt(), phase: rng.range(0.0, TAU), churn: 0.4 * k }
            })
            .collect();
        // Scale to unit variance per axis; a cosine has mean square one half.
        let total: f64 = modes.iter().map(|m| m.push.length_squared() * 0.5).sum();
        for m in &mut modes {
            m.push *= (3.0 / total).sqrt();
        }
        let kelvin = weather.celsius + 273.15;
        Self {
            density: 101_325.0 / (287.05 * kelvin),
            plumes: Vec::new(),
            way: Vec2::new(-from.sin(), -from.cos()),
            sigma: (weather.gust - weather.wind).max(0.0) / 2.6,
            modes,
            clock: 0.0,
            weather,
        }
    }

    pub fn advance(&mut self, dt: f64) {
        self.clock += dt;
    }

    /// Unit vector the wind blows towards.
    pub fn way(&self) -> Vec2 {
        self.way
    }

    /// Mean speed at a height above ground.
    pub fn mean(&self, height: f64) -> f64 {
        self.weather.wind * ((height.max(0.3) + ROUGH) / ROUGH).ln() / ((10.0 + ROUGH) / ROUGH).ln()
    }

    /// Wind at a point. `shelter` runs from 0 in the open to 1 right behind a building.
    pub fn at(&self, p: Vec3, height: f64, shelter: f64) -> Vec3 {
        let mean = self.mean(height) * (1.0 - 0.85 * shelter);
        let carried = p - (self.way * self.weather.wind * self.clock).extend(0.0);
        let mut eddy = Vec3::ZERO;
        if self.sigma > 0.0 {
            for m in &self.modes {
                eddy += m.push * (m.k.dot(carried) + m.churn * self.sigma * self.clock + m.phase).cos();
            }
            // The ground blocks vertical motion; wakes add their own turbulence.
            eddy.z *= (0.2 + height / 25.0).min(0.8);
            eddy *= self.sigma * (1.0 + 0.5 * shelter) * (0.35 + height / 8.0).min(1.0);
        }
        (self.way * mean).extend(0.0) + eddy + self.updraft(p)
    }

    /// Buoyant plume above each fire (McCaffrey's correlation).
    fn updraft(&self, p: Vec3) -> Vec3 {
        let mut up = 0.0;
        for f in &self.plumes {
            let z = p.z - f.at.z;
            if z < 0.0 || f.power < 1.0 {
                continue;
            }
            let lean = self.way * self.mean(z * 0.5) * z / (1.1 * f.power.cbrt() / z.max(1.0).cbrt());
            let r2 = (p.truncate() - f.at.truncate() - lean).length_squared();
            let flame = 0.2 * f.power.powf(0.4);
            let core = if z < flame { 1.9 * f.power.powf(0.2) } else { 1.1 * (f.power / z).cbrt() };
            let b = 0.6 + 0.13 * z;
            up += core * (-r2 / (b * b)).exp();
        }
        Vec3::Z * up.min(14.0)
    }
}
