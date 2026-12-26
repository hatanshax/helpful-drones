//! The coach plays each mission through the operator's interface. If it cannot finish, neither can a player.

use hd_coach::{Adviser, Coach, Guide, Novice, Operator, Step};
use hd_sim::Sim;
use hd_sim::layer;
use hd_sim::log::{Fact, Mark};
use hd_sim::order::{Order, Stop};
use hd_sim::people::Stage;
use hd_sim::physics::{Hull, Pose, Vec2, Vec3};
use hd_sim::sense::camera::Sighting;
use hd_sim::unit::{Craft, Item, Model};
use hd_sim::vehicle::Mode;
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

/// Everyone comes home, and well, and nothing in the book has been left out.
fn succeeds(who: impl Operator, name: &str, seed: Option<u64>, least: f64) {
    let sim = play(who, name, seed, sim_limit(name));
    let score = sim.score();
    println!("{score:?} after {:.0} s", sim.time);
    assert!(sim.people.iter().all(|p| p.stage == Stage::Safe), "{name} with seed {seed:?}");
    assert!(score.total > least && score.procedure > 14.9, "{name} with seed {seed:?}: {score:?}");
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
    assert!(score.total > 95.0 && score.procedure > 14.9, "{score:?}");
    let once = |pick: fn(&Fact) -> bool| assert_eq!(sim.log.count(pick), 1);
    once(|f| matches!(f, Fact::SizedUp { .. }));
    once(|f| matches!(f, Fact::FireFound { .. }));
    once(|f| matches!(f, Fact::FireOut));
}

/// One test for every mission and seed, so that they share the processor with all the others.
macro_rules! each {
    ($who:expr, $least:literal: $($name:ident $mission:literal $seed:literal),*) => {
        $(#[test]
        fn $name() {
            succeeds($who($seed), $mission, Some($seed), $least);
        })*
    };
}

/// Success does not hang on the wind: some that once went wrong for the coach. `drones sweep` tries many more.
mod winds {
    use super::*;
    each!(|_| Coach::default(), 90.0: quake_26 "minase/quake" 26, quake_46 "minase/quake" 46, quake_63 "minase/quake" 63);
    each!(|_| Coach::default(), 90.0: flood_29 "minase/flood" 29, flood_63 "minase/flood" 63, flood_85 "minase/flood" 85, flood_112 "minase/flood" 112, flood_167 "minase/flood" 167);
}

/// Somebody with one pair of hands, who takes their time and does no more than the next step for one vehicle after the
/// other, brings everybody home as well: the guide does not count on being obeyed at once. These once left somebody behind.
mod novice {
    use super::*;
    each!(Novice::new, 88.0: quake_11 "minase/quake" 11, quake_43 "minase/quake" 43, quake_96 "minase/quake" 96, fire_1 "minase/fire" 1);
    each!(Novice::new, 88.0: flood_25 "minase/flood" 25, flood_31 "minase/flood" 31, flood_41 "minase/flood" 41, flood_64 "minase/flood" 64);
}

/// The steps suggested are enough even when nobody at the command post sorts people and sends crews for them. In the flood the
/// boat once lay in a corner between two walls and found no way out.
mod alone {
    use super::*;
    each!(Novice::alone, 88.0: quake_7 "minase/quake" 7, flood_64 "minase/flood" 64, fire_3 "minase/fire" 3, start_5 "field/start" 5, joint_3 "rtf/joint" 3);
}

/// Sends an aircraft from a low hover to a place, and makes sure it stays clear of everything on the way and there.
fn crosses(name: &str, to: Vec2, z: Option<f64>) {
    let mut sim = Sim::open(&sites(), name).expect("scenario loads");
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
    crosses("minase/quake", Vec2::new(84.0, -90.0), None);
}

/// The ground there lies higher than the height asked for, and cedars stand on it.
#[test]
fn an_aircraft_stays_above_a_wooded_slope() {
    crosses("minase/quake", Vec2::new(276.0, -61.0), Some(28.0));
}

/// The plant there is a steel frame that one could look through, and higher than what was asked for.
#[test]
fn an_aircraft_stays_above_a_steel_frame() {
    crosses("rtf/joint", Vec2::new(5.0, -113.0), Some(22.0));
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

/// Somebody marked from a glimpse or by hand, who does not answer: only a look at them tells whether they live.
#[test]
fn a_robot_looks_at_whoever_does_not_answer() {
    let mut sim = Sim::open(&sites(), "minase/fire").expect("scenario loads");
    let who = sim.people.iter().find(|p| p.spec.id == "daiki").expect("known").at;
    sim.order(Order::Pin { mark: Mark::Person, at: who }).expect("marked");
    sim.run(0.5);
    let mut board = Board::of(&sim);
    // Long after the fire.
    board.blaze = None;
    let k = board.units.iter().position(|u| u.id == "mogura").expect("a robot");
    let u = &mut board.units[k];
    (u.checked, u.speaker, u.at) = (true, true, who + Vec3::new(4.9, -0.6, 0.0));
    (u.camera.on, u.camera.settled) = (Some(who + Vec3::X * 10.0), true);
    let next = |board: &Board| {
        let advice = Guide::default().next(board, k, true).expect("something to do");
        assert_eq!(advice.step, Step::Meet);
        advice.orders
    };
    let turned = next(&board).into_iter().find_map(|o| if let Order::Track { at, .. } = o { at } else { None }).expect("its camera turns");
    assert!((turned - who).length() < 1.0);
    (board.units[k].camera.on, board.units[k].camera.fov) = (Some(turned), 0.6);
    let near = next(&board).into_iter().find_map(|o| if let Order::Reach { near, .. } = o { near } else { None });
    assert!(near.expect("it goes closer if nothing shows") < 4.0);
    board.units[k].sightings = vec![Sighting { person: None, at: who, frame: [-0.4, -0.1, 0.4, 0.1], confidence: 0.4, known: true }];
    assert!(next(&board).iter().all(|o| !matches!(o, Order::Track { .. })), "it keeps looking");
}

/// Through a rack the next aisle shows only in part, and in haze next to nothing of it. One round leads through every aisle.
#[test]
fn a_robot_searches_every_aisle() {
    let mut scenario = hd_sim::Scenario::read(&sites(), "minase/fire").expect("scenario reads");
    (scenario.blaze, scenario.limit, scenario.weather.visibility) = (None, 0.0, 17.0);
    scenario.sectors.truncate(1);
    scenario.people.retain(|p| p.id == "daiki");
    scenario.people[0].at = Vec2::new(0.4, -0.4);
    let mut sim = Sim::build(&sites(), scenario).expect("scenario loads");
    let mut coach = Coach::default();
    while sim.people[0].stage < Stage::Located && sim.time < 900.0 {
        let next = sim.time + 5.0;
        coach.play(&mut sim, next);
    }
    println!("found after {:.0} s", sim.time);
    assert!(sim.people[0].stage >= Stage::Located);
    assert!(!sim.log.entries.iter().any(|e| matches!(e.fact, Fact::SearchAgain { .. })), "found only in a second round");
}

/// Marked by hand and never seen clearly by any detector, somebody is looked after like everybody else: from the air if there is
/// an aircraft, by the boat alone if there is none, and under rubble by the robot, however far that is.
#[test]
fn somebody_marked_by_hand_is_fetched() {
    for (name, who, vehicles) in [("rtf/joint", "daisuke", vec!["tobi", "kawauso"]), ("rtf/joint", "daisuke", vec!["kawauso"]), ("minase/quake", "haruko", vec!["tobi", "mogura"])]
    {
        let mut scenario = hd_sim::Scenario::read(&sites(), name).expect("scenario reads");
        scenario.people.retain(|p| p.id == who);
        (scenario.missing, scenario.sectors) = (Some(1), Vec::new());
        scenario.units.retain(|u| vehicles.contains(&u.id.as_str()));
        let limit = scenario.limit;
        let mut sim = Sim::build(&sites(), scenario).expect("scenario loads");
        let at = sim.people[0].at + Vec3::new(1.2, -0.8, 0.0);
        sim.order(Order::Pin { mark: Mark::Person, at }).expect("a map");
        assert!(Board::of(&sim).people[0].posture.is_none());
        Coach::default().play(&mut sim, limit);
        println!("{who} with {vehicles:?}: {:?} after {:.0} s", sim.people[0].stage, sim.time);
        assert_eq!(sim.people[0].stage, Stage::Safe);
    }
}

/// Whoever is left does what the others would have done: a robot searches the open ground where there is no aircraft, and where
/// there is no robot a crew goes to somebody under rubble whom no aircraft can speak to, once a neighbour has pointed there.
#[test]
fn one_vehicle_alone_is_enough() {
    for vehicle in ["mogura", "tsubame"] {
        let mut scenario = hd_sim::Scenario::read(&sites(), "field/start").expect("scenario reads");
        scenario.units.retain(|u| u.id == vehicle);
        let limit = scenario.limit;
        let mut sim = Sim::build(&sites(), scenario).expect("scenario loads");
        if vehicle == "tsubame" {
            let at = sim.people.iter().find(|p| p.spec.id == "shota").expect("known").at;
            sim.order(Order::Pin { mark: Mark::Person, at }).expect("a map");
        }
        Coach::default().play(&mut sim, limit);
        println!("{vehicle} alone: {:?} after {:.0} s", sim.people.iter().map(|p| p.stage).collect::<Vec<_>>(), sim.time);
        assert!(sim.people.iter().all(|p| p.stage == Stage::Safe));
    }
}

/// The command post is nearer than the landing, but no boat gets there. Whoever is aboard is brought to the landing.
#[test]
fn a_boat_goes_where_there_is_water() {
    let mut scenario = hd_sim::Scenario::read(&sites(), "minase/flood").expect("scenario reads");
    scenario.people.retain(|p| p.id == "ryo");
    (scenario.people[0].at, scenario.missing) = (Vec2::new(-67.0, 90.0), Some(1));
    let landing = scenario.landings[0];
    let sim = Sim::build(&sites(), scenario).expect("scenario loads");
    let mut board = Board::of(&sim);
    let k = board.units.iter().position(|u| u.id == "kawauso").expect("a boat");
    (board.units[k].checked, board.units[k].aboard, board.units[k].at) = (true, 1, Vec3::new(-67.0, 90.0, 5.0));
    let a = Guide::default().next(&board, k, true).expect("something to do");
    let goal = a.orders.iter().find_map(|o| if let Order::Reach { x, y, .. } = o { Some(Vec2::new(*x, *y)) } else { None });
    assert!((board.base - Vec2::new(-67.0, 90.0)).length() < (landing - Vec2::new(-67.0, 90.0)).length(), "the command post is no nearer");
    assert_eq!((a.step, goal), (Step::Ashore, Some(landing)));
}

/// Somebody has marked a danger where there is none, right where somebody lies under rubble. No crew goes there until the robot
/// has been to see.
#[test]
fn a_false_alarm_is_looked_into() {
    let mut scenario = hd_sim::Scenario::read(&sites(), "field/start").expect("scenario reads");
    scenario.people.retain(|p| p.id == "shota");
    scenario.missing = Some(1);
    let limit = scenario.limit;
    let mut sim = Sim::build(&sites(), scenario).expect("scenario loads");
    let at = sim.people[0].at + Vec3::new(0.3, -0.2, 0.0);
    sim.order(Order::Pin { mark: Mark::Hazard, at }).expect("a map");
    Coach::default().play(&mut sim, limit);
    println!("{:?} after {:.0} s, {} marks left", sim.people[0].stage, sim.time, sim.reports.iter().filter(|r| r.mark == Mark::Hazard && !r.gone).count());
    assert_eq!(sim.people[0].stage, Stage::Safe);
}

/// Of somebody in the stream who has passed out little shows and nothing is heard. The aircraft comes close enough with its
/// camera to know, and the helicopter fetches them.
#[test]
fn a_swimmer_who_has_passed_out_is_noticed() {
    let mut scenario = hd_sim::Scenario::read(&sites(), "minase/flood").expect("scenario reads");
    scenario.people.retain(|p| p.id == "ryo");
    scenario.people[0].vitality = 0.3;
    scenario.events.clear();
    let mut sim = Sim::build(&sites(), scenario).expect("scenario loads");
    Coach::default().play(&mut sim, 600.0);
    println!("{:?} after {:.0} s", sim.people[0].stage, sim.time);
    assert!(sim.people[0].stage == Stage::Safe && sim.people[0].flown);
}

/// What somebody asks for is fetched: one thing after the other where both together are too heavy, and in place of what nobody
/// has asked for where an aircraft is full already.
#[test]
fn what_nobody_carries_is_fetched() {
    for (model, cargo) in [(Model::Quad, vec![]), (Model::Hexa, vec![Item::LifeBuoy, Item::LifeBuoy, Item::Handset])] {
        let mut scenario = hd_sim::Scenario::read(&sites(), "field/start").expect("scenario reads");
        let needs = [Item::Relief, Item::Medicine];
        let mut people = vec![scenario.people[0].clone(); needs.len()];
        for (i, p) in people.iter_mut().enumerate() {
            (p.id, p.at, p.needs) = (i.to_string(), p.at + Vec2::new(9.0 * i as f64, 0.0), Some(needs[i]));
        }
        scenario.people = people;
        // Nobody comes on foot who would make it needless.
        scenario.crews.clear();
        scenario.units.truncate(1);
        (scenario.units[0].model, scenario.units[0].cargo) = (model, cargo);
        let limit = scenario.limit;
        let mut sim = Sim::build(&sites(), scenario).expect("scenario loads");
        let mut coach = Coach::default();
        while sim.time < limit && !sim.people.iter().zip(&needs).all(|(p, n)| p.kit.contains(n)) {
            let until = sim.time + 1.0;
            coach.play(&mut sim, until);
        }
        println!("{model:?}: {:?} after {:.0} s", sim.people.iter().map(|p| &p.kit).collect::<Vec<_>>(), sim.time);
        assert!(sim.time < limit);
    }
}

/// Behind the houses the boat falls silent, turns back, and would do so for ever: an aircraft above passes it on, even if
/// somebody has told it not to.
#[test]
fn an_aircraft_passes_on_a_boat_that_falls_silent() {
    for vehicles in [vec!["kawauso"], vec!["tobi", "kawauso"]] {
        let mut scenario = hd_sim::Scenario::read(&sites(), "rtf/joint").expect("scenario reads");
        scenario.people.retain(|p| p.id == "daisuke");
        (scenario.missing, scenario.sectors, scenario.antenna) = (Some(1), Vec::new(), Some(Vec3::new(274.0, -214.0, 3.0)));
        scenario.units.retain(|u| vehicles.contains(&u.id.as_str()));
        let mut sim = Sim::build(&sites(), scenario).expect("scenario loads");
        let at = sim.people[0].at;
        sim.order(Order::Pin { mark: Mark::Person, at }).expect("a map");
        let above = sim.order(Order::Relay { unit: "tobi".into(), on: false }).is_ok();
        let mut coach = Coach::default();
        let mut steps = BTreeSet::new();
        while !sim.over && sim.time < 600.0 {
            let until = sim.time + 0.2;
            coach.play(&mut sim, until);
            steps.extend(coach.advice(0).map(|a| format!("{:?}", a.step)));
        }
        let lost = sim.log.count(|f| matches!(f, Fact::LinkLost { unit } if unit == "kawauso"));
        println!("{vehicles:?}: {:?} after {:.0} s, silent {lost} times, {steps:?}", sim.people[0].stage, sim.time);
        assert!(lost > 0 && steps.contains("Relay") == above && (sim.people[0].stage == Stage::Safe) == above);
    }
}

/// Somebody deep inside a burning building is marked by hand, and in the wrong aisle: the fire comes first, and then they are found.
#[test]
fn a_robot_fights_its_way_in() {
    let mut scenario = hd_sim::Scenario::read(&sites(), "minase/fire").expect("scenario reads");
    scenario.people.retain(|p| p.id == "daiki");
    scenario.missing = Some(1);
    let limit = scenario.limit;
    let mut sim = Sim::build(&sites(), scenario).expect("scenario loads");
    let at = sim.people[0].at + Vec3::new(1.0, -2.6, 0.0);
    sim.order(Order::Pin { mark: Mark::Person, at }).expect("a map");
    let (mut coach, mut hottest) = (Coach::default(), 0_f64);
    while !sim.over && sim.time < limit {
        let until = sim.time + 1.0;
        coach.play(&mut sim, until);
        hottest = hottest.max(sim.units[1].warmth);
    }
    println!("{:?} after {:.0} s, robot at {hottest:.0} °C", sim.people[0].stage, sim.time);
    assert!(sim.people[0].stage == Stage::Safe && sim.units[1].harm.is_none() && hottest < 75.0);
}

/// Side by side in one picture: whoever has been found accounts for one of them and not for both.
#[test]
fn somebody_beside_another_is_found_too() {
    let mut scenario = hd_sim::Scenario::read(&sites(), "minase/flood").expect("scenario reads");
    let first = scenario.people.iter().find(|p| p.id == "mitsuko").expect("known").at;
    scenario.people.iter_mut().find(|p| p.id == "kota").expect("known").at = first + Vec2::new(2.2, 0.4);
    let limit = scenario.limit;
    let mut sim = Sim::build(&sites(), scenario).expect("scenario loads");
    Coach::default().play(&mut sim, limit);
    println!("{:?} after {:.0} s", sim.score(), sim.time);
    assert!(sim.people.iter().all(|p| p.stage == Stage::Safe), "{:?}", sim.people.iter().map(|p| (&p.spec.id, p.stage)).collect::<Vec<_>>());
}

/// A mark for a blocked way says nothing about who lies beside it.
#[test]
fn a_blocked_way_does_not_hide_anybody() {
    let mut sim = Sim::open(&sites(), "minase/fire").expect("scenario loads");
    let who = sim.people.iter().find(|p| p.spec.id == "daiki").expect("known").at;
    sim.order(Order::Pin { mark: Mark::Blocked, at: who + Vec3::new(3.0, 1.0, 0.0) }).expect("marked");
    let mut board = Board::of(&sim);
    let k = board.units.iter().position(|u| u.id == "mogura").expect("a robot");
    (board.units[k].checked, board.units[k].at) = (true, who + Vec3::new(4.9, -0.6, 0.0));
    board.units[k].sightings = vec![Sighting { person: None, at: who, frame: [-0.4, -0.1, 0.4, 0.1], confidence: 0.9, known: false }];
    assert_eq!(Guide::default().next(&board, k, true).expect("something to do").step, Step::Report);
}

/// Between a look at the picture and a key, the aircraft flies on: the report still says where they are.
#[test]
fn a_report_waits_for_the_key() {
    let mut sim = Sim::open(&sites(), "rtf/joint").expect("scenario loads");
    let who = sim.people.iter().find(|p| p.spec.id == "daisuke").expect("known").at;
    let unit = || "tobi".to_string();
    let over = |x: f64| Stop { x: who.x + x, y: who.y, z: Some(who.z + 22.0), speed: Some(5.0), heading: None, pause: 0.0 };
    sim.order(Order::Check { unit: unit() }).expect("ready");
    sim.order(Order::Go { unit: unit(), route: vec![over(-30.0), over(60.0)], over: true }).expect("cleared");
    sim.order(Order::Look { unit: unit(), yaw: 0.0, pitch: -1.15, pan: 0.0, fov: Some(0.96) }).expect("a camera");
    let step = loop {
        sim.run(0.1);
        assert!(sim.time < 90.0, "never shows");
        if let Some(advice) = Guide::default().next(&Board::of(&sim), 0, true).filter(|a| a.step == Step::Report) {
            break advice;
        }
    };
    sim.run(2.0);
    step.orders.into_iter().for_each(|o| sim.order(o).expect("a map"));
    let marks: Vec<_> = sim.log.entries.iter().filter_map(|e| if let Fact::Marked { hit, error, .. } = e.fact { Some((hit, error)) } else { None }).collect();
    println!("reported two seconds later: {marks:.2?}");
    assert!(matches!(marks[..], [(true, Some(e))] if e < 2.0));
}

/// Whoever turns the camera of a searching aircraft to something else is told to bring it back, once it is there, and every time.
#[test]
fn a_camera_turned_away_comes_back() {
    let mut sim = Sim::open(&sites(), "minase/quake").expect("scenario loads");
    let mut coach = Coach::default();
    let searches = |sim: &Sim| Guide::default().next(&Board::of(sim), 0, true).is_some_and(|a| a.step == Step::Search && a.orders.is_empty());
    while !searches(&sim) {
        let until = sim.time + 1.0;
        coach.play(&mut sim, until);
        assert!(sim.time < 200.0, "never searches");
    }
    let mut adviser = Adviser::default();
    let mut waits = |sim: &Sim| {
        adviser.look(&Board::of(sim), true);
        adviser.waits(0).then(|| (adviser.next(0).expect("a step").step, adviser.take(0)))
    };
    let unit = || "tobi".to_string();
    for away in [Order::Look { unit: unit(), yaw: 1.5, pitch: 0.0, fov: None, pan: 0.0 }, Order::Watch { unit: unit(), whom: "mogura".into(), across: 10.0 }] {
        assert!(waits(&sim).is_none(), "all is well");
        sim.order(away).expect("a camera");
        sim.run(0.1);
        assert!(waits(&sim).is_none(), "it is given its time");
        sim.run(3.0);
        let (step, orders) = waits(&sim).expect("word of it");
        assert!(step == Step::Search && matches!(orders[..], [Order::Look { yaw: 0.0, pitch: -1.15, .. }]), "{step:?} {orders:?}");
        orders.into_iter().for_each(|o| sim.order(o).expect("a camera"));
        sim.run(2.0);
        assert!(searches(&sim), "it looks ahead again");
    }
}

/// After looking all round, a boat on its way to somebody looks where it goes: whoever steers it may have no other picture.
#[test]
fn a_camera_stops_going_round() {
    let mut sim = Sim::open(&sites(), "rtf/joint").expect("scenario loads");
    let who = sim.people.iter().find(|p| p.spec.id == "daisuke").expect("known").at;
    sim.order(Order::Pin { mark: Mark::Person, at: who }).expect("marked");
    sim.run(0.5);
    let mut board = Board::of(&sim);
    board.units.retain(|u| u.model == Model::Boat);
    board.units[0].checked = true;
    let still = |orders: &[Order]| orders.iter().any(|o| matches!(o, Order::Look { yaw: 0.0, pan: 0.0, .. }));
    let next = |board: &Board| Guide::default().next(board, 0, true).expect("somebody to fetch");
    assert!(next(&board).step == Step::Fetch && !still(&next(&board).orders), "it has not begun to");
    board.units[0].camera.pan = 0.6;
    assert!(still(&next(&board).orders), "{:?}", next(&board));
    board.units[0].camera.pan = 0.0;
    board.units[0].camera.yaw = 1.2;
    assert!(still(&next(&board).orders), "{:?}", next(&board));
    board.units[0].camera.yaw = 0.0;
    board.units[0].camera.on = Some(who);
    assert!(still(&next(&board).orders), "{:?}", next(&board));

    // An aircraft that is called home does not go on looking back at whom it leaves.
    let mut board = Board::of(&sim);
    board.units.retain(|u| u.model.flies());
    let u = &mut board.units[0];
    (u.flying, u.checked, u.mode, u.charge) = (true, true, Some(Mode::Hold), 0.1);
    assert!(!still(&next(&board).orders));
    board.units[0].camera.on = Some(who);
    assert!(next(&board).step == Step::GoHome && still(&next(&board).orders), "{:?}", next(&board));

    // A robot that only puts something on the map goes on looking round, and one that has to get out of the heat does not.
    let mut board = Board::of(&sim);
    board.units.retain(|u| u.model == Model::Crawler);
    let u = &mut board.units[0];
    (u.checked, u.camera.pan, u.gas) = (true, 0.6, 50.0);
    assert!(next(&board).step == Step::ReportGas && !still(&next(&board).orders));
    let u = &mut board.units[0];
    (u.warmth, u.at) = (75.0, u.home + Vec3::new(20.0, 12.0, 0.0));
    assert!(next(&board).step == Step::CoolOff && still(&next(&board).orders), "{:?}", next(&board));
}

/// Somebody zooms in on something while a robot looks all round: it stops there, and with the next step looks round again, wide open.
#[test]
fn a_search_needs_a_wide_lens() {
    let mut scenario = hd_sim::Scenario::read(&sites(), "minase/fire").expect("scenario reads");
    scenario.blaze = None;
    scenario.units.retain(|u| u.id == "mogura");
    scenario.people.retain(|p| p.id == "daiki");
    let mut sim = Sim::build(&sites(), scenario).expect("scenario loads");
    sim.run(1.5);
    let mut board = Board::of(&sim);
    board.units[0].checked = true;
    let looks = |board: &Board| {
        let advice = Guide::default().next(board, 0, true).expect("something to do");
        assert_eq!(advice.step, Step::Search);
        advice.orders.into_iter().find(|o| matches!(o, Order::Look { pan, fov: Some(fov), .. } if *pan > 0.0 && *fov > 1.0))
    };
    sim.order(Order::Check { unit: "mogura".into() }).expect("ready");
    sim.run(8.0);
    sim.order(looks(&board).expect("it begins to")).expect("a camera");
    sim.run(2.0);
    let camera = |sim: &Sim| Board::of(sim).units[0].camera.clone();
    board.units[0].camera = camera(&sim);
    assert!(looks(&board).is_none(), "it does already");
    sim.order(Order::Zoom { unit: "mogura".into(), by: 0.3 }).expect("a lens");
    sim.run(2.0);
    let (seen, later) = (camera(&sim), {
        sim.run(1.0);
        camera(&sim)
    });
    assert!(seen.fov < 0.5 && (seen.yaw - later.yaw).abs() < 1e-6, "what somebody wants to see better stays in the picture");
    board.units[0].camera = later;
    assert!(looks(&board).is_some(), "it sees next to nothing");

    // Whoever has given an order is not asked for it again because the best place has moved a little meanwhile.
    board.units[0].camera.pan = 0.6;
    let mut adviser = Adviser::default();
    let mut waits = |board: &Board| {
        adviser.look(board, true);
        adviser.waits(0).then(|| adviser.take(0))
    };
    let orders = waits(&board).expect("asked to go");
    let Some((x, y)) = orders.iter().find_map(|o| if let Order::Reach { x, y, .. } = o { Some((*x, *y)) } else { None }) else {
        panic!("expected Reach in {orders:?}");
    };
    board.units[0].lamp = true;
    board.units[0].route = vec![Vec3::new(x, y, board.units[0].at.z)];
    assert!(waits(&board).is_none(), "on its way to where it was told");
    board.units[0].speed = 1.0;
    board.units[0].route[0].x = x + 4.0;
    assert!(waits(&board).is_none(), "it is on its way");
}

/// Struck off the map by mistake, somebody is put back on it: no crew could be sent to them.
#[test]
fn somebody_struck_off_is_put_back() {
    let mut sim = Sim::open(&sites(), "minase/fire").expect("scenario loads");
    let who = sim.people.iter().find(|p| p.spec.id == "daiki").expect("known").at;
    let marked = |sim: &Sim| Board::of(sim).people.iter().map(|p| p.report.is_some()).collect::<Vec<_>>();
    sim.order(Order::Pin { mark: Mark::Person, at: who }).expect("marked");
    assert_eq!(marked(&sim), [true]);
    sim.order(Order::Unmark { report: 0 }).expect("a mark");
    assert_eq!(marked(&sim), [false]);
    let mut board = Board::of(&sim);
    let k = board.units.iter().position(|u| u.id == "mogura").expect("a robot");
    board.units[k].checked = true;
    let advice = Guide::default().next(&board, k, true).expect("something to do");
    assert_eq!(advice.step, Step::Report);
    advice.orders.into_iter().for_each(|o| sim.order(o).expect("a map"));
    assert_eq!(marked(&sim), [true]);
}

/// Called home while there is still enough in it to land with some to spare, it gets a fresh battery and goes on.
#[test]
fn an_aircraft_is_called_home_in_time() {
    let mut sim = Sim::open(&sites(), "minase/quake").expect("scenario loads");
    let mut coach = Coach::default();
    coach.play(&mut sim, 60.0);
    sim.units[0].battery_mut().charge = 0.22;
    let left = |s: &Sim| s.log.entries.iter().find_map(|e| if let Fact::Landed { charge, .. } = &e.fact { Some(*charge) } else { None });
    while left(&sim).is_none() && sim.time < 400.0 {
        let until = sim.time + 1.0;
        coach.play(&mut sim, until);
    }
    let landed = left(&sim).expect("home");
    println!("landed after {:.0} s with {landed:.3}", sim.time);
    assert!((hd_sim::log::EMPTY..0.2).contains(&landed));
    let until = sim.time + 200.0;
    coach.play(&mut sim, until);
    assert!(sim.units[0].battery().charge > 0.8 && sim.units[0].airborne());
}
