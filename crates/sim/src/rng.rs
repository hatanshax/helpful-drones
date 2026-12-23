//! Small seeded generator, so that a scenario replays identically everywhere.

#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed ^ 0x9e37_79b9_7f4a_7c15)
    }
    /// An independent stream for a named purpose: adding one consumer never disturbs another.
    pub fn fork(seed: u64, purpose: &str) -> Self {
        let mix = purpose.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3));
        Self::new(seed.wrapping_mul(0x2545_f491_4f6c_dd1d) ^ mix)
    }
    pub fn bits(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    /// Uniform in [0, 1).
    pub fn unit(&mut self) -> f64 {
        (self.bits() >> 11) as f64 / (1u64 << 53) as f64
    }
    pub fn range(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.unit()
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.unit() * n as f64) as usize
    }
    pub fn chance(&mut self, p: f64) -> bool {
        self.unit() < p
    }
    /// Standard normal.
    pub fn normal(&mut self) -> f64 {
        (-2.0 * (1.0 - self.unit()).ln()).sqrt() * (std::f64::consts::TAU * self.unit()).cos()
    }
}

/// Noise that wanders and returns: `spread` is its standard deviation, `memory` its time constant.
#[derive(Clone, Debug)]
pub struct Wander {
    pub value: f64,
    pub spread: f64,
    pub memory: f64,
}

impl Wander {
    pub fn new(spread: f64, memory: f64, rng: &mut Rng) -> Self {
        Self { value: rng.normal() * spread, spread, memory }
    }
    pub fn step(&mut self, dt: f64, rng: &mut Rng) -> f64 {
        let keep = (-dt / self.memory).exp();
        self.value = self.value * keep + self.spread * (1.0 - keep * keep).sqrt() * rng.normal();
        self.value
    }
}
