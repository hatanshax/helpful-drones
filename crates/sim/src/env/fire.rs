//! Burning goods: growth, spread by radiation, and what water does about it.

use super::smoke::Source;
use hd_physics::Vec3;

/// Heat of combustion of mixed stored goods, kJ/g.
const CALORIFIC: f64 = 20.0;
const SOOT_YIELD: f64 = 0.055;
/// Share of the heat that leaves as radiation.
const RADIANT: f64 = 0.33;
/// Flux at which wrapped goods catch fire after a while, kW/m2.
const PILOT: f64 = 11.0;
/// Heat one kilogram of water takes away when it evaporates, kJ.
const LATENT: f64 = 2590.0;
/// Share of a hose stream that lands where it does any good.
const HIT: f64 = 0.45;

#[derive(Clone, Debug)]
pub struct Fuel {
    pub at: Vec3,
    pub radius: f64,
    /// Remaining energy and what there was, MJ.
    pub energy: f64,
    full: f64,
    /// Peak heat release, kW.
    pub peak: f64,
    /// Growth coefficient of a t-squared fire, kW/s2.
    pub growth: f64,
    /// Present heat release, kW.
    pub power: f64,
    /// Seconds for which it has been growing, up to its peak, or `None` while it does not burn.
    pub burning: Option<f64>,
    dose: f64,
    /// Water clinging to the surface, kg.
    pub wet: f64,
}

/// Energy set free by the time most of the surface is black, MJ.
const CHAR: f64 = 12.0;

/// Growth of the fire in one stack of goods, kW/s2: a little faster than what fire engineers call medium.
const GROWTH: f64 = 0.015;

impl Fuel {
    pub fn new(at: Vec3, volume: f64) -> Self {
        Self {
            at,
            radius: volume.cbrt() * 0.6,
            energy: volume * 900.0,
            full: volume * 900.0,
            peak: 900.0 * volume.powf(0.7),
            growth: GROWTH,
            power: 0.0,
            burning: None,
            dose: 0.0,
            wet: 0.0,
        }
    }
}

impl Fuel {
    /// How far its surface has turned to char, 0 to 1.
    pub fn charred(&self) -> f64 {
        1.0 - ((self.energy - self.full) / CHAR).exp()
    }
}

/// Height of the flames over burning goods, m (Heskestad, for a fire about a metre wide).
pub fn flame(power: f64) -> f64 {
    (0.235 * power.max(0.0).powf(0.4) - 1.02).max(0.0)
}

#[derive(Clone, Debug, Default)]
pub struct Fires {
    pub fuels: Vec<Fuel>,
}

impl Fires {
    pub fn ignite(&mut self, near: Vec3, power: f64) {
        if let Some(f) = self.fuels.iter_mut().min_by(|a, b| (a.at - near).length_squared().total_cmp(&(b.at - near).length_squared())) {
            f.power = power.min(f.peak);
            f.burning = Some((f.power / f.growth).sqrt());
        }
    }

    /// kW.
    pub fn power(&self) -> f64 {
        self.fuels.iter().map(|f| f.power).sum()
    }

    /// Heat that flames bring to goods above them, on the next shelf: far more than those beside them get, kW/m2.
    fn lick(&self, at: Vec3) -> f64 {
        let over = |f: &&Fuel| f.power > 0.0 && at.z > f.at.z + 0.3 && at.z < f.at.z + 0.6 + flame(f.power) && (at - f.at).truncate().length() < f.radius + 0.4;
        self.fuels.iter().filter(over).map(|f| 35.0 * (f.power / 300.0).min(1.0)).sum()
    }

    /// Radiant heat arriving at a point, kW/m2.
    pub fn flux(&self, at: Vec3) -> f64 {
        self.fuels.iter().filter(|f| f.power > 0.0).map(|f| RADIANT * f.power / (12.57 * (f.at - at).length_squared().max(f.radius * f.radius))).sum()
    }

    /// Water from a nozzle landing at a point, kg. Returns the heat it carried off, kJ.
    pub fn douse(&mut self, at: Vec3, water: f64) -> f64 {
        let mut near: Vec<(usize, f64)> = self.fuels.iter().enumerate().filter_map(|(i, f)| ((f.at - at).length() < f.radius + 0.9).then_some((i, (f.at - at).length()))).collect();
        near.sort_by(|a, b| a.1.total_cmp(&b.1));
        near.truncate(3);
        for (i, _) in &near {
            self.fuels[*i].wet = (self.fuels[*i].wet + water * HIT / near.len() as f64).min(25.0);
        }
        if near.is_empty() { 0.0 } else { water * HIT * LATENT }
    }

    pub fn step(&mut self, dt: f64) {
        let flux: Vec<f64> = self.fuels.iter().map(|f| if f.burning.is_some() { 0.0 } else { self.flux(f.at) + self.lick(f.at) }).collect();
        for (f, q) in self.fuels.iter_mut().zip(flux) {
            // Whatever water is there boils off first.
            let boil = |heat: f64, wet: &mut f64| {
                let used = (heat / LATENT).min(*wet);
                *wet -= used;
                heat - used * LATENT
            };
            match &mut f.burning {
                None => {
                    let heat = boil(q * dt, &mut f.wet);
                    if f.wet <= 0.0 && heat > 0.0 && q > PILOT * 0.5 {
                        f.dose += (q - PILOT * 0.5) * dt;
                    }
                    if f.dose > PILOT * 40.0 && f.energy > 0.0 {
                        f.burning = Some(8.0);
                    }
                }
                Some(t) => {
                    let taken = {
                        let before = f.wet;
                        // A burning surface can shed about 60 % of its own output into wetting water.
                        boil(f.power.max(40.0) * 1.6 * dt, &mut f.wet);
                        (before - f.wet) * LATENT / dt
                    };
                    let grown = f.growth * *t * *t;
                    if taken > 0.0 {
                        // Cooling the surface sets the fire back rather than pausing it.
                        *t = (*t - dt * 6.0 * (taken / f.power.max(40.0)).min(2.0)).max(0.0);
                    } else {
                        *t = (*t + dt).min((f.peak / f.growth).sqrt());
                    }
                    f.power = (grown - taken * 0.5).max(0.0);
                    f.energy -= f.power * dt / 1000.0;
                    if f.energy <= 0.0 {
                        f.power = 0.0;
                        f.burning = None;
                    } else if *t <= 0.0 {
                        // Out, but it can be lit again by its neighbours.
                        (f.power, f.burning, f.dose) = (0.0, None, 0.0);
                    }
                }
            }
        }
    }

    pub fn sources(&self) -> Vec<Source> {
        self.fuels
            .iter()
            .filter(|f| f.power > 1.0)
            .map(|f| Source { at: f.at + Vec3::Z * f.radius * 0.7, radius: f.radius.max(0.6), heat: f.power * (1.0 - RADIANT), soot: f.power / CALORIFIC * SOOT_YIELD })
            .collect()
    }
}
