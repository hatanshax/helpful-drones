//! A warehouse on fire as the vehicles find it.

use hd_physics::{Vec2, Vec3};
use hd_sim::Sim;
use hd_sim::order::{Order, Stop};
use hd_sim::scenario::Scenario;
use hd_sim::view::Board;
use std::path::PathBuf;

fn sites() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../sites")
}

fn open() -> Sim {
    Sim::open(&sites(), "minase/fire").expect("scenario loads")
}

/// Upright, eyes in the smoke, nobody would see the end of the aisle; bent down, everybody does.
#[test]
fn the_smoke_leaves_clear_air_near_the_floor() {
    let s = open();
    let smoke = s.smoke.as_ref().expect("it burns");
    let floor = s.site.buildings.iter().find(|b| b.spec.id == "depot").expect("the warehouse").frame.p.z;
    let along = |z: f64| smoke.clear(Vec3::new(109.0, -237.3, floor + z), Vec3::new(121.0, -237.3, floor + z), false);
    let (low, high) = (along(0.5), along(1.8));
    println!("contrast left over 12 m: {low:.2} at 0.5 m, {high:.2} at 1.8 m");
    assert!(low > 0.6 && high < 0.05);
    assert!(smoke.clear(Vec3::new(109.0, -237.3, floor + 1.8), Vec3::new(121.0, -237.3, floor + 1.8), true) > high * 3.0, "heat gets through better than light");
}

#[test]
fn a_side_counts_once_it_has_been_looked_at() {
    let mut s = open();
    let id = s.units[0].id.clone();
    let blaze = |s: &Sim| Board::of(s).blaze.expect("a building on fire");
    let wall = blaze(&s).outline;
    let middle = wall.iter().sum::<Vec2>() / 4.0;
    assert_eq!(blaze(&s).sides, [false; 4]);
    s.order(Order::Check { unit: id.clone() }).expect("ready");
    s.order(Order::TakeOff { unit: id.clone(), height: 10.0 }).expect("cleared");
    s.order(Order::Track { unit: id.clone(), at: Some(middle.extend(4.0)) }).expect("it can turn its camera");
    let stop = |x: f64| Stop { x, y: wall[0].y - 14.0, z: Some(10.0), speed: Some(4.0), heading: None, pause: 0.0 };
    s.run(6.0);
    s.order(Order::Go { unit: id, route: vec![stop(wall[0].x + 5.0), stop(wall[1].x - 5.0)] }).expect("a way");
    s.run(14.0);
    // The first side runs along the quay; what lies behind the house nobody has seen yet.
    let sides = blaze(&s).sides;
    assert!(sides[0] && !sides[2], "{sides:?}");
}

/// The fire with the robot where a test wants it.
fn robot_at(x: f64, y: f64, change: impl Fn(&mut Scenario)) -> Sim {
    let mut scenario = Scenario::read(&sites(), "minase/fire").expect("a scenario");
    (scenario.units[1].at, scenario.units[1].yaw) = (Vec2::new(x, y), 0.0);
    change(&mut scenario);
    let mut s = Sim::build(&sites(), scenario).expect("a site");
    s.order(Order::Check { unit: "mogura".into() }).expect("ready");
    s
}

/// Under the shutter through which it came in.
#[test]
fn a_robot_finds_its_way_out_again() {
    let mut s = robot_at(125.0, -243.0, |_| ());
    let reach = |x: f64, y: f64| Order::Reach { unit: "mogura".into(), x, y, z: None, speed: Some(1.4), near: None };
    s.order(Order::Look { unit: "mogura".into(), yaw: 0.0, pitch: -0.2, fov: Some(1.18), pan: 1.2 }).expect("a camera");
    s.run(8.0);
    for (x, y) in [(123.0, -237.0), (125.0, -245.0)] {
        s.order(reach(x, y)).expect("a way");
        s.run(20.0);
        let at = s.units[1].nav.pos.truncate();
        println!("sent to {x} {y}, stands at {at:.1}");
        assert!((at - Vec2::new(x, y)).length() < 1.0);
    }
}

/// Half a metre in front of the rear wall and beside one of its posts there is no room to turn, nor to back off.
#[test]
fn a_robot_with_its_tail_to_the_wall_gets_away_from_it() {
    let unit = || "mogura".to_string();
    for (x, y) in [(133.0, -231.0), (123.0, -227.0)] {
        let mut s = robot_at(134.4, -224.5, |scenario| scenario.units[1].yaw = -90.0);
        s.order(Order::Look { unit: unit(), yaw: 0.0, pitch: -0.2, fov: Some(1.18), pan: 1.2 }).expect("a camera");
        s.run(8.0);
        s.order(Order::Reach { unit: unit(), x, y, z: None, speed: Some(1.2), near: None }).expect("a way");
        let mut took = 0.0;
        while !s.units[1].helm.route.is_empty() && took < 60.0 {
            s.run(1.0);
            took += 1.0;
        }
        let at = s.units[1].frame(&s.world).p.truncate();
        println!("{took:.0} s to {at:.1}");
        assert!(took < 40.0 && at.distance(Vec2::new(x, y)) < 1.0, "still at {at:.1} after {took:.0} s");
    }
}

/// A detector is never sure of somebody whom smoke half hides. A shape that stays for as long as a camera is kept on it from
/// close by is somebody all the same.
#[test]
fn a_shape_that_stays_in_the_smoke_is_somebody() {
    let mut s = robot_at(113.1, -232.8, |scenario| scenario.weather.visibility = 17.0);
    let who = s.people.iter().find(|p| p.spec.id == "daiki").expect("known").at;
    let unit = || "mogura".to_string();
    s.order(Order::Look { unit: unit(), yaw: 0.0, pitch: 0.0, fov: Some(0.3), pan: 0.0 }).expect("a camera");
    s.order(Order::Track { unit: unit(), at: Some(who) }).expect("it can turn its camera");
    let mut look = |seconds: f64| {
        s.run(seconds);
        let b = Board::of(&s);
        let shows = b.units[1].sightings.iter().filter(|v| (v.at - who).length() < 2.0).map(|v| v.confidence).fold(0.0, f64::max);
        let clue = b.clues.iter().filter(|c| (c.at - who).length() < 2.0).map(|c| c.confidence).fold(0.0, f64::max);
        println!("{seconds:.0} s: {:.0} % in the picture, {:.0} % as a clue", shows * 100.0, clue * 100.0);
        (shows, clue)
    };
    let (shows, clue) = look(5.0);
    assert!((0.3..0.6).contains(&shows) && clue < 0.65);
    let (shows, clue) = look(7.0);
    assert!(shows < 0.65 && clue > 0.8);
}

/// One hose against eight burning stacks: kept on the first it runs off again while the others carry the fire on.
#[test]
fn a_nozzle_left_to_itself_sweeps_over_the_fire() {
    let unit = || "mogura".to_string();
    let hose = |auto: bool, at: Option<Vec3>| Order::Hose { unit: unit(), on: true, at, auto };
    let fight = |auto: bool| {
        let mut s = robot_at(129.0, -237.0, |_| ());
        s.order(hose(true, None)).expect("a hose");
        s.run(1.0);
        assert!(s.units[1].nozzle.as_ref().is_some_and(|n| !n.open), "nothing is known to burn yet");
        s.order(Order::Thermal { unit: unit(), on: true }).expect("a thermal camera");
        s.order(Order::Track { unit: unit(), at: Some(Vec3::new(129.8, -230.5, 3.5)) }).expect("it can turn its camera");
        s.run(3.0);
        let first = Board::of(&s).units[1].nozzle.and_then(|n| n.attack).expect("something to hit").at;
        s.order(hose(auto, Some(first))).expect("a hose");
        let (before, mut hit) = (s.fires.power(), vec![first]);
        for _ in 0..60 {
            s.run(1.0);
            let on = s.units[1].nozzle.as_ref().and_then(|n| n.on);
            hit.extend(on.filter(|p| hit.iter().all(|h| (*h - *p).length() > 0.3)));
        }
        println!("{} places hit in a minute: {before:.0} kW before, {:.0} kW after", hit.len(), s.fires.power());
        (hit.len(), s.fires.power() / before)
    };
    let (fixed, swept) = (fight(false), fight(true));
    assert!(fixed.0 == 1 && swept.0 > 2 && swept.1 < 0.6 * fixed.1, "{fixed:?} {swept:?}");
}

/// A hot roof tells where it burns, but not how high. Water that has no effect goes up from shelf to shelf.
#[test]
fn the_stream_climbs_to_a_fire_that_only_the_roof_has_shown() {
    let mut s = robot_at(125.0, -225.5, |_| ());
    for f in s.fires.fuels.iter_mut().filter(|f| f.at.z < 4.0 || f.at.y < -232.0) {
        (f.power, f.burning) = (0.0, None);
    }
    let eye = || "tsubame".to_string();
    s.order(Order::Check { unit: eye() }).expect("ready");
    s.order(Order::TakeOff { unit: eye(), height: 25.0 }).expect("cleared");
    s.order(Order::Thermal { unit: eye(), on: true }).expect("a thermal camera");
    s.order(Order::Track { unit: eye(), at: Some(Vec3::new(130.0, -230.5, 8.0)) }).expect("it can turn its camera");
    s.run(15.0);
    let known = |s: &Sim| Board::of(s).blaze.expect("a building on fire").hot;
    let (guess, before) = (known(&s)[0].at, s.fires.power());
    assert!(guess.z < 3.0, "nobody knows how high it burns");
    s.order(Order::Hose { unit: "mogura".into(), on: true, at: None, auto: true }).expect("a hose");
    s.run(60.0);
    println!("{before:.0} kW before, {:.0} kW after; it first aimed at {guess:.1}", s.fires.power());
    assert!(s.fires.power() < 0.3 * before);
}
