//! The coach plays each mission through the operator's interface. If it cannot finish, neither can a player.

use hd_coach::{Coach, Guide, Novice, Operator, Step};
use hd_sim::Sim;
use hd_sim::layer;
use hd_sim::order::Order;
use hd_sim::people::Stage;
use hd_sim::physics::{Hull, Pose, Vec2, Vec3};
use hd_sim::unit::Craft;
use hd_sim::view::Board;
use std::collections::BTreeSet;
use std::path::PathBuf;

fn sites() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../sites")
}

/// Plays a mission, in other gusts than the scenario's own when a seed is given.
fn play(mut who: impl Operator, name: &str, seed: Option<u64>, seconds: f64) -> Sim {
    let mut scenario = hd_sim::Scenario::read(&sites(), name).expect("scenario reads");
    scenario.seed = seed.unwrap_or(scenario.seed);
    let mut sim = Sim::build(&sites(), scenario).expect("scenario loads");
    who.play(&mut sim, seconds);
    sim
}

/// Everyone comes home, and well.
fn succeeds(who: impl Operator, name: &str, seed: Option<u64>, least: f64) {
    let sim = play(who, name, seed, sim_limit(name));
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
    succeeds(Coach::default(), "minase/quake", None, 94.0);
}

#[test]
fn flood() {
    succeeds(Coach::default(), "minase/flood", None, 94.0);
}

/// The exercise for beginners is no riddle, and all its instructor has to say has its moment.
#[test]
fn first_rescue() {
    let mut sim = Sim::open(&sites(), "field/start").expect("scenario loads");
    let mut coach = Coach::default();
    // The first two are for idle hands; the others come up only for some players.
    let mut met = BTreeSet::from(["switch", "wait", "inspect", "meet_ground", "survey"].map(String::from));
    let word = |v: serde_json::Value| v.as_str().expect("a name").to_string();
    while !sim.over {
        let until = sim.time + 0.2;
        coach.play(&mut sim, until);
        for (k, unit) in sim.units.iter().enumerate() {
            let Some(a) = coach.advice(k) else { continue };
            let step = word(serde_json::to_value(a.step).expect("a word"));
            let kind = match unit.craft {
                Craft::Air(_) => "air",
                Craft::Ground(_) => "ground",
                Craft::Sea(_) => "water",
            };
            met.extend([format!("{step}_{kind}"), step]);
        }
    }
    met.extend(sim.log.entries.iter().map(|e| word(serde_json::to_value(&e.fact).expect("a fact")["what"].clone())));
    let score = sim.score();
    println!("{score:?} after {:.0} s", sim.time);
    assert!(sim.people.iter().all(|p| p.stage == Stage::Safe) && score.total > 95.0, "{score:?}");
    let unsaid: Vec<_> = sim.scenario.says.keys().filter(|k| !met.contains(*k)).collect();
    assert!(unsaid.is_empty(), "never said: {unsaid:?}");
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

/// `drones sweep` tries many more.
#[test]
fn success_does_not_hang_on_the_wind() {
    std::thread::scope(|s| {
        // Winds that once went wrong.
        for (name, seeds) in [("minase/quake", [26, 46, 63].as_slice()), ("minase/flood", &[29, 63, 85, 112, 167])] {
            for seed in seeds {
                s.spawn(move || succeeds(Coach::default(), name, Some(*seed), 90.0));
            }
        }
    });
}

/// Somebody with one pair of hands, who takes their time and does no more than the next step for one vehicle after the
/// other, brings everybody home as well: the guide does not count on being obeyed at once.
#[test]
fn novices_manage() {
    std::thread::scope(|s| {
        // Beginners who once left somebody behind.
        for (name, seeds) in [("minase/quake", [11, 43, 96].as_slice()), ("minase/flood", &[25, 31, 41, 64]), ("minase/fire", &[1])] {
            for seed in seeds {
                s.spawn(move || succeeds(Novice::new(*seed), name, Some(*seed), 88.0));
            }
        }
    });
}

/// Sends an aircraft from a low hover to a place, and makes sure it stays clear of everything on the way and there.
fn crosses(to: Vec2, z: Option<f64>) {
    let mut sim = Sim::open(&sites(), "minase/quake").expect("scenario loads");
    let id = sim.units.iter().find(|u| matches!(u.craft, Craft::Air(_))).expect("an aircraft").id.clone();
    let k = sim.unit(&id).expect("known");
    sim.order(Order::Check { unit: id.clone() }).expect("ready");
    sim.order(Order::TakeOff { unit: id.clone(), height: 5.0 }).expect("cleared");
    sim.run(8.0);
    sim.order(Order::Reach { unit: id, x: to.x, y: to.y, z, speed: None, near: None }).expect("a way");
    for _ in 0..60 {
        sim.run(1.0);
        let p = sim.units[k].frame(&sim.world).p;
        let below = sim.world.ray(p, -Vec3::Z, 200.0, layer::SOLID | layer::FOLIAGE, Some(sim.units[k].body())).map_or(200.0, |h| h.distance);
        assert!(below > 4.0, "{below:.1} m above something at {p:.1}");
    }
    let p = sim.units[k].nav.pos;
    assert!((p.truncate() - to).length() < 2.0 && sim.units[k].harm.is_none(), "{p:.1}");
}

#[test]
fn an_aircraft_climbs_before_it_crosses_the_town() {
    crosses(Vec2::new(84.0, -90.0), None);
}

/// The ground there lies higher than the height asked for, and cedars stand on it.
#[test]
fn an_aircraft_stays_above_a_wooded_slope() {
    crosses(Vec2::new(276.0, -61.0), Some(28.0));
}

#[test]
fn the_same_orders_give_the_same_mission() {
    let [a, b] = [(); 2].map(|()| play(Coach::default(), "minase/quake", None, 120.0));
    let text = |s: &Sim| s.log.entries.iter().map(|e| format!("{e:?}")).collect::<Vec<_>>();
    assert_eq!(text(&a), text(&b));
    for (u, v) in a.units.iter().zip(&b.units) {
        assert_eq!(u.nav.pos, v.nav.pos, "{}", u.id);
    }
}

#[test]
fn a_robot_leaves_the_heat_until_it_has_cooled() {
    let mut board = Board::of(&Sim::open(&sites(), "minase/fire").expect("scenario loads"));
    let k = board.units.iter().position(|u| u.id == "mogura").expect("a robot");
    let home = board.units[k].home;
    (board.units[k].checked, board.units[k].at) = (true, home + Vec3::new(20.0, 12.0, 0.0));
    let mut guide = Guide::default();
    let mut out = |celsius: f64| {
        board.units[k].warmth = celsius;
        guide.next(&board, k, true).filter(|a| a.step == Step::CoolOff).map(|a| a.orders)
    };
    assert!(out(60.0).is_none(), "it can stand that");
    assert!(matches!(out(75.0).expect("too hot")[..], [Order::Reach { x, y, .. }] if (x, y) == (home.x, home.y)));
    assert!(out(60.0).is_some(), "not cool enough to go back");
    assert!(out(40.0).is_none());
}
