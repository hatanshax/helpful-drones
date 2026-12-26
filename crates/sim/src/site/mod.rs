//! Places: terrain, buildings and what a disaster does to them.

pub mod block;
pub mod collapse;
pub mod house;
pub mod parts;
pub mod props;
pub mod spec;

pub use collapse::{Fall, Void};
pub use parts::{Part, Role, Shape, Skin};
pub use spec::{Building, Grid, Kind, Roof, Spec, Text};

use crate::layer;
use crate::surface::Surface;
use hd_physics::{Fixed, Pose, Quat, Terrain, Vec2, Vec3, World};
use parts::Hulls;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

pub fn build(b: &Building) -> Vec<Part> {
    match b.kind {
        Kind::House => house::house(b, b.open),
        Kind::Block => block::block(b),
        Kind::Hall => block::hall(b),
    }
}

/// A building in place, with its parts as they stood and as they are now.
pub struct Standing {
    pub spec: Building,
    pub frame: Pose,
    pub parts: Vec<Part>,
    /// Poses after a collapse, in the building's frame.
    pub ruin: Option<Vec<Pose>>,
}

impl Standing {
    pub fn pose_now(&self, i: usize) -> Pose {
        self.frame.then(self.ruin.as_ref().map_or(&self.parts[i].pose, |r| &r[i]))
    }
    /// Footprint corners on the map.
    pub fn outline(&self) -> [Vec2; 4] {
        let h = self.spec.size * 0.5;
        [Vec2::new(-h.x, -h.y), Vec2::new(h.x, -h.y), Vec2::new(h.x, h.y), Vec2::new(-h.x, h.y)].map(|c| self.frame.point(c.extend(0.0)).truncate())
    }
    /// How high it reached before anything happened to it.
    pub fn top(&self) -> f64 {
        let rise = |p: &Part| {
            let up = p.pose.q.inverse() * Vec3::Z;
            p.pose.p.z + up.abs().dot(p.half)
        };
        self.frame.p.z + self.parts.iter().map(rise).fold(0.0, f64::max)
    }
    pub fn covers(&self, p: Vec2, grow: f64) -> bool {
        let l = self.frame.inv_point(p.extend(self.frame.p.z));
        l.x.abs() < self.spec.size.x * 0.5 + grow && l.y.abs() < self.spec.size.y * 0.5 + grow
    }
}

/// A loaded site bundle.
pub struct Site {
    pub spec: Spec,
    pub root: PathBuf,
    /// Before the disaster: what maps and models still show.
    pub before: Terrain,
    /// Trees as they stood before the disaster: for the map.
    pub grown: BTreeMap<String, Vec<[f64; 4]>>,
    /// As it is now.
    pub now: Terrain,
    /// Level of the sea.
    pub sea: f64,
    pub buildings: Vec<Standing>,
}

pub type Fault = Box<dyn std::error::Error + Send + Sync>;

fn floats(path: &Path, count: usize) -> Result<Vec<f32>, Fault> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if bytes.len() != count * 4 {
        return Err(format!("{}: {} bytes, expected {}", path.display(), bytes.len(), count * 4).into());
    }
    Ok(bytes.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect())
}

pub fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, Fault> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()).into())
}

/// Whose work a site was made from.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Credit {
    pub name: Text,
    #[serde(default)]
    pub credit: String,
}

impl Credit {
    /// Of every site in a folder that owes something to somebody.
    pub fn all(sites: &Path) -> Vec<Self> {
        let mut folders: Vec<_> = std::fs::read_dir(sites).into_iter().flatten().flatten().map(|e| e.path().join("site.json")).filter(|f| f.is_file()).collect();
        folders.sort();
        folders.iter().filter_map(|f| read_json::<Self>(f).ok()).filter(|c| !c.credit.is_empty()).collect()
    }
}

/// Nothing keeps standing where the ground rose or sank by more, m.
const SWEPT: f64 = 0.6;

impl Site {
    /// Whether a collapsed building stands so close.
    pub fn ruined(&self, p: Vec2, within: f64) -> bool {
        self.buildings.iter().any(|b| b.ruin.is_some() && b.covers(p, within))
    }

    /// Reads a bundle. `after` names the terrain left by the disaster; `falls` lists collapsed buildings.
    pub fn load(root: &Path, after: Option<&str>, falls: &HashMap<String, Fall>, ruins: Option<&Path>) -> Result<Self, Fault> {
        let mut spec: Spec = read_json(&root.join("site.json"))?;
        let g = &spec.grid;
        let count = g.nx * g.ny;
        let ground = |name: &str, kinds: &str| -> Result<Terrain, Fault> {
            let heights = floats(&root.join(name), count)?;
            let surface = std::fs::read(root.join(kinds)).map_err(|e| format!("{kinds}: {e}"))?;
            Ok(Terrain::new(g.origin, g.cell, g.nx, g.ny, heights, surface))
        };
        let before = ground("heights.f32", "surface.u8")?;
        let now = match after {
            Some(name) => ground(&format!("{name}.f32"), &format!("{name}.u8"))?,
            None => before.clone(),
        };
        let mut buildings = Vec::new();
        for b in &spec.buildings {
            let mut b = b.clone();
            let fall = falls.get(&b.id);
            b.open |= fall.is_some();
            let frame = Pose::new(b.at.extend(now.height(b.at.x, b.at.y)), Quat::from_rotation_z(b.yaw.to_radians()));
            let mut parts = build(&b);
            let mut ruin = None;
            if let Some(fall) = fall {
                parts = fall.prepare(parts);
                let file = ruins.map(|r| r.join(format!("{}.pose", b.id)));
                ruin = Some(match file.as_ref().and_then(|f| std::fs::read(f).ok()) {
                    Some(bytes) if bytes.len() == parts.len() * 28 => collapse::decode(&bytes),
                    // Missing or out of date: work it out now, which takes a few seconds.
                    _ => fall.run(&parts),
                });
            }
            buildings.push(Standing { spec: b, frame, parts, ruin });
        }
        let buried = |at: Vec2| {
            buildings.iter().filter(|b| b.ruin.is_some()).any(|b| {
                let l = b.frame.inv_point(at.extend(0.0)).truncate().abs() - b.spec.size * 0.5;
                l.max_element() < 1.6
            })
        };
        spec.props.retain(|p| !(props::is_light(&p.kind) && buried(p.at)));
        let grown = spec.trees.clone();
        spec.sweep(|at| (now.height(at.x, at.y) - before.height(at.x, at.y)).abs() > SWEPT);
        let sea = spec.waters.as_ref().and_then(|w| w.sea()).unwrap_or(f64::NEG_INFINITY);
        Ok(Self { spec, root: root.into(), before, grown, now, sea, buildings })
    }

    /// Puts the ground, buildings and fences into the physics world. Tags carry the building's index.
    pub fn install(&self, world: &mut World, wet: bool) {
        world.terrain = Some(self.now.clone());
        world.ground = Surface::ground(wet);
        let mut hulls = Hulls::default();
        for (k, b) in self.buildings.iter().enumerate() {
            for (i, p) in b.parts.iter().enumerate() {
                if let Some(r) = &b.ruin
                    && collapse::shattered(p, &p.pose, &r[i])
                {
                    continue;
                }
                let layer = match (&b.ruin, p.skin) {
                    (Some(_), _) => layer::DEBRIS,
                    (None, Skin::Glass) => layer::GLASS,
                    _ => layer::SCENERY,
                };
                world.fix(Fixed { hull: hulls.get(p), pose: b.pose_now(i), material: p.skin.surface().material(), layer, tag: k as u64 + 1 });
            }
        }
        for f in &self.spec.fences {
            for piece in fence(f, &self.now) {
                world.fix(Fixed { hull: hulls.get(&piece), pose: piece.pose, material: piece.skin.surface().material(), layer: layer::SCENERY, tag: 0 });
            }
        }
        props::install_all(&self.spec, &self.now, self.sea, world);
        world.prepare();
    }
}

/// Upright panels along a line, stepping with the ground.
pub fn fence(f: &spec::Fence, ground: &Terrain) -> Vec<Part> {
    let mut kit = parts::Kit::default();
    for w in f.points.windows(2) {
        let d = w[1] - w[0];
        let n = (d.length() / 2.0).ceil().max(1.0);
        let piece = d / n;
        for i in 0..n as usize {
            let at = w[0] + piece * (i as f64 + 0.5);
            let z = ground.height(at.x, at.y);
            let pose = Pose::new(Vec3::new(at.x, at.y, z + f.height * 0.5 - 0.15), Quat::from_rotation_z(d.y.atan2(d.x)));
            let shape = if f.skin == Skin::Aluminium { Shape::Railing } else { Shape::Box };
            kit.place(Role::Wall, f.skin, shape, Vec3::new(piece.length() * 0.5, 0.06, f.height * 0.5 + 0.15), pose, 1800.0);
        }
    }
    kit.parts
}
