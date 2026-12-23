//! Radio links: free-space loss, plus what the signal has to go through or bend around.

use crate::surface::Surface;
use hd_physics::{Vec3, World};

#[derive(Clone, Copy, Debug)]
pub struct Band {
    pub megahertz: f64,
    /// Transmit power plus antenna gains, dBm.
    pub power: f64,
    /// Weakest usable signal, dBm.
    pub floor: f64,
}

impl Band {
    /// Digital video and control as used by commercial drones.
    pub const VIDEO: Self = Self { megahertz: 2400.0, power: 24.0, floor: -92.0 };
    /// Robot-use band at 169 MHz: slow, but bends round corners. Control only.
    pub const CONTROL: Self = Self { megahertz: 169.0, power: 30.0, floor: -108.0 };
}

/// Received power between two antennas, dBm.
pub fn received(world: &World, band: &Band, a: Vec3, b: Vec3) -> f64 {
    let d = (b - a).length().max(1.0);
    let free = 20.0 * d.log10() + 20.0 * band.megahertz.log10() - 27.55;
    // Lower frequencies penetrate better, roughly with the square root of frequency.
    let ease = (band.megahertz / 2400.0).sqrt();
    let mut solid = 0.0;
    world.through(a, b, crate::layer::SCENERY | crate::layer::DEBRIS | crate::layer::FOLIAGE, |s, thick| solid += (Surface::of(s).radio_loss() * thick).min(40.0) * ease);
    // Above a certain loss the path over or around the obstacle wins.
    let bent = 22.0 + 10.0 * (d / 50.0).ln_1p() * ease;
    band.power - free - solid.min(bent.max(26.0) * (0.55 + 0.45 * ease))
}

/// Link margin mapped to 0 (lost) … 1 (clean).
pub fn quality(received: f64, band: &Band) -> f64 {
    ((received - band.floor) / 25.0).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use hd_physics::{Fixed, Hull, Pose};
    use std::sync::Arc;

    #[test]
    fn open_ground_reaches_kilometres_and_rubble_does_not() {
        let mut w = World::new();
        let far = received(&w, &Band::VIDEO, Vec3::Z * 2.0, Vec3::new(3000.0, 0.0, 100.0));
        assert!(quality(far, &Band::VIDEO) > 0.2, "{far} dBm at 3 km in the clear");
        for i in 0..12 {
            w.fix(Fixed {
                hull: Arc::new(Hull::cuboid(Vec3::new(0.06, 4.0, 3.0))),
                pose: Pose::at(Vec3::new(100.0 + i as f64, 0.0, 1.0)),
                material: Surface::Concrete.material(),
                layer: crate::layer::DEBRIS,
                tag: 0,
            });
        }
        w.prepare();
        let (a, b) = (Vec3::Z, Vec3::new(115.0, 0.0, 0.5));
        let (video, control) = (received(&w, &Band::VIDEO, a, b), received(&w, &Band::CONTROL, a, b));
        println!("behind twelve slabs: video {video:.0} dBm, control {control:.0} dBm");
        assert!(quality(control, &Band::CONTROL) > quality(video, &Band::VIDEO));
    }
}
