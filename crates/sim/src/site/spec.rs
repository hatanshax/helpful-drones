//! The site file: a place as it stood before the disaster. Written by tools, read by the simulation.
//!
//! Lengths in metres, angles in degrees counter-clockwise from east, x east and y north of the origin.

use super::parts::Skin;
use hd_physics::{Pose, Quat, Vec2, Vec3};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

/// Words shown to people, in both languages.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Text {
    pub ja: String,
    pub en: String,
}

impl Text {
    pub fn new(ja: &str, en: &str) -> Self {
        Self { ja: ja.into(), en: en.into() }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Geo {
    pub lat: f64,
    pub lon: f64,
    pub alt: f64,
}

/// A regular grid shared by heights, surfaces and water: sample (0, 0) lies at `origin`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Grid {
    pub origin: Vec2,
    pub cell: f64,
    pub nx: usize,
    pub ny: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// Timber house.
    House,
    /// Reinforced concrete block: school, flats, clinic.
    Block,
    /// Steel-framed hall with an open interior.
    Hall,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Roof {
    #[default]
    Gable,
    Flat,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Building {
    pub id: String,
    pub kind: Kind,
    pub at: Vec2,
    #[serde(default)]
    pub yaw: f64,
    pub size: Vec2,
    #[serde(default = "one")]
    pub floors: u32,
    #[serde(default)]
    pub roof: Roof,
    pub wall: Skin,
    /// Of the roof.
    pub skin: Skin,
    #[serde(default)]
    pub seed: u64,
    /// Modelled inside, so that vehicles can enter.
    #[serde(default)]
    pub open: bool,
    #[serde(default)]
    pub name: Option<Text>,
}

fn one() -> u32 {
    1
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Road {
    pub points: Vec<Vec2>,
    pub width: f64,
    /// `highway` has lane markings; `lane` and `path` do not; a `court` is a yard with corners.
    #[serde(default)]
    pub class: String,
}

/// Something placed by name: a tree, a pole, a vehicle, a sign.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Prop {
    pub kind: String,
    pub at: Vec2,
    #[serde(default)]
    pub yaw: f64,
    #[serde(default = "unit")]
    pub scale: f64,
    /// Above ground.
    #[serde(default)]
    pub lift: f64,
}

fn unit() -> f64 {
    1.0
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Fence {
    pub points: Vec<Vec2>,
    pub height: f64,
    pub skin: Skin,
}

/// A utility pole; wires run between pairs of them.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pole {
    pub at: Vec2,
    #[serde(default)]
    pub yaw: f64,
    #[serde(default)]
    pub lamp: bool,
    #[serde(default)]
    pub transformer: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Bridge {
    pub ends: [Vec2; 2],
    pub width: f64,
    /// Elevation of the deck.
    pub level: f64,
    /// How far along the deck its piers stand, from the first end.
    #[serde(default)]
    pub piers: Vec<f64>,
}

/// A road under a roof against falling rock: a wall towards the hill on its left, columns on its right, and a tunnel at
/// its far end.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Gallery {
    pub ends: [Vec2; 2],
    /// Between wall and columns.
    pub width: f64,
    /// Elevation of the road.
    pub level: f64,
}

impl Gallery {
    /// Room below the roof, m.
    const HIGH: f64 = 5.2;

    /// Its blocks: where they stand and half their size. The last one is the dark of the tunnel.
    pub fn blocks(&self) -> Vec<(Pose, Vec3)> {
        let d = self.ends[1] - self.ends[0];
        let turn = Quat::from_rotation_z(d.to_angle());
        let (long, wide) = (d.length(), self.width * 0.5);
        let spans = (long / 4.0).round().max(1.0) as usize;
        let half = long / spans as f64 * 0.5;
        let mut out = Vec::new();
        let mut put = |at: Vec3, size: Vec3| out.push((Pose::new(self.ends[0].extend(self.level) + turn * at, turn), size));
        for i in 0..spans {
            let x = (2 * i + 1) as f64 * half;
            put(Vec3::new(x, 0.0, Self::HIGH + 0.3), Vec3::new(half, wide + 0.9, 0.3));
            put(Vec3::new(x, wide + 0.25, Self::HIGH * 0.5), Vec3::new(half, 0.25, Self::HIGH * 0.5));
            put(Vec3::new(x, -wide - 0.35, Self::HIGH - 0.3), Vec3::new(half, 0.35, 0.3));
            put(Vec3::new(x, -wide - 0.35, 0.4), Vec3::new(half - 0.35, 0.15, 0.4));
            put(Vec3::new(x - half + 0.35, -wide - 0.35, Self::HIGH * 0.5 - 0.3), Vec3::new(0.35, 0.35, Self::HIGH * 0.5 - 0.3));
        }
        put(Vec3::new(-0.2, 0.0, Self::HIGH + 0.55), Vec3::new(0.2, wide + 1.1, 0.65));
        put(Vec3::new(long - 0.1, 0.0, Self::HIGH * 0.5), Vec3::new(0.1, wide, Self::HIGH * 0.5));
        out
    }
}

/// A road tunnel standing in the open: a round lining of concrete between two square portals.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Tunnel {
    pub ends: [Vec2; 2],
    /// Between its walls where they meet the road.
    pub width: f64,
    /// From the road to the crown.
    pub height: f64,
    /// Elevation of the road.
    pub level: f64,
}

impl Tunnel {
    /// Of the lining, m.
    const THICK: f64 = 0.35;
    /// How far a portal reaches along the road, beyond the vault to either side and above its crown, m.
    const PORTAL: Vec3 = Vec3::new(3.0, 1.9, 2.6);
    /// Pieces that the vault is bent from, and how long each may be, m.
    const BENDS: usize = 14;
    const LONG: f64 = 12.5;

    fn turn(&self) -> Quat {
        Quat::from_rotation_z((self.ends[1] - self.ends[0]).to_angle())
    }

    /// What its roof covers.
    pub fn outline(&self) -> [Vec2; 4] {
        let [a, b] = self.ends;
        let side = (b - a).normalize().perp() * (self.width * 0.5 + Self::THICK);
        [a - side, b - side, b + side, a + side]
    }

    /// Its two sides, from end to end.
    pub fn walls(&self) -> [[Vec2; 2]; 2] {
        let [a, b, c, d] = self.outline();
        [[a, b], [c, d]]
    }

    /// Elevation of what covers its road.
    pub fn top(&self) -> f64 {
        self.level + self.height + Self::PORTAL.z
    }

    /// Its blocks: where they stand and half their size.
    pub fn blocks(&self) -> Vec<(Pose, Vec3)> {
        let (turn, long) = (self.turn(), (self.ends[1] - self.ends[0]).length());
        // The circle through both feet and the crown.
        let foot = self.width * 0.5;
        let r = (self.height * self.height + foot * foot) / (2.0 * self.height);
        let middle = self.height - r;
        let low = (middle / r).asin();
        let bend = |k: usize| -low + (PI + 2.0 * low) * k as f64 / Self::BENDS as f64;
        let on = |a: f64| Vec2::from_angle(a) * r + Vec2::Y * middle;
        let mut out = Vec::new();
        let mut put = |at: Vec3, lean: f64, half: Vec3| out.push((Pose::new(self.ends[0].extend(self.level) + turn * at, turn * Quat::from_rotation_x(lean)), half));
        let pieces = (long / Self::LONG).ceil();
        for k in 0..Self::BENDS {
            let (a, b) = (on(bend(k)), on(bend(k + 1)));
            let across = b - a;
            let out = -across.perp().normalize();
            let at = (a + b) * 0.5 + out * Self::THICK * 0.5;
            let half = Vec3::new(long / pieces * 0.5, across.length() * 0.5 + 0.04, Self::THICK * 0.5);
            for i in 0..pieces as usize {
                put(Vec3::new((2 * i + 1) as f64 * half.x, at.x, at.y), across.to_angle(), half);
            }
        }
        let deep = Self::PORTAL.x * 0.5;
        let top = self.height + Self::PORTAL.z;
        // A finger's breadth ahead of the lining.
        for x in [deep - 0.05, long - deep + 0.05] {
            // Upright strips around the opening, then a pillar to either side of it.
            let mut strip = |from: f64, to: f64, foot: f64| {
                put(Vec3::new(x, (from + to) * 0.5, (foot + top) * 0.5), 0.0, Vec3::new(deep, (to - from) * 0.5, (top - foot) * 0.5));
            };
            for k in 0..Self::BENDS {
                let (a, b) = (on(bend(k)), on(bend(k + 1)));
                if a.x - b.x > 0.05 {
                    strip(b.x, a.x, a.y.max(b.y));
                }
            }
            let wide = r + Self::PORTAL.y;
            strip(r, wide, -0.5);
            strip(-wide, -r, -0.5);
        }
        out
    }
}

/// Water in the open: a sea or a lake, the river that runs into it, ponds and canals.
///
/// What stands or slides by on an ordinary day may lie in `water.f32`: the elevation of its surface at every sample of the
/// ground, NaN where there is none.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Waters {
    /// A sea or lake covers everything south of this line that lies low enough.
    pub shore: Option<f64>,
    /// The sea comes in over the edges of the map wherever the ground there is lower than the tide.
    pub coast: bool,
    pub tide: f64,
    pub river: Option<River>,
    /// How steeply the land goes on falling past the edges of the map, m/km, so that water runs off there. If zero, they are walls.
    pub fall: f64,
}

impl Waters {
    /// Level of the open water, if there is any.
    pub fn sea(&self) -> Option<f64> {
        (self.shore.is_some() || self.coast).then_some(self.tide)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct River {
    /// Corners of the upstream strip that feeds the channel.
    pub inflow: [Vec2; 2],
    /// Downstream direction there.
    pub course: Vec2,
    /// Its discharge on an ordinary day, m3/s.
    #[serde(default = "calm")]
    pub calm: f64,
}

fn calm() -> f64 {
    18.0
}

/// A plain solid block: a ramp, a step, a wall, a landing stage.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Slab {
    /// Its middle, with the elevation of that.
    pub at: Vec3,
    pub size: Vec3,
    #[serde(default)]
    pub yaw: f64,
    /// Its far end up.
    #[serde(default)]
    pub pitch: f64,
    pub skin: Skin,
}

impl Slab {
    pub fn pose(&self) -> Pose {
        Pose::new(self.at, Quat::from_rotation_z(self.yaw.to_radians()) * Quat::from_rotation_y(-self.pitch.to_radians()))
    }
}

/// White paint on asphalt or concrete.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Line {
    pub points: Vec<Vec2>,
    pub width: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Spec {
    pub id: String,
    pub name: Text,
    /// Whose work it was made from, and on what terms; empty if it owes nothing to anybody.
    #[serde(default)]
    pub credit: String,
    pub geo: Geo,
    pub grid: Grid,
    #[serde(default)]
    pub waters: Option<Waters>,
    #[serde(default)]
    pub roads: Vec<Road>,
    #[serde(default)]
    pub buildings: Vec<Building>,
    #[serde(default)]
    pub fences: Vec<Fence>,
    #[serde(default)]
    pub props: Vec<Prop>,
    #[serde(default)]
    pub poles: Vec<Pole>,
    #[serde(default)]
    pub wires: Vec<[usize; 2]>,
    #[serde(default)]
    pub bridges: Vec<Bridge>,
    #[serde(default)]
    pub galleries: Vec<Gallery>,
    #[serde(default)]
    pub tunnels: Vec<Tunnel>,
    #[serde(default)]
    pub slabs: Vec<Slab>,
    #[serde(default)]
    pub lines: Vec<Line>,
    /// By species: x, y, scale, yaw.
    #[serde(default)]
    pub trees: std::collections::BTreeMap<String, Vec<[f64; 4]>>,
    /// Named places for briefings, the map and spoken reports.
    #[serde(default)]
    pub places: Vec<Place>,
    #[serde(default)]
    pub far: Option<Far>,
}

impl Spec {
    /// Takes away what stood where `gone` holds, and the wires that hung there.
    pub fn sweep(&mut self, gone: impl Fn(Vec2) -> bool) {
        self.props.retain(|p| !gone(p.at));
        self.trees.values_mut().for_each(|list| list.retain(|t| !gone(Vec2::new(t[0], t[1]))));
        let left: Vec<Option<usize>> = self.poles.iter().scan(0, |n, p| Some((!gone(p.at)).then(|| std::mem::replace(n, *n + 1)))).collect();
        self.poles.retain(|p| !gone(p.at));
        self.wires = self.wires.iter().filter_map(|[a, b]| Some([left[*a]?, left[*b]?])).collect();
    }
}

/// Land around the grid, for the eye only: heights on square rings from the grid's edge outwards in `far.f32`, and what
/// covers it in `far.png` (distance to a shore, woodland, settlement).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Far {
    /// Half widths.
    pub rings: Vec<f64>,
    /// Samples along one side of a ring.
    pub side: usize,
    /// Half the width of the picture.
    pub reach: f64,
    /// The heights are those of the water's surface where there is any, as surveys give them, not those of its bed.
    #[serde(default)]
    pub flush: bool,
    #[serde(default, skip_serializing)]
    pub houses: Vec<Outlier>,
    /// By species: x, y, z, scale, yaw.
    #[serde(default, skip_serializing)]
    pub trees: std::collections::BTreeMap<String, Vec<[f64; 5]>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Outlier {
    pub z: f64,
    #[serde(flatten)]
    pub building: Building,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Place {
    pub name: Text,
    pub at: Vec3,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tunnel_has_the_room_it_promises() {
        let t = Tunnel { ends: [Vec2::new(10.0, 5.0), Vec2::new(45.0, 40.0)], width: 8.8, height: 6.36, level: 3.0 };
        let (blocks, turn) = (t.blocks(), t.turn());
        let solid = |x: f64, y: f64, z: f64| {
            let p = t.ends[0].extend(t.level) + turn * Vec3::new(x, y, z);
            blocks.iter().any(|(pose, half)| pose.inv_point(p).abs().cmple(*half).all())
        };
        for x in [0.2, 1.5, 24.0, 48.0, 49.4] {
            let free = [(0.0, 0.05), (0.0, 6.25), (4.3, 0.1), (-4.3, 0.1), (3.0, 4.8)].iter().all(|(y, z)| !solid(x, *y, *z));
            let shut = [(0.0, 6.6), (4.62, 0.1), (-4.62, 0.1), (3.4, 5.1)].iter().all(|(y, z)| solid(x, *y, *z));
            assert!(free && shut, "{x} m in: free {free}, shut {shut}");
        }
        assert!(solid(1.0, 6.0, 8.0) && !solid(24.0, 6.0, 8.0), "only the portals are square");
    }
}
