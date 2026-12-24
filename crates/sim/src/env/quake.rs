//! Ground motion of an earthquake, synthesised in the band that brings timber houses down.

use crate::rng::Rng;
use hd_physics::{Vec3, power};
use std::f64::consts::TAU;

#[derive(Clone, Debug)]
pub struct Quake {
    /// m/s2.
    pub peak: f64,
    pub seconds: f64,
    waves: Vec<(Vec3, f64, f64)>,
}

impl Quake {
    pub fn new(peak: f64, seconds: f64, seed: u64) -> Self {
        let mut rng = Rng::fork(seed, "quake");
        let waves: Vec<(Vec3, f64, f64)> = (0..14)
            .map(|i| {
                let hz = 0.5 * power(1.22, i);
                // Energy centred on periods of one to two seconds, the "killer pulse".
                let weight = (-power((hz / 0.8).ln() / 0.75, 2)).exp() + 0.12;
                (Vec3::new(rng.normal(), rng.normal() * 0.7, rng.normal() * 0.3) * weight, TAU * hz, rng.range(0.0, TAU))
            })
            .collect();
        let mut q = Self { peak, seconds, waves };
        let highest = (0..2000).map(|i| q.raw(i as f64 * 0.01).length()).fold(1e-6, f64::max);
        for w in &mut q.waves {
            w.0 *= peak / highest;
        }
        q
    }

    fn raw(&self, t: f64) -> Vec3 {
        self.waves.iter().map(|(a, w, p)| *a * (w * t + p).sin()).sum()
    }

    /// Ground acceleration, fading in quickly and out slowly.
    pub fn at(&self, t: f64) -> Vec3 {
        if t < 0.0 || t > self.seconds {
            return Vec3::ZERO;
        }
        let x = t / self.seconds;
        self.raw(t) * (x / 0.12).min(1.0) * ((1.0 - x) / 0.45).min(1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peaks_as_asked_and_ends() {
        let q = Quake::new(8.0, 12.0, 3);
        let peak = (0..1200).map(|i| q.at(i as f64 * 0.01).length()).fold(0.0, f64::max);
        assert!(peak > 5.0 && peak <= 8.01, "{peak}");
        assert_eq!(q.at(12.5), Vec3::ZERO);
    }
}
