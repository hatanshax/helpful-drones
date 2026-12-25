//! One instant as it really is, for whoever draws it. Unlike the operator's [`Board`](hd_sim::view::Board),
//! which only knows what the vehicles report.

use hd_sim::env::smoke::Vent;
use hd_sim::ops::{CLIMB, seat_of};
use hd_sim::people::Work;
use hd_sim::physics::{G, Pose, Vec2, Vec3};
use hd_sim::scenario::Posture;
use hd_sim::{Craft, Item, Sim};
use std::f64::consts::{PI, TAU};

#[derive(Clone, Debug, Default)]
pub struct Machine {
    pub pose: Pose3,
    /// From there to where it takes itself to be.
    pub error: Vec3,
    pub eye: Pose3,
    pub fov: f64,
    /// Rotor speeds, rad/s, positive counter-clockwise seen from above.
    pub spins: Vec<f64>,
    /// Flipper angles: front left, front right, rear left, rear right.
    pub flippers: [f64; 4],
    /// Track speeds, m/s, left and right.
    pub belts: [f64; 2],
    /// Water jets, -1 to 1, left and right.
    pub jets: [f64; 2],
    pub mast: f64,
    pub lamp: bool,
    pub thermal: bool,
    pub broken: bool,
    /// Metres above whatever is below.
    pub height: f64,
    /// How hard it bears on the air or the water that carries it, N.
    pub push: f64,
    /// Where the winch line ends.
    pub hook: Option<Vec3>,
    /// Carries something to let down.
    pub laden: bool,
    /// How far the nozzle is turned to the left and up, rad, and the hose as it lies behind the robot.
    pub nozzle: [f64; 2],
    pub hose: Vec<Vec3>,
}

/// A pose that has a neutral value, for building frames up.
#[derive(Clone, Copy, Debug)]
pub struct Pose3(pub Pose);

impl Default for Pose3 {
    fn default() -> Self {
        Self(Pose::IDENTITY)
    }
}

#[derive(Clone, Debug)]
pub struct Figure {
    pub at: Vec3,
    pub yaw: f64,
    pub posture: Posture,
    pub awake: bool,
    pub calling: bool,
    pub buoy: bool,
    /// Climbing into a boat, 0 to 1.
    pub climb: f64,
    /// The boat they sit in, and the crew whose stretcher they lie on.
    pub aboard: Option<usize>,
    pub carried: Option<usize>,
    /// Taken away by the helicopter.
    pub flown: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Stand,
    Walk,
    Run,
    /// Working on their knees.
    Kneel,
    /// Walking with a stretcher.
    Carry,
    Down,
}

#[derive(Clone, Debug)]
pub struct Walker {
    pub at: Vec3,
    pub yaw: f64,
    pub act: Act,
    /// What they work on.
    pub on: Option<Vec3>,
    /// While they walk: how tall they can be there, and the room to their left and right, m.
    pub room: Option<[f64; 3]>,
}

#[derive(Clone, Debug)]
pub struct Parcel {
    pub item: Item,
    pub pose: Pose,
    pub taken: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Flame {
    /// Which piece of goods burns, or has burnt.
    pub id: usize,
    pub at: Vec3,
    pub radius: f64,
    /// kW.
    pub power: f64,
    /// How far its surface has turned to char, 0 to 1.
    pub charred: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Frame {
    pub time: f64,
    pub units: Vec<Machine>,
    pub people: Vec<Figure>,
    pub crews: Vec<Walker>,
    pub parcels: Vec<Parcel>,
    pub flames: Vec<Flame>,
    /// Smoke that leaves the burning building.
    pub vent: Option<Vent>,
    /// The winch of the crewed helicopter, and its hook while the rope is out.
    pub visitor: Option<Vec3>,
    pub hook: Option<Vec3>,
    /// Points along the hose stream.
    pub stream: Vec<Vec3>,
    /// Acceleration of the ground, m/s2.
    pub shake: Vec3,
    pub wind: Vec3,
    /// Pieces that came down since the start; they only ever grow in number.
    pub debris: usize,
}

impl Frame {
    pub fn of(s: &Sim) -> Self {
        Self {
            time: s.time,
            units: (0..s.units.len()).map(|k| machine(s, k)).collect(),
            people: (0..s.people.len()).map(|i| figure(s, i)).collect(),
            crews: s
                .crews
                .iter()
                .map(|c| Walker {
                    at: c.at,
                    yaw: c.yaw,
                    room: c.walking.then(|| s.room(c.at, Vec2::from_angle(c.yaw))),
                    on: match c.work {
                        Work::Freeing { person, .. } => Some(s.people[person].at),
                        Work::Closing { leak, .. } => s.leaks.get(leak).map(|l| l.at.extend(c.at.z)),
                        _ => None,
                    },
                    act: match c.work {
                        Work::Hurt => Act::Down,
                        Work::Carrying { .. } if c.walking => Act::Carry,
                        Work::Freeing { .. } | Work::Closing { .. } => Act::Kneel,
                        _ if c.walking => {
                            if c.hurry {
                                Act::Run
                            } else {
                                Act::Walk
                            }
                        }
                        _ => Act::Stand,
                    },
                })
                .collect(),
            parcels: s.drops.iter().map(|d| Parcel { item: d.item, pose: s.world.body(d.body).frame(), taken: d.taken }).collect(),
            flames: s
                .fires
                .fuels
                .iter()
                .enumerate()
                .map(|(id, f)| Flame { id, at: f.at, radius: f.radius, power: f.power, charred: f.charred() })
                .filter(|f| f.power > 1.0 || f.charred > 0.05)
                .collect(),
            vent: s.smoke.as_ref().map(|m| m.vent()),
            visitor: s.visitor.as_ref().and_then(|v| v.at(s.time)),
            hook: s.visitor.as_ref().and_then(|v| v.hook(s.time)),
            stream: s.jet.clone(),
            shake: s.quake.as_ref().map_or(Vec3::ZERO, |(q, start)| q.at(s.time - start)),
            wind: s.air.way().extend(0.0) * s.air.mean(10.0),
            debris: s.debris.len(),
        }
    }

    /// The instant between this and a later one.
    pub fn blend(&self, next: &Self, t: f64) -> Self {
        if t <= 0.0 {
            return self.clone();
        }
        let mut out = next.clone();
        let mix = |a: f64, b: f64| a + (b - a) * t;
        out.time = mix(self.time, next.time);
        out.shake = self.shake.lerp(next.shake, t);
        for (o, a) in out.units.iter_mut().zip(&self.units) {
            o.pose.0 = between(&a.pose.0, &o.pose.0, t);
            o.error = a.error.lerp(o.error, t);
            o.eye.0 = between(&a.eye.0, &o.eye.0, t);
            o.fov = mix(a.fov, o.fov);
            o.hook = a.hook.zip(o.hook).map(|(p, q)| p.lerp(q, t)).or(o.hook);
            for i in 0..4 {
                o.flippers[i] = mix(a.flippers[i], o.flippers[i]);
            }
            for i in 0..2 {
                o.nozzle[i] = mix(a.nozzle[i], o.nozzle[i]);
            }
        }
        for (o, a) in out.people.iter_mut().zip(&self.people) {
            // Being set down or lifted is a jump, not a slide.
            if (a.at - o.at).length() < 1.0 {
                (o.at, o.yaw) = (a.at.lerp(o.at, t), turn(a.yaw, o.yaw, t));
            }
        }
        for (o, a) in out.crews.iter_mut().zip(&self.crews) {
            (o.at, o.yaw) = (a.at.lerp(o.at, t), turn(a.yaw, o.yaw, t));
        }
        for (o, a) in out.parcels.iter_mut().zip(&self.parcels) {
            o.pose = between(&a.pose, &o.pose, t);
        }
        let mix = |a: Option<Vec3>, b: Option<Vec3>| a.zip(b).map(|(a, b)| a.lerp(b, t)).or(b);
        (out.visitor, out.hook) = (mix(self.visitor, next.visitor), mix(self.hook, next.hook));
        out
    }
}

fn between(a: &Pose, b: &Pose, t: f64) -> Pose {
    Pose::new(a.p.lerp(b.p, t), a.q.slerp(b.q, t))
}

fn turn(a: f64, b: f64, t: f64) -> f64 {
    a + ((b - a + PI).rem_euclid(TAU) - PI) * t
}

fn machine(s: &Sim, k: usize) -> Machine {
    let u = &s.units[k];
    let pose = u.frame(&s.world);
    let mut m = Machine {
        pose: Pose3(pose),
        error: u.gnss.error,
        eye: Pose3(u.eye.pose(&pose)),
        fov: u.eye.fov,
        mast: u.mast,
        lamp: u.lamp,
        thermal: u.eye.thermal,
        broken: u.harm.is_some(),
        height: u.around.height,
        hook: u.winch.map(|w| s.world.body(s.drops[w.drop].body).frame().p),
        laden: !u.cargo.is_empty(),
        ..Default::default()
    };
    if let Some(n) = &u.nozzle {
        (m.nozzle, m.hose) = ([n.yaw, n.pitch], n.line.clone());
    }
    match &u.craft {
        Craft::Air(c) => {
            m.spins = c.spins.iter().zip(&c.frame.rotors).map(|(spin, mount)| spin.speed * mount.turn).collect();
            m.push = if c.flying() { c.pilot.thrust.max(0.0) } else { 0.0 };
        }
        Craft::Ground(c) => {
            m.flippers = c.lifts(&s.world);
            m.belts = c.belts;
        }
        Craft::Sea(c) => {
            m.jets = c.jets;
            m.push = s.world.body(u.body()).mass() * G;
        }
    }
    m
}

fn figure(s: &Sim, i: usize) -> Figure {
    let p = &s.people[i];
    let (mut at, mut yaw) = (p.at, p.yaw);
    if let Some(k) = p.aboard {
        // Seats move with the deck at every step, not only when the operation is reviewed.
        let deck = s.units[k].frame(&s.world);
        let seat = s.people[..i].iter().filter(|o| o.aboard == Some(k)).count();
        let nose = deck.q * Vec3::X;
        (at, yaw) = (deck.point(seat_of(seat)), nose.y.atan2(nose.x));
    }
    Figure {
        at,
        yaw,
        posture: p.posture,
        awake: p.conscious(),
        calling: p.calling(s.time).is_some(),
        buoy: p.kit.contains(&Item::LifeBuoy),
        climb: (p.climb / CLIMB).min(1.0),
        aboard: p.aboard,
        carried: p.crew.filter(|c| matches!(s.crews[*c].work, Work::Carrying { .. })),
        flown: p.flown,
    }
}
