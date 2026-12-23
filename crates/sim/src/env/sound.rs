//! Sound: how a knock under rubble competes with rain, engines and rotors.

use crate::surface::Surface;
use hd_physics::{BodyId, Vec3, World};

/// Somebody calling for help.
#[derive(Clone, Copy, Debug)]
pub struct Cry {
    pub who: usize,
    pub at: Vec3,
    /// One metre away, dB(A).
    pub level: f64,
    /// Knocking on something solid, which the ground carries as well.
    pub knock: bool,
}

/// A machine or a crew at work.
#[derive(Clone, Copy, Debug)]
pub struct Noise {
    pub from: Option<BodyId>,
    pub at: Vec3,
    pub level: f64,
    pub aloft: bool,
}

/// dB that stand out clearly enough to be noticed.
pub const CLEAR: f64 = 3.0;
/// Tremor of the ground when nothing goes on, dB.
pub const REST: f64 = 34.0;
/// A knock of ordinary strength, and that of somebody weak, dB.
const KNOCK: f64 = 74.0;
const FAINT: f64 = 72.0;
/// What the way into the rubble costs, and how much more of it from the air, dB.
const CONTACT: f64 = 12.0;
const AIRBORNE: f64 = 25.0;

/// Level at a listener from a source rated at one metre, dB(A).
pub fn heard(world: &World, source: Vec3, level: f64, ear: Vec3) -> f64 {
    let d = (ear - source).length().max(1.0);
    let mut solid = 0.0;
    world.through(source, ear, crate::layer::SOLID, |s, thick| solid += (Surface::of(s).sound_loss() * thick).min(12.0));
    // Gaps between debris leak: rubble never silences completely.
    level - 20.0 * d.log10() - solid.min(28.0) - 0.005 * d
}

/// Level of a knock at a microphone resting on the rubble, dB. It travels through the structure itself.
pub fn felt(source: Vec3, level: f64, foot: Vec3) -> f64 {
    level - 20.0 * (foot - source).length().max(1.0).log10() - CONTACT
}

/// How much a noise shakes the ground at a microphone, dB.
pub fn shaken(n: &Noise, foot: Vec3) -> f64 {
    felt(n.at, n.level, foot) - if n.aloft { AIRBORNE } else { 0.0 }
}

/// How far off even a faint knock stands out from a tremor, m.
pub fn earshot(tremor: f64) -> f64 {
    10_f64.powf((FAINT - CONTACT - CLEAR - tremor) / 20.0)
}

/// About how far off somebody knocks who stands out from a tremor by a margin, m. Closer than one can tell it is right
/// here, and farther than a ruin is wide it is not from under it.
pub fn range(margin: f64, tremor: f64) -> f64 {
    10_f64.powf((KNOCK - CONTACT - margin - tremor) / 20.0).clamp(2.0, 13.0)
}

/// Adds independent noises.
pub fn sum(levels: impl IntoIterator<Item = f64>) -> f64 {
    let power: f64 = levels.into_iter().map(|l| 10_f64.powf(l / 10.0)).sum();
    10.0 * power.max(1e-3).log10()
}

/// Rain and wind around a microphone.
pub fn ambient(rain: f64, wind: f64) -> f64 {
    sum([34.0, if rain > 0.1 { 40.0 + 12.0 * (1.0 + rain).log10() } else { 0.0 }, 22.0 + 25.0 * wind.max(1.0).log10()])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_add_and_fall_with_distance() {
        assert!((sum([60.0, 60.0]) - 63.01).abs() < 0.02);
        let w = World::new();
        assert!((heard(&w, Vec3::ZERO, 80.0, Vec3::X * 10.0) - 60.0).abs() < 0.1);
    }

    #[test]
    fn silence_carries_a_knock_and_work_nearby_drowns_it() {
        assert!((13.0..15.0).contains(&earshot(REST)));
        let saw = |aloft| Noise { from: None, at: Vec3::X * 40.0, level: 96.0, aloft };
        assert!(earshot(sum([REST, shaken(&saw(false), Vec3::ZERO)])) < 4.0);
        assert!(earshot(sum([REST, shaken(&saw(true), Vec3::ZERO)])) > 11.0);
    }
}
