//! Buildings as loose parts: the same list stands before a disaster and lies in a heap after it.

use crate::surface::Surface;
use hd_physics::{Hull, Pose, Quat, Vec2, Vec3};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[repr(u8)]
pub enum Shape {
    Box,
    /// A triangle standing on its base, thin along y.
    Gable,
    /// Drawn with a sash and glass; solid like a box.
    Window,
    Door,
    /// Drawn as posts and rails.
    Railing,
    /// Drawn as a corrugated roller door.
    Shutter,
}

macro_rules! skins {
    ($($name:ident $surface:ident;)*) => {
        /// Outer finish, matched to photographed materials by the display.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        #[repr(u8)]
        pub enum Skin { $($name),* }
        impl Skin {
            pub const ALL: &[Skin] = &[$(Skin::$name),*];
            pub fn surface(self) -> Surface {
                match self { $(Skin::$name => Surface::$surface),* }
            }
        }
    };
}

skins! {
    PlasterWhite Plaster;
    PlasterBeige Plaster;
    PlasterYellow Plaster;
    PlasterGrey Plaster;
    CedarWall Wood;
    Cladding Wood;
    Timber Wood;
    Planks Wood;
    Plywood Wood;
    Board Plaster;
    Tatami Cloth;
    FloorWood Wood;
    TileGrey Tile;
    TileClay Tile;
    TileDark Tile;
    SheetMetal Metal;
    RustyMetal Metal;
    Concrete Concrete;
    ConcreteBlock Concrete;
    FacadeTile Tile;
    Bitumen Asphalt;
    Aluminium Metal;
    Steel Metal;
    Fabric Cloth;
    Goods Wood;
    Glass Glass;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[repr(u8)]
pub enum Role {
    /// Part of the ground: never moves.
    Base,
    Floor,
    Post,
    Beam,
    Wall,
    Partition,
    Roof,
    Furniture,
}

#[derive(Clone, Copy, Debug)]
pub struct Part {
    pub shape: Shape,
    pub skin: Skin,
    pub role: Role,
    pub half: Vec3,
    /// In the building's frame: origin on the ground at its centre, front towards -y.
    pub pose: Pose,
    pub mass: f64,
}

impl Part {
    pub fn hull(&self) -> Hull {
        let h = self.half;
        match self.shape {
            Shape::Gable => Hull::prism(&[Vec2::new(-h.x, -h.z), Vec2::new(h.x, -h.z), Vec2::new(0.0, h.z)], h.y),
            _ => Hull::cuboid(h),
        }
    }
    pub fn volume(&self) -> f64 {
        let v = 8.0 * self.half.x * self.half.y * self.half.z;
        if self.shape == Shape::Gable { v * 0.5 } else { v }
    }
}

/// Collects parts given by opposite corners.
#[derive(Default)]
pub struct Kit {
    pub parts: Vec<Part>,
}

impl Kit {
    pub fn add(&mut self, role: Role, skin: Skin, shape: Shape, lo: Vec3, hi: Vec3, density: f64) -> &mut Part {
        let half = ((hi - lo) * 0.5).abs().max(Vec3::splat(0.005));
        self.place(role, skin, shape, half, Pose::at((lo + hi) * 0.5), density)
    }
    pub fn place(&mut self, role: Role, skin: Skin, shape: Shape, half: Vec3, pose: Pose, density: f64) -> &mut Part {
        let mut part = Part { shape, skin, role, half, pose, mass: 0.0 };
        part.mass = (part.volume() * density).max(0.5);
        self.parts.push(part);
        self.parts.last_mut().expect("just pushed")
    }
}

/// Repeated hulls are shared, which keeps thousands of parts cheap.
#[derive(Default)]
pub struct Hulls {
    known: Vec<(Shape, Vec3, Arc<Hull>)>,
}

impl Hulls {
    pub fn get(&mut self, part: &Part) -> Arc<Hull> {
        let round = if part.shape == Shape::Gable { Shape::Gable } else { Shape::Box };
        if let Some((_, _, h)) = self.known.iter().find(|(s, half, _)| *s == round && (*half - part.half).abs().max_element() < 1e-6) {
            return h.clone();
        }
        let hull = Arc::new(part.hull());
        self.known.push((round, part.half, hull.clone()));
        hull
    }
}

pub fn yawed(at: Vec3, yaw: f64) -> Pose {
    Pose::new(at, Quat::from_rotation_z(yaw))
}
