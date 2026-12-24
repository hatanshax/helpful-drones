//! Radio links: loss over the distance, and what the signal has to go through or bend around.

use crate::{layer, surface::Surface};
use hd_physics::{Vec3, World, power};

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

    /// Wavelength, m.
    pub fn wave(&self) -> f64 {
        299.792 / self.megahertz
    }
}

/// What a signal meets between two antennas.
///
/// It gets through things, weaker, and it bends over the top and round both sides of them. As behind a screen of finite width in
/// ITU-R P.526-16 (5.1), what arrives by each way adds up; where several things stand one behind the other, the two horizons
/// meet in one edge (Bullington, 4.5.1).
#[derive(Clone, Debug)]
pub struct Path {
    length: f64,
    /// Loss straight through, dB at 2.4 GHz.
    solid: f64,
    /// For each way round: the product of the slopes at which both ends see past everything, and what covers them, dB.
    edges: Vec<(f64, f64)>,
}

impl Path {
    pub fn between(world: &World, a: Vec3, b: Vec3) -> Self {
        let length = (b - a).length().max(1.0);
        let solid = through(world, a, b);
        let mut edges = Vec::new();
        if solid > CLEAR {
            let along = b - a;
            let side = along.cross(Vec3::Z).normalize_or(Vec3::X);
            let up = side.cross(along).normalize_or(Vec3::Z);
            for way in [up, side, -side] {
                let ends = [(a, along), (b, -along)].map(|(p, along)| match horizon(world, p, along, way) {
                    Some(slope) => Some((slope, 0.0)),
                    // Nothing but lid above: out through it, and steeply down again.
                    None if way == up => Some((STEEP, through(world, p, p + Vec3::Z * 30.0))),
                    None => None,
                });
                if let [Some((p, lid)), Some((q, cap))] = ends {
                    edges.push((p * q, lid + cap));
                }
            }
        }
        Self { length, solid, edges }
    }

    /// Received power, dBm.
    pub fn received(&self, band: &Band) -> f64 {
        let free = 20.0 * self.length.log10() + 20.0 * band.megahertz.log10() - 27.55;
        // Lower frequencies penetrate better, roughly with the square root of frequency.
        let ease = (band.megahertz / 2400.0).sqrt();
        let share = |loss: f64| 10f64.powf(-0.1 * loss);
        let round = self.edges.iter().map(|(slopes, lid)| share(knife((2.0 * self.length * slopes / band.wave()).sqrt()) + lid * ease)).sum::<f64>();
        band.power - free + 10.0 * (share(self.solid * ease) + round).min(1.0).log10()
    }

    /// Link margin from 0 (lost) to 1 (clean).
    pub fn quality(&self, band: &Band) -> f64 {
        ((self.received(band) - band.floor) / 25.0).clamp(0.0, 1.0)
    }
}

/// Losses below this are leaves and window panes, dB.
const CLEAR: f64 = 1.0;
/// The slope that stands for straight up.
const STEEP: f64 = 6.0;

fn through(world: &World, a: Vec3, b: Vec3) -> f64 {
    let mut loss = 0.0;
    world.through(a, b, layer::SOLID | layer::FOLIAGE, |s, thick| loss += Surface::of(s).radio_loss() * thick);
    loss
}

/// How steeply to look up, or aside, to see past everything on the way to the other end.
fn horizon(world: &World, from: Vec3, along: Vec3, way: Vec3) -> Option<f64> {
    let free = |slope: f64| world.clear(from, from + along + way * (slope * along.length()), layer::OPAQUE, None);
    let (mut low, mut high) = (0.0, STEEP / 256.0);
    while !free(high) {
        (low, high) = (high, high * 2.0);
        if high > STEEP {
            return None;
        }
    }
    for _ in 0..4 {
        let middle = 0.5 * (low + high);
        if free(middle) {
            high = middle;
        } else {
            low = middle;
        }
    }
    Some(high)
}

/// Loss behind an edge, dB, from the Fresnel parameter: P.526-16, equation 31.
fn knife(v: f64) -> f64 {
    6.9 + 20.0 * ((power(v - 0.1, 2) + 1.0).sqrt() + v - 0.1).log10()
}

#[cfg(test)]
mod tests {
    use super::*;
    use hd_physics::{Fixed, Hull, Pose};
    use std::sync::Arc;

    fn wall(w: &mut World, at: Vec3, half: Vec3, of: Surface) {
        w.fix(Fixed { hull: Arc::new(Hull::cuboid(half)), pose: Pose::at(at), material: of.material(), layer: layer::DEBRIS, tag: 0 });
    }

    #[test]
    fn open_ground_reaches_kilometres_and_rubble_does_not() {
        let mut w = World::new();
        let far = Path::between(&w, Vec3::Z * 2.0, Vec3::new(3000.0, 0.0, 100.0));
        assert!(far.quality(&Band::VIDEO) > 0.2, "{} dBm at 3 km in the clear", far.received(&Band::VIDEO));
        for i in 0..12 {
            wall(&mut w, Vec3::new(100.0 + i as f64, 0.0, 1.0), Vec3::new(0.06, 4.0, 3.0), Surface::Concrete);
        }
        w.prepare();
        let path = Path::between(&w, Vec3::Z, Vec3::new(115.0, 0.0, 0.5));
        println!("behind twelve slabs: video {:.0} dBm, control {:.0} dBm", path.received(&Band::VIDEO), path.received(&Band::CONTROL));
        assert!(path.quality(&Band::CONTROL) > 0.9 && path.quality(&Band::VIDEO) < 0.6);
    }

    /// A steel wall too long to go round, half way between two antennas, 8 m higher than they are.
    #[test]
    fn a_signal_bends_over_an_edge_as_the_handbook_says() {
        let mut w = World::new();
        wall(&mut w, Vec3::new(100.0, 0.0, 0.0), Vec3::new(0.05, 2000.0, 10.0), Surface::Metal);
        wall(&mut w, Vec3::new(100.0, 0.0, 0.0), Vec3::new(5.0, 2000.0, 5.0), Surface::Metal);
        w.prepare();
        let (a, b) = (Vec3::Z * 2.0, Vec3::new(200.0, 0.0, 2.0));
        let (path, open) = (Path::between(&w, a, b), Path::between(&World::new(), a, b));
        for band in [Band::VIDEO, Band::CONTROL] {
            let v = 8.0 * (2.0 / band.wave() * (1.0 / 100.0 + 1.0 / 100.0)).sqrt();
            let loss = open.received(&band) - path.received(&band);
            println!("{} MHz: {loss:.1} dB, {:.1} by the formula for v = {v:.2}", band.megahertz, knife(v));
            assert!((loss - knife(v)).abs() < 0.4);
        }
    }

    /// Just hidden, a boat in a basin is still on the air; deep in a cellar, only what hovers above it reaches a robot.
    #[test]
    fn what_hides_an_antenna_decides_how_much_is_lost() {
        let mut w = World::new();
        wall(&mut w, Vec3::new(-20.0, 0.0, -5.0), Vec3::new(8.0, 300.0, 7.0), Surface::Soil);
        w.prepare();
        let rim = Path::between(&w, Vec3::new(-400.0, 0.0, 30.0), Vec3::ZERO);
        println!("behind a rim: {:.0} dBm", rim.received(&Band::VIDEO));
        assert!(rim.quality(&Band::VIDEO) > 0.2);
        // A cellar under a slab.
        let mut w = World::new();
        wall(&mut w, Vec3::new(0.0, 0.0, 2.0), Vec3::new(5.0, 5.0, 0.1), Surface::Concrete);
        for (x, y) in [(5.0, 0.0), (-5.0, 0.0), (0.0, 5.0), (0.0, -5.0)] {
            wall(&mut w, Vec3::new(x * 3.0, y * 3.0, -1.0), Vec3::new(if x == 0.0 { 25.0 } else { 10.0 }, if y == 0.0 { 25.0 } else { 10.0 }, 2.9), Surface::Soil);
        }
        w.prepare();
        let (base, above) = (Path::between(&w, Vec3::new(-90.0, 0.0, 6.0), Vec3::ZERO), Path::between(&w, Vec3::new(-5.0, 0.0, 40.0), Vec3::ZERO));
        println!(
            "in a cellar: video {:.0} dBm from the post, {:.0} from above; control {:.0}",
            base.received(&Band::VIDEO),
            above.received(&Band::VIDEO),
            base.received(&Band::CONTROL)
        );
        assert!(above.quality(&Band::VIDEO) > base.quality(&Band::VIDEO) + 0.3 && base.quality(&Band::CONTROL) > 0.5);
    }
}
