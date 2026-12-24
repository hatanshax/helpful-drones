//! What the tests of whole missions share.
// Not every test needs all of it.
#![allow(dead_code)]

use hd_sim::Sim;
use hd_sim::log::Fact;
use hd_sim::order::{Order, Stop};
use hd_sim::physics::{Pose, Quat, Vec2, Vec3};
use hd_sim::scenario::Scenario;
use hd_sim::unit::{Craft, Hands};
use std::path::{Path, PathBuf};

pub fn sites() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sites")
}

/// A mission without what its scenario has in store, unless a test wants that.
pub fn open(name: &str, change: impl FnOnce(&mut Scenario)) -> Sim {
    let mut scenario = Scenario::read(&sites(), name).expect("a scenario");
    scenario.events.clear();
    change(&mut scenario);
    Sim::build(&sites(), scenario).expect("a site")
}

pub fn who(s: &Sim, id: &str) -> usize {
    s.people.iter().position(|p| p.spec.id == id).expect("known")
}

pub fn count(s: &Sim, pick: impl Fn(&Fact) -> bool) -> usize {
    s.log.count(pick)
}

pub fn stop(at: Vec2, z: f64, speed: f64) -> Stop {
    Stop { x: at.x, y: at.y, z: Some(z), speed: Some(speed), heading: None, pause: 0.0 }
}

pub fn go(unit: &str, to: Stop) -> Order {
    Order::Go { unit: unit.into(), route: vec![to], over: false }
}

pub fn push(unit: &str, x: f64) -> Order {
    Order::Hands { unit: unit.into(), hands: Hands { x, ..Hands::default() } }
}

/// Checked and in the air.
pub fn aloft(s: &mut Sim, unit: &str, height: f64) {
    s.order(Order::Check { unit: unit.into() }).expect("ready");
    s.order(Order::TakeOff { unit: unit.into(), height }).expect("cleared");
    s.run(4.0 + height / 2.0);
}

/// What it cost, by name.
pub fn costs(s: &Sim, what: &str) -> f64 {
    s.score().losses.iter().filter(|l| l.what == what).map(|l| l.points).sum()
}

/// Puts a vehicle somewhere, at rest and with all its parts.
pub fn place(s: &mut Sim, k: usize, at: Vec3, turn: Quat) {
    let parts = match &s.units[k].craft {
        Craft::Ground(c) => c.ids().to_vec(),
        _ => vec![s.units[k].body()],
    };
    let old = s.units[k].frame(&s.world);
    let swing = turn * old.q.inverse();
    for id in parts {
        let body = s.world.body_mut(id);
        body.pose = Pose::new(at + swing * (body.pose.p - old.p), swing * body.pose.q);
        (body.vel, body.spin) = (Vec3::ZERO, Vec3::ZERO);
    }
}

pub fn facing(way: Vec2) -> Quat {
    Quat::from_rotation_z(way.to_angle())
}
