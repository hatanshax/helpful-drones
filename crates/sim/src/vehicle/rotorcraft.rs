//! A multirotor: rotors on a rigid frame, driven by an autopilot or by raw motor commands.

use super::battery::{Battery, Rating};
use super::pilot::{Nav, Pilot};
use super::rotor::{Blade, Load, Spin, Stream};
use crate::surface::Surface;
use hd_physics::{Body, BodyDef, BodyId, Hull, Mat3, Pose, Vec2, Vec3, World, power};
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct Mount {
    pub at: Vec3,
    /// +1 turns counter-clockwise seen from above.
    pub turn: f64,
}

/// What the manufacturer's data sheet would say.
#[derive(Clone, Debug)]
pub struct Airframe {
    pub name: &'static str,
    pub rotors: Vec<Mount>,
    pub blade: Blade,
    /// Rotor speed at full throttle and full charge, rad/s.
    pub full_speed: f64,
    /// Time constant of a motor, s.
    pub lag: f64,
    /// Motor and controller together.
    pub efficiency: f64,
    /// Avionics, camera and radio, W.
    pub idle: f64,
    /// Ready to fly, without payload, kg.
    pub mass: f64,
    pub payload: f64,
    pub half: Vec3,
    /// Drag coefficient times area along each body axis, m2.
    pub drag_area: Vec3,
    pub tilt: f64,
    pub speed: f64,
    pub climb: f64,
    pub sink: f64,
    pub pack: Rating,
}

/// Counted counter-clockwise from the nose, seen from above. As customary, the one on the front right turns that way, too.
fn ring_of(count: usize, radius: f64, height: f64, first: f64) -> Vec<Mount> {
    (0..count)
        .map(|i| {
            let a = first + std::f64::consts::TAU * i as f64 / count as f64;
            Mount { at: Vec3::new(radius * a.cos(), radius * a.sin(), height), turn: if i % 2 == 0 { -1.0 } else { 1.0 } }
        })
        .collect()
}

impl Airframe {
    /// Heavy-lift hexacopter in the class of the DJI Matrice 600 Pro.
    pub fn hexa() -> Self {
        Self {
            name: "hexa",
            rotors: ring_of(6, 0.5665, 0.10, std::f64::consts::FRAC_PI_6),
            blade: Blade::FOLDING_21,
            full_speed: 495.0,
            lag: 0.055,
            efficiency: 0.82,
            idle: 22.0,
            mass: 9.5,
            payload: 6.0,
            half: Vec3::new(0.20, 0.20, 0.11),
            drag_area: Vec3::new(0.085, 0.085, 0.16),
            tilt: 25_f64.to_radians(),
            speed: 18.0,
            climb: 5.0,
            sink: 3.0,
            // Six TB47S packs.
            pack: Rating { volts: 22.2, amp_hours: 27.0, milliohms: 2.6 },
        }
    }

    /// Long-endurance quadcopter in the class of the DJI Matrice 350 RTK.
    pub fn quad() -> Self {
        Self {
            name: "quad",
            rotors: ring_of(4, 0.4475, 0.06, std::f64::consts::FRAC_PI_4),
            // Six-way vision, RTK and dual-band radio.
            idle: 40.0,
            mass: 6.47,
            payload: 2.7,
            half: Vec3::new(0.18, 0.14, 0.10),
            // What a 30 degree tilt can push at 23 m/s.
            drag_area: Vec3::new(0.066, 0.075, 0.13),
            tilt: 30_f64.to_radians(),
            speed: 23.0,
            climb: 6.0,
            sink: 5.0,
            // Two TB65 packs.
            pack: Rating { volts: 44.76, amp_hours: 11.76, milliohms: 12.0 },
            ..Self::hexa()
        }
    }

    fn definition(&self, payload: f64) -> BodyDef {
        let arm = 0.045;
        let motors = self.mass * 0.055;
        let shell = Surface::Plastic.material();
        let reach = self.rotors[0].at.truncate().length();
        let legs = -self.half.z - 0.32;
        let mut def = BodyDef::default().ballast(Vec3::new(0.0, 0.0, 0.02), self.half, self.mass - motors * self.rotors.len() as f64 - 0.8);
        def = def.shell(Arc::new(Hull::cuboid(self.half)), Pose::IDENTITY, shell);
        for r in &self.rotors {
            def = def.ballast(r.at - Vec3::Z * 0.03, Vec3::splat(0.03), motors);
        }
        // Propeller discs strike things: one thin slab per rotor.
        let disc = Arc::new(Hull::cuboid(Vec3::new(self.blade.radius * 0.75, self.blade.radius * 0.75, 0.012)));
        for r in &self.rotors {
            def = def.shell(disc.clone(), Pose::at(r.at), shell);
        }
        let skid = Arc::new(Hull::cuboid(Vec3::new(0.22, arm * 0.4, arm * 0.4)));
        for side in [-1.0, 1.0] {
            def = def.solid(skid.clone(), Pose::at(Vec3::new(0.0, side * reach * 0.45, legs)), shell, 0.4);
        }
        if payload > 0.0 {
            def = def.ballast(Vec3::new(0.0, 0.0, -self.half.z - 0.08), Vec3::splat(0.08), payload);
        }
        def
    }

    /// How far the tips of the rotors reach out from the middle.
    pub fn reach(&self) -> f64 {
        self.rotors.iter().map(|r| r.at.truncate().length()).fold(0.0, f64::max) + self.blade.radius
    }

    /// Height of the body origin above the skids' soles.
    pub fn stance(&self) -> f64 {
        self.half.z + 0.32 + 0.018
    }

    /// Rotor speed that gives a thrust in still air: blade element and momentum theory in closed form.
    fn speed_for(&self, thrust: f64, density: f64) -> f64 {
        let b = &self.blade;
        let t = thrust.max(0.0);
        let k = density * b.area() * 0.5 * b.solidity * 5.7;
        let c1 = k * b.pitch / 3.0;
        let c2 = k * 0.5 * (t / (2.0 * density * b.area())).sqrt();
        (c2 + (c2 * c2 + 4.0 * c1 * t).sqrt()) / (2.0 * c1) / b.radius
    }
}

pub struct Rotorcraft {
    pub frame: Airframe,
    pub body: BodyId,
    pub battery: Battery,
    pub pilot: Pilot,
    /// Raw motor commands, 0 to 1, that bypass the pilot when set.
    pub direct: Option<Vec<f64>>,
    pub failed: Vec<bool>,
    pub spins: Vec<Spin>,
    pub load: f64,
    /// Electric power, W.
    pub watts: f64,
    /// Worst vortex-ring intensity among the rotors.
    pub ring: f64,
    clock: f64,
}

/// Air and ground around the aircraft during one step.
#[derive(Clone, Copy, Debug)]
pub struct Around {
    pub wind: Vec3,
    pub density: f64,
    /// Of the body origin above whatever is below.
    pub height: f64,
}

impl Rotorcraft {
    pub fn new(world: &mut World, frame: Airframe, at: Pose) -> Self {
        let mut body = frame.definition(0.0).build(at);
        body.sleeps = false;
        body.layer = crate::layer::CRAFT;
        let n = frame.rotors.len();
        Self {
            body: world.add(body),
            battery: Battery::new(frame.pack.clone()),
            pilot: Pilot::new(&frame),
            direct: None,
            failed: vec![false; n],
            spins: vec![Spin::default(); n],
            load: 0.0,
            watts: 0.0,
            ring: 0.0,
            clock: 0.0,
            frame,
        }
    }

    pub fn carry(&mut self, world: &mut World, payload: f64) {
        self.load = payload;
        world.body_mut(self.body).refit(self.frame.definition(payload));
        self.pilot.mass = self.frame.mass + payload;
    }

    pub fn flying(&self) -> bool {
        self.pilot.live() || self.direct.as_ref().is_some_and(|m| m.iter().any(|x| *x > 0.02))
    }

    /// Outer loops, once per step.
    pub fn think(&mut self, nav: &Nav, dt: f64) {
        self.pilot.loose = self.failed.contains(&true);
        self.pilot.steer(nav, dt);
    }

    /// Inner loop and aerodynamics, every sub-step.
    pub fn actuate(&mut self, world: &mut World, around: &Around, h: f64) {
        self.clock += h;
        let body = world.body_mut(self.body);
        let n = self.frame.rotors.len();
        let sag = self.battery.volts / self.battery.full_volts();
        let ceiling = if self.battery.empty() { 0.0 } else { self.frame.full_speed * sag };
        let wanted: Vec<f64> = if let Some(raw) = &self.direct {
            raw.iter().map(|x| ceiling * x.clamp(0.0, 1.0)).collect()
        } else if self.pilot.live() {
            let rate = body.pose.q.inverse() * body.spin;
            let twist = self.pilot.twist(body.pose.q, rate, body.inertia(), h);
            let most = {
                // Thrust at the ceiling, with a margin for inflow.
                let unit = self.frame.speed_for(10.0, around.density);
                10.0 * power(ceiling / unit, 2) * 0.98
            };
            // A motor that is out takes the one opposite with it.
            let turning = n.saturating_sub(2 * self.failed.iter().filter(|f| **f).count());
            self.pilot.most = most * turning as f64;
            let forces = self.mix(body, [self.pilot.thrust, twist.x, twist.y, twist.z], most);
            forces.iter().map(|f| self.frame.speed_for(*f, around.density).clamp(40.0, ceiling.max(40.0))).collect()
        } else {
            vec![0.0; n]
        };

        let q = body.pose.q;
        let inv = q.inverse();
        let mut shaft = 0.0;
        self.ring = 0.0;
        for i in 0..n {
            let target = if self.failed[i] || self.battery.empty() { 0.0 } else { wanted[i] };
            let lag = if target < self.spins[i].speed { self.frame.lag * 1.4 } else { self.frame.lag };
            self.spins[i].speed += (target - self.spins[i].speed) * (h / lag).min(1.0);
            let mount = &self.frame.rotors[i];
            let arm = body.arm(mount.at);
            let air = inv * (body.velocity_at(arm) - around.wind);
            let hub = around.height + (q * mount.at).z;
            let stream = Stream { climb: air.z, slide: Vec2::new(air.x, air.y), density: around.density, height: hub };
            let load: Load = self.spins[i].step(&self.frame.blade, &stream, h);
            self.ring = self.ring.max(load.ring);
            // In the vortex ring state the wake sheds in bursts, each rotor on its own.
            let shake = load.ring * 0.28 * ((self.clock * 23.0 + i as f64 * 2.1).sin() * 0.6 + (self.clock * 37.0 + i as f64 * 4.7).sin() * 0.4);
            let force = Vec3::new(load.side.x, load.side.y, load.thrust * (1.0 + shake));
            body.push(q * force, arm);
            body.twist(q * Vec3::new(0.0, 0.0, -mount.turn * load.torque));
            shaft += load.torque * self.spins[i].speed;
        }
        let air = inv * (body.vel - around.wind);
        let drag = -air * self.frame.drag_area * (0.5 * around.density * air.length());
        body.push(q * drag, Vec3::ZERO);
        // Fuselage and propellers resist turning.
        body.twist(q * (rate_drag(&self.frame, inv * body.spin)));
        self.watts = self.frame.idle + shaft / self.frame.efficiency;
        self.battery.draw(self.watts, h);
    }

    /// Splits a wanted thrust and torque among the working rotors. Being level outranks height, and both outrank heading.
    fn mix(&self, body: &Body, want: [f64; 4], most: f64) -> Vec<f64> {
        use least_squares::solve;
        let n = self.frame.rotors.len();
        let ratio = self.torque_ratio();
        let reach = self.frame.rotors[0].at.truncate().length();
        let rows: Vec<[f64; 4]> = self
            .frame
            .rotors
            .iter()
            .map(|r| {
                let a = body.pose.q.inverse() * body.arm(r.at);
                [1.0, a.y / reach, -a.x / reach, -r.turn * ratio / reach]
            })
            .collect();
        let mut goal = [want[0], want[1] / reach, want[2] / reach, want[3] / reach];
        // With a motor out, the one opposite must keep turning or roll control is lost one way.
        // Its unbalanced torque makes the aircraft spin slowly; that is the price.
        let least = if self.pilot.loose { 0.13 } else { 0.02 } * most;
        let mut out = vec![0.0; n];
        let mut free: Vec<bool> = self.failed.iter().map(|f| !f).collect();
        let share = |row: &[f64; 4], x: [f64; 4]| (0..4).map(|k| row[k] * x[k]).sum::<f64>();
        if !self.failed.contains(&true) {
            // Rotors that already give all they have cannot turn it upright: they carry a little less.
            let x = solve(&rows, &free, [1e-6; 4], [0.0, goal[1], goal[2], 0.0]);
            let top = rows.iter().map(|r| share(r, x)).fold(0.0, f64::max);
            goal[0] = goal[0].min(n as f64 * (most - top).max(least));
        }
        for round in 0..4 {
            let mut left = goal;
            for i in (0..n).filter(|i| !free[*i]) {
                for k in 0..4 {
                    left[k] -= rows[i][k] * out[i];
                }
            }
            // Heading gives way first once a motor is out or saturated.
            let ease = if round == 0 && !self.failed.contains(&true) { [1e-6, 1e-6, 1e-6, 1e-6] } else { [3e-2, 1e-4, 1e-4, 0.2] };
            let x = solve(&rows, &free, ease, left);
            let mut clipped = false;
            for i in (0..n).filter(|i| free[*i]).collect::<Vec<_>>() {
                out[i] = share(&rows[i], x);
                if out[i] < least || out[i] > most {
                    out[i] = out[i].clamp(least, most);
                    free[i] = false;
                    clipped = true;
                }
            }
            if !clipped || free.iter().filter(|f| **f).count() < 2 {
                break;
            }
        }
        for i in 0..n {
            if self.failed[i] {
                out[i] = 0.0;
            }
        }
        out
    }

    /// Shaft torque per newton of thrust near hover.
    fn torque_ratio(&self) -> f64 {
        let b = &self.frame.blade;
        let t = self.frame.mass * hd_physics::G / self.frame.rotors.len() as f64;
        let tip = self.frame.speed_for(t, 1.2) * b.radius;
        let v = (t / (2.0 * 1.2 * b.area())).sqrt();
        (b.kappa * v + b.solidity * b.drag / 8.0 * 1.2 * b.area() * power(tip, 3) / t) / tip * b.radius
    }
}

fn rate_drag(frame: &Airframe, rate: Vec3) -> Vec3 {
    let k = 0.02 * frame.mass / 9.5;
    -rate * Vec3::new(k * 4.0, k * 4.0, k) * (1.0 + rate.abs())
}

/// Damped least squares over four wrench components.
mod least_squares {
    pub fn solve(rows: &[[f64; 4]], free: &[bool], ease: [f64; 4], goal: [f64; 4]) -> [f64; 4] {
        let mut m = [[0.0; 5]; 4];
        for (r, _) in rows.iter().zip(free).filter(|(_, f)| **f) {
            for i in 0..4 {
                for j in 0..4 {
                    m[i][j] += r[i] * r[j];
                }
            }
        }
        for i in 0..4 {
            m[i][i] += ease[i];
            m[i][4] = goal[i];
        }
        for i in 0..4 {
            let p = (i..4).max_by(|a, b| m[*a][i].abs().total_cmp(&m[*b][i].abs())).unwrap_or(i);
            m.swap(i, p);
            for j in i + 1..4 {
                let k = m[j][i] / m[i][i];
                for c in i..5 {
                    m[j][c] -= k * m[i][c];
                }
            }
        }
        let mut x = [0.0; 4];
        for i in (0..4).rev() {
            x[i] = (m[i][4] - (i + 1..4).map(|j| m[i][j] * x[j]).sum::<f64>()) / m[i][i];
        }
        x
    }
}

/// Used by the pilot to turn wanted angular acceleration into torque.
pub(super) fn torque_for(inertia: Mat3, rate: Vec3, accel: Vec3) -> Vec3 {
    inertia * accel + rate.cross(inertia * rate)
}
