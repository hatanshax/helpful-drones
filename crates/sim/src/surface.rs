//! What things are made of, and what that means for tracks, radio, sound and fire.

use hd_physics::Material;
use serde::{Deserialize, Serialize};

macro_rules! surfaces {
    ($($name:ident $friction:literal $rolling:literal $density:literal $radio:literal $sound:literal;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        #[repr(u8)]
        pub enum Surface { $($name),* }

        impl Surface {
            pub const ALL: &[Surface] = &[$(Surface::$name),*];
            const TABLE: &[[f64; 5]] = &[$([$friction, $rolling, $density, $radio, $sound]),*];
        }
    };
}

// Friction against a rubber track, rolling resistance, density kg/m3,
// radio loss dB/m at 2.4 GHz, sound loss dB/m.
surfaces! {
    Asphalt  0.90 0.020 2300.0 40.0 60.0;
    Concrete 0.85 0.020 2400.0 45.0 60.0;
    Soil     0.70 0.060 1800.0 60.0 50.0;
    Grass    0.65 0.070 1600.0 60.0 50.0;
    Mud      0.35 0.180 1700.0 80.0 50.0;
    Gravel   0.60 0.050 1900.0 50.0 45.0;
    Sand     0.55 0.100 1600.0 40.0 45.0;
    Rubble   0.75 0.030 1900.0 35.0 30.0;
    Wood     0.55 0.030  500.0 12.0 30.0;
    Plaster  0.60 0.030  900.0 10.0 35.0;
    Tile     0.60 0.030 2000.0 25.0 45.0;
    Metal    0.40 0.020 7800.0 400.0 60.0;
    Glass    0.35 0.020 2500.0  9.0 40.0;
    Cloth    0.60 0.080  120.0  2.0 12.0;
    Plastic  0.45 0.030  950.0  3.0 30.0;
    Foliage  0.60 0.120   15.0  0.8  0.4;
    Skin     0.70 0.150  985.0 70.0 20.0;
}

impl Surface {
    pub fn of(index: u8) -> Self {
        // `through` reports the ground itself as 255.
        Self::ALL.get(index as usize).copied().unwrap_or(Self::Soil)
    }
    fn row(self) -> &'static [f64; 5] {
        &Self::TABLE[self as usize]
    }
    pub fn rolling(self) -> f64 {
        self.row()[1]
    }
    pub fn density(self) -> f64 {
        self.row()[2]
    }
    pub fn radio_loss(self) -> f64 {
        self.row()[3]
    }
    pub fn sound_loss(self) -> f64 {
        self.row()[4]
    }
    pub fn material(self) -> Material {
        Material { friction: self.row()[0], bounce: if self == Self::Cloth || self == Self::Foliage { 0.0 } else { 0.08 }, surface: self as u8 }
    }
    /// Ground materials for the physics world, optionally rain-soaked.
    pub fn ground(wet: bool) -> Vec<Material> {
        Self::ALL
            .iter()
            .map(|s| {
                let m = s.material();
                Material { friction: m.friction * if wet { 0.8 } else { 1.0 }, ..m }
            })
            .collect()
    }
}
