//! Every fault an examiner may note, committed on purpose.

use hd_sim::Sim;
use hd_sim::exam::{Fault, Leg, Part, Task, Verdict};
use hd_sim::log::Fact;
use hd_sim::order::Order;
use hd_sim::physics::{Vec2, Vec3};
use hd_sim::scenario::Scenario;
use hd_sim::unit::Hands;
use std::path::Path;

/// A test that asks only for `tasks`. The vehicle starts so far `aside`.
fn lesson(name: &str, tasks: &[Task], limit: f64, aside: f64) -> Sim {
    let sites = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sites");
    let mut scenario = Scenario::read(&sites, name).expect("a lesson");
    scenario.units[0].at.x += aside;
    let exam = scenario.exam.as_mut().expect("a test");
    let title = exam.parts[0].title.clone();
    exam.parts = vec![Part { title, limit, mode: None, legs: tasks.iter().map(|t| Leg { say: String::new(), task: t.clone() }).collect() }];
    exam.pace = None;
    Sim::build(&sites, scenario).expect("a site")
}

fn steer(s: &mut Sim, hands: Hands) {
    let unit = s.units[0].id.clone();
    s.order(Order::Hands { unit, hands }).ok();
    s.run(0.1);
}

/// A flying test that begins at three metres above the pad, and somebody who has climbed there by hand.
fn aloft(task: Task, limit: f64) -> Sim {
    let mut s = lesson("field/second", &[Task::Hover { at: PAD, seconds: 2.0 }, task], limit, 0.0);
    let unit = s.units[0].id.clone();
    s.order(Order::Check { unit }).expect("ready");
    while s.trial.as_ref().is_some_and(|t| t.leg == 0) && s.time < 60.0 {
        let z = ((PAD.z - s.units[0].nav.height) * 0.5).clamp(-0.4, 0.4);
        steer(&mut s, Hands { z, ..Hands::default() });
    }
    s
}

/// The faults noted while `hands` steer for up to 25 seconds, and how it ended. They know the time and how far from the
/// pad they are.
fn mark(mut s: Sim, hands: &dyn Fn(f64, Vec3) -> Hands) -> (Vec<Fault>, Option<Verdict>) {
    let begun = s.time;
    while s.time < begun + 25.0 && s.trial.as_ref().is_some_and(|t| t.verdict.is_none()) {
        let hands = hands(s.time - begun, s.units[0].nav.pos - PAD);
        steer(&mut s, hands);
    }
    let trial = s.trial.as_ref().expect("a test");
    println!("{:.1} s, {:.2}, {:?}", s.time - begun, s.units[0].nav.pos, trial.faults);
    assert_eq!(s.log.count(|f| matches!(f, Fact::Docked { .. })), trial.faults.len(), "the candidate hears of every one");
    (trial.faults.clone(), trial.verdict)
}

const PAD: Vec3 = Vec3::new(0.0, 30.0, 3.0);

fn spin(seconds: f64) -> Task {
    Task::Spin { at: PAD, turns: 1.0, seconds }
}

fn line(heading: Option<f64>, wide: bool) -> Task {
    Task::Line { to: PAD + Vec3::Y * 60.0, heading, cut: None, wide }
}

fn land(aside: f64) -> Task {
    Task::Land { at: PAD.truncate() + Vec2::X * aside }
}

#[test]
fn every_fault_in_the_air_is_noted() {
    let still = Hands::default();
    let turn = |r: f64| move |_: f64, _: Vec3| Hands { r, ..still };
    let sink = |z: f64| move |_: f64, _: Vec3| Hands { z, ..still };
    let fly = |task: Task, limit: f64, hands: &dyn Fn(f64, Vec3) -> Hands| mark(aloft(task, limit), hands);
    let cases = [
        // Clockwise, though the other way round was asked for.
        (Fault::Astray, fly(spin(12.0), 90.0, &turn(0.6))),
        (Fault::TooFast, fly(spin(40.0), 90.0, &turn(-0.6))),
        (Fault::TooSlow, fly(spin(2.0), 90.0, &turn(-0.6))),
        (Fault::Wild, fly(line(None, false), 90.0, &|_, _| Hands { x: 1.0, ..still })),
        (Fault::Jerky, fly(line(None, false), 90.0, &|t, _| Hands { x: if ((t / 1.2) as usize).is_multiple_of(2) { 1.0 } else { -1.0 }, ..still })),
        (Fault::Heading, fly(line(Some(180.0), false), 90.0, &|_, _| Hands { x: 0.2, ..still })),
        (Fault::Height, fly(line(None, false), 90.0, &|t, _| Hands { x: 0.1, z: if t < 2.0 { 0.5 } else { 0.0 }, ..still })),
        (Fault::OffLine, fly(line(None, false), 90.0, &|_, at| Hands { x: 0.1, y: (1.9 - at.x) * 0.05, ..still })),
        (Fault::WayOff, fly(line(None, false), 90.0, &|_, _| Hands { y: 0.3, ..still })),
        (Fault::MissedCircle, fly(land(1.6), 90.0, &sink(-0.4))),
        (Fault::Overtime, fly(line(None, false), 20.0, &|_, _| still)),
    ];
    for (fault, (faults, verdict)) in cases {
        assert!(faults.contains(&fault), "{fault:?}: {faults:?}");
        assert_eq!(faults.iter().map(|f| f.points()).sum::<f64>() > 30.0, verdict == Some(Verdict::Failed), "{fault:?}: {faults:?}, {verdict:?}");
    }
}

/// Its own autopilot always comes down gently; one from outside may let it drop the last bit.
#[test]
fn a_hard_landing_costs_marks() {
    let down = Hands { z: -1.0, ..Hands::default() };
    assert_eq!(mark(aloft(land(0.0), 90.0), &|_, _| down), (vec![], Some(Verdict::Passed)));
    let mut s = aloft(land(0.0), 90.0);
    while s.units[0].nav.height > 0.4 {
        steer(&mut s, down);
    }
    s.units[0].drive(Some(&[0.0; 4]));
    s.run(2.0);
    assert_eq!((&s.trial.as_ref().expect("a test").faults[..], s.units[0].harm), (&[Fault::HardLanding][..], None));
}

/// Into a cone with one track, and nowhere near enough room to turn.
#[test]
fn a_robot_that_hits_something_loses_marks() {
    let far = Task::Gate { at: Vec2::new(74.0, 60.0), radius: 0.5 };
    // Touched gently, nobody minds.
    for (x, faults) in [(1.0, vec![Fault::Collision]), (0.3, vec![])] {
        assert_eq!(mark(lesson("field/crawler", std::slice::from_ref(&far), 60.0, 0.3), &|_, _| Hands { x, ..Hands::default() }).0, faults);
    }
}
