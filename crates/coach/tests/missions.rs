//! The coach plays each mission through the operator's interface. If it cannot finish, neither can a player.

use hd_coach::Coach;
use hd_sim::Sim;
use hd_sim::layer;
use hd_sim::order::Order;
use hd_sim::people::Stage;
use hd_sim::physics::{Hull, Pose, Vec2, Vec3};
use hd_sim::unit::Craft;
use std::path::PathBuf;

fn sites() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../sites")
}

/// Plays a mission, in other gusts than the scenario's own when a seed is given.
fn play(name: &str, seed: Option<u64>, seconds: f64) -> Sim {
    let mut scenario = hd_sim::Scenario::read(&sites(), name).expect("scenario reads");
    scenario.seed = seed.unwrap_or(scenario.seed);
    let mut sim = Sim::build(&sites(), scenario).expect("scenario loads");
    let mut coach = Coach::default();
    coach.play(&mut sim, seconds);
    sim
}

/// Everyone comes home, and well.
fn succeeds(name: &str, seed: Option<u64>, least: f64) {
    let sim = play(name, seed, sim_limit(name));
    let score = sim.score();
    println!("{score:?} after {:.0} s", sim.time);
    assert!(sim.people.iter().all(|p| p.stage == Stage::Safe), "{name} with seed {seed:?}");
    assert!(score.total > least, "{name} with seed {seed:?}: {score:?}");
}

fn sim_limit(name: &str) -> f64 {
    hd_sim::Scenario::read(&sites(), name).expect("scenario reads").limit
}

#[test]
fn quake() {
    succeeds("minase/quake", None, 94.0);
}

#[test]
fn flood() {
    succeeds("minase/flood", None, 94.0);
}

/// Everybody gets out alive, the robot does not burn, and nobody walks through a wall or a rack of goods on the way.
#[test]
fn fire() {
    let mut sim = Sim::open(&sites(), "minase/fire").expect("scenario loads");
    let mut coach = Coach::default();
    // As high as somebody is who ducks under a half-open shutter.
    let ducked = std::sync::Arc::new(Hull::cuboid(Vec3::new(0.1, 0.1, 0.2)));
    while !sim.over {
        let until = sim.time + 0.5;
        coach.play(&mut sim, until);
        for c in &sim.crews {
            assert!(!sim.world.blocked(&ducked, &Pose::at(c.at + Vec3::Z * 1.0), layer::SCENERY), "{} stands inside something at {:.1}, {:.0} s", c.id, c.at, sim.time);
        }
    }
    let score = sim.score();
    println!("{score:?} after {:.0} s", sim.time);
    assert!(sim.people.iter().all(|p| p.stage == Stage::Safe) && sim.units.iter().all(|u| u.harm.is_none()));
    assert!(score.total > 90.0, "{score:?}");
}

/// `hd sweep` tries many more.
#[test]
fn success_does_not_hang_on_the_wind() {
    std::thread::scope(|s| {
        // Winds that once went wrong.
        for (name, seeds) in [("minase/quake", [26, 46, 63].as_slice()), ("minase/flood", &[29, 63, 85, 112, 167])] {
            for seed in seeds {
                s.spawn(move || succeeds(name, Some(*seed), 90.0));
            }
        }
    });
}

/// Sent across the town from a low hover, an aircraft goes up before it goes there.
#[test]
fn an_aircraft_climbs_before_it_crosses_the_town() {
    let mut sim = Sim::open(&sites(), "minase/quake").expect("scenario loads");
    let id = sim.units.iter().find(|u| matches!(u.craft, Craft::Air(_))).expect("an aircraft").id.clone();
    let k = sim.unit(&id).expect("known");
    sim.order(Order::Check { unit: id.clone() }).expect("ready");
    sim.order(Order::TakeOff { unit: id.clone(), height: 5.0 }).expect("cleared");
    sim.run(8.0);
    let to = Vec2::new(84.0, -90.0);
    sim.order(Order::Reach { unit: id, x: to.x, y: to.y, z: None, speed: None, near: None }).expect("a way");
    for _ in 0..60 {
        sim.run(1.0);
        let p = sim.units[k].frame(&sim.world).p;
        let below = sim.world.ray(p, -Vec3::Z, 200.0, hd_sim::layer::SOLID, Some(sim.units[k].body())).map_or(200.0, |h| h.distance);
        assert!(below > 4.0, "{below:.1} m above something at {p:.1}");
    }
    let p = sim.units[k].nav.pos;
    assert!((p.truncate() - to).length() < 2.0 && sim.units[k].harm.is_none(), "{p:.1}");
}

#[test]
fn the_same_orders_give_the_same_mission() {
    let (a, b) = (play("minase/quake", None, 120.0), play("minase/quake", None, 120.0));
    let text = |s: &Sim| s.log.entries.iter().map(|e| format!("{e:?}")).collect::<Vec<_>>();
    assert_eq!(text(&a), text(&b));
    for (u, v) in a.units.iter().zip(&b.units) {
        assert_eq!(u.nav.pos, v.nav.pos, "{}", u.id);
    }
}
