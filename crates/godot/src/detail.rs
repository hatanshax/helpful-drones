//! Small things on buildings that vehicles never touch: gutters, trims, door leaves, vents, bars of railings.

use hd_sim::physics::{Pose, Vec3};
use hd_sim::site::{Kind, Part, Role, Shape, Skin, Standing};
use hd_sim::{Rng, site::house};

/// Finishes that only exist on screen, numbered after the last [`Skin`].
#[derive(Clone, Copy, PartialEq)]
pub enum Finish {
    Skin(Skin),
    Paint,
    Shutter,
}

impl Finish {
    pub fn layer(self) -> f32 {
        match self {
            Self::Skin(s) => s as u8 as f32,
            Self::Paint => Skin::ALL.len() as f32,
            Self::Shutter => Skin::ALL.len() as f32 + 1.0,
        }
    }
}

pub type Tint = [f32; 3];
pub const PLAIN: Tint = [1.0; 3];
const BROWN: Tint = [0.10, 0.065, 0.045];
const WHITE: Tint = [0.80, 0.79, 0.76];
const BLACK: Tint = [0.03, 0.03, 0.035];
const SILVER: Tint = [0.55, 0.56, 0.57];

/// How a piece meets its neighbours.
#[derive(Clone, Copy, PartialEq)]
pub enum Fit {
    /// A thing by itself, with worn edges.
    Single = 0,
    /// One panel of a larger surface: no edges to be seen.
    Joined = 1,
    /// Come down with the rest and covered in its dust.
    Fallen = 2,
}

/// One drawn piece: a unit shape with half sizes.
#[derive(Clone, Copy)]
pub struct Piece {
    pub shape: Shape,
    pub finish: Finish,
    pub tint: Tint,
    pub half: Vec3,
    pub pose: Pose,
    pub fit: Fit,
}

impl Piece {
    pub fn new(shape: Shape, finish: Finish, tint: Tint, half: Vec3) -> Self {
        Self { shape, finish, tint, half, pose: Pose::IDENTITY, fit: Fit::Single }
    }
    pub fn at(self, pose: Pose) -> Self {
        Self { pose, ..self }
    }
    pub fn fit(self, fit: Fit) -> Self {
        Self { fit, ..self }
    }
    /// Too thin or small to be seen from afar.
    pub fn is_fine(&self) -> bool {
        let mut h = self.half.to_array();
        h.sort_by(f64::total_cmp);
        h[1] < 0.055 || h[2] < 0.16
    }
}

fn bit(finish: Finish, tint: Tint, half: [f64; 3], at: Vec3) -> Piece {
    Piece::new(Shape::Box, finish, tint, Vec3::from(half)).at(Pose::at(at))
}

/// Paint for finishes that come in neutral grey.
fn colour(skin: Skin, rng: &mut Rng) -> Option<Tint> {
    let list: &[Tint] = match skin {
        Skin::Cladding => &[[0.92, 0.89, 0.82], [0.70, 0.67, 0.61], [0.82, 0.74, 0.62], [0.56, 0.60, 0.63], [0.98, 0.97, 0.94], [0.52, 0.44, 0.38]],
        Skin::SheetMetal => &[[0.24, 0.34, 0.44], [0.21, 0.33, 0.27], [0.36, 0.20, 0.155], [0.52, 0.54, 0.55], [0.30, 0.285, 0.28]],
        Skin::FacadeTile => &[[0.86, 0.70, 0.56], [0.72, 0.55, 0.45], [0.94, 0.91, 0.85], [0.78, 0.76, 0.70]],
        _ => return None,
    };
    Some(list[((rng.unit() * list.len() as f64) as usize).min(list.len() - 1)])
}

/// Everything to draw for one building, part by part, as it stands or lies now.
pub fn building(b: &Standing) -> Vec<Piece> {
    let mut rng = Rng::fork(b.spec.seed, "tint");
    let shade = rng.range(0.90, 1.04) as f32;
    let warm = rng.range(-0.02, 0.02) as f32;
    let plain: Tint = [shade + warm, shade, shade - warm];
    let wall = colour(b.spec.wall, &mut rng).unwrap_or(plain);
    let roof = colour(b.spec.skin, &mut rng).unwrap_or(PLAIN);
    let trim = if rng.chance(0.55) { BROWN } else { WHITE };
    let sash = if rng.chance(0.4) { BROWN } else { SILVER };
    let mut out = Vec::with_capacity(b.parts.len() * 2);
    let intact = b.ruin.is_none();
    let fit = if intact { Fit::Joined } else { Fit::Fallen };
    for (i, p) in b.parts.iter().enumerate() {
        let pose = b.pose_now(i);
        if let Some(r) = &b.ruin
            && hd_sim::site::collapse::shattered(p, &p.pose, &r[i])
        {
            continue;
        }
        let mut add = |piece: Piece| out.push(Piece { fit: if intact { piece.fit } else { fit }, ..piece.at(pose.then(&piece.pose)) });
        match p.shape {
            Shape::Railing => railing(p.half, if p.skin == Skin::Aluminium { SILVER } else { PLAIN }).into_iter().for_each(&mut add),
            Shape::Shutter => add(Piece::new(Shape::Box, Finish::Shutter, [0.72, 0.74, 0.74], p.half)),
            Shape::Door if b.spec.kind == Kind::House => door(p.half, trim, &mut rng.clone()).into_iter().for_each(&mut add),
            _ => {
                let tint = match p.role {
                    _ if p.shape == Shape::Window => {
                        if b.spec.kind == Kind::House {
                            sash
                        } else {
                            SILVER
                        }
                    }
                    Role::Wall if p.skin == b.spec.wall => wall,
                    Role::Roof if p.skin == b.spec.skin => roof,
                    _ => PLAIN,
                };
                let joined = matches!(p.role, Role::Wall | Role::Roof | Role::Floor) && p.half.max_element() > 0.3;
                add(Piece::new(p.shape, Finish::Skin(p.skin), tint, p.half).fit(if joined { fit } else { Fit::Single }));
            }
        }
        if b.spec.kind == Kind::House && p.role == Role::Roof && p.half.y > 0.6 {
            eaves(b, i, trim).into_iter().for_each(&mut add);
        }
    }
    if intact {
        match b.spec.kind {
            Kind::House => around_house(b, trim, &mut out),
            Kind::Block => around_block(b, &mut out),
            Kind::Hall => {}
        }
    }
    out
}

/// Posts, two rails and upright bars.
pub fn railing(h: Vec3, tint: Tint) -> Vec<Piece> {
    let metal = Finish::Paint;
    let mut out = vec![
        bit(metal, tint, [h.x, 0.024, 0.022], Vec3::new(0.0, 0.0, h.z - 0.022)),
        bit(metal, tint, [h.x, 0.016, 0.016], Vec3::new(0.0, 0.0, -h.z + 0.10)),
        bit(metal, tint, [0.022, 0.022, h.z], Vec3::new(-h.x + 0.022, 0.0, 0.0)),
        bit(metal, tint, [0.022, 0.022, h.z], Vec3::new(h.x - 0.022, 0.0, 0.0)),
    ];
    let n = (h.x * 2.0 / 0.125).floor().max(1.0);
    for i in 1..n as usize {
        let x = -h.x + h.x * 2.0 * i as f64 / n;
        out.push(bit(metal, tint, [0.008, 0.008, h.z - 0.06], Vec3::new(x, 0.0, 0.04)));
    }
    out
}

/// A Japanese front door: aluminium frame, panelled leaf, a tall narrow pane and a bar handle.
fn door(h: Vec3, trim: Tint, rng: &mut Rng) -> Vec<Piece> {
    let leaf: Tint = *[[0.16, 0.09, 0.055], [0.09, 0.10, 0.11], [0.23, 0.15, 0.09], [0.12, 0.14, 0.13]].get((rng.unit() * 4.0) as usize).unwrap_or(&trim);
    let paint = Finish::Paint;
    let frame = 0.05;
    let split = h.x * 0.30;
    let mut out = vec![
        bit(paint, trim, [frame * 0.5, h.y + 0.02, h.z], Vec3::new(-h.x + frame * 0.5, 0.0, 0.0)),
        bit(paint, trim, [frame * 0.5, h.y + 0.02, h.z], Vec3::new(h.x - frame * 0.5, 0.0, 0.0)),
        bit(paint, trim, [frame * 0.5, h.y + 0.02, h.z], Vec3::new(split, 0.0, 0.0)),
        bit(paint, trim, [h.x, h.y + 0.02, frame * 0.5], Vec3::new(0.0, 0.0, h.z - frame * 0.5)),
        bit(paint, SILVER, [h.x, h.y + 0.05, 0.02], Vec3::new(0.0, 0.0, -h.z + 0.02)),
        // The leaf, with raised panels.
        bit(paint, leaf, [(split + h.x) * 0.5 - frame, h.y * 0.5, h.z - frame], Vec3::new((split - h.x) * 0.5, 0.01, 0.0)),
        bit(paint, SILVER, [0.012, 0.012, 0.22], Vec3::new(split - 0.13, -h.y * 0.5 - 0.05, 0.05)),
        bit(paint, SILVER, [0.012, 0.03, 0.012], Vec3::new(split - 0.13, -h.y * 0.5 - 0.02, 0.24)),
        bit(paint, SILVER, [0.012, 0.03, 0.012], Vec3::new(split - 0.13, -h.y * 0.5 - 0.02, -0.14)),
    ];
    for k in 0..4 {
        let z = -h.z + 0.28 + k as f64 * (h.z * 2.0 - 0.4) / 4.0;
        out.push(bit(paint, leaf, [(split + h.x) * 0.5 - 0.16, h.y * 0.5 + 0.012, (h.z * 2.0 - 0.4) / 8.0 - 0.03], Vec3::new((split - h.x) * 0.5, 0.01, z + 0.12)));
    }
    let side = Vec3::new((split + h.x) * 0.5, 0.0, 0.0);
    out.push(Piece::new(Shape::Box, Finish::Skin(Skin::Glass), [0.55, 0.58, 0.58], Vec3::new((h.x - split) * 0.5 - frame * 0.5, 0.01, h.z - frame)).at(Pose::at(side)));
    out
}

/// Gutter, fascia and verge boards on the slope panels that end the roof.
fn eaves(b: &Standing, i: usize, trim: Tint) -> Vec<Piece> {
    let p = &b.parts[i];
    let mut out = Vec::new();
    let same = |o: &Part| o.role == Role::Roof && o.half.y > 0.6 && o.pose.q.dot(p.pose.q).abs() > 0.9999;
    let (mut lowest, mut first, mut last) = (true, true, true);
    let side = p.pose.q * Vec3::X;
    for o in b.parts.iter().filter(|o| same(o)) {
        lowest &= o.pose.p.z > p.pose.p.z - 0.3;
        let along = (o.pose.p - p.pose.p).dot(side);
        first &= along > -0.3;
        last &= along < 0.3;
    }
    let paint = Finish::Paint;
    // The entrance canopy is thinner than any roof.
    let gutter = p.half.z > 0.045;
    if lowest {
        out.push(bit(paint, trim, [p.half.x + 0.002, 0.012, p.half.z + 0.05], Vec3::new(0.0, -p.half.y - 0.012, -0.05)));
        if gutter {
            out.push(bit(paint, trim, [p.half.x + 0.002, 0.052, 0.036], Vec3::new(0.0, -p.half.y - 0.076, -0.048)));
        }
    }
    for (end, on) in [(-1.0, first), (1.0, last)] {
        if on {
            out.push(bit(paint, trim, [0.014, p.half.y, p.half.z + 0.055], Vec3::new(end * (p.half.x + 0.014), 0.0, -0.045)));
        }
    }
    // Boarded underside.
    out.push(bit(paint, [0.62, 0.58, 0.52], [p.half.x, p.half.y, 0.006], Vec3::new(0.0, 0.0, -p.half.z - 0.006)));
    out
}

fn around_house(b: &Standing, trim: Tint, out: &mut Vec<Piece>) {
    let mut add = |mut p: Piece| {
        p.pose = b.frame.then(&p.pose);
        out.push(p);
    };
    let (hx, hy) = (b.spec.size.x * 0.5, b.spec.size.y * 0.5);
    let face = 0.0525 + 0.09;
    let paint = Finish::Paint;
    // A band where the storeys meet, and one at the foot of the wall.
    let mut belts = vec![(house::RAISED - 0.055, 0.02, 0.018)];
    if b.spec.floors > 1 {
        belts.push((house::RAISED + house::STOREY - 0.05, 0.075, 0.016));
    }
    for (k, (z, h, t)) in belts.into_iter().enumerate() {
        for s in [-1.0, 1.0] {
            add(bit(paint, trim, [hx + face + t, t, h], Vec3::new(0.0, s * (hy + face), z)));
            // The right-hand wall steps back above the extension.
            if s < 0.0 || k == 0 {
                add(bit(paint, trim, [t, hy + face, h], Vec3::new(s * (hx + face), 0.0, z)));
            }
        }
    }
    // Foundation vents.
    for s in [-1.0, 1.0] {
        let n = (hx / 1.4) as i32;
        for i in 0..n {
            let x = -hx + (i as f64 + 0.5) * 2.0 * hx / n as f64;
            add(bit(paint, BLACK, [0.16, 0.012, 0.055], Vec3::new(x, s * (hy + 0.075), 0.24)));
        }
    }
    // Downpipes at the corners under the main eaves.
    let top = house::RAISED + b.spec.floors.min(2) as f64 * house::STOREY;
    for (sx, sy) in [(-1.0, -1.0), (-1.0, 1.0)] {
        add(bit(paint, trim, [0.026, 0.026, (top - 0.35) * 0.5], Vec3::new(sx * (hx + face - 0.12), sy * (hy + face + 0.05), (top - 0.35) * 0.5)));
        for z in [0.9, 2.4, 4.4] {
            if z < top - 0.5 {
                add(bit(paint, trim, [0.034, 0.05, 0.012], Vec3::new(sx * (hx + face - 0.12), sy * (hy + face + 0.02), z)));
            }
        }
    }
    // Two steps at the entrance, under the canopy.
    let n = (hx * 2.0 / house::MODULE).round() as i32;
    let x = -hx + ((n / 2 - 1).max(1) as f64 + 1.0) * house::MODULE;
    let stone = Finish::Skin(Skin::Concrete);
    add(bit(stone, PLAIN, [1.15, 0.45, 0.19], Vec3::new(x, -hy - face - 0.45, 0.13)));
    add(bit(stone, PLAIN, [0.95, 0.17, 0.10], Vec3::new(x, -hy - face - 1.05, 0.05)));
    // Letter box and lamp.
    add(bit(paint, [0.14, 0.14, 0.15], [0.15, 0.06, 0.09], Vec3::new(x + 1.25, -hy - face - 0.06, 1.35)));
    add(bit(paint, WHITE, [0.06, 0.06, 0.09], Vec3::new(x + 1.12, -hy - face - 0.06, 2.15)));
}

fn around_block(b: &Standing, out: &mut Vec<Piece>) {
    let mut add = |mut p: Piece| {
        p.pose = b.frame.then(&p.pose);
        out.push(p);
    };
    let (hx, hy) = (b.spec.size.x * 0.5, b.spec.size.y * 0.5);
    let top = b.spec.floors.max(1) as f64 * 3.4 + 0.3;
    // Rainwater pipes, and a cap on the parapet.
    let mut x = -hx + 0.18;
    while x < hx {
        for s in [-1.0, 1.0] {
            add(bit(Finish::Paint, [0.62, 0.62, 0.58], [0.045, 0.045, top * 0.5], Vec3::new(x, s * (hy + 0.05), top * 0.5)));
        }
        x += 10.8;
    }
    for s in [-1.0, 1.0] {
        add(bit(Finish::Paint, SILVER, [hx + 0.16, 0.13, 0.018], Vec3::new(0.0, s * (hy + 0.02), top + 1.018)));
        add(bit(Finish::Paint, SILVER, [0.13, hy, 0.018], Vec3::new(s * (hx + 0.02), 0.0, top + 1.018)));
    }
}
