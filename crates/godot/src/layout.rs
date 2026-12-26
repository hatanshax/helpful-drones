//! Everything that stays put, sorted into batches of equal meshes per stretch of town.

use crate::axes;
use crate::detail::{self, Finish, Fit, PLAIN, Piece, Tint};
use crate::rubble;
use half::f16;
use hd_sim::physics::{Pose, Quat, Terrain, Vec2, Vec3};
use hd_sim::site::props::{POLE, SAG, WIRE};
use hd_sim::site::spec::{Bridge, Prop, Road};
use hd_sim::site::{self, Shape, Site, Skin, Standing, fence};
use hd_sim::{Rng, Sim, Surface};
use std::collections::BTreeMap;
use std::f64::consts::FRAC_PI_2;

/// Side of the squares into which batches are cut, so that what is out of sight costs nothing.
const TILE: f64 = 80.0;
/// The same for models that come in several levels of detail: the smaller, the fewer are drawn at a level too rich for them.
const PLOT: f64 = 26.0;
/// Road picture, metres per texel.
pub const FINE: f64 = 0.5;

/// Instances of one mesh: a 3x4 matrix, a tint with a random number, and four numbers for the shader each.
pub struct Batch {
    pub name: String,
    pub data: Vec<f32>,
    pub lo: Vec3,
    pub hi: Vec3,
}

pub const STRIDE: usize = 20;

#[derive(Default)]
struct Sorter {
    batches: BTreeMap<(String, i32, i32, i32), Batch>,
}

impl Sorter {
    #[allow(clippy::too_many_arguments)]
    fn add(&mut self, name: &str, tile: f64, pose: &Pose, half: Vec3, reach: f64, tint: Tint, extra: [f32; 4], random: f32) {
        let key = (name.to_string(), tile as i32, (pose.p.x / tile).floor() as i32, (pose.p.y / tile).floor() as i32);
        let b = self.batches.entry(key).or_insert_with(|| Batch { name: name.into(), data: Vec::new(), lo: Vec3::INFINITY, hi: Vec3::NEG_INFINITY });
        axes::matrix(&mut b.data, pose, half);
        b.data.extend([tint[0], tint[1], tint[2], random]);
        b.data.extend(extra);
        (b.lo, b.hi) = (b.lo.min(pose.p - reach), b.hi.max(pose.p + reach));
    }

    /// `foot` is the height of the ground a wall rises from, for splashes and moss.
    fn piece(&mut self, p: &Piece, foot: f64, random: f32) {
        let name = match p.shape {
            Shape::Gable => "gable",
            // Whoever can look into a building must be able to look through its windows.
            Shape::Window if p.fit == Fit::Joined => "window",
            Shape::Window => "pane",
            _ if p.is_fine() => "fine",
            _ => "box",
        };
        self.add(name, TILE, &p.pose, p.half, p.half.length(), p.tint, [p.finish.layer(), foot as f32, p.fit as u8 as f32, 0.0], random);
    }

    fn model(&mut self, name: &str, tile: f64, pose: &Pose, scale: f64, reach: f64, rng: &mut Rng) {
        let tint = [rng.unit() as f32, rng.unit() as f32, rng.unit() as f32];
        self.add(name, tile, pose, Vec3::splat(scale), reach * scale, tint, [0.0; 4], rng.unit() as f32);
    }
}

/// Triangles with positions, normals and two numbers per corner.
#[derive(Default)]
pub struct Strip {
    pub at: Vec<Vec3>,
    pub normal: Vec<Vec3>,
    pub uv: Vec<Vec2>,
}

impl Strip {
    /// Corners go round counter-clockwise as seen from the front, which the display winds the other way.
    fn quad(&mut self, corners: [Vec3; 4], normals: [Vec3; 4], uv: [Vec2; 4]) {
        for i in [0, 2, 1, 0, 3, 2] {
            self.at.push(corners[i]);
            self.normal.push(normals[i]);
            self.uv.push(uv[i]);
        }
    }
}

pub struct Layout {
    pub batches: Vec<Batch>,
    /// Per half metre: metres to the road edge, place across the lane (-1 in a yard, where nobody keeps to one), dust from
    /// ruins, and what runs there: nothing, a farm track, a buried road or a clear one.
    pub paint: Vec<[f16; 4]>,
    pub fine: [usize; 2],
    /// How much of the sky trees take, per cell of the ground.
    pub woods: Vec<u8>,
    /// Trees as they stood before the disaster: for the map.
    pub grown: Vec<u8>,
    /// Road markings; uv is metres along and across.
    pub marks: Strip,
    /// Wires as ribbons a shader turns to the viewer: normal is the direction, uv the side and radius.
    pub wires: Strip,
}

impl Layout {
    pub fn of(s: &Sim) -> Self {
        let (spec, ground) = (&s.site.spec, &s.site.now);
        let mut sorter = Sorter::default();
        for b in &s.site.buildings {
            let mut rng = Rng::fork(b.spec.seed, "piece");
            for mut p in detail::building(b) {
                if b.spec.open && p.shape == Shape::Window {
                    p.fit = Fit::Single;
                }
                sorter.piece(&p, b.frame.p.z, rng.unit() as f32);
            }
        }
        let mut rng = Rng::new(3);
        for p in rubble::around(s) {
            sorter.piece(&p, -100.0, rng.unit() as f32);
        }
        for f in &spec.fences {
            for part in fence(f, ground) {
                let foot = part.pose.p.z - part.half.z + 0.3;
                for mut p in wall(&part) {
                    p.pose = part.pose.then(&p.pose);
                    sorter.piece(&p, foot, rng.unit() as f32);
                }
            }
        }
        for b in &spec.bridges {
            for p in bridge(b, ground) {
                sorter.piece(&p, -100.0, rng.unit() as f32);
            }
        }
        for g in &spec.galleries {
            let blocks = g.blocks();
            for (i, (pose, half)) in blocks.iter().enumerate() {
                let tint = if i + 1 < blocks.len() { PLAIN } else { [0.0; 3] };
                sorter.piece(&Piece::new(Shape::Box, Finish::Skin(Skin::Concrete), tint, *half).at(*pose).fit(Fit::Joined), g.level, rng.unit() as f32);
            }
        }
        for t in &spec.tunnels {
            for (pose, half) in t.blocks() {
                sorter.piece(&Piece::new(Shape::Box, Finish::Skin(Skin::Concrete), PLAIN, half).at(pose).fit(Fit::Joined), t.level, rng.unit() as f32);
            }
        }
        for s in &spec.slabs {
            let foot = ground.height(s.at.x, s.at.y);
            sorter.piece(&Piece::new(Shape::Box, Finish::Skin(s.skin), PLAIN, s.size * 0.5).at(s.pose()).fit(Fit::Joined), foot, rng.unit() as f32);
        }
        let tree = |sorter: &mut Sorter, species: &str, tile: f64, at: Vec3, scale: f64, yaw: f64, rng: &mut Rng| {
            let (_, trunk, _, crown) = site::props::tree_size(species);
            sorter.model(species, tile, &Pose::new(at - Vec3::Z * 0.05, Quat::from_rotation_z(yaw.to_radians())), scale, trunk + crown, rng);
        };
        for (species, list) in &spec.trees {
            for t in list {
                tree(&mut sorter, species, PLOT, Vec3::new(t[0], t[1], ground.height(t[0], t[1])), t[2], t[3], &mut rng);
            }
        }
        if let Some(far) = &spec.far {
            for (species, list) in &far.trees {
                for t in list {
                    tree(&mut sorter, species, TILE, Vec3::new(t[0], t[1], t[2]), t[3], t[4], &mut rng);
                }
            }
            for h in &far.houses {
                let b = Standing {
                    frame: Pose::new(h.building.at.extend(h.z), Quat::from_rotation_z(h.building.yaw.to_radians())),
                    parts: site::build(&h.building),
                    spec: h.building.clone(),
                    ruin: None,
                };
                for p in detail::building(&b) {
                    sorter.piece(&p, h.z, rng.unit() as f32);
                }
            }
        }
        for p in &spec.poles {
            let pose = Pose::new(p.at.extend(ground.height(p.at.x, p.at.y)), Quat::from_rotation_z(p.yaw.to_radians()));
            sorter.model("pole", PLOT, &pose, 1.0, POLE, &mut rng);
            if p.lamp {
                sorter.model("pole_lamp", PLOT, &pose, 1.0, POLE, &mut rng);
            }
            if p.transformer {
                sorter.model("pole_transformer", PLOT, &pose, 1.0, POLE, &mut rng);
            }
        }
        for p in spec.props.iter().chain(&s.scenario.props) {
            prop(&mut sorter, p, &s.site, &mut rng);
        }
        let (paint, fine) = paint(s);
        Self {
            batches: sorter.batches.into_values().collect(),
            paint,
            fine,
            woods: woods(&spec.grid, &spec.trees),
            grown: woods(&spec.grid, &s.site.grown),
            marks: marks(s),
            wires: wires(s),
        }
    }

    /// Only what came down since the mission began.
    pub fn debris(s: &Sim) -> Vec<Batch> {
        let (mut sorter, mut rng) = (Sorter::default(), Rng::new(9));
        s.debris.iter().for_each(|p| prop(&mut sorter, p, &s.site, &mut rng));
        sorter.batches.into_values().collect()
    }
}

fn prop(sorter: &mut Sorter, p: &Prop, at: &Site, rng: &mut Rng) {
    let pose = site::props::place(p, &at.now, at.sea);
    match site::props::fallen(&p.kind) {
        // The model stands upright.
        Some(species) => {
            let (r, trunk, _, crown) = site::props::tree_size(species);
            let turn = pose.q * Quat::from_rotation_y(FRAC_PI_2) * Quat::from_rotation_z(p.yaw);
            sorter.model(&p.kind, PLOT, &Pose::new(pose.p + pose.q * Vec3::Z * r, turn), p.scale, trunk + crown, rng);
        }
        None => sorter.model(&p.kind, PLOT, &pose, p.scale, 6.0, rng),
    }
}

/// A garden wall panel with its coping, or a light railing.
fn wall(part: &hd_sim::site::Part) -> Vec<Piece> {
    if part.shape == Shape::Railing {
        return detail::railing(part.half, [0.42, 0.40, 0.38]);
    }
    let h = part.half;
    let body = Piece::new(Shape::Box, Finish::Skin(part.skin), PLAIN, h).fit(Fit::Joined);
    let cap = Piece::new(Shape::Box, Finish::Skin(Skin::Concrete), PLAIN, Vec3::new(h.x, h.y + 0.02, 0.03)).at(Pose::at(Vec3::Z * (h.z + 0.02)));
    vec![body, cap]
}

fn bridge(b: &Bridge, ground: &Terrain) -> Vec<Piece> {
    let d = b.ends[1] - b.ends[0];
    let turn = Quat::from_rotation_z(d.y.atan2(d.x));
    let mid = ((b.ends[0] + b.ends[1]) * 0.5).extend(b.level);
    let (long, wide) = (d.length() * 0.5, b.width * 0.5);
    let mut out = Vec::new();
    let mut put = |skin: Skin, tint: Tint, half: Vec3, at: Vec3| {
        out.push(Piece::new(Shape::Box, Finish::Skin(skin), tint, half).at(Pose::new(mid + turn * at, turn)).fit(Fit::Joined));
    };
    let n = (long / 3.0).round() as i32;
    for i in 0..n {
        let x = -long + (i as f64 + 0.5) * 2.0 * long / n as f64;
        let half = long / n as f64;
        put(Skin::Bitumen, [0.9, 0.9, 0.92], Vec3::new(half, wide - 0.35, 0.04), Vec3::new(x, 0.0, -0.04));
        put(Skin::Concrete, PLAIN, Vec3::new(half, wide, 0.14), Vec3::new(x, 0.0, -0.22));
        for y in [-0.75, -0.25, 0.25, 0.75] {
            put(Skin::Concrete, [0.85; 3], Vec3::new(half, 0.18, 0.34), Vec3::new(x, y * wide, -0.70));
        }
        for s in [-1.0, 1.0] {
            put(Skin::Concrete, PLAIN, Vec3::new(half - 0.004, 0.12, 0.40), Vec3::new(x, s * (wide - 0.12), 0.40));
            put(Skin::Aluminium, PLAIN, Vec3::new(half, 0.035, 0.035), Vec3::new(x, s * (wide - 0.12), 1.06));
            put(Skin::Aluminium, PLAIN, Vec3::new(0.03, 0.03, 0.13), Vec3::new(x, s * (wide - 0.12), 0.93));
        }
    }
    for at in b.piers.iter().map(|t| b.ends[0] + d.normalize() * *t) {
        let foot = ground.height(at.x, at.y) - 1.0;
        let h = b.level - 1.45 - foot;
        let stone = |tint: f32, half: Vec3, z: f64| Piece::new(Shape::Box, Finish::Skin(Skin::Concrete), [tint; 3], half).at(Pose::new(at.extend(z), turn));
        out.push(stone(0.90, Vec3::new(0.7, b.width * 0.36, h * 0.5), foot + h * 0.5));
        out.push(stone(0.95, Vec3::new(0.95, b.width * 0.47, 0.35), b.level - 1.4));
    }
    out
}

/// Nearest point on a line: distance, side, and metres along it.
fn beside(line: &[Vec2], p: Vec2) -> (f64, f64, f64) {
    let (mut best, mut run) = ((f64::MAX, 0.0, 0.0), 0.0);
    for w in line.windows(2) {
        let d = w[1] - w[0];
        let len = d.length().max(1e-9);
        let t = ((p - w[0]).dot(d) / (len * len)).clamp(0.0, 1.0);
        let off = p - (w[0] + d * t);
        if off.length() < best.0 {
            best = (off.length(), d.perp_dot(off).signum(), run + t * len);
        }
        run += len;
    }
    best
}

/// The point at most `reach` from a stretch of line, on the side of `p`.
fn beside_point(w: &[Vec2], p: Vec2, reach: f64) -> Vec2 {
    let d = w[1] - w[0];
    let on = w[0] + d * ((p - w[0]).dot(d) / d.length_squared()).clamp(0.0, 1.0);
    on + (p - on).clamp_length_max(reach)
}

fn paint(s: &Sim) -> (Vec<[f16; 4]>, [usize; 2]) {
    let g = &s.site.spec.grid;
    let size = [((g.nx - 1) as f64 * g.cell / FINE) as usize, ((g.ny - 1) as f64 * g.cell / FINE) as usize];
    let mut out = vec![[8.0_f32, 0.0, 0.0, 0.0]; size[0] * size[1]];
    let index = |p: Vec2| ((p - g.origin) / FINE).as_ivec2();
    let centre = |x: usize, y: usize| g.origin + Vec2::new(x as f64 + 0.5, y as f64 + 0.5) * FINE;
    let each = |lo: Vec2, hi: Vec2, f: &mut dyn FnMut(usize, Vec2)| {
        let (a, b) = (index(lo).max(Default::default()), index(hi));
        for y in a.y as usize..=(b.y.max(0) as usize).min(size[1] - 1) {
            for x in a.x as usize..=(b.x.max(0) as usize).min(size[0] - 1) {
                f(y * size[0] + x, centre(x, y));
            }
        }
    };
    for r in &s.site.spec.roads {
        let half = r.width * 0.5;
        let court = r.class == "court";
        for w in r.points.windows(2) {
            let reach = Vec2::splat(half + 4.5);
            each(w[0].min(w[1]) - reach, w[0].max(w[1]) + reach, &mut |i, p| {
                let (mut d, _, _) = beside(w, p);
                if court {
                    // A yard has corners, and nobody drives along its middle.
                    let (way, q) = ((w[1] - w[0]).normalize(), p - (w[0] + w[1]) * 0.5);
                    let l = Vec2::new(q.dot(way).abs() - w[0].distance(w[1]) * 0.5, q.perp_dot(way).abs() - half);
                    d = half + l.max(Vec2::ZERO).length() + l.max_element().min(0.0);
                }
                let out_by = (d - half) as f32;
                if out_by < out[i][0] {
                    out[i][0] = out_by;
                    out[i][1] = if court { -1.0 } else { (d / half).min(1.0) as f32 };
                    // The grid is too coarse for the kerb itself, so ask a metre further in.
                    let inner = beside_point(w, p, (half - 1.0).max(0.3));
                    out[i][3] = match Surface::of(s.site.now.surface_at(inner.x, inner.y)) {
                        _ if r.class == "path" => 1.0 / 3.0,
                        Surface::Asphalt => 1.0,
                        _ => 2.0 / 3.0,
                    };
                }
            });
        }
    }
    for b in s.site.buildings.iter().filter(|b| b.ruin.is_some()) {
        let r = b.spec.size.length() * 0.5 + 9.0;
        each(b.spec.at - r, b.spec.at + r, &mut |i, p| {
            let l = b.frame.inv_point(p.extend(b.frame.p.z)).truncate().abs() - b.spec.size * 0.5;
            let away = l.max(Vec2::ZERO).length() + l.max_element().min(0.0);
            let dust = (1.0 - away / 6.0).clamp(0.0, 1.0);
            out[i][2] = out[i][2].max(dust as f32);
        });
    }
    (out.into_iter().map(|p| p.map(f16::from_f32)).collect(), size)
}

fn woods(g: &site::Grid, trees: &BTreeMap<String, Vec<[f64; 4]>>) -> Vec<u8> {
    let mut shade = vec![0.0_f64; g.nx * g.ny];
    for t in trees.values().flatten() {
        let (at, reach) = ((Vec2::new(t[0], t[1]) - g.origin) / g.cell, 6.0 / g.cell);
        let span = |c: f64, n: usize| (c - reach).max(0.0) as usize..=((c + reach) as usize).min(n - 1);
        for y in span(at.y, g.ny) {
            for x in span(at.x, g.nx) {
                let d = Vec2::new(x as f64, y as f64).distance(at) / reach;
                shade[y * g.nx + x] += (1.0 - d * d).max(0.0) * 0.75;
            }
        }
    }
    shade.iter().map(|v| (v.min(1.0) * 255.0) as u8).collect()
}

/// White lines, on whatever they were painted on and is still there.
fn marks(s: &Sim) -> Strip {
    let (spec, ground) = (&s.site.spec, &s.site.now);
    let mut out = Strip::default();
    let deck = |p: Vec2| {
        spec.bridges.iter().find_map(|b| {
            let d = b.ends[1] - b.ends[0];
            let (t, off) = ((p - b.ends[0]).dot(d) / d.length_squared(), (p - b.ends[0]).perp_dot(d) / d.length());
            ((0.0..=1.0).contains(&t) && off.abs() < b.width * 0.5).then_some(b.level)
        })
    };
    let other = |me: &Road, p: Vec2, grow: f64| spec.roads.iter().any(|r| !std::ptr::eq(r, me) && r.class != "path" && beside(&r.points, p).0 < r.width * 0.5 + grow);
    let mut stripe = |a: Vec2, b: Vec2, half: f64, run: f64, on: &[Surface]| {
        let n = ((b - a).length() / 1.0).ceil().max(1.0) as usize;
        let side = (b - a).normalize().perp() * half;
        for i in 0..n {
            let (p, q) = (a.lerp(b, i as f64 / n as f64), a.lerp(b, (i + 1) as f64 / n as f64));
            let mid = (p + q) * 0.5;
            if deck(mid).is_none() && !on.contains(&Surface::of(ground.surface_at(mid.x, mid.y))) {
                continue;
            }
            let up = |c: Vec2| {
                let (h, n) = deck(c).map_or_else(|| ground.sample(c.x, c.y), |h| (h, Vec3::Z));
                (c.extend(h + 0.012), n)
            };
            let c = [p - side, q - side, q + side, p + side].map(up);
            let (u, v) = (run + (p - a).length(), run + (q - a).length());
            out.quad(c.map(|c| c.0), c.map(|c| c.1), [Vec2::new(u, -half), Vec2::new(v, -half), Vec2::new(v, half), Vec2::new(u, half)]);
        }
    };
    for r in &spec.roads {
        let mut run = 0.0;
        let half = r.width * 0.5;
        for w in r.points.windows(2) {
            let d = w[1] - w[0];
            let len = d.length();
            let (way, side) = (d / len, (d / len).perp());
            if r.class == "highway" {
                // Five metres on, five off.
                let mut t = -(run % 10.0);
                while t < len {
                    let (a, b) = (t.max(0.0), (t + 5.0).min(len));
                    if b > a && !other(r, w[0] + way * (a + b) * 0.5, 0.0) {
                        stripe(w[0] + way * a, w[0] + way * b, 0.075, run + a, &[Surface::Asphalt]);
                    }
                    t += 10.0;
                }
                for e in [-1.0, 1.0] {
                    let mut t = 0.0;
                    while t < len {
                        let b = (t + 1.0).min(len);
                        let line = |t: f64| w[0] + way * t + side * e * (half - 0.45);
                        if !other(r, line((t + b) * 0.5), 1.2) {
                            stripe(line(t), line(b), 0.075, run + t, &[Surface::Asphalt]);
                        }
                        t = b;
                    }
                }
            }
            run += len;
        }
        if r.class == "lane" {
            // Give way where a lane meets a bigger road, on the left as one drives in Japan.
            for (end, next) in [(r.points[0], r.points[1]), (r.points[r.points.len() - 1], r.points[r.points.len() - 2])] {
                let back = (next - end).normalize();
                let Some(big) = spec.roads.iter().filter(|o| o.class == "highway").find(|o| beside(&o.points, end).0 < o.width * 0.5 + 6.0) else { continue };
                let mut at = end;
                while beside(&big.points, at).0 < big.width * 0.5 + 1.6 {
                    at += back * 0.25;
                }
                let left = -back.perp() * -1.0;
                stripe(at + left * 0.15, at + left * (half - 0.2), 0.22, 0.0, &[Surface::Asphalt]);
            }
        }
    }
    for l in &spec.lines {
        for w in l.points.windows(2) {
            stripe(w[0], w[1], l.width * 0.5, 0.0, &[Surface::Asphalt, Surface::Concrete]);
        }
    }
    out
}

fn wires(s: &Sim) -> Strip {
    let (spec, ground) = (&s.site.spec, &s.site.now);
    let mut out = Strip::default();
    let foot = |k: usize| spec.poles[k].at.extend(ground.height(spec.poles[k].at.x, spec.poles[k].at.y));
    for [i, j] in &spec.wires {
        let (a, b) = (foot(*i), foot(*j));
        let across = (b - a).truncate().perp().normalize_or_zero().extend(0.0);
        // Three high-voltage conductors, two low-voltage, a bundle of telephone cables.
        for (x, z, r, sag) in [
            (-0.75, WIRE + 0.32, 0.007, SAG),
            (0.0, WIRE + 0.36, 0.007, SAG),
            (0.75, WIRE + 0.32, 0.007, SAG * 1.05),
            (0.28, WIRE - 1.35, 0.011, SAG),
            (0.28, WIRE - 1.65, 0.011, SAG),
            (-0.24, 5.9, 0.022, SAG * 0.8),
            (-0.24, 5.62, 0.014, SAG * 0.95),
        ] {
            let shift = across * x + Vec3::Z * z;
            let at = |t: f64| (a + shift).lerp(b + shift, t) - Vec3::Z * sag * 4.0 * t * (1.0 - t);
            let slope = |t: f64| (b - a - Vec3::Z * sag * 4.0 * (1.0 - 2.0 * t)).normalize();
            for k in 0..14 {
                let (t, u) = (k as f64 / 14.0, (k + 1) as f64 / 14.0);
                let (p, q, m, n) = (at(t), at(u), slope(t), slope(u));
                out.quad([p, q, q, p], [m, n, n, m], [Vec2::new(-1.0, r), Vec2::new(-1.0, r), Vec2::new(1.0, r), Vec2::new(1.0, r)]);
            }
        }
    }
    out
}
