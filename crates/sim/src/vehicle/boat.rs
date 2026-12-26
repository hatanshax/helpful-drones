//! A rescue boat: twin water jets under a broad inflatable-collared hull that people can climb onto.

use super::battery::{Battery, Rating};
use crate::env::{Air, Water};
use crate::surface::Surface;
use hd_physics::{BodyDef, BodyId, G, Hull, Material, Pose, Vec2, Vec3, World, power};
use std::sync::Arc;

pub const LENGTH: f64 = 2.6;
pub const BEAM: f64 = 1.3;
const DEPTH: f64 = 0.38;
/// Friction of smooth polyethylene, such that it slides on concrete at 0.3.
const SLICK: f64 = 0.11;
/// The mast amidships that carries lights and camera: how far forward it stands, and half the width and the top above the water of
/// its crossarm and of what stands on that, m.
const MAST: f64 = 0.1;
const ARM: Vec2 = Vec2::new(0.26, 1.32);
const EYE: Vec2 = Vec2::new(0.06, 1.65);
/// Static thrust of one jet, N.
const THRUST: f64 = 380.0;
/// Speed at which a jet no longer pushes, m/s.
const JET: f64 = 7.5;
/// Reverse buckets turn back less than half of the flow.
const ASTERN: f64 = 0.45;
/// Seconds in which an impeller comes up to speed, and how much more than the difference it is asked for meanwhile.
const LAG: f64 = 0.35;
const LEAD: f64 = 1.5;
/// How far each jet sits from the centreline, m.
const SPREAD: f64 = 0.32;
const COLUMNS: (usize, usize) = (12, 5);
/// Speed at which its bow wave is as long as the hull, m/s, and what making waves costs beyond it, as a share of its weight.
const HUMP: f64 = 2.525;
const WAVES: f64 = 0.13;
/// What somebody on board adds with a boat hook when it is aground, N.
const HOOK: f64 = 150.0;
/// A mooring line: how it stretches, N/m, and how it dampens, N s/m.
const LINE: (f64, f64) = (300.0, 130.0);

pub struct Boat {
    pub body: BodyId,
    pub battery: Battery,
    /// Left and right jets, -1 to 1.
    pub throttle: [f64; 2],
    /// Reached so far: impellers take a moment.
    pub jets: [f64; 2],
    pub watts: f64,
    pub load: Vec<(Vec3, f64)>,
    pub afloat: bool,
    /// Lying on something: whoever is aboard pushes the way the jets do.
    pub aground: bool,
    pub powered: bool,
    /// Where lines hold it by bow and stern until its jets first start.
    pub berth: Option<[Vec2; 2]>,
}

/// Bow and stern along the keel, m.
const ENDS: [f64; 2] = [LENGTH * 0.5, -LENGTH * 0.5];

/// Underside of the hull: a shallow vee, swept up at the bow.
fn keel(x: f64, y: f64) -> f64 {
    let bow = ((x - 0.45) / (LENGTH * 0.5 - 0.45)).max(0.0);
    -0.16 + 0.24 * bow * bow + 0.10 * (y / (BEAM * 0.5)).abs()
}

impl Boat {
    pub const MASS: f64 = 85.0;
    pub const PAYLOAD: f64 = 300.0;
    /// The most that is ever asked of it through the water, m/s.
    pub const SPEED: f64 = 3.6;

    fn definition(load: &[(Vec3, f64)]) -> BodyDef {
        let shell = Material { friction: SLICK, ..Surface::Plastic.material() };
        let l = LENGTH * 0.5;
        let profile = [
            Vec2::new(-l, keel(-l, 0.0)),
            Vec2::new(0.45, keel(0.45, 0.0)),
            Vec2::new(0.95, keel(0.95, 0.0)),
            Vec2::new(l, keel(l, 0.0)),
            Vec2::new(l, DEPTH - 0.16),
            Vec2::new(-l, DEPTH - 0.16),
        ];
        let upright = |wide: f64, from: f64, to: f64| (Arc::new(Hull::cuboid(Vec3::new(0.05, wide, (to - from) * 0.5))), Pose::at(Vec3::new(MAST, 0.0, (from + to) * 0.5)));
        let (arm, eye) = (upright(ARM.x, DEPTH - 0.2, ARM.y), upright(EYE.x, ARM.y, EYE.y));
        let mut def = BodyDef::default()
            .solid(Arc::new(Hull::prism(&profile, BEAM * 0.5)), Pose::IDENTITY, shell, 40.0)
            .shell(arm.0, arm.1, shell)
            .shell(eye.0, eye.1, shell)
            .ballast(Vec3::new(-0.35, 0.0, -0.08), Vec3::new(0.45, 0.35, 0.06), 45.0);
        for (at, mass) in load {
            def = def.ballast(*at, Vec3::new(0.35, 0.2, 0.2), *mass);
        }
        def
    }

    pub fn new(world: &mut World, at: Pose) -> Self {
        let mut body = Self::definition(&[]).build(at);
        body.sleeps = false;
        body.layer = crate::layer::CRAFT;
        body.mask = !crate::layer::FOLIAGE;
        Self {
            body: world.add(body),
            battery: Battery::new(Rating { volts: 48.0, amp_hours: 80.0, milliohms: 12.0 }),
            throttle: [0.0; 2],
            jets: [0.0; 2],
            watts: 0.0,
            load: Vec::new(),
            afloat: false,
            aground: false,
            powered: true,
            berth: None,
        }
    }

    /// Ties it up where it lies.
    pub fn moor(mut self, world: &World) -> Self {
        let frame = world.body(self.body).frame();
        self.berth = Some(ENDS.map(|x| frame.point(Vec3::X * x).truncate()));
        self
    }

    pub fn stow(&mut self, world: &mut World, load: Vec<(Vec3, f64)>) {
        world.body_mut(self.body).refit(Self::definition(&load));
        self.load = load;
    }

    /// The most one jet pushes at a speed through the water, ahead and astern, N.
    fn range(speed: f64) -> (f64, f64) {
        (THRUST * (1.0 - speed / JET).clamp(0.3, 1.0), -THRUST * ASTERN)
    }

    /// What it takes to turn it, with the water that turns along, kg m².
    pub fn heft(&self, world: &World) -> f64 {
        1.3 * world.body(self.body).inertia().z_axis.z
    }

    /// How quickly it takes up or stops a turn while it makes some speed through the water, rad/s².
    pub fn swing(&self, world: &World, speed: f64) -> f64 {
        let (most, least) = Self::range(speed);
        0.7 * (most - least) * SPREAD / self.heft(world)
    }

    /// Sets the jets for a push along the keel (N) and a turning moment (N m, counter-clockwise). When both are not to be
    /// had, turning gets the larger share, but never by going on where it is to stop. `speed` is through the water.
    pub fn thrust(&mut self, ahead: f64, moment: f64, speed: f64) {
        let (most, least) = Self::range(speed);
        let ahead = ahead * 0.5;
        let twist = if ahead > 0.0 { (ahead - least).min((most - least) * (0.5 - 0.225 * (ahead / most).min(1.0))) } else { 0.5 * (ahead.max(least) - 2.0 * least) };
        let twist = (moment / (2.0 * SPREAD)).clamp(-twist, twist);
        let ahead = ahead.max(least + twist.abs()).min(most - twist.abs());
        let goal = [ahead - twist, ahead + twist].map(|f| if f >= 0.0 { (f / most).sqrt().min(1.0) } else { -(f / least).sqrt().min(1.0) });
        // Impellers get there sooner when they are asked for a little more than is wanted.
        self.throttle = [0, 1].map(|i| (goal[i] + (LEAD * (goal[i] - self.jets[i])).clamp(-0.25, 0.25)).clamp(-1.0, 1.0));
    }

    /// Roughly what the hull resists at a speed through the water, N: friction, and the waves it makes with its weight.
    pub fn drag(&self, speed: f64) -> f64 {
        let hump = power(speed / HUMP, 4);
        speed * (13.5 + 9.5 * speed.abs()) + WAVES * G * (Self::MASS + self.aboard()) * hump / (1.0 + hump) * speed.signum()
    }

    /// Seconds in which it loses most of its way sideways: its flank is a bluff plate, and the deeper it lies the more of it
    /// is in the water, but the heavier it is.
    pub fn skid(&self) -> f64 {
        let mass = Self::MASS + self.aboard();
        let deep = 0.05 + mass / (1000.0 * LENGTH * BEAM);
        mass / (30.0 * LENGTH * BEAM + 0.5 * 600.0 * LENGTH * deep)
    }

    /// What it makes good through the water with whoever is aboard, m/s, and still has something left to steer with.
    pub fn pace(&self) -> f64 {
        let spare = |v: f64| 1.6 * THRUST * (1.0 - v / JET) - self.drag(v);
        let (mut low, mut high) = (0.0, Self::SPEED);
        for _ in 0..12 {
            let v = 0.5 * (low + high);
            *(if spare(v) > 0.0 { &mut low } else { &mut high }) = v;
        }
        high
    }

    pub fn aboard(&self) -> f64 {
        self.load.iter().map(|l| l.1).sum()
    }

    pub fn actuate(&mut self, world: &mut World, water: Option<&Water>, air: &Air, time: f64, h: f64) {
        let live = self.powered && !self.battery.empty();
        for i in 0..2 {
            let goal = if live { self.throttle[i].clamp(-1.0, 1.0) } else { 0.0 };
            self.jets[i] += (goal - self.jets[i]) * (h / LAG).min(1.0);
        }
        let body = world.body_mut(self.body);
        let frame = body.frame();
        let q = frame.q;
        let inv = q.inverse();
        self.afloat = false;
        let mut spent = 0.0;

        if let Some(water) = water {
            let (nx, ny) = COLUMNS;
            let (dx, dy) = (LENGTH / nx as f64, BEAM / ny as f64);
            let area = dx * dy;
            let mut wet = 0;
            let mut stream = Vec2::ZERO;
            for i in 0..nx {
                let x = -LENGTH * 0.5 + dx * (i as f64 + 0.5);
                for j in 0..ny {
                    let y = -BEAM * 0.5 + dy * (j as f64 + 0.5);
                    let low = frame.point(Vec3::new(x, y, keel(x, y)));
                    let Some(here) = water.at(low.truncate()) else { continue };
                    let swell = water.swell(low.truncate(), time, here.depth);
                    let sunk = (here.level + swell.height - low.z).clamp(0.0, DEPTH + 0.05);
                    if sunk <= 0.0 {
                        continue;
                    }
                    wet += 1;
                    stream += here.flow;
                    let arm = low + Vec3::Z * sunk * 0.5 - body.pose.p;
                    let slip = inv * (body.velocity_at(arm) - here.flow.extend(0.0) - swell.motion);
                    let lift = 1000.0 * G * area * sunk;
                    // Water presses at right angles to its surface.
                    let mut f = (-swell.slope).extend(1.0) * lift;
                    // Lengthwise: skin friction, plus wave-making in proportion to displacement past the hump.
                    let hump = power(slip.x / HUMP, 4);
                    let waves = WAVES * lift * hump / (1.0 + hump) * slip.x.signum();
                    // Sideways the immersed flank is a bluff plate, shared by the columns across it.
                    let flank = 0.5 * 1000.0 * 1.2 * sunk / BEAM;
                    let side = Vec3::new(
                        -slip.x * area * (5.0 + 3.5 * slip.x.abs()) - waves,
                        -slip.y * area * (30.0 + flank * slip.y.abs()),
                        -slip.z * area * (650.0 + 900.0 * slip.z.abs()),
                    );
                    f += q * side;
                    body.push(f, arm);
                }
            }
            if wet > 0 {
                self.afloat = true;
                let stream = (stream / wet as f64).extend(0.0);
                for (i, y) in [SPREAD, -SPREAD].iter().enumerate() {
                    // Water is drawn in near the keel, where it stays immersed.
                    let nozzle = Vec3::new(-LENGTH * 0.5 + 0.12, *y, keel(-1.0, 0.12));
                    let arm = body.arm(nozzle);
                    let at = body.pose.p + arm;
                    let drowned = water.at(at.truncate()).is_some_and(|w| w.level > at.z);
                    if !drowned {
                        continue;
                    }
                    let speed = (inv * (body.velocity_at(arm) - stream)).x;
                    let jet = self.jets[i];
                    let push = jet * jet.abs() * THRUST * if jet < 0.0 { ASTERN } else { (1.0 - speed / JET).clamp(0.0, 1.0) };
                    body.push(q * Vec3::X * push, arm);
                    spent += power(jet.abs(), 3) * THRUST * JET * 0.5 / 0.55;
                }
            }
        }
        if self.aground {
            let way = (self.jets[0] + self.jets[1]).clamp(-1.0, 1.0);
            body.push(q * Vec3::X * way * HOOK * self.load.len() as f64, Vec3::ZERO);
        }
        if self.throttle != [0.0; 2] {
            self.berth = None;
        }
        for (x, held) in ENDS.into_iter().zip(self.berth.into_iter().flatten()) {
            let arm = body.arm(Vec3::X * x);
            let pull = (held - (body.pose.p + arm).truncate()) * LINE.0 - body.velocity_at(arm).truncate() * LINE.1;
            body.push(pull.extend(0.0), arm);
        }
        let p = body.pose.p;
        let wind = air.at(p, 1.0, 0.0) - body.vel;
        let local = inv * wind;
        let blow = local * Vec3::new(0.35, 0.85, 0.0) * (0.5 * air.density * local.length());
        body.push(q * blow, Vec3::ZERO);
        self.watts = if live { 40.0 + spent } else { 0.0 };
        self.battery.draw(self.watts, h);
    }
}
