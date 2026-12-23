//! Solid shapes behind the objects placed on a site. How they look is the display's business.

use super::spec::{Bridge, Pole, Prop, Spec};
use crate::layer;
use crate::surface::Surface;
use hd_physics::{Fixed, Hull, Pose, Quat, Terrain, Vec3, World};
use std::sync::Arc;

pub const POLE: f64 = 9.6;
/// Wires hang here at the poles, and lower between them.
pub const WIRE: f64 = 9.0;
pub const SAG: f64 = 0.7;

struct Solid {
    half: Vec3,
    at: Vec3,
    surface: Surface,
    layer: u32,
}

fn solid(half: [f64; 3], at: [f64; 3], surface: Surface) -> Solid {
    Solid { half: Vec3::from(half), at: Vec3::from(at), surface, layer: layer::SCENERY }
}

fn shapes(kind: &str) -> Vec<Solid> {
    use Surface::*;
    let car =
        |l: f64, w: f64, h: f64| vec![solid([l * 0.5, w * 0.5, h * 0.24], [0.0, 0.0, h * 0.36], Metal), solid([l * 0.30, w * 0.44, h * 0.21], [-0.05 * l, 0.0, h * 0.79], Metal)];
    match kind {
        "kei_car" => car(3.4, 1.48, 1.62),
        "van" => car(4.2, 1.7, 1.95),
        "sedan" => car(4.5, 1.75, 1.45),
        "kei_truck" => vec![solid([1.7, 0.74, 0.30], [0.0, 0.0, 0.55], Metal), solid([0.55, 0.70, 0.45], [1.1, 0.0, 1.35], Metal)],
        "vending" => vec![solid([0.5, 0.37, 0.92], [0.0, 0.0, 0.92], Metal)],
        "fish_crates" => vec![solid([0.6, 0.45, 0.4], [0.0, 0.0, 0.4], Plastic)],
        "boulder" => vec![solid([0.75, 0.65, 0.5], [0.0, 0.0, 0.35], Rubble)],
        "tree_trunk" => vec![solid([3.2, 0.19, 0.19], [0.0, 0.0, 0.2], Wood)],
        "fallen_cedar" => felled("cedar"),
        "fallen_oak" => felled("oak"),
        "fallen_pole" => vec![solid([4.8, 0.15, 0.15], [0.0, 0.0, 0.17], Concrete)],
        "block_wall_debris" => vec![solid([1.0, 0.55, 0.12], [0.0, 0.0, 0.1], Concrete)],
        "barrier" => vec![solid([1.0, 0.3, 0.42], [0.0, 0.0, 0.42], Concrete)],
        "tent" => vec![solid([2.7, 1.8, 0.08], [0.0, 0.0, 2.4], Cloth)],
        "crate" => vec![solid([0.5, 0.5, 0.5], [0.0, 0.0, 0.5], Metal)],
        "desk" => vec![solid([0.36, 0.9, 0.36], [0.0, 0.0, 0.36], Metal)],
        "flood_light" => vec![solid([0.4, 0.4, 0.5], [0.0, 0.0, 0.5], Metal), solid([0.2, 0.55, 0.25], [0.0, 0.0, 2.5], Metal)],
        "generator" => vec![solid([0.28, 0.4, 0.29], [0.0, 0.0, 0.29], Metal)],
        "ambulance" => vec![solid([2.8, 0.95, 1.05], [0.0, 0.0, 1.4], Metal)],
        "fire_engine" => vec![solid([2.8, 0.95, 0.85], [0.0, 0.0, 1.15], Metal), solid([0.75, 0.9, 0.35], [1.9, 0.0, 2.2], Metal)],
        "aircon" => vec![solid([0.2, 0.42, 0.35], [0.0, 0.0, 0.35], Metal)],
        "gas_bottles" => vec![solid([0.22, 0.42, 0.68], [0.0, 0.0, 0.68], Metal)],
        "bicycle" => vec![solid([0.85, 0.12, 0.45], [0.0, 0.0, 0.5], Metal)],
        "bin" => vec![solid([0.22, 0.24, 0.3], [0.0, 0.0, 0.3], Plastic)],
        "plant_pots" => vec![solid([0.3, 0.6, 0.16], [0.0, 0.0, 0.16], Concrete)],
        "post_box" => vec![solid([0.23, 0.23, 0.66], [0.0, 0.0, 0.66], Metal)],
        "fishing_boat" => vec![solid([3.4, 0.92, 0.60], [0.1, 0.0, 0.62], Plastic)],
        "road_cone" => vec![solid([0.12, 0.12, 0.35], [0.0, 0.0, 0.35], Plastic)],
        "road_mirror" | "sign_shelter" => vec![solid([0.05, 0.05, 1.3], [0.0, 0.0, 1.3], Metal), solid([0.05, 0.38, 0.45], [0.05, 0.0, 2.3], Metal)],
        "guard_rail" => vec![solid([2.0, 0.08, 0.2], [0.0, 0.0, 0.7], Metal), solid([2.0, 0.05, 0.35], [0.0, 0.05, 0.35], Metal)],
        "step_field" => step_field(),
        "buoy" => vec![solid([0.28, 0.28, 0.45], [0.0, 0.0, 0.45], Plastic)],
        "windsock" => vec![solid([0.045, 0.045, 2.5], [0.0, 0.0, 2.5], Metal)],
        "dummy" => vec![solid([0.86, 0.24, 0.12], [-0.06, 0.0, 0.13], Cloth)],
        "placard" => vec![solid([0.03, 0.31, 0.31], [0.0, 0.0, 1.05], Metal), solid([0.03, 0.03, 0.4], [-0.03, 0.0, 0.4], Metal)],
        "shrub" | "shrub_round" => vec![Solid { layer: layer::FOLIAGE, ..solid([0.5, 0.5, 0.5], [0.0, 0.0, 0.5], Foliage) }],
        "small_tree" => vec![solid([0.05, 0.05, 1.0], [0.0, 0.0, 1.0], Wood), Solid { layer: layer::FOLIAGE, ..solid([0.9, 0.9, 1.0], [0.0, 0.0, 2.5], Foliage) }],
        _ => Vec::new(),
    }
}

/// A tree on the ground, its foot at the origin and its top ahead.
fn felled(species: &str) -> Vec<Solid> {
    let (r, trunk, wide, crown) = tree_size(species);
    vec![
        solid([trunk * 0.5, r, r], [trunk * 0.5, 0.0, r], Surface::Wood),
        Solid { layer: layer::FOLIAGE, ..solid([crown * 0.5, wide * 0.7, wide * 0.45], [trunk + crown * 0.5, 0.0, wide * 0.4], Surface::Foliage) },
    ]
}

/// The species of a tree that lies on the ground, if the prop is one.
pub fn fallen(kind: &str) -> Option<&str> {
    kind.strip_prefix("fallen_").filter(|k| matches!(*k, "cedar" | "oak"))
}

/// Posts of 0.1 m by 0.1 m, 0.1 to 0.4 m high, with a ridge along the diagonal: what robots are tested on.
fn step_field() -> Vec<Solid> {
    let post = |i: i32, j: i32| {
        let half = 0.05 * (4 - ((i - j).abs() + 1) / 2).max(1) as f64;
        solid([0.049, 0.049, half], [(i as f64 - 5.5) * 0.1, (j as f64 - 5.5) * 0.1, half], Surface::Wood)
    };
    (0..12).flat_map(|i| (0..12).map(move |j| post(i, j))).collect()
}

/// What stands against a house and goes under with it.
pub fn is_light(kind: &str) -> bool {
    matches!(kind, "aircon" | "gas_bottles" | "bicycle" | "bin" | "plant_pots" | "shrub" | "shrub_round")
}

/// Where an object is: standing on the ground or, if it floats, on the water where that is higher.
pub fn place(prop: &Prop, ground: &Terrain, sea: f64) -> Pose {
    let low = ground.height(prop.at.x, prop.at.y);
    let draught = match prop.kind.as_str() {
        "fishing_boat" => Some(0.26),
        "buoy" => Some(0.3),
        "dummy" => Some(0.15),
        _ => None,
    };
    let z = draught.map_or(low, |d| low.max(sea - d));
    let turn = Quat::from_rotation_z(prop.yaw.to_radians());
    // Long things lie along the ground.
    let lean = fallen(&prop.kind).map_or(0.0, |species| {
        let (_, trunk, _, crown) = tree_size(species);
        let reach = (trunk + crown * 0.6) * prop.scale;
        let top = prop.at + (turn * Vec3::X * reach).truncate();
        -((ground.height(top.x, top.y) - low) / reach).atan()
    });
    Pose::new(prop.at.extend(z + prop.lift), turn * Quat::from_rotation_y(lean))
}

pub fn install(prop: &Prop, ground: &Terrain, sea: f64, world: &mut World) {
    let base = place(prop, ground, sea);
    for s in shapes(&prop.kind) {
        world.fix(Fixed {
            hull: Arc::new(Hull::cuboid(s.half * prop.scale)),
            pose: base.then(&Pose::at(s.at * prop.scale)),
            material: s.surface.material(),
            layer: s.layer,
            tag: 0,
        });
    }
}

/// Trunk radius, trunk height, crown radius and crown height at scale one.
pub fn tree_size(species: &str) -> (f64, f64, f64, f64) {
    match species {
        "cedar" => (0.20, 4.5, 1.7, 13.0),
        "pine" => (0.18, 4.0, 2.2, 7.0),
        _ => (0.17, 2.6, 2.6, 6.0),
    }
}

fn tree(species: &str, t: &[f64; 4], ground: &Terrain, world: &mut World, shapes: &[Arc<Hull>; 2]) {
    let (_, trunk, _, crown) = tree_size(species);
    let z = ground.height(t[0], t[1]);
    world.fix(Fixed { hull: shapes[0].clone(), pose: Pose::at(Vec3::new(t[0], t[1], z + trunk * 0.5)), material: Surface::Wood.material(), layer: layer::SCENERY, tag: 0 });
    world.fix(Fixed {
        hull: shapes[1].clone(),
        pose: Pose::at(Vec3::new(t[0], t[1], z + trunk + crown * 0.5 - 0.6)),
        material: Surface::Foliage.material(),
        layer: layer::FOLIAGE,
        tag: 0,
    });
}

fn pole(p: &Pole, ground: &Terrain, world: &mut World, hull: &Arc<Hull>) {
    let z = ground.height(p.at.x, p.at.y);
    world.fix(Fixed { hull: hull.clone(), pose: Pose::at(p.at.extend(z + POLE * 0.5)), material: Surface::Concrete.material(), layer: layer::SCENERY, tag: 0 });
}

fn wire(a: Vec3, b: Vec3, world: &mut World) {
    // Four straight pieces follow the sag closely enough to fly into.
    let at = |t: f64| a.lerp(b, t) - Vec3::Z * SAG * 4.0 * t * (1.0 - t);
    for i in 0..4 {
        let (p, q) = (at(i as f64 / 4.0), at((i + 1) as f64 / 4.0));
        let d = q - p;
        let turn = Quat::from_rotation_z(d.y.atan2(d.x)) * Quat::from_rotation_y(-(d.z / d.length()).asin());
        world.fix(Fixed {
            hull: Arc::new(Hull::cuboid(Vec3::new(d.length() * 0.5, 0.03, 0.35))),
            pose: Pose::new((p + q) * 0.5, turn),
            material: Surface::Metal.material(),
            layer: layer::WIRE,
            tag: 0,
        });
    }
}

fn bridge(b: &Bridge, ground: &Terrain, world: &mut World) {
    let d = b.ends[1] - b.ends[0];
    let turn = Quat::from_rotation_z(d.y.atan2(d.x));
    let mid = ((b.ends[0] + b.ends[1]) * 0.5).extend(b.level);
    let mut put = |half: Vec3, at: Vec3| {
        world.fix(Fixed { hull: Arc::new(Hull::cuboid(half)), pose: Pose::new(at, turn), material: Surface::Asphalt.material(), layer: layer::SCENERY, tag: 0 });
    };
    let long = d.length() * 0.5;
    put(Vec3::new(long, b.width * 0.5, 0.5), mid - Vec3::Z * 0.5);
    for side in [-1.0, 1.0] {
        put(Vec3::new(long, 0.08, 0.55), mid + turn * Vec3::new(0.0, side * (b.width * 0.5 - 0.1), 0.55));
    }
    for at in b.piers.iter().map(|t| b.ends[0] + d.normalize() * *t) {
        let foot = ground.height(at.x, at.y) - 1.0;
        let h = b.level - 1.0 - foot;
        put(Vec3::new(0.7, b.width * 0.36, h * 0.5), at.extend(foot + h * 0.5));
    }
}

/// Everything on the site that is not a building or a fence.
pub fn install_all(spec: &Spec, ground: &Terrain, sea: f64, world: &mut World) {
    for p in &spec.props {
        install(p, ground, sea, world);
    }
    for (species, list) in &spec.trees {
        let (r, trunk, wide, crown) = tree_size(species);
        let shapes = [Arc::new(Hull::cuboid(Vec3::new(r, r, trunk * 0.5))), Arc::new(Hull::cuboid(Vec3::new(wide * 0.7, wide * 0.7, crown * 0.5)))];
        for t in list {
            tree(species, t, ground, world, &shapes);
        }
    }
    let column = Arc::new(Hull::cuboid(Vec3::new(0.15, 0.15, POLE * 0.5)));
    for p in &spec.poles {
        pole(p, ground, world, &column);
    }
    for [i, j] in &spec.wires {
        let top = |k: usize| spec.poles[k].at.extend(ground.height(spec.poles[k].at.x, spec.poles[k].at.y) + WIRE);
        wire(top(*i), top(*j), world);
    }
    for b in &spec.bridges {
        bridge(b, ground, world);
    }
    for (pose, half) in spec.galleries.iter().flat_map(|g| g.blocks()).chain(spec.tunnels.iter().flat_map(|t| t.blocks())) {
        world.fix(Fixed { hull: Arc::new(Hull::cuboid(half)), pose, material: Surface::Concrete.material(), layer: layer::SCENERY, tag: 0 });
    }
    for s in &spec.slabs {
        world.fix(Fixed { hull: Arc::new(Hull::cuboid(s.size * 0.5)), pose: s.pose(), material: s.skin.surface().material(), layer: layer::SCENERY, tag: 0 });
    }
}
