//! Lets ArduPilot's own firmware fly or drive a vehicle. It runs as a program on a computer and asks for its sensors over UDP, once
//! for every sub-step: <https://ardupilot.org/dev/docs/sitl-with-JSON.html>.
//!
//! Its home has to be the origin of the site, for it takes positions as metres north, east and down from there.

use crate::station::Autopilot;
use hd_sim::Unit;
use hd_sim::physics::{G, Quat, Vec3, World};
use hd_sim::unit::Model;
use std::f64::consts::{FRAC_1_SQRT_2, TAU};
use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::time::Duration;

/// First number of a call with 16 outputs, and of one with 32.
const SHORT: u16 = 18458;
const LONG: u16 = 29569;
/// How long a silent firmware holds up the simulation before it goes on without.
const PATIENCE: Duration = Duration::from_millis(500);
/// Vibration above this is filtered out by an accelerometer, Hz.
const SMOOTH: f64 = 100.0;

/// Rotors by ArduPilot's motor number, for its frames `HEXA/X` and `QUAD/X`.
const HEXA: [usize; 6] = [4, 1, 0, 3, 5, 2];
const QUAD: [usize; 4] = [3, 1, 0, 2];
/// Outputs for the left and the right side of whatever steers like a tank.
const SIDES: [usize; 2] = [0, 2];

pub struct ArduPilot {
    socket: UdpSocket,
    /// Who called, and the number of the call; none while nobody does.
    peer: Option<(SocketAddr, u32)>,
    /// Velocity one sub-step ago, and what the accelerometer reads.
    before: Option<Vec3>,
    push: Vec3,
}

impl ArduPilot {
    /// Waits for a call at one of this computer's addresses.
    pub fn at(here: IpAddr, port: u16) -> std::io::Result<Self> {
        let socket = UdpSocket::bind((here, port))?;
        socket.set_nonblocking(true)?;
        Ok(Self { socket, peer: None, before: None, push: Vec3::ZERO })
    }

    /// Waits for the next commands, microseconds per output. While nobody calls, nobody waits.
    fn hear(&mut self, state: &str) -> Option<Vec<u16>> {
        let mut packet = [0_u8; 256];
        loop {
            let Ok((n, from)) = self.socket.recv_from(&mut packet) else {
                if self.peer.take().is_some() {
                    self.socket.set_nonblocking(true).ok()?;
                }
                return None;
            };
            let Some((count, outputs)) = read(&packet[..n]) else { continue };
            if self.peer == Some((from, count)) {
                // The answer has not arrived there.
                self.socket.send_to(state.as_bytes(), from).ok()?;
                continue;
            }
            if self.peer.is_none() {
                self.socket.set_nonblocking(false).ok()?;
                self.socket.set_read_timeout(Some(PATIENCE)).ok()?;
            }
            self.peer = Some((from, count));
            return Some(outputs);
        }
    }

    /// What its sensors measure now, in the firmware's axes: ahead, right, down; north, east, down.
    fn sense(&mut self, world: &World, unit: &Unit, time: f64, h: f64) -> String {
        let body = world.body(unit.body());
        let (pose, inv) = (body.frame(), body.frame().q.inverse());
        let raw = (body.vel - self.before.replace(body.vel).unwrap_or(body.vel)) / h + Vec3::Z * G;
        self.push += (raw - self.push) * (h / (h + 1.0 / (TAU * SMOOTH)));
        let battery = unit.battery();
        serde_json::json!({
            "timestamp": time,
            "imu": { "gyro": keel(inv * body.spin), "accel_body": keel(inv * self.push) },
            "position": north(pose.p),
            "velocity": north(body.vel),
            "quaternion": attitude(pose.q),
            "rng_1": (unit.around.height - unit.stance()).max(0.0),
            "battery": { "voltage": battery.volts, "current": unit.watts() / battery.volts.max(1.0) },
        })
        .to_string()
    }
}

impl Autopilot for ArduPilot {
    fn exchange(&mut self, world: &World, unit: &mut Unit, time: f64, h: f64) {
        let state = format!("\n{}\n", self.sense(world, unit, time, h));
        if let Some((peer, _)) = self.peer {
            // Should it be lost, the firmware will ask again.
            let _ = self.socket.send_to(state.as_bytes(), peer);
        }
        let outputs = self.hear(&state).unwrap_or_default();
        let one = |i: usize, rest: f64, span: f64| outputs.get(i).filter(|w| **w > 0).map_or(0.0, |w| (f64::from(*w) - rest) / span);
        let rotors = |order: &[usize]| {
            let mut m = vec![0.0; order.len()];
            order.iter().enumerate().for_each(|(i, k)| m[*k] = one(i, 1000.0, 1000.0));
            m
        };
        unit.drive(Some(&match unit.model {
            Model::Hexa => rotors(&HEXA),
            Model::Quad => rotors(&QUAD),
            Model::Crawler | Model::Boat => SIDES.map(|i| one(i, 1500.0, 500.0)).to_vec(),
        }));
    }
}

/// The number of a call and its outputs.
fn read(packet: &[u8]) -> Option<(u32, Vec<u16>)> {
    let word = |i: usize| Some(u16::from_le_bytes([*packet.get(i)?, *packet.get(i + 1)?]));
    let outputs = match word(0)? {
        SHORT => 16,
        LONG => 32,
        _ => return None,
    };
    let count = u32::from(word(4)?) | u32::from(word(6)?) << 16;
    Some((count, (0..outputs).map(|i| word(8 + 2 * i)).collect::<Option<_>>()?))
}

/// From ahead, left, up to ahead, right, down.
fn keel(v: Vec3) -> [f64; 3] {
    [v.x, -v.y, -v.z]
}

/// From east, north, up to north, east, down.
fn north(v: Vec3) -> [f64; 3] {
    [v.y, v.x, -v.z]
}

/// The same turn between the firmware's axes: w, x, y, z.
fn attitude(q: Quat) -> [f64; 4] {
    let q = Quat::from_xyzw(FRAC_1_SQRT_2, FRAC_1_SQRT_2, 0.0, 0.0) * q * Quat::from_xyzw(1.0, 0.0, 0.0, 0.0);
    [q.w, q.x, q.y, q.z]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speaks_the_firmwares_axes() {
        // Nose to the east, 20 degrees up; to the firmware that is a yaw of 90 degrees and a pitch of 20.
        let pitch = 20_f64.to_radians();
        let [w, x, y, z] = attitude(Quat::from_rotation_y(-pitch));
        let q = Quat::from_xyzw(x, y, z, w);
        let nose = q * Vec3::X;
        assert!((nose - Vec3::new(0.0, pitch.cos(), -pitch.sin())).length() < 1e-9, "{nose}");
        // Its right side points south.
        assert!((q * Vec3::Y - Vec3::NEG_X).length() < 1e-9, "{}", q * Vec3::Y);
        assert_eq!(north(Vec3::new(1.0, 2.0, 3.0)), [2.0, 1.0, -3.0]);
    }

    #[test]
    fn reads_both_kinds_of_call() {
        let packet = |magic: u16, outputs: u16| {
            let mut p = [magic, 400, 7, 1].iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<u8>>();
            p.extend((0..outputs).flat_map(|i| (1000 + i).to_le_bytes()));
            p
        };
        for (magic, n) in [(SHORT, 16), (LONG, 32)] {
            let (count, outputs) = read(&packet(magic, n)).expect("a call");
            assert_eq!((count, outputs.len(), outputs[2]), (65543, n as usize, 1002));
        }
        assert!(read(&packet(1, 16)).is_none() && read(&packet(SHORT, 15)).is_none());
    }
}
