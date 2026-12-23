//! Knowing where one is: satellites with an error that wanders and a sky that buildings and rubble cover, and what
//! helps out where they fail, counting on by eye or finding oneself between known walls by laser.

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
    /// How large the error across the ground may well be, as far as the vehicle can tell, m.
    pub doubt: f64,
    /// Share of the sky in view.
    pub sky: f64,
    /// Has a laser scanner to match with the map.
    scanner: bool,
    drift: [Wander; 3],
    rng: Rng,
    due: f64,
    last: Option<Vec3>,
}

impl Gnss {
    /// Error across the ground of satellites alone, m, in two cases out of three, and what is gathered per metre of it and
    /// metre of way when counting on without any help.
    const ACROSS: f64 = 1.1;
    const BLIND: f64 = 0.04;
    /// How far away walls are of use to the scanner, m, and in how many of eight directions it needs them.
    const NEAR: f64 = 15.0;
    const WALLS: usize = 3;

    pub fn new(corrected: bool, scanner: bool, seed: u64, who: &str) -> Self {
        let mut rng = Rng::fork(seed, who);
        // Typical single-frequency code positioning: about a metre across, twice that in height.
        let drift = [Wander::new(0.8, 90.0, &mut rng), Wander::new(0.8, 90.0, &mut rng), Wander::new(1.4, 120.0, &mut rng)];
        Self { corrected, fix: Fix::Single, error: Vec3::ZERO, doubt: Self::ACROSS, sky: 1.0, scanner, drift, rng, due: 0.0, last: None }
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
            self.fix = match self.sky {
                sky if sky > 0.7 && self.corrected => Fix::Rtk,
                _ if self.scanner && Self::walled(world, at, me) => Fix::Scan,
                sky if sky < 0.3 => Fix::None,
                _ if self.corrected => Fix::Float,
                _ => Fix::Single,
            };
        }
        let wander = Vec3::new(self.drift[0].step(dt, &mut self.rng), self.drift[1].step(dt, &mut self.rng), self.drift[2].step(dt, &mut self.rng));
        let moved = (at - self.last.replace(at).unwrap_or(at)).length();
        // Reflections off walls add to the error where half the sky is hidden.
        let echo = 1.0 + 2.5 * (1.0 - self.sky);
        let share = match self.fix {
            Fix::Rtk => 0.015,
            Fix::Scan => 0.07,
            // Corrections still take out what the atmosphere does to the signal.
            Fix::Float => 0.3 * echo,
            Fix::Single => echo,
            // Counting on from the last good place: up to a few percent of the way since then.
            Fix::None => {
                self.error += wander * Self::BLIND * moved;
                self.doubt += Self::ACROSS * Self::BLIND * moved;
                return;
            }
        };
        // Filters smooth the jump when corrections come and go.
        let blend = (dt / 2.0).min(1.0);
        self.error += (wander * share - self.error) * blend;
        self.doubt += (Self::ACROSS * share - self.doubt) * blend;
    }

    /// Whether enough of what is on the map stands around to tell where one is by it.
    fn walled(world: &World, at: Vec3, me: BodyId) -> bool {
        let hit = |i: &usize| {
            let a = TAU * *i as f64 / 8.0;
            world.ray(at + Vec3::Z * 0.4, Vec3::new(a.cos(), a.sin(), 0.0), Self::NEAR, crate::layer::SCENERY, Some(me)).is_some()
        };
        (0..8).filter(hit).count() >= Self::WALLS
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hd_physics::{BodyDef, Fixed, Hull, Pose};
    use std::sync::Arc;

    /// Under a roof between walls, half a minute after coming in with a poor position.
    fn indoors(scanner: bool) -> Gnss {
        let mut w = World::new();
        let slab = |at: Vec3, half: Vec3| Fixed {
            hull: Arc::new(Hull::cuboid(half)),
            pose: Pose::at(at),
            material: crate::Surface::Concrete.material(),
            layer: crate::layer::SCENERY,
            tag: 0,
        };
        for part in [
            slab(Vec3::Z * 5.0, Vec3::new(9.0, 9.0, 0.1)),
            slab(Vec3::new(8.0, 0.0, 2.5), Vec3::new(0.1, 9.0, 2.5)),
            slab(Vec3::new(-8.0, 0.0, 2.5), Vec3::new(0.1, 9.0, 2.5)),
            slab(Vec3::new(0.0, 8.0, 2.5), Vec3::new(9.0, 0.1, 2.5)),
        ] {
            w.fix(part);
        }
        w.prepare();
        let me = w.add(BodyDef::default().solid(Arc::new(Hull::cuboid(Vec3::splat(0.2))), Pose::IDENTITY, crate::Surface::Plastic.material(), 20.0).build(Pose::at(Vec3::Z * 0.3)));
        let mut g = Gnss::new(false, scanner, 5, "robot");
        g.error = Vec3::new(1.2, -0.8, 1.5);
        for i in 0..3000 {
            g.step(&w, Vec3::new((i as f64 * 0.01).sin(), 0.0, 0.3), me, 0.01);
        }
        g
    }

    #[test]
    fn a_laser_scanner_finds_its_place_between_known_walls() {
        let (with, without) = (indoors(true), indoors(false));
        println!("off by {:.2} m with a scanner, {:.2} m without", with.error.length(), without.error.length());
        assert!(with.fix == Fix::Scan && with.error.length() < 0.25 && with.doubt < 0.1);
        assert!(without.fix == Fix::None && without.error.length() > 3.0 * with.error.length() && without.doubt > 1.0);
    }
}
