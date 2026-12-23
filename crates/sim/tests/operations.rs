//! What the control station keeps for an operator who has only two eyes and two hands.

use hd_sim::Sim;
use hd_sim::log::Mark;
use hd_sim::order::{Order, Stop};
use hd_sim::people::Stage;
use hd_sim::physics::Vec3;
use hd_sim::view::Board;
use std::path::Path;

fn quake() -> Sim {
    Sim::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sites"), "minase/quake").expect("scenario loads")
}

fn who(s: &Sim, id: &str) -> usize {
    s.people.iter().position(|p| p.spec.id == id).expect("known")
}

/// The aircraft over somebody and on, while nobody looks at its picture.
fn passes(s: &mut Sim, at: Vec3) {
    let unit = || "tobi".to_string();
    let over = |dx: f64| Stop { x: at.x + dx, y: at.y, z: Some(38.0), speed: Some(8.0), heading: None, pause: 0.0 };
    s.order(Order::Check { unit: unit() }).expect("ready");
    s.order(Order::Look { unit: unit(), yaw: 0.0, pitch: -1.15, fov: Some(0.96), pan: 0.0 }).expect("a camera");
    s.order(Order::Go { unit: unit(), route: vec![over(-60.0), over(90.0)] }).expect("cleared");
}

#[test]
fn what_showed_in_passing_is_kept_until_it_is_dealt_with() {
    let mut s = quake();
    let at = s.people[who(&s, "yuna")].at;
    passes(&mut s, at);
    s.run(75.0);
    let b = Board::of(&s);
    assert!(!b.units[0].sightings.iter().any(|v| (v.at - at).length() < 5.0), "still in the picture");
    let clue = b.clues.iter().find(|c| (c.at - at).length() < 3.0).expect("a clue is left");
    println!("seen {:.0} s ago with {:.0} %", b.time - clue.time, clue.confidence * 100.0);
    assert!(clue.confidence > 0.6 && clue.unit == "tobi" && !clue.heard);

    s.order(Order::Pin { mark: Mark::Person, at: clue.at }).expect("a place");
    s.run(0.5);
    assert_eq!(s.people[who(&s, "yuna")].stage, Stage::Located);
    assert!(!Board::of(&s).clues.iter().any(|c| c.id == clue.id), "nothing left to look into");
}

/// Whoever is found too late for the helicopter is fetched all the same.
#[test]
fn a_helicopter_comes_back_for_somebody_found_later() {
    let mut s = quake();
    s.run(1000.0);
    let fumi = who(&s, "fumi");
    assert!(s.visitor.is_none() && s.people[fumi].stage < Stage::Located);
    s.order(Order::Pin { mark: Mark::Person, at: s.people[fumi].at }).expect("a place");
    s.run(1.0);
    let due = Board::of(&s).helicopter.expect("on its way");
    println!("back in {due:.0} s");
    s.run(due + 100.0);
    assert_eq!(s.people[fumi].stage, Stage::Safe);
}
