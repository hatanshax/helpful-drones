//! What the control station keeps for an operator who has only two eyes and two hands.

use hd_sim::Sim;
use hd_sim::log::{Fact, Mark};
use hd_sim::order::{Order, Stop};
use hd_sim::people::Stage;
use hd_sim::physics::{Vec2, Vec3};
use hd_sim::scenario::{Event, Scenario};
use hd_sim::twin::{PERCH, beside};
use hd_sim::view::Board;
use std::path::{Path, PathBuf};

fn sites() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sites")
}

fn quake() -> Sim {
    Sim::open(&sites(), "minase/quake").expect("scenario loads")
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

/// Laundry beside somebody who has been found looks like a second person for a moment; the first one does not confirm it.
#[test]
fn whoever_has_been_found_vouches_for_nobody_else() {
    let mut s = quake();
    let yuna = s.people[who(&s, "yuna")].at;
    let unit = || "tobi".to_string();
    s.order(Order::Pin { mark: Mark::Person, at: yuna }).expect("a place");
    s.order(Order::Check { unit: unit() }).expect("ready");
    s.order(Order::Go { unit: unit(), route: vec![Stop { x: yuna.x - 8.0, y: yuna.y, z: Some(26.0), speed: Some(9.0), heading: Some(90.0), pause: 0.0 }] }).expect("cleared");
    s.order(Order::Look { unit: unit(), yaw: 0.0, pitch: -1.2, fov: Some(0.3), pan: 0.0 }).expect("a camera");
    s.order(Order::Track { unit: unit(), at: Some(yuna) }).expect("a camera");
    s.run(40.0);
    let (mut shapes, mut best) = (Vec::new(), 0.0_f64);
    while s.time < 460.0 {
        s.run(0.2);
        let b = Board::of(&s);
        shapes.extend(b.units[0].sightings.iter().filter(|v| v.person.is_none() && (v.at - yuna).length() < 4.0).map(|v| (v.at.x * 10.0) as i64));
        best = b.clues.iter().filter(|c| (c.at - yuna).length() < 8.0).map(|c| c.confidence).fold(best, f64::max);
    }
    shapes.dedup();
    println!("{} such shapes, taken for somebody with {:.0} % at most", shapes.len(), best * 100.0);
    assert!(shapes.len() > 1 && best < 0.6);

    for side in [-1.5, 0.0, 1.5] {
        s.order(Order::Pin { mark: Mark::Person, at: yuna + Vec3::new(side, 1.0, 0.0) }).expect("a place");
    }
    assert_eq!(s.reports.len(), 1, "the same person again");
    assert!((s.reports[0].at - yuna).length() < 0.1);
}

/// On the roof of his truck behind a block of flats: from over the flats nobody shows, and that says nothing about him.
#[test]
fn a_house_in_the_way_rules_nobody_out() {
    let mut s = Sim::open(&sites(), "minase/flood").expect("scenario loads");
    let (kota, goro) = (s.people[who(&s, "kota")].at, s.people[who(&s, "goro")].at);
    let blind = s.twin.hidden(kota);
    println!("blind sides {blind:?}");
    assert!(blind.contains(&180.0) && !blind.contains(&0.0) && s.twin.hidden(goro).is_empty());
    let free = beside(Vec2::NEG_Y, &blind);
    assert!(s.twin.overlooks(kota + (free * PERCH[0]).extend(PERCH[1]), kota));

    let unit = || "tobi".to_string();
    let home = s.units[0].home.z;
    let to = |p: Vec3| Order::Go { unit: unit(), route: vec![Stop { x: p.x, y: p.y, z: Some(p.z - home), speed: Some(9.0), heading: None, pause: 0.0 }] };
    let clue = |s: &Sim| Board::of(s).clues.into_iter().find(|c| (c.at - kota).length() < 3.0);
    s.order(Order::Check { unit: unit() }).expect("ready");
    s.order(to(kota + Vec3::new(-11.0, 16.0, 26.0))).expect("cleared");
    s.order(Order::Track { unit: unit(), at: Some(kota) }).expect("a camera");
    while clue(&s).is_none() {
        assert!(s.time < 90.0, "never showed");
        s.run(0.2);
    }
    // On without another look at him, and then for half a minute from the wrong side.
    s.order(Order::Track { unit: unit(), at: None }).expect("a camera");
    s.order(Order::Look { unit: unit(), yaw: 3.0, pitch: -0.3, fov: Some(0.3), pan: 0.0 }).expect("a camera");
    s.order(to(kota + Vec3::new(0.0, -PERCH[0], PERCH[1]))).expect("cleared");
    s.run(25.0);
    s.order(Order::Track { unit: unit(), at: Some(kota) }).expect("a camera");
    s.run(30.0);
    let c = clue(&s).expect("still to be looked into");
    println!("{:.0} % sure, last shown {:.0} s ago", c.confidence * 100.0, s.time - c.time);
    assert!(s.time - c.time > 45.0 && c.hidden.contains(&180.0));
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

/// Somebody in the flood who has lost consciousness can no longer climb into a boat, and no crew can walk to them.
#[test]
fn a_helicopter_fetches_whoever_is_too_weak_for_the_boat() {
    let sites = sites();
    for planned in [true, false] {
        let mut scenario = Scenario::read(&sites, "minase/flood").expect("a scenario");
        if !planned {
            scenario.events.clear();
        }
        let mut s = Sim::build(&sites, scenario).expect("a site");
        let (ryo, sayuri) = (who(&s, "ryo"), who(&s, "sayuri"));
        s.run(300.0);
        for i in [ryo, sayuri] {
            s.order(Order::Pin { mark: Mark::Person, at: s.people[i].at }).expect("a place");
        }
        s.run(1.0);
        assert!(s.people[ryo].stage == Stage::Located && Board::of(&s).helicopter.is_none(), "a boat can still take him");
        s.people[ryo].vitality = 0.3;
        s.people[ryo].advance(Stage::Contacted, s.time);
        s.run(3.0);
        let b = Board::of(&s);
        let due = b.helicopter.expect("on its way");
        assert!(b.people.iter().find(|p| p.id == "ryo").expect("on the board").air);
        s.run(due + 100.0);
        println!("planned {planned}: due in {due:.0} s, {:?} at {:.0} s", s.people[ryo].stage, s.time);
        assert_eq!(s.people[ryo].stage, Stage::Safe);
        assert_eq!(s.log.count(|f| matches!(f, Fact::Faded { person } if person == "ryo")), 1);
        // The scenario's own helicopter still comes for whom it was meant.
        s.run(600.0);
        assert_eq!(s.people[sayuri].stage == Stage::Safe, planned);
    }
}

/// A crewed helicopter has the air to itself. Whoever stays up beside it hears about it once, and pays for it.
#[test]
fn nobody_flies_beside_a_helicopter() {
    let sites = sites();
    let mut scenario = Scenario::read(&sites, "minase/flood").expect("a scenario");
    for e in &mut scenario.events {
        if let Event::Helicopter { at, warning, .. } = e {
            (*at, *warning) = (30.0, 20.0);
        }
    }
    let mut s = Sim::build(&sites, scenario).expect("a site");
    let conflicts = |s: &Sim| s.log.count(|f| matches!(f, Fact::Conflict { .. }));
    s.order(Order::Pin { mark: Mark::Person, at: s.people[who(&s, "sayuri")].at }).expect("a place");
    s.order(Order::Check { unit: "tobi".into() }).expect("ready");
    s.order(Order::TakeOff { unit: "tobi".into(), height: 20.0 }).expect("cleared");
    s.run(25.0);
    assert!(Board::of(&s).helicopter.is_some_and(|t| t > 0.0) && conflicts(&s) == 0, "announced, not here yet");
    s.run(80.0);
    assert_eq!(conflicts(&s), 1);
    let losses = s.score().losses;
    assert!(losses.iter().any(|l| (l.what, l.count, l.points) == ("conflict", 1, 7.0)), "{losses:?}");
}

/// Two spots in one quarter of the town, the smaller one easily forgotten: both are named.
#[test]
fn every_spot_that_was_missed_is_named() {
    let mut s = Sim::open(&sites(), "minase/flood").expect("scenario loads");
    let town = s.scenario.sectors.iter().position(|k| k.name.en == "Nakamachi").expect("a sector");
    let gaps = |s: &mut Sim| {
        s.run(1.5);
        Board::of(s).sectors[town].gaps.clone()
    };
    s.twin.reveal(Vec2::new(30.0, -30.0), 400.0, 0.0);
    assert!(gaps(&mut s).is_empty());
    let missed = [(Vec2::new(105.0, -15.0), 10.0), (Vec2::new(80.0, -54.0), 4.0)];
    for (at, r) in missed {
        let cells = s.twin.inside(&[Vec2::new(-r, -r), Vec2::new(r, -r), Vec2::new(r, r), Vec2::new(-r, r)].map(|d| at + d));
        s.twin.doubt(&cells);
    }
    let found = gaps(&mut s);
    println!("{found:?}");
    assert!(found.len() == 2 && found.iter().zip(missed).all(|(p, (at, r))| (*p - at).length() < 1.5 * r));
}
