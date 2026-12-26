//! Orders no mission depends on. Programs give them all the same.

mod shared;

use hd_sim::Sim;
use hd_sim::log::{Fact, Mark};
use hd_sim::order::{Order, Refusal, Stop};
use hd_sim::physics::{Fixed, Hull, Pose, Quat, Vec2, Vec3};
use hd_sim::unit::{Hands, Harm};
use hd_sim::vehicle::Mode;
use hd_sim::view::Board;
use hd_sim::{Surface, layer};
use shared::*;
use std::sync::Arc;

/// Neither through the trees nor out of sight, whatever it is told. What stands in the way it rises over: on the way out there
/// are three roofs just as high as it flies.
#[test]
fn an_aircraft_returns_at_the_height_it_is_told() {
    let transit = |unit: &str, height: f64| Order::Transit { unit: unit.into(), height };
    for (told, kept) in [(28.0, 28.0), (5.0, 15.0)] {
        let mut s = open("field/start", |_| {});
        let home = s.units[0].nav.pos;
        s.order(transit("tsubame", told)).expect("an aircraft");
        aloft(&mut s, "tsubame", 8.0);
        s.order(go("tsubame", stop(home.truncate() + Vec2::new(0.0, 90.0), 8.0, 10.0))).expect("a way");
        s.run(24.0);
        assert!((s.units[0].nav.pos - home - Vec3::new(0.0, 90.0, 8.0)).length() < 1.0, "past the roofs");
        s.order(Order::Mode { unit: "tsubame".into(), mode: Mode::Home }).expect("a way home");
        let mut top = 0.0f64;
        while s.units[0].airborne() && s.time < 150.0 {
            s.run(0.5);
            top = top.max(s.units[0].nav.pos.z - home.z);
        }
        println!("told {told}: at most {top:.1} m up, down after {:.0} s, {:.2} m from where it had started", s.time, (s.units[0].nav.pos - home).length());
        assert!((top - kept).abs() < 2.0);
        assert!((s.units[0].nav.pos - home).length() < 1.0);
    }
    let mut s = open("field/start", |_| {});
    s.order(transit("tsubame", 900.0)).expect("an aircraft");
    assert_eq!(Board::of(&s).units[0].transit, Some(150.0));
    assert_eq!(s.order(transit("mogura", 30.0)), Err(Refusal::NotFitted));
}

/// Neither an order nor the sticks take it beyond the height that the autopilot is limited to, and nothing off the map.
#[test]
fn an_aircraft_keeps_below_its_ceiling_and_on_the_map() {
    for (what, order) in [
        ("sent", go("tsubame", Stop { z: Some(1000.0), ..stop(Vec2::new(-63.0, 16.0), 0.0, 10.0) })),
        ("steered", Order::Hands { unit: "tsubame".into(), hands: Hands { z: 1.0, ..Hands::default() } }),
    ] {
        let mut s = open("field/start", |_| {});
        let home = s.units[0].nav.pos.z;
        aloft(&mut s, "tsubame", 30.0);
        let mut top = 0.0f64;
        for k in 0..100 {
            // Sticks nobody holds any more are let go.
            if k == 0 || what == "steered" {
                s.order(order.clone()).expect("in the air");
            }
            s.run(0.5);
            top = top.max(s.units[0].nav.pos.z - home);
        }
        println!("{what} up: at most {top:.1} m");
        assert!((148.0..151.0).contains(&top));
        // Nor does something in its way that is higher still.
        let at = s.units[0].nav.pos;
        let hull = Arc::new(Hull::cuboid(Vec3::new(60.0, 0.5, 30.0)));
        s.world.fix(Fixed { hull, pose: Pose::at(at + Vec3::new(0.0, 40.0, 5.0)), material: Surface::Concrete.material(), layer: layer::SCENERY, tag: 0 });
        s.order(go("tsubame", stop(at.truncate() + Vec2::new(0.0, 80.0), 150.0, 10.0))).expect("in the air");
        for _ in 0..40 {
            s.run(0.5);
            top = top.max(s.units[0].nav.pos.z - home);
        }
        println!("... and before a wall at {top:.1} m, {:.1} m from it", 40.0 - (s.units[0].nav.pos - at).y);
        assert!(top < 151.0 && s.units[0].harm.is_none());
        assert_eq!(s.order(go("tsubame", stop(Vec2::new(5000.0, 0.0), 30.0, 10.0))), Err(Refusal::Outside));
    }
}

/// Between two places it climbs over what the map shows there if it is told to, a steel frame as well as a house, only as high
/// as it takes and never above its ceiling.
#[test]
fn an_aircraft_climbs_over_what_the_map_shows() {
    let mut s = open("rtf/joint", |_| {});
    let home = s.units[0].nav.pos.z;
    let plant = s.site.spec.places.iter().find(|p| p.name.en == "Plant").expect("a steel frame").at.truncate();
    let top = s.twin.top(plant) - home;
    aloft(&mut s, "tobi", 20.0);
    let sides = [-1.0, 1.0].map(|side| stop(plant + Vec2::new(30.0, 24.0) * side, 20.0, 9.0));
    s.order(Order::Go { unit: "tobi".into(), route: vec![sides[1], sides[0]], over: true }).expect("a way");
    let (mut above, mut most) = (f64::INFINITY, 0.0f64);
    while !Board::of(&s).units[0].route.is_empty() && s.time < 120.0 {
        s.run(0.5);
        let at = s.units[0].nav.pos;
        most = most.max(at.z - home);
        if (at.truncate() - plant).length() < 12.0 {
            above = above.min(at.z - home - top);
        }
    }
    let end = s.units[0].nav.pos - Vec3::new(sides[0].x, sides[0].y, home + 20.0);
    println!("{top:.1} m high: {above:.1} m above it at least, {most:.1} m at most, {:.1} m off at {:.0} s", end.length(), s.time);
    assert!(top > 30.0 && above > 3.0 && most < top + 9.0 && end.length() < 1.0);
    // Had it started at the bottom of a deep valley, the way back would lead too high.
    s.units[0].home.z -= 130.0;
    assert_eq!(s.order(Order::Go { unit: "tobi".into(), route: vec![sides[1]], over: true }), Err(Refusal::NoRoute { look: None }));
}

/// Sent somewhere without a height, it keeps the one it has, and rises only over what stands on the way. From the ground it sets
/// out above low houses.
#[test]
fn an_aircraft_sent_without_a_height_keeps_the_one_it_has() {
    let mut s = open("rtf/joint", |_| {});
    let home = s.units[0].nav.pos;
    let plant = s.site.spec.places.iter().find(|p| p.name.en == "Plant").expect("a steel frame").at.truncate();
    let top = s.twin.top(plant) - home.z;
    let fly = |s: &mut Sim, order: Order| {
        s.order(order).expect("a way");
        let mut above = f64::INFINITY;
        while !Board::of(s).units[0].route.is_empty() && s.time < 300.0 {
            s.run(0.5);
            let at = s.units[0].nav.pos;
            if (at.truncate() - plant).length() < 12.0 {
                above = above.min(at.z - home.z - top);
            }
        }
        (s.units[0].nav.pos.z - home.z, above)
    };
    let reach = |to: Vec2| Order::Reach { unit: "tobi".into(), x: to.x, y: to.y, z: None, speed: Some(9.0), near: None };
    let [near, far] = [1.0, -1.0].map(|side| plant + Vec2::new(30.0, 24.0) * side);
    s.order(Order::Check { unit: "tobi".into() }).expect("ready");
    let (first, _) = fly(&mut s, reach(home.truncate() + Vec2::new(14.0, 0.0)));
    fly(&mut s, Order::Go { unit: "tobi".into(), route: vec![stop(near, 6.0, 9.0)], over: true });
    let (last, above) = fly(&mut s, reach(far));
    println!("from the ground at {first:.1} m; from 6 m over {top:.1} m with {above:.1} m to spare, and there at {last:.1} m");
    assert!((first - 20.0).abs() < 1.0 && above > 3.0 && (last - 6.0).abs() < 1.0);
}

/// Of two aircraft in the air, the one that can see it does.
#[test]
fn an_aircraft_passes_on_a_robot_behind_the_houses() {
    let mut s = open("minase/quake", |scenario| {
        let mut other = scenario.units[0].clone();
        (other.id, other.at) = ("above".into(), other.at + Vec2::new(-8.0, 0.0));
        scenario.units.push(other);
    });
    let relay = |unit: &str, on: bool| Order::Relay { unit: unit.into(), on };
    let at = Vec2::new(18.0, -58.0);
    let ground = s.footing(at);
    place(&mut s, 1, at.extend(ground + 0.12), Quat::IDENTITY);
    let link = |s: &mut Sim, what: &str| {
        s.run(3.0);
        let l = s.units[1].link;
        println!("{what}: {:.2}{}", l.video, if l.relayed { " through an aircraft" } else { "" });
        (l.video, l.relayed)
    };
    let alone = link(&mut s, "alone");
    assert!(alone.0 < 0.3 && !alone.1);
    // The first one stays low beside the command post, where it sees no more than the antenna does.
    aloft(&mut s, "tobi", 3.0);
    let low = link(&mut s, "one low");
    assert!(low.0 < 0.3);
    aloft(&mut s, "above", 40.0);
    s.order(go("above", stop(Vec2::new(40.0, -30.0), 40.0, 10.0))).expect("a way");
    s.run(12.0);
    let high = link(&mut s, "one above");
    assert!(high.0 > 0.8 && high.1);
    s.order(relay("above", false)).expect("an aircraft");
    let off = link(&mut s, "switched off");
    assert!(off.0 < 0.3 && !off.1);
    s.order(relay("above", true)).expect("an aircraft");
    assert!(link(&mut s, "switched on").1);
    assert_eq!(s.order(relay("mogura", true)), Err(Refusal::NotFitted));
}

/// By hand to any angle, one end or both, and back to finding its own way with them.
#[test]
fn flippers_go_where_they_are_told() {
    let mut s = open("field/start", |_| {});
    let mut flip = |front: Option<f64>, rear: Option<f64>| {
        s.order(Order::Flippers { unit: "mogura".into(), front, rear }).expect("a robot");
        s.run(4.0);
        let u = &Board::of(&s).units[1];
        println!("{front:?} {rear:?}: {:.2?}, hull {:.2} m up", u.flippers.expect("a robot"), u.height);
        (u.flippers.expect("a robot"), u.height)
    };
    let near = |is: [f64; 4], front: f64, rear: f64| is.into_iter().zip([front, front, rear, rear]).all(|(a, b)| (a - b).abs() < 0.05);
    let (folded, low) = flip(None, None);
    assert!(near(flip(Some(0.6), Some(0.1)).0, 0.6, 0.1));
    assert!(near(flip(None, Some(0.9)).0, 0.6, 0.9), "the other end stays as it is");
    let (down, high) = flip(Some(-0.7), Some(-0.7));
    assert!(near(down, -0.7, -0.7) && high > low + 0.1, "it stands on its tips");
    assert!(near(flip(Some(9.0), Some(9.0)).0, 1.5, 1.5), "no further than they go");
    assert_eq!(flip(None, None).0.map(|a| (a * 20.0).round()), folded.map(|a| (a * 20.0).round()));
    assert_eq!(s.order(Order::Flippers { unit: "tsubame".into(), front: None, rear: None }), Err(Refusal::NotFitted));
}

/// Raised, a robot's camera sees over what hides somebody from it.
#[test]
fn a_mast_shows_what_lies_behind_a_wall() {
    let mast = |unit: &str, up: f64| Order::Mast { unit: unit.into(), up };
    let mut s = open("field/start", |_| {});
    let who = s.people[0].at;
    let from = who.truncate() + Vec2::new(-5.0, 0.0);
    let ground = s.footing(from);
    s.world.fix(Fixed {
        hull: Arc::new(Hull::cuboid(Vec3::new(0.1, 3.0, 0.31))),
        pose: Pose::at((from + Vec2::new(2.0, 0.0)).extend(ground + 0.31)),
        material: Surface::Concrete.material(),
        layer: layer::SCENERY,
        tag: 0,
    });
    s.order(Order::Check { unit: "mogura".into() }).expect("ready");
    s.run(8.0);
    place(&mut s, 1, from.extend(ground + 0.12), Quat::IDENTITY);
    s.run(1.0);
    s.order(Order::Track { unit: "mogura".into(), at: Some(who) }).expect("a camera");
    let mut raise = |up: f64| {
        s.order(mast("mogura", up)).expect("a mast");
        s.run(6.0);
        let u = &s.units[1];
        let (pose, seen) = (u.frame(&s.world), u.watch.sightings.iter().any(|v| (v.at - who).length() < 1.5));
        let height = u.eye.pose(&pose).p.z - ground;
        println!("mast at {:.2}: camera {height:.2} m above the ground, {}", u.mast, if seen { "sees them" } else { "sees nobody" });
        (height, seen)
    };
    let (low, hidden) = raise(-1.0);
    let (high, shown) = raise(9.0);
    assert!((high - low - 0.75).abs() < 0.05, "no further than it goes");
    assert!(!hidden && shown);
    assert_eq!(s.order(mast("tsubame", 1.0)), Err(Refusal::NotFitted));
}

/// Whoever steers by another vehicle's picture has theirs in the middle of it, always as large, while both are under way;
/// behind a house the camera waits where the map has it.
#[test]
fn a_camera_follows_another_vehicle() {
    let watch = |whom: &str, across: f64| Order::Watch { unit: "tsubame".into(), whom: whom.into(), across };
    let mut s = open("field/start", |_| {});
    aloft(&mut s, "tsubame", 25.0);
    s.order(Order::Check { unit: "mogura".into() }).expect("ready");
    s.order(watch("mogura", 8.0)).expect("a camera");
    s.run(4.0);
    s.order(push("mogura", 0.8)).expect("sticks");
    let home = s.units[0].nav.pos;
    s.order(go("tsubame", stop(home.truncate() + Vec2::new(30.0, 0.0), 25.0, 6.0))).expect("a way");
    // In the picture: how far from its middle, and how many metres it shows there.
    let look = |s: &Sim| {
        let (eye, at) = (&s.units[0].eye, s.units[1].frame(&s.world).p);
        let pose = eye.pose(&s.units[0].frame(&s.world));
        (eye.project(&pose, at).map_or(9.9, |p| p.length()), 2.0 * (eye.fov * 0.5).tan() * (at - pose.p).length())
    };
    let from = s.units[1].nav.pos;
    let (mut off, mut least, mut most) = (0.0f64, f64::INFINITY, 0.0f64);
    for _ in 0..30 {
        s.run(0.5);
        let (o, shown) = look(&s);
        (off, least, most) = (off.max(o), least.min(shown), most.max(shown));
    }
    let gone = (s.units[1].nav.pos - from).length();
    println!("the robot went {gone:.1} m, at most {off:.2} from the middle of the picture, which showed {least:.1} to {most:.1} m");
    assert!(gone > 5.0 && off < 0.12);
    assert!((7.5..8.5).contains(&least) && (7.5..8.5).contains(&most));
    let ward = |s: &Sim| Board::of(s).units[0].camera.ward.clone().expect("somebody to watch");
    assert_eq!((ward(&s).unit.as_str(), ward(&s).across), ("mogura", 8.0));
    let zoom = |by: f64| Order::Zoom { unit: "tsubame".into(), by };
    s.order(zoom(2.0)).expect("a lens");
    s.run(2.0);
    assert!((14.0..18.0).contains(&look(&s).1) && look(&s).0 < 0.12, "more of the same, {:.1} m", look(&s).1);
    s.order(zoom(100.0)).expect("a lens");
    s.run(3.0);
    let widest = look(&s).1;
    s.order(zoom(0.5)).expect("a lens");
    s.run(3.0);
    assert!(look(&s).1 < widest * 0.6, "it closes in at once, however wide was asked for before");

    // A wall between them: it turns to where the robot reports to be.
    s.order(push("mogura", 0.0)).expect("sticks");
    s.run(3.0);
    let (eye, at) = (s.units[0].frame(&s.world).p, s.units[1].frame(&s.world).p);
    let wall = Hull::cuboid(Vec3::new(6.0, 6.0, 0.2));
    let turn = Quat::from_rotation_arc(Vec3::Z, (eye - at).normalize());
    s.world.fix(Fixed { hull: Arc::new(wall), pose: Pose::new(at.lerp(eye, 0.4), turn), material: Surface::Concrete.material(), layer: layer::SCENERY, tag: 0 });
    s.units[1].gnss.error = Vec3::new(3.0, 0.0, 0.0);
    s.run(0.3);
    let goal = s.units[0].gaze.expect("a place");
    assert!((goal - s.units[1].nav.pos).length() < 0.1 && (goal - at).length() > 1.0, "no more than it can know");

    s.order(Order::Look { unit: "tsubame".into(), yaw: 0.5, pitch: -0.3, fov: None, pan: 0.0 }).expect("a camera");
    assert!(Board::of(&s).units[0].camera.ward.is_none(), "a hand on the camera ends it");
    assert_eq!(s.order(watch("nobody", 8.0)), Err(Refusal::NoSuch { name: "nobody".into() }));
    assert_eq!(s.order(watch("tsubame", 8.0)), Err(Refusal::NoSuch { name: "tsubame".into() }), "it cannot see itself");
}

/// At the station a vehicle that is no longer heard stands where it last was, and a camera that follows it waits there.
#[test]
fn what_falls_silent_stays_as_it_was_last_heard() {
    let mut s = open("field/start", |_| {});
    s.order(Order::Pin { mark: Mark::Person, at: s.people[0].at }).expect("marked");
    aloft(&mut s, "tsubame", 25.0);
    s.order(Order::Check { unit: "mogura".into() }).expect("ready");
    s.order(Order::Watch { unit: "tsubame".into(), whom: "mogura".into(), across: 8.0 }).expect("a camera");
    s.order(push("mogura", 1.0)).expect("sticks");
    s.run(4.0);
    let heard = Board::of(&s);
    // Something blocks the view and the antenna is gone.
    let at = s.units[1].frame(&s.world).p;
    let wall = Hull::cuboid(Vec3::new(9.0, 9.0, 0.2));
    s.world.fix(Fixed { hull: Arc::new(wall), pose: Pose::at(at + Vec3::Z * 3.0), material: Surface::Concrete.material(), layer: layer::SCENERY, tag: 0 });
    s.base = Vec3::new(60e3, 60e3, 2.0);
    let mut last = heard.clone();
    for _ in 0..40 {
        s.run(0.1);
        let mut now = Board::of(&s);
        // Somebody sits in it.
        let x = now.units[1].at;
        now.people.iter_mut().for_each(|p| (p.aboard, p.at) = (Some("mogura".into()), x));
        last = if now.units.iter().any(|u| u.control <= 0.0) { now.held(&last) } else { now };
    }
    let (real, shown) = (&Board::of(&s).units[1], &last.units[1]);
    println!("silent for {:.1} s, shown {:.2} m from where it has got to", shown.silent, (shown.at - real.at).length());
    assert!(real.control == 0.0 && shown.silent > 2.0);
    assert!((shown.at - real.at).length() > 0.3 && shown.charge >= real.charge);
    assert!((s.units[0].gaze.expect("a place") - real.at).length() > 0.3, "the camera knows no more");
    assert!(heard.units[1].dark == 0.0 && shown.dark > 2.0, "neither is there a picture");
    assert_eq!((shown.video, last.time), (real.video, s.time), "all the rest is of now");
    assert_eq!(last.people[0].at, shown.at, "whoever sits in it stays with it");
}

/// A harmed camera shows no picture even while the link holds (as along a hose), and a silent vehicle does not go on showing sticks
/// from before the link dropped.
#[test]
fn a_harmed_camera_goes_dark_and_a_silent_vehicle_keeps_its_sticks() {
    let mut s = open("minase/fire", |s| s.blaze = None);
    assert!(s.units[0].model.flies() && s.units[1].nozzle.is_some());
    s.units[0].harm = Some(Harm::Crashed);
    s.units[1].harm = Some(Harm::Overheated);
    s.run(1.5);
    assert!(s.units[0].link.video >= 0.03 && s.units[0].link.dark > 1.0, "harmed aircraft goes dark");
    assert_eq!((s.units[1].link.video, s.units[1].link.control), (1.0, 1.0), "hose link holds");
    assert!(s.units[1].link.dark > 1.0, "harmed hose robot goes dark");

    let mut s = open("field/start", |_| {});
    s.order(Order::Check { unit: "mogura".into() }).expect("ready");
    s.order(push("mogura", 0.7)).expect("sticks");
    s.run(0.5);
    let last = Board::of(&s);
    assert!(last.units[1].hands.x > 0.5, "sticks held: {:?}", last.units[1].hands);
    s.base = Vec3::new(60e3, 60e3, 2.0);
    s.run(2.0);
    let now = Board::of(&s);
    let held = now.held(&last);
    assert_eq!(now.units[1].control, 0.0);
    assert_eq!(held.units[1].hands.x, now.units[1].hands.x);
    assert_eq!(held.units[1].hands.x, 0.0);
}

/// Told to watch what nobody hears, a camera turns to where that was last heard, and no longer to what it was on before. A zoom in the
/// same instant goes by the new picture, and the board has the other one where it says it is, however well the picture shows it.
#[test]
fn a_camera_looks_for_a_silent_vehicle() {
    let mut s = open("field/start", |_| {});
    aloft(&mut s, "tsubame", 25.0);
    let at = s.units[1].frame(&s.world).p;
    s.order(Order::Track { unit: "tsubame".into(), at: Some(at + Vec3::new(-90.0, 60.0, 0.0)) }).expect("a camera");
    s.run(3.0);
    s.units[1].link.control = 0.0;
    s.units[1].heard = at + Vec3::new(4.0, 3.0, 0.0);
    s.order(Order::Watch { unit: "tsubame".into(), whom: "mogura".into(), across: 8.0 }).expect("a camera");
    s.order(Order::Zoom { unit: "tsubame".into(), by: 0.5 }).expect("a lens");
    let (u, ward) = (&s.units[0], Board::of(&s).units[0].camera.ward.clone().expect("somebody to watch"));
    assert_eq!(u.gaze, Some(s.units[1].heard));
    assert!((3.8..4.2).contains(&ward.across), "{:.2} m", ward.across);

    // It hears again, and does not quite know where it is.
    s.units[1].gnss.error = Vec3::new(1.5, 0.0, 0.0);
    s.run(3.0);
    let board = Board::of(&s);
    assert!((s.units[0].gaze.expect("a place") - s.units[1].frame(&s.world).p).length() < 0.1, "the picture shows it");
    assert_eq!(board.units[0].camera.on, Some(board.units[1].at));
    assert!((board.units[1].at - s.units[1].frame(&s.world).p).length() > 0.3);
}

/// What stands beside an aircraft it feels on that side.
#[test]
fn an_aircraft_tells_what_stands_beside_it() {
    let mut s = open("field/start", |_| {});
    aloft(&mut s, "tsubame", 25.0);
    assert!(Board::of(&s).units[0].around.is_empty(), "nothing but air");
    let at = s.units[0].frame(&s.world).p;
    let hull = Arc::new(Hull::cuboid(Vec3::new(0.2, 8.0, 8.0)));
    s.world.fix(Fixed { hull, pose: Pose::at(at + Vec3::new(6.2, 0.0, 0.0)), material: Surface::Concrete.material(), layer: layer::SCENERY, tag: 0 });
    s.run(0.5);
    let around = &Board::of(&s).units[0].around;
    println!("{around:?}");
    let near = around.iter().min_by(|a, b| a[1].total_cmp(&b[1])).expect("a wall");
    assert!((near[0] - 90.0).abs() < 23.0 && (4.5..6.1).contains(&near[1]));
}

/// A crew that finds nobody comes back and says so, and is not sent there again once the mark is gone. A danger that is none
/// it strikes off itself.
#[test]
fn wrong_reports_are_taken_back() {
    let mut s = open("minase/quake", |_| {});
    let base = s.scenario.base;
    let pin = |s: &mut Sim, mark: Mark, at: Vec2| {
        let at = at.extend(s.footing(at));
        s.order(Order::Pin { mark, at }).expect("a map");
        s.reports.len() - 1
    };
    let send = |crew: &str, report: usize| Order::Send { crew: crew.into(), report };
    let nobody = pin(&mut s, Mark::Person, base + Vec2::new(-14.0, 8.0));
    let nothing = pin(&mut s, Mark::Hazard, base + Vec2::new(12.0, 14.0));
    s.order(send("alpha", nobody)).expect("a way");
    s.order(send("bravo", nothing)).expect("a way");
    assert_eq!(s.order(send("alpha", nothing)), Err(Refusal::CrewBusy));
    s.run(60.0);
    let vain = |report: usize| count(&s, |f| matches!(f, Fact::NothingThere { report: r, .. } if *r == report));
    assert_eq!((vain(nobody), vain(nothing)), (1, 1));
    assert!(s.crews.iter().all(|c| c.free()), "back and ready");
    let open: Vec<usize> = Board::of(&s).reports.iter().map(|r| r.id).collect();
    assert_eq!(open, [nobody], "who may still lie there is for the command post to say");
    s.order(Order::Unmark { report: nobody }).expect("a mark");
    assert!(Board::of(&s).reports.is_empty());
    assert_eq!(s.order(send("alpha", nobody)), Err(Refusal::NoSuch { name: nobody.to_string() }));
}

/// Whether a way is clear or blocked counts by what is really there.
#[test]
fn marks_for_ways_are_right_or_wrong() {
    let mut s = open("minase/quake", |_| {});
    let (free, ruin) = (s.scenario.base, s.people[who(&s, "haruko")].at.truncate());
    for (mark, at, right) in [(Mark::Clear, free, true), (Mark::Blocked, free, false), (Mark::Clear, ruin, false), (Mark::Blocked, ruin, true)] {
        s.order(Order::Pin { mark, at: at.extend(s.footing(at)) }).expect("a map");
        let hit = s.log.entries.iter().rev().find_map(|e| if let Fact::Marked { hit, .. } = e.fact { Some(hit) } else { None });
        assert_eq!(hit, Some(right), "{mark:?} at {at:.0}");
    }
}
