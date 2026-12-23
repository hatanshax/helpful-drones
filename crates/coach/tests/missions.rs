//! The coach plays each mission through the operator's interface. If it cannot finish, neither can a player.

use hd_coach::Coach;
use hd_sim::people::Stage;
use hd_sim::Sim;
use std::path::PathBuf;

fn sites() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../sites")
}

fn play(name: &str, seconds: f64) -> Sim {
    let mut sim = Sim::open(&sites(), name).expect("scenario loads");
    let mut coach = Coach::new(name).expect("a demonstration exists");
    coach.play(&mut sim, seconds);
    sim
}

/// Everyone comes home, and well.
fn succeeds(name: &str, least: f64) {
    let sim = play(name, sim_limit(name));
    let score = sim.score();
    println!("{score:?} after {:.0} s", sim.time);
    assert!(sim.people.iter().all(|p| p.stage == Stage::Safe));
    assert!(score.total > least, "{score:?}");
}

fn sim_limit(name: &str) -> f64 {
    hd_sim::Scenario::read(&sites(), name).expect("scenario reads").limit
}

#[test]
fn quake() {
    succeeds("minase/quake", 88.0);
}

#[test]
fn flood() {
    succeeds("minase/flood", 88.0);
}

#[test]
fn the_same_orders_give_the_same_mission() {
    let (a, b) = (play("minase/quake", 120.0), play("minase/quake", 120.0));
    let text = |s: &Sim| s.log.entries.iter().map(|e| format!("{e:?}")).collect::<Vec<_>>();
    assert_eq!(text(&a), text(&b));
    for (u, v) in a.units.iter().zip(&b.units) {
        assert_eq!(u.nav.pos, v.nav.pos, "{}", u.id);
    }
}
