//! Concrete blocks (school, flats, clinic) and steel halls (warehouses).

use super::parts::*;
use super::spec::Building;
use crate::rng::Rng;
use hd_physics::{Pose, Quat, Vec3};
use std::f64::consts::FRAC_PI_2;

const STOREY: f64 = 3.4;
const RC: f64 = 2400.0;

/// Wall strips and windows bay by bay, slabs, parapet and a rooftop tank.
pub fn block(b: &Building) -> Vec<Part> {
    let mut kit = Kit::default();
    let mut rng = Rng::fork(b.seed, "block");
    let (hx, hy) = (b.size.x * 0.5, b.size.y * 0.5);
    let floors = b.floors.max(1) as i32;
    let top = floors as f64 * STOREY + 0.3;
    kit.add(Role::Base, Skin::Concrete, Shape::Box, Vec3::new(-hx - 0.15, -hy - 0.15, -0.6), Vec3::new(hx + 0.15, hy + 0.15, 0.3), RC);
    for f in 0..floors {
        let (z0, z1) = (0.3 + f as f64 * STOREY, 0.3 + (f + 1) as f64 * STOREY);
        // A slab edge that casts the shadow line of every such building.
        kit.add(Role::Base, Skin::Concrete, Shape::Box, Vec3::new(-hx - 0.12, -hy - 0.12, z1 - 0.22), Vec3::new(hx + 0.12, hy + 0.12, z1), RC);
        for side in 0..4 {
            let along_x = side < 2;
            let len = if along_x { b.size.x } else { b.size.y };
            let bays = (len / 3.6).round().max(1.0) as i32;
            let bay = len / bays as f64;
            let turn = [0.0, std::f64::consts::PI, FRAC_PI_2 * 3.0, FRAC_PI_2][side];
            let depth = if along_x { hy } else { hx };
            // Lay the facade out facing -y, then turn it into place.
            let q = Quat::from_rotation_z(turn);
            for i in 0..bays {
                let (u0, u1) = (-len * 0.5 + i as f64 * bay, -len * 0.5 + (i + 1) as f64 * bay);
                let mut put = |skin: Skin, shape: Shape, a: f64, c: f64, lo: f64, hi: f64, inset: f64, thick: f64| {
                    let mid = q * Vec3::new((a + c) * 0.5, -depth + inset + thick * 0.5, (lo + hi) * 0.5);
                    kit.place(Role::Base, skin, shape, Vec3::new((c - a) * 0.5, thick * 0.5, (hi - lo) * 0.5), Pose::new(mid, q), RC);
                };
                let pier = 0.35;
                put(b.wall, Shape::Box, u0, u0 + pier, z0, z1 - 0.22, 0.0, 0.25);
                put(b.wall, Shape::Box, u1 - pier, u1, z0, z1 - 0.22, 0.0, 0.25);
                let entrance = side == 0 && f == 0 && i == bays / 2;
                let blank = !along_x && rng.chance(0.6);
                if blank {
                    put(b.wall, Shape::Box, u0 + pier, u1 - pier, z0, z1 - 0.22, 0.0, 0.2);
                } else if entrance {
                    put(Skin::Aluminium, Shape::Door, u0 + pier, u1 - pier, z0, z0 + 2.3, 0.12, 0.08);
                    put(b.wall, Shape::Box, u0 + pier, u1 - pier, z0 + 2.3, z1 - 0.22, 0.03, 0.2);
                } else {
                    put(b.wall, Shape::Box, u0 + pier, u1 - pier, z0, z0 + 0.95, 0.03, 0.2);
                    let mid = (u0 + u1) * 0.5;
                    put(Skin::Glass, Shape::Window, u0 + pier, mid, z0 + 0.95, z1 - 0.42, 0.10, 0.07);
                    put(Skin::Glass, Shape::Window, mid, u1 - pier, z0 + 0.95, z1 - 0.42, 0.10, 0.07);
                    put(b.wall, Shape::Box, u0 + pier, u1 - pier, z1 - 0.42, z1 - 0.22, 0.03, 0.2);
                }
            }
        }
    }
    let rail = 1.0;
    for (lo, hi) in [
        (Vec3::new(-hx - 0.12, -hy - 0.12, top - 0.02), Vec3::new(hx + 0.12, -hy + 0.08, top + rail)),
        (Vec3::new(-hx - 0.12, hy - 0.08, top - 0.02), Vec3::new(hx + 0.12, hy + 0.12, top + rail)),
        (Vec3::new(-hx - 0.12, -hy + 0.08, top - 0.02), Vec3::new(-hx + 0.08, hy - 0.08, top + rail)),
        (Vec3::new(hx - 0.08, -hy + 0.08, top - 0.02), Vec3::new(hx + 0.12, hy - 0.08, top + rail)),
    ] {
        kit.add(Role::Base, b.wall, Shape::Box, lo, hi, RC);
    }
    kit.add(Role::Base, b.wall, Shape::Box, Vec3::new(-hx + 1.0, hy - 5.0, top), Vec3::new(-hx + 5.0, hy - 1.0, top + 2.8), RC);
    kit.add(Role::Base, Skin::Aluminium, Shape::Box, Vec3::new(hx - 4.5, hy - 4.0, top + 0.6), Vec3::new(hx - 2.0, hy - 2.0, top + 2.4), 400.0);
    kit.add(Role::Base, Skin::Concrete, Shape::Box, Vec3::new(-2.0, -hy - 2.2, 2.75), Vec3::new(2.4, -hy - 0.1, 2.95), RC);
    kit.parts
}

pub const HALL_FLOOR: f64 = 0.12;
/// Of the office inside a hall, from its back left corner.
pub const OFFICE: (f64, f64, f64) = (6.0, 4.5, 2.9);

/// A portal-framed warehouse. The shutter on the right of its front stands half open.
pub fn hall(b: &Building) -> Vec<Part> {
    let mut kit = Kit::default();
    let (hx, hy) = (b.size.x * 0.5, b.size.y * 0.5);
    let eaves = 5.4;
    let rise = 1.3;
    let steel = 1200.0;
    let base = |kit: &mut Kit, skin: Skin, shape: Shape, lo: Vec3, hi: Vec3| {
        kit.add(Role::Base, skin, shape, lo, hi, steel);
    };
    base(&mut kit, Skin::Concrete, Shape::Box, Vec3::new(-hx - 0.2, -hy - 0.2, -0.6), Vec3::new(hx + 0.2, hy + 0.2, HALL_FLOOR));
    let frames = (b.size.x / 6.0).round().max(2.0) as i32;
    let step = b.size.x / frames as f64;
    let slope = (rise / hy).atan();
    let run = hy / slope.cos();
    for i in 0..=frames {
        let x = (-hx + i as f64 * step).clamp(-hx + 0.12, hx - 0.12);
        for side in [-1.0, 1.0] {
            let y = side * (hy - 0.15);
            base(&mut kit, Skin::Steel, Shape::Box, Vec3::new(x - 0.10, y - 0.13, HALL_FLOOR), Vec3::new(x + 0.10, y + 0.13, eaves));
            let q = Quat::from_rotation_x(-side * slope);
            kit.place(Role::Base, Skin::Steel, Shape::Box, Vec3::new(0.08, run * 0.5, 0.14), Pose::new(Vec3::new(x, side * hy * 0.5, eaves + rise * 0.5 - 0.10), q), steel);
        }
    }
    for i in 0..frames {
        for side in [-1.0, 1.0] {
            let q = Quat::from_rotation_x(-side * slope) * Quat::from_rotation_z(if side < 0.0 { 0.0 } else { std::f64::consts::PI });
            let mid = Vec3::new(-hx + (i as f64 + 0.5) * step, side * (hy + 0.35) * 0.5, eaves + rise * 0.5 + 0.12 - 0.35 * 0.5 * slope.tan());
            kit.place(Role::Base, b.skin, Shape::Box, Vec3::new(step * 0.5, (run + 0.36) * 0.5, 0.05), Pose::new(mid, q), steel);
        }
        for y in [-hy * 0.66, -hy * 0.33, hy * 0.33, hy * 0.66] {
            let z = eaves + rise * (1.0 - y.abs() / hy) + 0.02;
            base(&mut kit, Skin::Steel, Shape::Box, Vec3::new(-hx + i as f64 * step, y - 0.04, z - 0.06), Vec3::new(-hx + (i + 1) as f64 * step, y + 0.04, z + 0.05));
        }
    }
    // Side and back sheeting over a concrete skirt, with a strip of windows.
    let mut side_wall = |lo: Vec3, hi: Vec3, glazed: bool| {
        let cut = |z0: f64, z1: f64| (Vec3::new(lo.x, lo.y, z0), Vec3::new(hi.x, hi.y, z1));
        let (a, c) = cut(HALL_FLOOR, 1.0);
        base(&mut kit, Skin::ConcreteBlock, Shape::Box, a, c);
        if glazed {
            let (a, c) = cut(1.0, 3.6);
            base(&mut kit, b.wall, Shape::Box, a, c);
            let (a, c) = cut(3.6, 4.4);
            let flat = (hi.x - lo.x) > (hi.y - lo.y);
            if flat {
                base(&mut kit, Skin::Glass, Shape::Window, a, c);
            } else {
                let half = Vec3::new((hi.y - lo.y) * 0.5, 0.05, 0.4);
                kit.place(Role::Base, Skin::Glass, Shape::Window, half, yawed((a + c) * 0.5, FRAC_PI_2), steel);
            }
            let (a, c) = cut(4.4, eaves);
            base(&mut kit, b.wall, Shape::Box, a, c);
        } else {
            let (a, c) = cut(1.0, eaves);
            base(&mut kit, b.wall, Shape::Box, a, c);
        }
    };
    for i in 0..frames {
        let (x0, x1) = (-hx + i as f64 * step, -hx + (i + 1) as f64 * step);
        // The office has its own window, low enough to be seen through.
        if i > 0 {
            side_wall(Vec3::new(x0, hy, 0.0), Vec3::new(x1, hy + 0.1, 0.0), i % 2 == 1);
        }
    }
    let rows = (b.size.y / 5.0).round().max(1.0) as i32;
    for j in 0..rows {
        let (y0, y1) = (-hy + b.size.y * j as f64 / rows as f64, -hy + b.size.y * (j + 1) as f64 / rows as f64);
        side_wall(Vec3::new(-hx - 0.1, y0, 0.0), Vec3::new(-hx, y1, 0.0), j % 2 == 1);
        side_wall(Vec3::new(hx, y0, 0.0), Vec3::new(hx + 0.1, y1, 0.0), j % 2 == 0);
    }
    for x in [-hx - 0.05, hx + 0.05] {
        kit.place(Role::Base, b.wall, Shape::Gable, Vec3::new(hy + 0.1, 0.05, rise * 0.5), yawed(Vec3::new(x, 0.0, eaves + rise * 0.5), FRAC_PI_2), steel);
    }
    let base = |kit: &mut Kit, skin: Skin, shape: Shape, lo: Vec3, hi: Vec3| {
        kit.add(Role::Base, skin, shape, lo, hi, steel);
    };
    // Front: two shutter openings between sheeted bays.
    let front = -hy - 0.1;
    let (l0, l1, r0, r1) = (-hx * 0.72, -hx * 0.22, hx * 0.22, hx * 0.72);
    for (a, c) in [(-hx, l0), (l1, r0), (r1, hx)] {
        base(&mut kit, Skin::ConcreteBlock, Shape::Box, Vec3::new(a, front, HALL_FLOOR), Vec3::new(c, front + 0.1, 1.0));
        base(&mut kit, b.wall, Shape::Box, Vec3::new(a, front, 1.0), Vec3::new(c, front + 0.1, eaves));
    }
    for (a, c, open) in [(l0, l1, 0.0), (r0, r1, 1.45)] {
        base(&mut kit, b.wall, Shape::Box, Vec3::new(a, front, 4.0), Vec3::new(c, front + 0.1, eaves));
        base(&mut kit, Skin::Aluminium, Shape::Shutter, Vec3::new(a, front + 0.02, HALL_FLOOR + open), Vec3::new(c, front + 0.08, 4.0));
        base(&mut kit, Skin::Concrete, Shape::Box, Vec3::new(a, front - 1.6, -0.3), Vec3::new(c, front - 0.1, HALL_FLOOR * 0.5));
    }
    if b.open {
        office(&mut kit, hx, hy, step, b.wall);
        racks(&mut kit, hx, hy, b.seed);
    } else {
        base(&mut kit, b.wall, Shape::Box, Vec3::new(-hx, hy, HALL_FLOOR), Vec3::new(-hx + step, hy + 0.1, eaves));
    }
    kit.parts
}

fn office(kit: &mut Kit, hx: f64, hy: f64, step: f64, wall: Skin) {
    let (w, d, h) = OFFICE;
    let (x0, x1, y0, y1) = (-hx, -hx + w, hy - d, hy);
    let mut put = |skin: Skin, shape: Shape, lo: Vec3, hi: Vec3| {
        kit.add(Role::Base, skin, shape, lo, hi, 700.0);
    };
    let f = HALL_FLOOR;
    // Outer wall with the window someone may wave from.
    put(Skin::ConcreteBlock, Shape::Box, Vec3::new(x0, y1, f), Vec3::new(x0 + step, y1 + 0.1, 1.0));
    put(wall, Shape::Box, Vec3::new(x0, y1, 1.0), Vec3::new(x0 + 1.6, y1 + 0.1, 2.3));
    put(Skin::Glass, Shape::Window, Vec3::new(x0 + 1.6, y1, 1.0), Vec3::new(x0 + 3.6, y1 + 0.1, 2.3));
    put(wall, Shape::Box, Vec3::new(x0 + 3.6, y1, 1.0), Vec3::new(x0 + step, y1 + 0.1, 2.3));
    put(wall, Shape::Box, Vec3::new(x0, y1, 2.3), Vec3::new(x0 + step, y1 + 0.1, 5.4));
    // Inner walls: a door to the hall, 0.9 m wide and shut.
    let t = 0.06;
    put(Skin::Board, Shape::Box, Vec3::new(x0, y0 - t, f), Vec3::new(x0 + 3.4, y0 + t, f + h));
    put(Skin::Board, Shape::Box, Vec3::new(x0 + 4.35, y0 - t, f), Vec3::new(x1, y0 + t, f + h));
    put(Skin::Board, Shape::Box, Vec3::new(x0 + 3.4, y0 - t, f + 2.05), Vec3::new(x0 + 4.35, y0 + t, f + h));
    put(Skin::Aluminium, Shape::Door, Vec3::new(x0 + 3.4, y0 - 0.03, f), Vec3::new(x0 + 4.35, y0 + 0.03, f + 2.05));
    put(Skin::Board, Shape::Box, Vec3::new(x1 - t, y0 + t, f), Vec3::new(x1 + t, y1, f + h));
    put(Skin::Plywood, Shape::Box, Vec3::new(x0, y0 - t, f + h), Vec3::new(x1 + t, y1, f + h + 0.1));
    for (x, y, w, d, h, skin) in [(1.0, 3.6, 1.4, 0.7, 0.72, Skin::FloorWood), (4.9, 3.6, 1.2, 0.7, 0.72, Skin::FloorWood), (0.35, 1.2, 0.45, 1.6, 1.8, Skin::Aluminium)] {
        put(skin, Shape::Box, Vec3::new(x0 + x - w * 0.5, y0 + y - d * 0.5, f), Vec3::new(x0 + x + w * 0.5, y0 + y + d * 0.5, f + h));
    }
}

/// Pallet racks in rows with aisles a small vehicle can use.
fn racks(kit: &mut Kit, hx: f64, hy: f64, seed: u64) {
    let mut rng = Rng::fork(seed, "racks");
    let f = HALL_FLOOR;
    for (row, y) in [-hy * 0.28, hy * 0.18].into_iter().enumerate() {
        let (x0, x1) = (-hx + if row == 1 { OFFICE.0 + 2.6 } else { 3.6 }, hx - 3.0);
        let bays = ((x1 - x0) / 2.6).floor() as i32;
        for i in 0..bays {
            let (a, c) = (x0 + i as f64 * 2.6, x0 + (i + 1) as f64 * 2.6);
            for x in [a, c - 0.08] {
                for s in [-0.5, 0.42] {
                    kit.add(Role::Base, Skin::Steel, Shape::Box, Vec3::new(x, y + s, f), Vec3::new(x + 0.08, y + s + 0.08, 3.6), 900.0);
                }
            }
            for z in [1.25, 2.45, 3.55] {
                kit.add(Role::Base, Skin::Steel, Shape::Box, Vec3::new(a, y - 0.5, z - 0.10), Vec3::new(c, y + 0.5, z), 300.0);
            }
            for z in [f, 1.25, 2.45] {
                let mut x = a + 0.15;
                while x < c - 0.9 {
                    let (w, h) = (rng.range(0.7, 1.05), rng.range(0.5, 1.0));
                    if rng.chance(0.82) {
                        kit.add(Role::Base, Skin::Goods, Shape::Box, Vec3::new(x, y - 0.42, z + 0.01), Vec3::new(x + w, y + 0.42, z + h), 250.0);
                    }
                    x += w + 0.12;
                }
            }
        }
    }
}
