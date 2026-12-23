//! A post-and-beam timber house on the Japanese 0.91 m module.

use super::parts::*;
use super::spec::{Building, Roof};
use crate::rng::Rng;
use hd_physics::{Pose, Quat, Vec3};

/// Half a tatami, the module of the whole frame.
pub const MODULE: f64 = 0.91;
const STUD: f64 = 0.0525;
/// Ground floor above ground.
pub const RAISED: f64 = 0.45;
pub const STOREY: f64 = 2.75;
const WALL: f64 = 0.045;
const PITCH: f64 = 0.42;

const TIMBER: f64 = 480.0;
const MORTAR: f64 = 620.0;
const PANE: f64 = 260.0;
const BOARD: f64 = 340.0;

struct Look {
    wall: Skin,
    roof: Skin,
    /// Of a square metre of roof 0.12 m thick, as a density.
    tile: f64,
}

/// `full` adds the frame, rooms and furniture that only matter if someone gets inside.
pub fn house(b: &Building, full: bool) -> Vec<Part> {
    let mut rng = Rng::fork(b.seed, "house");
    let mut kit = Kit::default();
    let nx = ((b.size.x / MODULE / 2.0).round() as i32).max(3) * 2;
    let ny = ((b.size.y / MODULE / 2.0).round() as i32).max(2) * 2;
    let look = Look { wall: b.wall, roof: b.skin, tile: if matches!(b.skin, Skin::SheetMetal | Skin::RustyMetal) { 140.0 } else { 480.0 } };
    let (hx, hy) = (nx as f64 * MODULE * 0.5, ny as f64 * MODULE * 0.5);

    foundation(&mut kit, hx, hy);
    // The upper floor often covers only part of the lower one.
    let inset = if b.floors > 1 && nx >= 8 { 2 } else { 0 };
    for level in 0..b.floors.min(2) as i32 {
        let shrink = if level > 0 { inset } else { 0 };
        let span = Span { x0: -hx, x1: hx - shrink as f64 * MODULE, y0: -hy, y1: hy, nx: nx - shrink, ny };
        let base = RAISED + level as f64 * STOREY;
        storey(&mut kit, &span, base, level, &look, full, &mut rng);
        if full {
            rooms(&mut kit, &span, base, &mut rng);
        }
    }
    let top = RAISED + b.floors.min(2) as f64 * STOREY;
    let main = Span { x0: -hx, x1: hx - inset as f64 * MODULE, y0: -hy, y1: hy, nx: nx - inset, ny };
    match b.roof {
        Roof::Flat => flat_roof(&mut kit, &main, top, &look),
        _ => gable_roof(&mut kit, &main, top, &look),
    }
    if inset > 0 {
        lean_to(&mut kit, hx - inset as f64 * MODULE, hx, -hy, hy, RAISED + STOREY, &look);
    }
    if b.floors > 1 {
        balcony(&mut kit, &main, RAISED + STOREY);
    }
    canopy(&mut kit, -hy, hx, &look);
    kit.parts
}

struct Span {
    x0: f64,
    x1: f64,
    y0: f64,
    y1: f64,
    nx: i32,
    ny: i32,
}

fn foundation(kit: &mut Kit, hx: f64, hy: f64) {
    let t = 0.075;
    let z = RAISED - 0.06;
    let mut rim = |lo: Vec3, hi: Vec3| {
        kit.add(Role::Base, Skin::Concrete, Shape::Box, lo, hi, 2400.0);
    };
    rim(Vec3::new(-hx - t, -hy - t, -0.5), Vec3::new(hx + t, -hy + t, z));
    rim(Vec3::new(-hx - t, hy - t, -0.5), Vec3::new(hx + t, hy + t, z));
    rim(Vec3::new(-hx - t, -hy + t, -0.5), Vec3::new(-hx + t, hy - t, z));
    rim(Vec3::new(hx - t, -hy + t, -0.5), Vec3::new(hx + t, hy - t, z));
    rim(Vec3::new(-hx + t, -hy + t, -0.5), Vec3::new(hx - t, hy - t, 0.05));
}

fn storey(kit: &mut Kit, s: &Span, base: f64, level: i32, look: &Look, full: bool, rng: &mut Rng) {
    let top = base + STOREY;
    let deck = if level == 0 { base - 0.06 } else { base - 0.04 };
    if full {
        // Floors in two-by-two panels, posts and beams on the same grid.
        for i in 0..s.nx / 2 {
            for j in 0..s.ny / 2 {
                let (x, y) = (s.x0 + i as f64 * 2.0 * MODULE, s.y0 + j as f64 * 2.0 * MODULE);
                let skin = if (i + j + level) % 3 == 0 { Skin::FloorWood } else { Skin::Tatami };
                kit.add(Role::Floor, skin, Shape::Box, Vec3::new(x + 0.005, y + 0.005, deck), Vec3::new(x + 2.0 * MODULE - 0.005, y + 2.0 * MODULE - 0.005, deck + 0.055), TIMBER);
            }
        }
        for i in 0..=s.nx / 2 {
            for j in 0..=s.ny / 2 {
                let (x, y) = (s.x0 + i as f64 * 2.0 * MODULE, s.y0 + j as f64 * 2.0 * MODULE);
                kit.add(Role::Post, Skin::Timber, Shape::Box, Vec3::new(x - STUD, y - STUD, base), Vec3::new(x + STUD, y + STUD, top - 0.25), TIMBER);
                if i < s.nx / 2 {
                    kit.add(Role::Beam, Skin::Timber, Shape::Box, Vec3::new(x + 0.003, y - STUD, top - 0.25), Vec3::new(x + 2.0 * MODULE - 0.003, y + STUD, top - 0.04), TIMBER);
                }
                if j < s.ny / 2 {
                    kit.add(
                        Role::Beam,
                        Skin::Timber,
                        Shape::Box,
                        Vec3::new(x - STUD, y + STUD + 0.003, top - 0.25),
                        Vec3::new(x + STUD, y + 2.0 * MODULE - STUD - 0.003, top - 0.04),
                        TIMBER,
                    );
                }
            }
        }
    } else {
        kit.add(Role::Floor, Skin::Board, Shape::Box, Vec3::new(s.x0, s.y0, top - 0.10), Vec3::new(s.x1, s.y1, top - 0.04), 60.0);
    }
    for side in 0..4 {
        facade(kit, s, side, base, top, level, look, rng);
    }
}

/// One outer wall: modules of plain wall, windows and the entrance.
fn facade(kit: &mut Kit, s: &Span, side: usize, base: f64, top: f64, level: i32, look: &Look, rng: &mut Rng) {
    let along_x = side < 2;
    let n = if along_x { s.nx } else { s.ny };
    let line = match side {
        0 => s.y0 - STUD - WALL,
        1 => s.y1 + STUD + WALL,
        2 => s.x0 - STUD - WALL,
        _ => s.x1 + STUD + WALL,
    };
    let start = if along_x { s.x0 } else { s.y0 };
    let ends = |i: i32, at: f64| {
        at + if i == 0 {
            -STUD - 2.0 * WALL
        } else if i == n {
            STUD + 2.0 * WALL
        } else {
            0.0
        }
    };
    let mut panel = |i: i32, j: i32, z0: f64, z1: f64, kind: u8| {
        // Corners overlap only on the long sides.
        let (mut a, mut b) = (start + i as f64 * MODULE, start + j as f64 * MODULE);
        if along_x {
            (a, b) = (ends(i, a), ends(j, b));
        } else {
            a += if i == 0 { -STUD } else { 0.0 };
            b += if j == n { STUD } else { 0.0 };
        }
        let gap = 0.002;
        let t = if kind == 0 { WALL } else { WALL * 0.8 };
        let (lo, hi) =
            if along_x { (Vec3::new(a + gap, line - t, z0), Vec3::new(b - gap, line + t, z1)) } else { (Vec3::new(line - t, a + gap, z0), Vec3::new(line + t, b - gap, z1)) };
        let (shape, skin, density) = match kind {
            0 => (Shape::Box, look.wall, MORTAR),
            1 => (Shape::Window, Skin::Glass, PANE),
            _ => (Shape::Door, Skin::Aluminium, PANE),
        };
        if kind == 0 || along_x {
            kit.add(Role::Wall, skin, shape, lo, hi, density);
        } else {
            // Windows and doors are drawn facing their local -y.
            let half = Vec3::new((hi.y - lo.y) * 0.5, t, (z1 - z0) * 0.5);
            kit.place(Role::Wall, skin, shape, half, yawed((lo + hi) * 0.5, std::f64::consts::FRAC_PI_2), density);
        }
    };
    let bottom = base - 0.06;
    let sunny = side == 1;
    let entrance = if side == 0 && level == 0 { (n / 2 - 1).max(1) } else { -1 };
    let mut i = 0;
    while i < n {
        if i == entrance {
            panel(i, i + 2, bottom, base + 2.05, 2);
            panel(i, i + 2, base + 2.05, top - 0.04, 0);
            i += 2;
            continue;
        }
        let corner = i == 0 || i == n - 1;
        let pair = !corner && i + 2 < n && i + 1 != entrance;
        let roll = rng.unit();
        if pair && roll < if sunny { 0.62 } else { 0.30 } {
            // Tall sliding windows to the garden, sills elsewhere.
            let sill = if sunny && level == 0 {
                bottom + 0.05
            } else if sunny {
                base + 0.55
            } else {
                base + 0.95
            };
            let head = base + 2.0;
            if sill > bottom + 0.1 {
                panel(i, i + 1, bottom, sill, 0);
                panel(i + 1, i + 2, bottom, sill, 0);
            }
            panel(i, i + 2, sill, head, 1);
            panel(i, i + 1, head, top - 0.04, 0);
            panel(i + 1, i + 2, head, top - 0.04, 0);
            i += 2;
        } else if !corner && roll > 0.80 {
            panel(i, i + 1, bottom, base + 1.2, 0);
            panel(i, i + 1, base + 1.2, base + 1.95, 1);
            panel(i, i + 1, base + 1.95, top - 0.04, 0);
            i += 1;
        } else {
            panel(i, i + 1, bottom, top - 0.04, 0);
            i += 1;
        }
    }
}

fn rooms(kit: &mut Kit, s: &Span, base: f64, rng: &mut Rng) {
    let head = base + STOREY - 0.26;
    let t = 0.03;
    let mid = (s.nx / 4) * 2;
    let x = s.x0 + mid as f64 * MODULE;
    let row = (s.ny / 4).max(1) * 2;
    let y = s.y0 + row as f64 * MODULE;
    for j in 0..s.ny / 2 {
        if j * 2 + 2 != row {
            let y0 = s.y0 + j as f64 * 2.0 * MODULE + STUD;
            kit.add(Role::Partition, Skin::Board, Shape::Box, Vec3::new(x - t, y0 + 0.01, base), Vec3::new(x + t, y0 + 2.0 * MODULE - 2.0 * STUD - 0.01, head), BOARD);
        }
    }
    for i in 0..s.nx / 2 {
        if i % 2 == 1 {
            let x0 = s.x0 + i as f64 * 2.0 * MODULE + STUD;
            kit.add(Role::Partition, Skin::Board, Shape::Box, Vec3::new(x0 + 0.01, y - t, base), Vec3::new(x0 + 2.0 * MODULE - 2.0 * STUD - 0.01, y + t, head), BOARD);
        }
    }
    // Heavy furniture: what survivable spaces form against.
    let mut item = |x: f64, y: f64, w: f64, d: f64, h: f64, skin: Skin, density: f64| {
        kit.add(Role::Furniture, skin, Shape::Box, Vec3::new(x - w * 0.5, y - d * 0.5, base + 0.002), Vec3::new(x + w * 0.5, y + d * 0.5, base + h), density);
    };
    let (w, e, n, f) = (s.x0 + 0.5, s.x1 - 0.5, s.y1 - 0.45, s.y0 + 0.45);
    item(w, f + 1.2, 0.45, 1.1, 1.75, Skin::Planks, 260.0);
    item(e, n - 1.0, 0.45, 0.9, 1.6, Skin::Planks, 240.0);
    item((s.x0 + x) * 0.5, y + 1.0, 1.0, 0.7, 0.38, Skin::FloorWood, 220.0);
    item(x + 1.4, f, 0.62, 0.62, 1.7, Skin::Aluminium, 160.0);
    item(x + 2.2, f, 0.9, 0.55, 0.82, Skin::Aluminium, 150.0);
    if rng.chance(0.6) {
        item(e - 1.0, f + 1.0, 1.4, 0.75, 0.42, Skin::Fabric, 110.0);
    }
    item((s.x0 + x) * 0.5, n - 0.6, 1.0, 2.0, 0.12, Skin::Fabric, 60.0);
}

fn gable_roof(kit: &mut Kit, s: &Span, top: f64, look: &Look) {
    let (over_x, over_y, thick) = (0.45, 0.65, 0.06);
    let (cx, cy) = ((s.x0 + s.x1) * 0.5, (s.y0 + s.y1) * 0.5);
    let half_y = (s.y1 - s.y0) * 0.5;
    let rise = half_y * PITCH;
    let angle = PITCH.atan();
    let run = half_y + over_y;
    let slope = run / angle.cos();
    let columns = (s.nx / 2).max(3);
    let (x0, x1) = (s.x0 - over_x, s.x1 + over_x);
    let width = (x1 - x0) / columns as f64;
    for side in [-1.0, 1.0] {
        let q = Quat::from_rotation_x(if side < 0.0 { angle } else { -angle }) * Quat::from_rotation_z(if side < 0.0 { 0.0 } else { std::f64::consts::PI });
        for c in 0..columns {
            for r in 0..2 {
                // r = 0 is the eave, 1 the ridge.
                let up = slope * (r as f64 + 0.5) / 2.0;
                let y = cy + side * (run - up * angle.cos());
                let z = top + rise - (run - up * angle.cos()) * PITCH + thick / angle.cos();
                let pose = Pose::new(Vec3::new(x0 + width * (c as f64 + 0.5), y, z), q);
                kit.place(Role::Roof, look.roof, Shape::Box, Vec3::new(width * 0.5 - 0.002, slope * 0.25 - 0.002, thick), pose, look.tile);
            }
        }
    }
    for c in 0..columns {
        let x = x0 + width * (c as f64 + 0.5);
        let z = top + rise + 2.0 * thick / angle.cos();
        kit.add(Role::Roof, look.roof, Shape::Box, Vec3::new(x - width * 0.5 + 0.002, cy - 0.13, z - 0.06), Vec3::new(x + width * 0.5 - 0.002, cy + 0.13, z + 0.14), 700.0);
    }
    for x in [s.x0 - STUD - WALL, s.x1 + STUD + WALL] {
        let half = Vec3::new(half_y + STUD + 2.0 * WALL, WALL, rise * 0.5);
        kit.place(Role::Wall, look.wall, Shape::Gable, half, yawed(Vec3::new(x, cy, top - 0.04 + rise * 0.5), std::f64::consts::FRAC_PI_2), 500.0);
    }
    // Purlin posts carry the ridge.
    for c in 0..=columns / 2 {
        let x = s.x0 + (s.x1 - s.x0) * c as f64 / (columns / 2) as f64;
        let x = x.clamp(s.x0 + 0.1, s.x1 - 0.1);
        kit.add(Role::Beam, Skin::Timber, Shape::Box, Vec3::new(x - STUD, cy - STUD, top - 0.04), Vec3::new(x + STUD, cy + STUD, top + rise - 0.06), TIMBER);
    }
    let _ = cx;
}

fn flat_roof(kit: &mut Kit, s: &Span, top: f64, look: &Look) {
    kit.add(Role::Roof, look.roof, Shape::Box, Vec3::new(s.x0 - 0.3, s.y0 - 0.3, top - 0.03), Vec3::new(s.x1 + 0.3, s.y1 + 0.3, top + 0.15), look.tile);
}

/// The single-pitch roof over a ground-floor extension.
fn lean_to(kit: &mut Kit, x0: f64, x1: f64, y0: f64, y1: f64, top: f64, look: &Look) {
    let pitch = 0.30_f64;
    let angle = pitch.atan();
    let run = x1 - x0 + 0.55;
    let slope = run / angle.cos();
    let rows = 4;
    let width = (y1 - y0 + 0.7) / rows as f64;
    for r in 0..rows {
        let y = y0 - 0.35 + width * (r as f64 + 0.5);
        let mid = Vec3::new(x0 + run * 0.5 + STUD + WALL * 2.0, y, top + (x1 - x0) * pitch - run * 0.5 * pitch + 0.08);
        let q = Quat::from_rotation_y(angle) * Quat::from_rotation_z(std::f64::consts::FRAC_PI_2);
        kit.place(Role::Roof, look.roof, Shape::Box, Vec3::new(width * 0.5 - 0.002, slope * 0.5, 0.05), Pose::new(mid, q), look.tile);
    }
    // Close the wedge between wall head and roof on both ends.
    let rise = (x1 - x0) * pitch;
    for y in [y0 - STUD - WALL, y1 + STUD + WALL] {
        kit.add(Role::Wall, look.wall, Shape::Box, Vec3::new(x0 + 0.06, y - WALL, top - 0.04), Vec3::new(x0 + (x1 - x0) * 0.55, y + WALL, top - 0.04 + rise * 0.42), 420.0);
    }
}

fn balcony(kit: &mut Kit, s: &Span, base: f64) {
    let (x0, x1) = (s.x0 + 2.0 * MODULE, s.x0 + (s.nx as f64 - 1.0).min(6.0) * MODULE);
    let (y0, y1) = (s.y1 + STUD + 2.0 * WALL + 0.01, s.y1 + 1.15);
    kit.add(Role::Beam, Skin::Aluminium, Shape::Box, Vec3::new(x0, y0, base - 0.12), Vec3::new(x1, y1, base - 0.04), 300.0);
    kit.add(Role::Wall, Skin::Aluminium, Shape::Railing, Vec3::new(x0, y1 - 0.05, base - 0.04), Vec3::new(x1, y1, base + 1.05), 60.0);
    for x in [x0, x1 - 0.05] {
        let half = Vec3::new((y1 - y0) * 0.5 - 0.03, 0.025, 0.545);
        kit.place(Role::Wall, Skin::Aluminium, Shape::Railing, half, yawed(Vec3::new(x + 0.025, (y0 + y1) * 0.5 - 0.03, base + 0.505), std::f64::consts::FRAC_PI_2), 60.0);
    }
}

/// A small roof over the entrance.
fn canopy(kit: &mut Kit, front: f64, hx: f64, look: &Look) {
    let n = (hx * 2.0 / MODULE).round() as i32;
    let x = -hx + ((n / 2 - 1).max(1) as f64 + 1.0) * MODULE;
    let y = front - STUD - 2.0 * WALL;
    let q = Quat::from_rotation_x(0.26);
    kit.place(Role::Roof, look.roof, Shape::Box, Vec3::new(1.25, 0.55, 0.04), Pose::new(Vec3::new(x, y - 0.50, RAISED + 2.42), q), look.tile);
}
