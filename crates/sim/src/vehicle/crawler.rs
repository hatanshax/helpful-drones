//! A tracked rescue robot: two main tracks and four powered flippers.

use super::battery::{Battery, Rating};
use crate::surface::Surface;
use hd_physics::{Belt, BodyDef, BodyId, Hull, Link, Material, Pose, Servo, Vec2, Vec3, World, power};
use std::sync::Arc;

pub const TRACK_RADIUS: f64 = 0.09;
/// Between the sprocket axles.
pub const WHEELBASE: f64 = 0.52;
pub const GAUGE: f64 = 0.42;
pub const TRACK_WIDTH: f64 = 0.09;
pub const FLIPPER: f64 = 0.33;
pub const FLIPPER_ROOT: f64 = 0.085;
pub const FLIPPER_TIP: f64 = 0.05;
const FLIPPER_WIDTH: f64 = 0.05;
pub const TOP_SPEED: f64 = 1.5;
/// Highest step it climbs, m.
pub const STEP: f64 = 0.32;
/// Traction one side can deliver, N.
const PULL: f64 = 420.0;
/// Skid steering slips sideways, so the tracks must run faster than geometry suggests.
const SKID: f64 = 1.45;

/// The outline of a belt running round two pulleys, counter-clockwise seen from the right.
fn stadium(length: f64, r0: f64, r1: f64, arc: usize) -> Vec<Vec2> {
    let lean = ((r0 - r1) / length).asin();
    let mut out = Vec::new();
    for i in 0..=arc {
        let a = -std::f64::consts::FRAC_PI_2 + lean + (std::f64::consts::PI - 2.0 * lean) * i as f64 / arc as f64;
        out.push(Vec2::new(length + r1 * a.cos(), r1 * a.sin()));
    }
    for i in 0..=arc {
        let a = std::f64::consts::FRAC_PI_2 - lean + (std::f64::consts::PI + 2.0 * lean) * i as f64 / arc as f64;
        out.push(Vec2::new(r0 * a.cos(), r0 * a.sin()));
    }
    out
}

pub struct Crawler {
    pub body: BodyId,
    /// Front left, front right, rear left, rear right.
    pub flippers: [BodyId; 4],
    joints: [usize; 4],
    pub battery: Battery,
    /// Wanted forward speed (m/s) and yaw rate (rad/s, left positive).
    pub drive: f64,
    pub turn: f64,
    /// Raw commands for the left and the right track, -1 to 1, that bypass both when set.
    pub direct: Option<[f64; 2]>,
    /// Wanted flipper elevation, front and rear, rad. Zero is level and outstretched.
    pub lift: [f64; 2],
    /// Rights itself with its flippers.
    pub heave: bool,
    pub belts: [f64; 2],
    pub watts: f64,
    pub load: f64,
    /// Rolling resistance on each part, N.
    resist: [f64; 5],
    /// Share of belt speed lost to slip, for the operator.
    pub slip: f64,
    pub powered: bool,
}

/// Mass on the deck: payload plus the folded or extended arm.
#[derive(Clone, Copy, Debug)]
pub struct Trim {
    pub payload: f64,
    pub arm: Vec3,
}

impl Crawler {
    pub const MASS: f64 = 52.0;
    pub const LENGTH: f64 = WHEELBASE + 2.0 * TRACK_RADIUS;
    pub const WIDTH: f64 = GAUGE + TRACK_WIDTH + 2.0 * (FLIPPER_WIDTH + 0.015);

    fn chassis(trim: &Trim) -> BodyDef {
        let shell = Surface::Plastic.material();
        let rubber = Material { friction: 1.0, bounce: 0.0, surface: Surface::Plastic as u8 };
        let track = Arc::new(Hull::prism(&stadium(WHEELBASE, TRACK_RADIUS, TRACK_RADIUS, 6), TRACK_WIDTH * 0.5));
        let back = Vec3::new(-WHEELBASE * 0.5, 0.0, 0.0);
        let mut def = BodyDef::default();
        for side in [1.0, -1.0] {
            def = def.solid(track.clone(), Pose::at(back + Vec3::Y * side * GAUGE * 0.5), rubber, 7.0);
        }
        def = def
            .solid(Arc::new(Hull::cuboid(Vec3::new(0.29, 0.155, 0.065))), Pose::at(Vec3::new(0.0, 0.0, 0.035)), shell, 25.0)
            // Batteries sit low.
            .ballast(Vec3::new(-0.02, 0.0, -0.01), Vec3::new(0.18, 0.12, 0.03), 4.0)
            .ballast(trim.arm, Vec3::splat(0.08), 4.0);
        if trim.payload > 0.0 {
            def = def.ballast(Vec3::new(-0.12, 0.0, 0.16), Vec3::new(0.12, 0.12, 0.06), trim.payload);
        }
        def
    }

    pub fn new(world: &mut World, at: Pose) -> Self {
        let mut body = Self::chassis(&Trim { payload: 0.0, arm: Vec3::new(0.05, 0.0, 0.15) }).build(at);
        body.sleeps = false;
        body.layer = crate::layer::CRAFT;
        for (i, _) in [1.0, -1.0].iter().enumerate() {
            body.colliders[i].belt = Some(Belt { axis: Vec3::Y, speed: 0.0, side_grip: 0.65 });
        }
        let body = world.add(body);
        let rubber = Material { friction: 1.0, bounce: 0.0, surface: Surface::Plastic as u8 };
        let paddle = Arc::new(Hull::prism(&stadium(FLIPPER, FLIPPER_ROOT, FLIPPER_TIP, 5), FLIPPER_WIDTH * 0.5));
        let out = GAUGE * 0.5 + TRACK_WIDTH * 0.5 + 0.015 + FLIPPER_WIDTH * 0.5;
        let mut flippers = [BodyId(0); 4];
        let mut joints = [0; 4];
        for i in 0..4 {
            let (end, side) = (if i < 2 { 1.0 } else { -1.0 }, if i % 2 == 0 { 1.0 } else { -1.0 });
            let axle = Vec3::new(end * WHEELBASE * 0.5, side * out, 0.0);
            let facing = if end > 0.0 { hd_physics::Quat::IDENTITY } else { hd_physics::Quat::from_rotation_z(std::f64::consts::PI) };
            let mut f = BodyDef::default().solid(paddle.clone(), Pose::IDENTITY, rubber, 2.0).build(at.then(&Pose::new(axle, facing)));
            f.sleeps = false;
            f.layer = crate::layer::CRAFT;
            f.colliders[0].belt = Some(Belt { axis: Vec3::Y * end, speed: 0.0, side_grip: 0.65 });
            flippers[i] = world.add(f);
            // Positive angles raise the tip at either end.
            let axis = at.q * Vec3::new(0.0, -end, 0.0);
            joints[i] = world.join(body, Some(flippers[i]), at.point(axle), axis, Link::Hinge { servo: Servo { angle: 0.0, speed: 1.3, torque: 130.0 } });
        }
        Self {
            body,
            flippers,
            joints,
            battery: Battery::new(Rating { volts: 44.4, amp_hours: 16.0, milliohms: 30.0 }),
            drive: 0.0,
            turn: 0.0,
            direct: None,
            lift: [1.2, 1.2],
            heave: false,
            belts: [0.0; 2],
            watts: 0.0,
            load: 0.0,
            resist: [0.0; 5],
            slip: 0.0,
            powered: true,
        }
    }

    pub fn trim(&mut self, world: &mut World, trim: &Trim) {
        self.load = trim.payload;
        world.body_mut(self.body).refit(Self::chassis(trim));
    }

    pub fn ids(&self) -> [BodyId; 5] {
        [self.body, self.flippers[0], self.flippers[1], self.flippers[2], self.flippers[3]]
    }

    pub fn lifts(&self, world: &World) -> [f64; 4] {
        self.joints.map(|j| world.joints[j].angle(&world.bodies))
    }

    /// Ground drag, every sub-step. It fades out at rest instead of chattering.
    pub fn actuate(&mut self, world: &mut World) {
        for (id, force) in self.ids().into_iter().zip(self.resist) {
            let b = world.body_mut(id);
            let v = b.vel;
            b.push(-v * (force / v.length().max(0.05)), Vec3::ZERO);
        }
        if self.heave && self.powered && !self.battery.empty() {
            // The flippers turn right round and lever the hull over. Their tips are not modelled as reaching that
            // far, so what they do to the hull is applied as a moment, within what their motors can hold.
            let b = world.body_mut(self.body);
            let lean = (b.pose.q * Vec3::Z).cross(Vec3::Z);
            let axis = if lean.length() > 0.3 { lean.normalize() } else { b.pose.q * Vec3::Y };
            b.twist(axis * ((1.6 - b.spin.dot(axis)) * 160.0).clamp(-300.0, 300.0));
        }
    }

    /// Track speeds, servos and energy, once per step.
    pub fn think(&mut self, world: &mut World, dt: f64) {
        let live = self.powered && !self.battery.empty();
        let (v, w) = if live { (self.drive.clamp(-TOP_SPEED, TOP_SPEED), self.turn.clamp(-2.0, 2.0)) } else { (0.0, 0.0) };
        let split = w * GAUGE * 0.5 * SKID;
        let over = ((v.abs() + split.abs()) / TOP_SPEED).max(1.0);
        let want = match self.direct {
            Some(raw) if live => raw.map(|x| x.clamp(-1.0, 1.0) * TOP_SPEED),
            _ => [(v - split) / over, (v + split) / over],
        };

        let q = world.body(self.body).pose.q;
        let nose = q * Vec3::X;
        let ids = self.ids();
        let (mut pull, mut drag) = ([0.0; 2], [0.0; 5]);
        for t in world.touches() {
            let Some(k) = ids.iter().position(|b| *b == t.body) else { continue };
            if t.other.is_some_and(|o| ids.contains(&o)) {
                continue;
            }
            let left = match k {
                0 if t.collider > 1 => continue,
                0 => t.collider == 0,
                _ => k % 2 == 1,
            };
            pull[if left { 0 } else { 1 }] += t.drag.dot(nose);
            drag[k] += Surface::of(t.surface).rolling() * t.force;
        }
        self.resist = drag;

        for i in 0..2 {
            let mut step = 2.6 * dt;
            let mut goal = want[i];
            if pull[i].abs() > PULL && pull[i] * goal > 0.0 {
                // The motor stalls rather than pulls harder.
                goal *= power(PULL / pull[i].abs(), 2);
                step *= 3.0;
            }
            self.belts[i] += (goal - self.belts[i]).clamp(-step, step);
        }
        let run = |world: &mut World, id: BodyId, collider: usize, speed: f64| {
            if let Some(b) = world.body_mut(id).colliders[collider].belt.as_mut() {
                b.speed = speed;
            }
        };
        run(world, self.body, 0, self.belts[0]);
        run(world, self.body, 1, self.belts[1]);
        for i in 0..4 {
            run(world, self.flippers[i], 0, self.belts[i % 2]);
            if let Link::Hinge { servo } = &mut world.joints[self.joints[i]].link {
                servo.angle = self.lift[i / 2];
                servo.torque = if live { 130.0 } else { 25.0 };
            }
        }

        let body = world.body(self.body);
        let actual = body.vel.dot(nose);
        let belt = 0.5 * (self.belts[0] + self.belts[1]);
        self.slip = if belt.abs() > 0.1 { (1.0 - actual / belt).clamp(0.0, 1.0) } else { 0.0 };
        // Worm gears hold for free; only moving costs power.
        let servo: f64 = (0..4)
            .map(|i| {
                let j = &world.joints[self.joints[i]];
                if (j.angle(&world.bodies) - self.lift[i / 2]).abs() > 0.03 { j.load.1.min(130.0) * 1.3 / 0.5 } else { 1.0 }
            })
            .sum();
        // The two tracks strain against each other; only the net work leaves the battery.
        let work = (0..2).map(|i| pull[i] * self.belts[i]).sum::<f64>().max(0.0);
        let friction: f64 = self.belts.iter().map(|b| b.abs() * 45.0).sum();
        let watts = if live { 38.0 + servo + (work + friction) / 0.62 } else { 0.0 };
        self.watts += (watts - self.watts) * 0.1;
        self.battery.draw(self.watts, dt);
    }
}
