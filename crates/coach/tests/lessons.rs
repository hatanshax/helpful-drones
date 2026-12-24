//! The coach takes every lesson of the training ground with the sticks. If it cannot pass, neither can a pupil.

use hd_coach::{Coach, Operator};
use hd_sim::exam::{Fault, Verdict};
use hd_sim::order::{Order, Refusal};
use hd_sim::unit::Hands;
use hd_sim::vehicle::Mode;
use hd_sim::{Scenario, Sim};
use std::path::PathBuf;

fn sites() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../sites")
}

fn open(name: &str, seed: u64) -> Sim {
    let mut scenario = Scenario::read(&sites(), name).expect("scenario reads");
    scenario.seed = seed;
    Sim::build(&sites(), scenario).expect("scenario loads")
}

fn passes(name: &str) {
    std::thread::scope(|s| {
        for seed in 1..=6 {
            s.spawn(move || {
                let mut sim = open(name, seed);
                Coach::default().play(&mut sim, 900.0);
                let t = sim.trial.as_ref().expect("a test");
                println!("{name} with seed {seed}: {:?}, {} marks, {:?} after {:.0} s", t.verdict, t.marks, t.faults, sim.time);
                assert!(t.verdict == Some(Verdict::Passed) && t.marks >= 95.0);
                assert!(sim.score().losses.is_empty(), "a demonstration that leaves something out: {:?}", sim.score().losses);
            });
        }
    });
}

#[test]
fn second_class() {
    passes("field/second");
}

#[test]
fn first_class() {
    passes("field/first");
}

#[test]
fn rough_ground() {
    passes("field/crawler");
}

#[test]
fn on_the_water() {
    passes("field/boat");
}

#[test]
fn one_figure_can_be_practised_alone() {
    let mut sim = open("field/second#3", 1);
    assert_eq!(sim.trial.as_ref().expect("a test").exam.parts.len(), 1);
    Coach::default().play(&mut sim, 200.0);
    assert_eq!(sim.trial.expect("a test").verdict, Some(Verdict::Passed));
    assert!(Scenario::read(&sites(), "field/second#4").is_err() && Scenario::read(&sites(), "minase/quake#1").is_err());
}

fn hands(z: f64, x: f64) -> Order {
    Order::Hands { unit: "tsubame".into(), hands: Hands { x, z, ..Hands::default() } }
}

/// Sticks start the motors; nothing takes off, holds or lands by itself.
#[test]
fn a_test_is_flown_by_hand() {
    let mut sim = open("field/first#1", 1);
    let unit = || "tsubame".to_string();
    for order in [
        Order::TakeOff { unit: unit(), height: 5.0 },
        Order::Mode { unit: unit(), mode: Mode::Hold },
        Order::Reach { unit: unit(), x: 0.0, y: 40.0, z: None, speed: None, near: None },
    ] {
        assert_eq!(sim.order(order), Err(Refusal::ByHand));
    }
    sim.order(hands(1.0, 0.0)).expect("starts");
    sim.run(1.0);
    assert!(sim.units[0].airborne());
    assert_eq!(sim.order(Order::Mode { unit: unit(), mode: Mode::Land }), Err(Refusal::ByHand));
}

/// Drifting off the course costs marks first, then it ends the test.
#[test]
fn leaving_the_course_ends_the_test() {
    let mut sim = open("field/second#1", 1);
    let mut coach = Coach::default();
    while sim.trial.as_ref().expect("a test").leg < 2 {
        let until = sim.time + 0.1;
        coach.play(&mut sim, until);
    }
    for _ in 0..200 {
        // The nose points at the examiner by now.
        let _ = sim.order(hands(0.0, 0.12));
        sim.run(0.1);
    }
    let t = sim.trial.expect("a test");
    println!("{:?}", t.faults);
    assert!(t.verdict == Some(Verdict::Failed) && t.faults.last() == Some(&Fault::WayOff) && t.faults.contains(&Fault::OffLine));
}
