//! Lithium packs: voltage falls with charge and sags under load.

use serde::{Deserialize, Serialize};

/// Rest voltage of a lithium-polymer cell every tenth of its charge, relative to nominal.
const SHAPE: [f64; 11] = [0.860, 0.952, 0.971, 0.981, 0.990, 1.000, 1.016, 1.034, 1.055, 1.076, 1.095];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Rating {
    pub volts: f64,
    pub amp_hours: f64,
    pub milliohms: f64,
}

#[derive(Clone, Debug)]
pub struct Battery {
    rating: Rating,
    /// 0 to 1.
    pub charge: f64,
    pub volts: f64,
    pub amps: f64,
}

impl Battery {
    pub fn new(rating: Rating) -> Self {
        let volts = rating.volts * SHAPE[10] / Self::mean();
        Self { rating, charge: 1.0, volts, amps: 0.0 }
    }

    // Normalises the curve so that a full discharge yields the rated energy.
    fn mean() -> f64 {
        (SHAPE.iter().sum::<f64>() - 0.5 * (SHAPE[0] + SHAPE[10])) / 10.0
    }

    fn rest_volts(&self) -> f64 {
        let x = self.charge.clamp(0.0, 1.0) * 10.0;
        let i = (x as usize).min(9);
        self.rating.volts * (SHAPE[i] + (SHAPE[i + 1] - SHAPE[i]) * (x - i as f64)) / Self::mean()
    }

    /// Rated energy, Wh.
    pub fn energy(&self) -> f64 {
        self.rating.volts * self.rating.amp_hours
    }

    pub fn full_volts(&self) -> f64 {
        self.rating.volts * SHAPE[10] / Self::mean()
    }

    pub fn empty(&self) -> bool {
        self.charge <= 0.0
    }

    /// Takes a power for `h` seconds.
    pub fn draw(&mut self, watts: f64, h: f64) {
        if self.empty() {
            (self.volts, self.amps) = (0.0, 0.0);
            return;
        }
        let (e, r) = (self.rest_volts(), self.rating.milliohms * 1e-3);
        // V I = P with V = E - I R.
        self.amps = (e - (e * e - 4.0 * r * watts).max(0.0).sqrt()) / (2.0 * r);
        self.volts = e - self.amps * r;
        self.charge = (self.charge - self.amps * h / (self.rating.amp_hours * 3600.0)).max(0.0);
    }
}
