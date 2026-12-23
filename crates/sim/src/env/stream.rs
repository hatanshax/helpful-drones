//! A fire hose: where its stream goes, and how to hold it to hit something.

use crate::layer;
use hd_physics::{BodyId, G, Vec2, Vec3, World};

/// Speed at the nozzle, m/s, and water, kg/s.
pub const SPEED: f64 = 24.0;
pub const RATE: f64 = 6.5;
/// Push back on whoever holds the nozzle, N.
pub const RECOIL: f64 = SPEED * RATE;
/// Share of its speed the stream loses to the air per metre.
const DRAG: f64 = 0.02;
const STEP: f64 = 0.05;

fn fly(v: &mut Vec3) -> Vec3 {
    *v += (Vec3::new(0.0, 0.0, -G) - *v * DRAG * v.length()) * STEP;
    *v * STEP
}

/// Points along the stream, and where it strikes something.
pub fn trace(world: &World, from: Vec3, way: Vec3, skip: Option<BodyId>) -> (Vec<Vec3>, Option<Vec3>) {
    let (mut path, mut v) = (vec![from], way * SPEED);
    for _ in 0..60 {
        let p = path[path.len() - 1];
        let d = fly(&mut v);
        if let Some(h) = world.ray(p, d.normalize(), d.length(), layer::SOLID, skip) {
            path.push(h.point);
            return (path, Some(h.point));
        }
        path.push(p + d);
    }
    (path, None)
}

/// Elevation at which it comes down on a point `ahead` metres away and `up` metres higher, if it carries that far.
pub fn elevate(ahead: f64, up: f64) -> Option<f64> {
    let mut pitch = up.atan2(ahead);
    for _ in 0..12 {
        let (mut p, mut v) = (Vec2::ZERO, Vec3::new(pitch.cos(), 0.0, pitch.sin()) * SPEED);
        for _ in 0..60 {
            let d = fly(&mut v);
            if p.x + d.x >= ahead {
                p += Vec2::new(d.x, d.z) * ((ahead - p.x) / d.x);
                break;
            }
            p += Vec2::new(d.x, d.z);
        }
        let miss = if p.x > ahead - 1e-6 { up - p.y } else { return None };
        if miss.abs() < 0.03 {
            return Some(pitch);
        }
        pitch = (pitch + miss / ahead).clamp(-1.2, 0.75);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_aimed_stream_strikes_what_it_was_aimed_at() {
        let mut w = World::new();
        w.fix(hd_physics::Fixed {
            hull: std::sync::Arc::new(hd_physics::Hull::cuboid(Vec3::new(0.1, 3.0, 3.0))),
            pose: hd_physics::Pose::at(Vec3::new(12.1, 0.0, 3.0)),
            material: crate::Surface::Wood.material(),
            layer: layer::SCENERY,
            tag: 0,
        });
        w.prepare();
        let from = Vec3::Z * 0.3;
        for up in [0.2, 1.5, 3.0] {
            let pitch = elevate(12.0, up - from.z).expect("within reach");
            let hit = trace(&w, from, Vec3::new(pitch.cos(), 0.0, pitch.sin()), None).1.expect("a wall is there");
            assert!((hit - Vec3::new(12.0, 0.0, up)).length() < 0.1, "aimed at {up}, struck {hit}");
        }
        assert!(elevate(60.0, 0.0).is_none());
    }
}
