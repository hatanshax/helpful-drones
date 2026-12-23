//! Sound: how a knock under rubble competes with rain, engines and rotors.

use crate::surface::Surface;
use hd_physics::{Vec3, World};

/// Level at a listener from a source rated at one metre, dB(A).
pub fn heard(world: &World, source: Vec3, level: f64, ear: Vec3) -> f64 {
    let d = (ear - source).length().max(1.0);
    let mut solid = 0.0;
    world.through(source, ear, crate::layer::SCENERY | crate::layer::DEBRIS, |s, thick| solid += (Surface::of(s).sound_loss() * thick).min(12.0));
    // Gaps between debris leak: rubble never silences completely.
    level - 20.0 * d.log10() - solid.min(28.0) - 0.005 * d
}

/// Level of a knock at a microphone resting on the rubble, dB. It travels through the structure itself.
pub fn felt(source: Vec3, level: f64, foot: Vec3) -> f64 {
    level - 20.0 * (foot - source).length().max(1.0).log10() - 12.0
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
}
