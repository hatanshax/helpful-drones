//! The tracked robot and the boat, against geometry, statics and comparable machines.

use hd_physics::{Fixed, Hull, Pose, Quat, Terrain, Vec2, Vec3, World};
use hd_sim::env::{Air, Fires, Water, Weather};
use hd_sim::site::Text;
use hd_sim::twin::Twin;
use hd_sim::unit::{Model, Scene, Unit};
use hd_sim::vehicle::boat::{BEAM, LENGTH};
use hd_sim::vehicle::{Boat, Course, Crawler, Fix, Helm, Nav};
use hd_sim::{DT, SUBSTEPS, Surface, layer};
use std::sync::Arc;

fn ground(surface: Surface, slope: f64) -> World {
    let mut w = World::new();
    w.ground = Surface::ground(false);
    let n = 401;
    // Level until x = 2, then a ramp.
    let heights = (0..n * n).map(|i| (((i % n) as f64 * 0.25 - 50.0 - 2.0).max(0.0) * slope) as f32).collect();
    w.terrain = Some(Terrain::new(Vec2::splat(-50.0), 0.25, n, n, heights, vec![surface as u8; n * n]));
    w
}

fn run(w: &mut World, c: &mut Crawler, seconds: f64) {
    for _ in 0..(seconds / DT) as usize {
        c.think(w, DT);
        w.step(DT, SUBSTEPS, |w, _| c.actuate(w));
    }
}

fn place(w: &World, c: &Crawler) -> Vec3 {
    w.body(c.body).frame().p
}

#[test]
fn drives_and_turns() {
    let mut w = ground(Surface::Asphalt, 0.0);
    let mut c = Crawler::new(&mut w, Pose::at(Vec3::Z * 0.10));
    run(&mut w, &mut c, 1.0);
    c.drive = 1.0;
    run(&mut w, &mut c, 5.0);
    let v = w.body(c.body).vel;
    println!("asked 1.0 m/s, got {:.2}; {:.0} W", v.x, c.watts);
    assert!((v.x - 1.0).abs() < 0.08);
    (c.drive, c.turn) = (0.0, 0.8);
    run(&mut w, &mut c, 5.0);
    let spin = w.body(c.body).spin.z;
    println!("asked 0.80 rad/s, got {spin:.2}; {:.0} W", c.watts);
    assert!(spin > 0.5 && spin < 1.1);
}

#[test]
fn climbs_thirty_five_degrees_but_not_fifty() {
    let mut reached = Vec::new();
    for angle in [35.0_f64, 50.0] {
        let mut w = ground(Surface::Concrete, angle.to_radians().tan());
        let mut c = Crawler::new(&mut w, Pose::at(Vec3::Z * 0.10));
        c.lift = [0.2, 0.0];
        c.drive = 0.6;
        run(&mut w, &mut c, 14.0);
        println!("{angle} degrees: height {:.2} m, {:.0} W", place(&w, &c).z, c.watts);
        reached.push(place(&w, &c).z);
    }
    assert!(reached[0] > 1.5 && reached[1] < 0.8, "{reached:?}");
}

#[test]
fn climbs_stairs_with_flippers() {
    // 18 cm risers, 28 cm treads: a public staircase.
    let mut w = ground(Surface::Asphalt, 0.0);
    for i in 0..10 {
        let half = Vec3::new(3.0, 1.0, 0.09);
        w.fix(Fixed {
            hull: Arc::new(Hull::cuboid(half)),
            pose: Pose::at(Vec3::new(1.5 + 0.28 * i as f64 + half.x, 0.0, 0.09 + 0.18 * i as f64)),
            material: Surface::Concrete.material(),
            layer: layer::SCENERY,
            tag: 0,
        });
    }
    let mut c = Crawler::new(&mut w, Pose::at(Vec3::Z * 0.10));
    c.lift = [0.6, 0.0];
    c.drive = 0.4;
    run(&mut w, &mut c, 5.0);
    c.lift = [0.0, -0.1];
    run(&mut w, &mut c, 15.0);
    let up = w.body(c.body).pose.q * Vec3::Z;
    println!("on the stairs: {:?}, up {:.2}", place(&w, &c), up.z);
    assert!(place(&w, &c).z > 1.7 && up.z > 0.7);
}

#[test]
fn rights_itself_with_its_flippers() {
    for (name, lying) in [("on its back", std::f64::consts::PI), ("on its side", 1.8)] {
        let mut w = ground(Surface::Asphalt, 0.0);
        let mut c = Crawler::new(&mut w, Pose::new(Vec3::Z * 0.35, Quat::from_rotation_x(lying)));
        let mut helm = Helm::default();
        let mut upright = None;
        for i in 0..(12.0 / DT) as usize {
            let (f, vel) = (w.body(c.body).frame(), w.body(c.body).vel);
            helm.crawler(&mut c, &w, &Nav { pos: f.p, vel, q: f.q, fix: Fix::Rtk, height: 0.0, touching: true }, DT);
            c.think(&mut w, DT);
            w.step(DT, SUBSTEPS, |w, _| c.actuate(w));
            if (f.q * Vec3::Z).z > 0.95 {
                upright.get_or_insert(i as f64 * DT);
            }
        }
        let f = w.body(c.body).frame();
        println!("{name}: upright after {upright:?} s, resting at {:.2} m", f.p.z);
        assert!((f.q * Vec3::Z).z > 0.95 && f.p.z < 0.2);
    }
}

/// Follows a route for a while with a position that is off by `error`; tells the steepest angle on the way.
fn follow(w: &mut World, c: &mut Crawler, to: Vec2, error: Vec3, seconds: f64) -> f64 {
    let mut helm = Helm::default();
    helm.follow(vec![to + error.truncate()], 1.0);
    let mut steepest = 0.0_f64;
    for _ in 0..(seconds / DT) as usize {
        let (f, vel) = (w.body(c.body).frame(), w.body(c.body).vel);
        helm.crawler(c, w, &Nav { pos: f.p + error, vel, q: f.q, fix: Fix::Single, height: 0.0, touching: true }, DT);
        c.think(w, DT);
        w.step(DT, SUBSTEPS, |w, _| c.actuate(w));
        steepest = steepest.max((f.q * Vec3::X).z);
    }
    steepest
}

#[test]
fn steers_round_a_wall_though_its_position_is_off() {
    let mut w = ground(Surface::Asphalt, 0.0);
    let half = Vec3::new(0.06, 2.0, 0.55);
    w.fix(Fixed { hull: Arc::new(Hull::cuboid(half)), pose: Pose::at(Vec3::new(-6.0, 0.6, half.z)), material: Surface::Concrete.material(), layer: layer::SCENERY, tag: 0 });
    let mut c = Crawler::new(&mut w, Pose::at(Vec3::new(-10.0, 0.0, 0.10)));
    let steepest = follow(&mut w, &mut c, Vec2::new(-1.0, 0.0), Vec3::new(1.6, -1.2, 2.0), 40.0);
    println!("arrived at {:.2?}, nose never above {steepest:.2}", place(&w, &c));
    assert!((place(&w, &c).truncate() - Vec2::new(-1.0, 0.0)).length() < 0.8 && steepest < 0.3);
}

/// People lie lower than a kerb it would climb, whichever way they lie.
#[test]
fn drives_round_somebody_who_lies_in_the_way() {
    for turn in [0.0, 0.4, 1.2, 1.57] {
        let mut w = ground(Surface::Asphalt, 0.0);
        let pose = Pose::new(Vec3::new(3.0, 0.1, 0.15), Quat::from_rotation_z(turn));
        w.fix(Fixed { hull: Arc::new(Hull::cuboid(Vec3::new(0.82, 0.22, 0.13))), pose, material: Surface::Skin.material(), layer: layer::PERSON, tag: 0 });
        let mut c = Crawler::new(&mut w, Pose::at(Vec3::Z * 0.10));
        let (mut helm, goal) = (Helm::default(), Vec2::new(6.0, 0.0));
        helm.follow(vec![goal], 1.0);
        let mut touched = false;
        for _ in 0..(25.0 / DT) as usize {
            let (f, vel) = (w.body(c.body).frame(), w.body(c.body).vel);
            helm.crawler(&mut c, &w, &Nav { pos: f.p, vel, q: f.q, fix: Fix::Rtk, height: 0.0, touching: true }, DT);
            run(&mut w, &mut c, DT);
            touched |= w.touches().any(|t| t.surface == Surface::Skin as u8);
        }
        let left = (place(&w, &c).truncate() - goal).length();
        println!("lying at {turn} rad: {left:.2} m from the goal, touched {touched}");
        assert!(left < 0.6 && !touched);
    }
}

/// Something too narrow to miss: a road cone, a post, whichever part of the robot it stands in front of.
#[test]
fn passes_a_post_wherever_it_stands_in_the_way() {
    for k in -5..=5 {
        let aside = k as f64 * 0.09;
        let mut w = ground(Surface::Asphalt, 0.0);
        let hull = Arc::new(Hull::cuboid(Vec3::new(0.12, 0.12, 0.35)));
        w.fix(Fixed { hull, pose: Pose::at(Vec3::new(4.0, aside, 0.35)), material: Surface::Plastic.material(), layer: layer::SCENERY, tag: 0 });
        let mut c = Crawler::new(&mut w, Pose::at(Vec3::Z * 0.10));
        let goal = Vec2::new(8.0, 0.0);
        follow(&mut w, &mut c, goal, Vec3::ZERO, 12.0);
        let left = (place(&w, &c).truncate() - goal).length();
        println!("{aside:.2} m to one side: {left:.2} m from the goal");
        assert!(left < 0.5);
    }
}

/// It likes some room beside it, but does without in a doorway.
#[test]
fn drives_through_a_doorway() {
    for wide in [0.90, 1.00, 1.10] {
        let mut w = ground(Surface::Asphalt, 0.0);
        for side in [-1.0, 1.0] {
            let pose = Pose::at(Vec3::new(4.0, side * (wide * 0.5 + 2.0), 1.0));
            w.fix(Fixed { hull: Arc::new(Hull::cuboid(Vec3::new(0.08, 2.0, 1.0))), pose, material: Surface::Wood.material(), layer: layer::SCENERY, tag: 0 });
        }
        let mut c = Crawler::new(&mut w, Pose::at(Vec3::new(0.0, 0.15, 0.10)));
        let goal = Vec2::new(7.0, 0.0);
        follow(&mut w, &mut c, goal, Vec3::ZERO, 12.0);
        let left = (place(&w, &c).truncate() - goal).length();
        println!("{wide:.2} m wide: {left:.2} m from the goal");
        assert!(left < 0.5);
    }
}

/// The satellites have put it somewhere else since it came in: the way back is the ground it has covered.
#[test]
fn goes_back_through_the_door_it_came_by() {
    for off in [Vec2::ZERO, Vec2::new(0.4, 1.8), Vec2::new(-0.5, -2.4)] {
        let mut w = ground(Surface::Asphalt, 0.0);
        for side in [-1.0, 1.0] {
            let pose = Pose::at(Vec3::new(-6.0, side * 4.5, 1.0));
            w.fix(Fixed { hull: Arc::new(Hull::cuboid(Vec3::new(0.08, 4.0, 1.0))), pose, material: Surface::Wood.material(), layer: layer::SCENERY, tag: 0 });
        }
        let mut c = Crawler::new(&mut w, Pose::at(Vec3::new(-12.0, 0.0, 0.10)));
        let mut helm = Helm::default();
        let mut drive = |c: &mut Crawler, helm: &mut Helm, off: Vec2, seconds: f64| {
            for _ in 0..(seconds / DT) as usize {
                let (f, vel) = (w.body(c.body).frame(), w.body(c.body).vel);
                helm.crawler(c, &w, &Nav { pos: f.p + off.extend(0.0), vel, q: f.q, fix: Fix::Rtk, height: 0.0, touching: true }, DT);
                run(&mut w, c, DT);
            }
            place(&w, c).truncate()
        };
        // In, a round inside, and out again.
        helm.follow(vec![Vec2::new(-3.0, 0.0), Vec2::new(-1.0, 3.0), Vec2::new(-4.0, 3.0), Vec2::new(-4.0, 1.0)], 1.0);
        let inside = drive(&mut c, &mut helm, Vec2::ZERO, 30.0);
        helm.set(Course::Retrace);
        let out = drive(&mut c, &mut helm, off, 50.0);
        println!("{off:.1} off: from {inside:.1} to {out:.1}");
        assert!(inside.x > -5.0 && (out - Vec2::new(-12.0, 0.0)).length() < 1.0);
    }
}

#[test]
fn takes_a_ramp_for_a_way_and_not_for_a_wall() {
    let mut w = ground(Surface::Asphalt, 0.0);
    // The ground has dropped by half a metre along a line.
    let n = 401;
    let heights = (0..n * n).map(|i| (((i % n) as f64 * 0.25 - 50.0 + 6.0) * 0.55).clamp(0.0, 0.55) as f32).collect();
    w.terrain = Some(Terrain::new(Vec2::splat(-50.0), 0.25, n, n, heights, vec![Surface::Asphalt as u8; n * n]));
    let mut c = Crawler::new(&mut w, Pose::at(Vec3::new(-10.0, 0.0, 0.10)));
    let mut aside = 0.0_f64;
    for _ in 0..20 {
        follow(&mut w, &mut c, Vec2::new(-1.0, 0.0), Vec3::ZERO, 1.0);
        aside = aside.max(place(&w, &c).y.abs());
    }
    println!("arrived at {:.2?}, {aside:.2} m aside on the way", place(&w, &c));
    assert!(place(&w, &c).x > -1.8 && aside < 0.6);
}

#[test]
fn mud_is_slow_and_costly() {
    let mut watts = Vec::new();
    for s in [Surface::Asphalt, Surface::Mud] {
        let mut w = ground(s, 0.0);
        let mut c = Crawler::new(&mut w, Pose::at(Vec3::Z * 0.10));
        c.drive = 1.0;
        run(&mut w, &mut c, 6.0);
        println!("{s:?}: {:.2} m/s, {:.0} W, slip {:.2}", w.body(c.body).vel.x, c.watts, c.slip);
        watts.push(c.watts);
    }
    assert!(watts[1] > watts[0] * 1.4);
}

fn pool(depth: f64, current: Vec2) -> (World, Water) {
    let mut w = World::new();
    w.terrain = Some(Terrain::flat(200.0, -depth));
    let n = 80;
    let mut water = Water::new(Vec2::splat(-80.0), 2.0, n, n, vec![-depth as f32; n * n]);
    let state: Vec<f32> = (0..n * n).flat_map(|_| [depth as f32, (depth * current.x) as f32, (depth * current.y) as f32]).collect();
    water.load(&state);
    (w, water)
}

fn sail(w: &mut World, b: &mut Boat, water: &Water, air: &Air, seconds: f64) {
    for _ in 0..(seconds / DT) as usize {
        let t = w.time();
        w.step(DT, SUBSTEPS, |w, h| b.actuate(w, Some(water), air, t, h));
    }
}

fn calm() -> Air {
    Air::new(Weather { wind: 0.0, gust: 0.0, ..Default::default() }, 1)
}

#[test]
fn boat_floats_to_archimedes_and_rights_itself() {
    let (mut w, water) = pool(3.0, Vec2::ZERO);
    let air = calm();
    let mut b = Boat::new(&mut w, Pose::new(Vec3::Z * 0.2, Quat::from_rotation_x(0.35)));
    sail(&mut w, &mut b, &water, &air, 8.0);
    let light = w.body(b.body).frame();
    let up = light.q * Vec3::Z;
    println!("light: origin {:.3} m above water, up {:.4}", light.p.z, up.z);
    assert!(up.z > 0.998);
    b.stow(&mut w, vec![(Vec3::new(0.1, 0.0, 0.25), 300.0)]);
    sail(&mut w, &mut b, &water, &air, 8.0);
    let deep = w.body(b.body).frame();
    // The swept bow sheds a little of the waterplane, so sinkage slightly exceeds the box estimate.
    let sunk = light.p.z - deep.p.z;
    let boxy = 300.0 / (1000.0 * LENGTH * BEAM);
    println!("300 kg sinks it {sunk:.3} m; a box would sink {boxy:.3} m; freeboard {:.3} m", 0.22 + deep.p.z);
    assert!(sunk > boxy * 0.95 && sunk < boxy * 1.35 && deep.p.z + 0.22 > 0.1);
}

#[test]
fn boat_speed_and_drift() {
    let (mut w, water) = pool(3.0, Vec2::ZERO);
    let air = calm();
    let mut b = Boat::new(&mut w, Pose::at(Vec3::new(-60.0, 0.0, 0.05)));
    b.throttle = [1.0, 1.0];
    sail(&mut w, &mut b, &water, &air, 18.0);
    let v = w.body(b.body).vel;
    println!("full ahead {:.2} m/s, {:.0} W", v.x, b.watts);
    assert!(v.x > 3.2 && v.x < 5.5 && v.y.abs() < 0.2);

    let (mut w, water) = pool(3.0, Vec2::new(0.0, 1.5));
    let mut b = Boat::new(&mut w, Pose::at(Vec3::new(0.0, -40.0, 0.05)));
    sail(&mut w, &mut b, &water, &air, 20.0);
    let v = w.body(b.body).vel;
    println!("adrift in 1.5 m/s: {:.2} m/s", v.y);
    assert!((v.y - 1.5).abs() < 0.15);
}

/// What a way across a stream is planned with has to be true of a full boat as well.
#[test]
fn a_loaded_boat_keeps_its_trim_and_makes_its_pace() {
    let air = calm();
    for aboard in 0..=4 {
        let (mut w, mut water) = pool(3.0, Vec2::ZERO);
        water.ruffle(4.0, Vec2::NEG_X, 5);
        let mut b = Boat::new(&mut w, Pose::at(Vec3::new(-60.0, 0.0, 0.05)));
        b.stow(&mut w, (0..aboard).map(|n| (hd_sim::ops::seat_of(n) + Vec3::Z * 0.05, 62.0)).collect());
        let (mut speed, mut nose, mut n) = (0.0, 0.0, 0.0);
        for i in 0..(24.0 / DT) as usize {
            let f = w.body(b.body).frame();
            let turn = -300.0 * (f.q * Vec3::X).y - 250.0 * w.body(b.body).spin.z;
            b.thrust(1e4, turn, w.body(b.body).vel.x);
            sail(&mut w, &mut b, &water, &air, DT);
            if i as f64 * DT > 12.0 {
                (speed, nose, n) = (speed + w.body(b.body).vel.x, nose + (f.q * Vec3::X).z, n + 1.0);
            }
        }
        println!("{aboard} aboard: {:.2} m/s, planned with {:.2}, nose up {:.3}", speed / n, b.pace(), nose / n);
        assert!(speed / n > 0.96 * b.pace() && speed / n < 1.35 * b.pace() && (nose / n).abs() < 0.06);
    }
}

#[test]
fn waves_carry_a_boat_along_and_do_not_draw_it_to_where_they_come_from() {
    let air = calm();
    let mut aside = Vec::new();
    for (wind, speed) in [(6.0, 0.0), (6.0, 3.0), (12.0, 3.0)] {
        let (mut w, mut water) = pool(3.0, Vec2::ZERO);
        // Waves run north through still air; the boat goes east, or lies still.
        water.ruffle(wind, Vec2::Y, 5);
        let mut b = Boat::new(&mut w, Pose::at(Vec3::Z * 0.1));
        let mut helm = Helm::default();
        if speed > 0.0 {
            helm.follow(vec![Vec2::new(60.0, 0.0)], speed);
        }
        let mut most = 0.0_f64;
        for _ in 0..(14.0 / DT) as usize {
            let (f, vel, spin) = (w.body(b.body).frame(), w.body(b.body).vel, w.body(b.body).spin.z);
            helm.boat(&mut b, &w, &Nav { pos: f.p, vel, q: f.q, fix: Fix::Rtk, height: 0.0, touching: true }, spin, Vec2::ZERO, None, DT);
            sail(&mut w, &mut b, &water, &air, DT);
            most = if f.p.y.abs() > most.abs() { f.p.y } else { most };
        }
        let height = 4.0 * water.ripples.iter().map(|r| 0.5 * r.amp * r.amp).sum::<f64>().sqrt();
        println!("waves of {:.0} cm: {:.1} m made good, {most:.2} m aside at most", height * 100.0, w.body(b.body).pose.p.x);
        aside.push(most);
    }
    assert!(aside.iter().all(|y| (-0.4..0.8).contains(y)), "{aside:.2?}");
}

#[test]
fn a_boat_works_itself_off_a_roof_just_awash() {
    let (mut w, water) = pool(3.0, Vec2::ZERO);
    let air = calm();
    let half = Vec3::new(1.7, 0.75, 1.0);
    w.fix(Fixed { hull: Arc::new(Hull::cuboid(half)), pose: Pose::at(Vec3::new(0.0, 0.3, -0.04 - half.z)), material: Surface::Metal.material(), layer: layer::SCENERY, tag: 0 });
    let mut b = Boat::new(&mut w, Pose::new(Vec3::Z * 0.35, Quat::from_rotation_z(2.0)));
    let mut helm = Helm::default();
    helm.follow(vec![Vec2::new(18.0, 0.0)], 2.5);
    let mut arrived = None;
    for i in 0..(90.0 / DT) as usize {
        let (f, vel, spin) = (w.body(b.body).frame(), w.body(b.body).vel, w.body(b.body).spin.z);
        helm.boat(&mut b, &w, &Nav { pos: f.p, vel, q: f.q, fix: Fix::Rtk, height: 0.0, touching: true }, spin, Vec2::ZERO, None, DT);
        if helm.stuck() {
            // An operator who asks for a new way at once must not keep it from freeing itself.
            helm.follow(vec![Vec2::new(18.0, 0.0)], 2.5);
        }
        sail(&mut w, &mut b, &water, &air, DT);
        if (f.p.truncate() - Vec2::new(18.0, 0.0)).length() < 1.5 {
            arrived.get_or_insert(i as f64 * DT);
        }
    }
    println!("free and there after {arrived:?} s");
    assert!(arrived.is_some());
}

/// The planner starts a route at the nearest cell that is open, which may lie on the far side of the boat: seen in the flood,
/// where a boat hung before such a loop until its time was up.
#[test]
fn a_route_that_leads_back_past_the_boat_does_not_hold_it() {
    let air = calm();
    for loops in [[(-0.2, -6.0), (-2.2, -4.0), (-2.2, -2.0), (-0.2, 0.0)], [(1.3, 6.0), (3.3, 4.0), (3.3, 2.0), (1.3, 0.0)]] {
        let (mut w, water) = pool(3.0, Vec2::ZERO);
        let mut b = Boat::new(&mut w, Pose::at(Vec3::Z * 0.1));
        let mut helm = Helm::default();
        let goal = Vec2::new(22.0, 0.0);
        let route: Vec<Vec2> = loops.iter().map(|(x, y)| Vec2::new(*x, *y)).chain([goal]).collect();
        helm.follow(route.clone(), 2.5);
        let mut arrived = None;
        for i in 0..(60.0 / DT) as usize {
            let (f, vel, spin) = (w.body(b.body).frame(), w.body(b.body).vel, w.body(b.body).spin.z);
            helm.boat(&mut b, &w, &Nav { pos: f.p, vel, q: f.q, fix: Fix::Rtk, height: 0.0, touching: true }, spin, Vec2::ZERO, None, DT);
            if helm.stuck() {
                helm.follow(route.clone(), 2.5);
            }
            sail(&mut w, &mut b, &water, &air, DT);
            if (f.p.truncate() - goal).length() < 1.5 {
                arrived.get_or_insert(i as f64 * DT);
            }
        }
        println!("round the loop and there after {arrived:?} s");
        assert!(arrived.is_some_and(|t| t < 30.0));
    }
}

fn sunken_car(w: &mut World, at: Vec3) {
    w.fix(Fixed { hull: Arc::new(Hull::cuboid(Vec3::new(0.75, 1.7, 1.0))), pose: Pose::at(at - Vec3::Z), material: Surface::Metal.material(), layer: layer::SCENERY, tag: 0 });
}

/// Full ahead over a car roof just awash, across a current: a loaded boat leans, but does not go over. Pinned against one in a
/// fast stream it does, as real ones do.
#[test]
fn a_loaded_boat_survives_a_sunken_car() {
    let ride = |flow: f64, top: f64, yaw: f64, x: f64| {
        let current = Vec2::new(0.0, -flow);
        let (mut w, water) = pool(3.0, current);
        let air = calm();
        sunken_car(&mut w, Vec3::new(x, -3.2, top));
        let mut b = Boat::new(&mut w, Pose::new(Vec3::Z * 0.05, Quat::from_rotation_z(yaw)));
        b.stow(&mut w, (0..3).map(|n| (hd_sim::ops::seat_of(n) + Vec3::Z * 0.05, 75.0)).collect());
        let mut helm = Helm::default();
        helm.x = 1.0;
        let mut least = 1.0_f64;
        for _ in 0..(20.0 / DT) as usize {
            let (f, vel, spin) = (w.body(b.body).frame(), w.body(b.body).vel, w.body(b.body).spin.z);
            least = least.min((f.q * Vec3::Z).z);
            helm.boat(&mut b, &w, &Nav { pos: f.p, vel, q: f.q, fix: Fix::Rtk, height: 0.0, touching: true }, spin, current, None, DT);
            sail(&mut w, &mut b, &water, &air, DT);
        }
        least.acos().to_degrees()
    };
    let mut worst = 0.0_f64;
    for yaw in [-0.5, -0.9, -1.3] {
        for top in [0.0, -0.05, -0.1] {
            for x in [1.0, 2.0, 3.0] {
                worst = worst.max(ride(0.5, top, yaw, x));
            }
        }
    }
    let pinned = [0.0, 0.5, 1.0].map(|x| ride(2.0, 0.0, -0.5, x)).into_iter().fold(0.0, f64::max);
    println!("leans {worst:.0} degrees at most in half a metre per second; pinned in four times that, {pinned:.0}");
    assert!(worst < 40.0 && pinned > 90.0);
}

#[test]
fn a_boat_lies_beside_people_and_not_between_wrecks() {
    let (mut w, water) = pool(3.0, Vec2::new(0.0, -0.7));
    // Somebody stands on the second of three cars parked side by side.
    for x in [-3.0, 0.0, 3.0] {
        sunken_car(&mut w, Vec3::new(x, 0.0, if x == 0.0 { 0.4 } else { -0.05 }));
    }
    w.prepare();
    let person = Vec2::new(0.0, -1.0);
    for from in [Vec2::new(-1.5, 9.0), Vec2::new(8.0, -3.0), Vec2::new(1.5, 5.0)] {
        let at = hd_sim::vehicle::coxswain::berths(&w, &water, person, 1.7, from)[0];
        println!("from {from:.1}: lies at {at:.1}");
        // Below the cars in the stream, close enough to step across.
        assert!(at.y < -2.0 && (at - person).length() < 2.4, "{at}");
    }
}

/// Late in a flood a porch hangs over the water where a boat would lie, and the rooms behind the wall are wide and empty: seen
/// in the flood, where a boat waited half an hour to get into the house.
#[test]
fn a_boat_lies_before_a_flooded_house_and_not_in_it() {
    let air = calm();
    for porch in [0.45, 0.65, 0.85, 1.05] {
        let (mut w, water) = pool(1.8, Vec2::ZERO);
        let mut stand = |at: [f64; 3], half: [f64; 3]| {
            w.fix(Fixed { hull: Arc::new(Hull::cuboid(Vec3::from(half))), pose: Pose::at(Vec3::from(at)), material: Surface::Wood.material(), layer: layer::SCENERY, tag: 0 });
        };
        // Four walls, eaves all round and the porch roof, its underside so high above the water.
        for s in [-1.0, 1.0] {
            stand([3.6 * s, 3.6, 0.0], [0.05, 3.6, 1.7]);
            stand([0.0, 3.6 + 3.6 * s, 0.0], [3.6, 0.05, 1.7]);
        }
        stand([0.0, 3.6, 1.8], [4.1, 4.2, 0.1]);
        stand([0.0, -0.5, porch + 0.1], [1.25, 0.55, 0.1]);
        w.prepare();
        let person = Vec3::new(0.0, 0.35, 1.9);
        let from = Vec2::new(-5.5, 1.5);
        let mut b = Boat::new(&mut w, Pose::at(from.extend(0.1)));
        let spot = hd_sim::vehicle::coxswain::berths(&w, &water, person.truncate(), 1.7, from)[0];
        let mut helm = Helm::default();
        helm.follow(vec![Vec2::new(-5.0, -3.0), spot], 0.8);
        let mut beside = 0.0_f64;
        for _ in 0..(60.0 / DT) as usize {
            let (f, vel, spin) = (w.body(b.body).frame(), w.body(b.body).vel, w.body(b.body).spin.z);
            helm.boat(&mut b, &w, &Nav { pos: f.p, vel, q: f.q, fix: Fix::Rtk, height: 0.0, touching: true }, spin, Vec2::ZERO, None, DT);
            sail(&mut w, &mut b, &water, &air, DT);
            let local = f.inv_point(person);
            beside = if local.x.abs() < 2.5 && local.y.abs() < 2.4 && vel.length() < 0.7 { beside + DT } else { 0.0 };
        }
        println!("porch {porch} m above the water: berth at {spot:.2}, beside for {beside:.0} s at the end");
        assert!(spot.y < -0.8 && beside > 20.0);
    }
}

/// Plays a boat at the helm for some time, in a current that also reaches its keel; `off` is the error of the satellites.
fn steer(w: &mut World, b: &mut Boat, helm: &mut Helm, water: &Water, seconds: f64, off: impl Fn(f64) -> Vec2) {
    let air = calm();
    for _ in 0..(seconds / DT) as usize {
        let (f, vel, spin) = (w.body(b.body).frame(), w.body(b.body).vel, w.body(b.body).spin.z);
        let flow = water.at(f.p.truncate()).map_or(Vec2::ZERO, |h| h.flow);
        let pos = f.p + off(w.time()).extend(0.0);
        helm.boat(b, w, &Nav { pos, vel, q: f.q, fix: Fix::Rtk, height: 0.0, touching: true }, spin, flow, Some(water), DT);
        sail(w, b, water, &air, DT);
    }
}

#[test]
fn a_boat_lies_at_its_berth_and_keeps_its_place_when_nobody_steers() {
    let (mut w, water) = pool(3.0, Vec2::new(0.0, 1.0));
    let mut b = Boat::new(&mut w, Pose::at(Vec3::Z * 0.1)).moor(&w);
    let mut helm = Helm::default();
    steer(&mut w, &mut b, &mut helm, &water, 60.0, |_| Vec2::ZERO);
    let moored = w.body(b.body).frame();
    println!("moored in 1 m/s: {:.2} m off, turned {:.2}", moored.p.truncate().length(), (moored.q * Vec3::X).y);
    assert!(moored.p.truncate().length() < 0.6 && (moored.q * Vec3::X).x > 0.98);
    helm.x = 0.8;
    steer(&mut w, &mut b, &mut helm, &water, 6.0, |_| Vec2::ZERO);
    helm.x = 0.0;
    steer(&mut w, &mut b, &mut helm, &water, 10.0, |_| Vec2::ZERO);
    let left = w.body(b.body).frame().p.truncate();
    steer(&mut w, &mut b, &mut helm, &water, 40.0, |_| Vec2::ZERO);
    let later = w.body(b.body).frame().p.truncate();
    println!("cast off, let go at {left:.1}, still at {later:.1}");
    assert!(b.berth.is_none() && left.length() > 5.0 && (later - left).length() < 2.0);
}

/// Without a link it goes back to where there was one: seen in the joint exercise, where a boat lay beside a house for minutes,
/// its place on the map wandering in and out of the walls, and never got away from there. Nor does it wait for ever on a way
/// that leads nowhere.
#[test]
fn a_boat_without_a_link_finds_its_way_back_from_a_wall() {
    for (what, on) in [("let go", None), ("sent through the wall", Some(Vec2::new(17.0, 0.0)))] {
        let (mut w, water) = pool(3.0, Vec2::new(0.1, 0.0));
        block(&mut w, Vec3::X * 17.0, Vec3::new(3.0, 5.0, 6.0));
        w.prepare();
        let (air, fires) = (calm(), Fires::default());
        let mut u = Unit::new(&mut w, "boat", Text::default(), Model::Boat, Vec3::ZERO, 1.4, false, 5);
        let mut sail = |u: &mut Unit, base: Vec3, seconds: f64| {
            for _ in 0..(seconds / DT) as usize {
                let scene = Scene { air: &air, water: Some(&water), smoke: None, fires: &fires, time: w.time() };
                u.listen_for(&w, base, None, DT);
                u.think(&mut w, &scene);
                w.step(DT, SUBSTEPS, |w, h| u.actuate(w, &scene, h));
            }
            u.frame(&w).p.truncate()
        };
        let (near, far) = (Vec3::new(-20.0, 0.0, 6.0), Vec3::new(-90_000.0, 0.0, 6.0));
        u.helm.follow(vec![Vec2::new(12.0, 0.0)], 1.0);
        sail(&mut u, near, 20.0);
        let there = match on {
            None => {
                u.helm.set(Course::Manual);
                sail(&mut u, near, 400.0)
            }
            Some(to) => {
                u.helm.follow(vec![to], 1.0);
                sail(&mut u, near, 60.0)
            }
        };
        // Fifteen seconds for the link to come back by itself, and the way.
        let back = sail(&mut u, far, 40.0);
        println!("{what}: lay at {there:.1}, came back to {back:.1}");
        assert!(there.x > 11.0 && back.length() < 4.0, "{what}");
    }
}

fn block(w: &mut World, at: Vec3, half: Vec3) {
    w.fix(Fixed { hull: Arc::new(Hull::cuboid(half)), pose: Pose::at(at), material: Surface::Concrete.material(), layer: layer::SCENERY, tag: 0 });
}

/// Seconds until a boat is that close to a place, and the hardest it has touched anything on the way, N.
fn voyage(w: &mut World, b: &mut Boat, helm: &mut Helm, water: &Water, to: Vec2, near: f64, patience: f64) -> (f64, f64) {
    let (start, mut hardest) = (w.time(), 0.0_f64);
    while w.time() - start < patience && (w.body(b.body).pose.p.truncate() - to).length() > near {
        steer(w, b, helm, water, 0.1, |_| Vec2::ZERO);
        hardest = w.touches().filter(|t| t.body == b.body).map(|t| t.force).fold(hardest, f64::max);
    }
    (w.time() - start, hardest)
}

/// Garden walls lie just under the surface of a flood. However a boat has come to lie on one, whoever is aboard, it gets off
/// again: seen in the flood, where one waited there with three people until the time was up.
#[test]
fn a_boat_gets_off_a_garden_wall() {
    let places = [("bow", -0.8, 0.0), ("middle", 0.0, 0.0), ("stern", 0.8, 0.0), ("aslant", 0.0, 0.8), ("along", 0.0, 1.5)];
    std::thread::scope(|s| {
        for aboard in [0, 1, 3, 4] {
            s.spawn(move || {
                for (name, x, yaw) in places {
                    let (mut w, water) = pool(3.0, Vec2::ZERO);
                    block(&mut w, Vec3::new(0.0, 0.0, -1.07), Vec3::new(0.06, 8.0, 1.0));
                    let mut b = Boat::new(&mut w, Pose::new(Vec3::new(x, 0.0, 0.12), Quat::from_rotation_z(yaw)));
                    b.stow(&mut w, (0..aboard).map(|n| (hd_sim::ops::seat_of(n) + Vec3::Z * 0.05, 62.0)).collect());
                    sail(&mut w, &mut b, &water, &calm(), 3.0);
                    let weight: f64 = w.touches().filter(|t| t.body == b.body).map(|t| t.force).sum();
                    let mut helm = Helm::default();
                    // On the side of the wall where most of it floats.
                    let to = Vec2::new(if x > 0.0 { 14.0 } else { -14.0 }, 1.0);
                    helm.follow(vec![to], 2.5);
                    let took = voyage(&mut w, &mut b, &mut helm, &water, to, 2.0, 120.0).0;
                    println!("{aboard} aboard, {name} on it with {weight:.0} N: there after {took:.0} s");
                    assert!(took < 75.0, "{aboard} aboard, {name} on the wall");
                }
            });
        }
    });
}

/// A pole close beside its lane, in a stream that sets across: it makes room for it without stopping.
#[test]
fn a_boat_passes_a_pole_beside_its_lane() {
    let (mut w, water) = pool(3.0, Vec2::new(0.8, 0.2));
    block(&mut w, Vec3::X * -1.1, Vec3::new(0.15, 0.15, 5.0));
    let mut b = Boat::new(&mut w, Pose::new(Vec3::new(0.0, 22.0, 0.05), Quat::from_rotation_z(-1.57)));
    let mut helm = Helm::default();
    let to = Vec2::new(0.0, -20.0);
    helm.follow(vec![to], 3.2);
    let (took, hardest) = voyage(&mut w, &mut b, &mut helm, &water, to, 2.0, 60.0);
    println!("there after {took:.1} s, touched it with {hardest:.0} N");
    assert!(took < 20.0 && hardest == 0.0);
}

/// A gate hardly wider than the boat, and a stream that sets on one of its posts: it brushes past rather than wait before it
/// for ever.
#[test]
fn a_boat_gets_through_a_narrow_gate() {
    for (stream, wide) in [(0.0, 2.0), (1.0, 2.2), (2.0, 2.2)] {
        let (mut w, water) = pool(3.0, Vec2::new(stream, 0.0));
        for s in [-1.0, 1.0] {
            block(&mut w, Vec3::X * s * (6.0 + 0.5 * wide), Vec3::new(6.0, 0.08, 3.0));
        }
        let mut b = Boat::new(&mut w, Pose::new(Vec3::new(-1.0, 8.0, 0.05), Quat::from_rotation_z(3.0)));
        let mut helm = Helm::default();
        let to = Vec2::new(0.0, -9.0);
        helm.follow(vec![Vec2::ZERO, to], 2.5);
        let (took, hardest) = voyage(&mut w, &mut b, &mut helm, &water, to, 2.0, 120.0);
        println!("gate {wide} m wide in {stream} m/s: through after {took:.0} s, touched it with {hardest:.0} N");
        assert!(took < 60.0, "{stream} m/s");
    }
}

/// Alongside a wall, bow to the dead end of a passage: it goes back out stern first, for there is no room to turn.
#[test]
fn a_boat_backs_out_from_between_two_walls() {
    let (mut w, water) = pool(3.0, Vec2::ZERO);
    for x in [-2.0, 0.95] {
        block(&mut w, Vec3::X * x, Vec3::new(0.2, 9.0, 5.0));
    }
    let mut b = Boat::new(&mut w, Pose::new(Vec3::new(0.0, 0.0, 0.05), Quat::from_rotation_z(-1.57)));
    let mut helm = Helm::default();
    let to = Vec2::new(0.0, 14.0);
    helm.follow(vec![Vec2::new(0.0, 6.0), to], 0.8);
    let (took, hardest) = voyage(&mut w, &mut b, &mut helm, &water, to, 2.0, 60.0);
    println!("out after {took:.1} s, touched the walls with {hardest:.0} N");
    assert!(took < 25.0);
}

/// A flood over a walled garden and between two houses, on the shared map. A boat is sent over a wall only if it is shut in, and
/// where it lies is what counts, not on which side of the wall the middle of its cell is.
#[test]
fn a_boat_is_sent_round_walls_and_clear_of_houses() {
    let (mut w, water) = pool(3.0, Vec2::ZERO);
    w.prepare();
    let ring = |a: Vec2, b: Vec2| [[a, Vec2::new(b.x, a.y)], [Vec2::new(b.x, a.y), b], [b, Vec2::new(a.x, b.y)], [Vec2::new(a.x, b.y), a]];
    let garden = ring(Vec2::new(10.5, 10.0), Vec2::new(24.0, 24.0));
    let houses = [(Vec2::new(-26.0, -4.0), Vec2::new(-19.2, 4.0)), (Vec2::new(-14.4, -4.0), Vec2::new(-8.0, 4.0))];
    let off = |p: Vec2, (a, b): &(Vec2, Vec2)| (*a - p).max(p - *b).max(Vec2::ZERO).length();
    let roof = |p: Vec2| houses.iter().any(|h| off(p, h) < 0.4).then_some(6.0);
    let map = Twin::new(&w, w.terrain.as_ref().unwrap(), roof, Vec::new(), garden.into_iter(), houses.into_iter().flat_map(|(a, b)| ring(a, b)), std::iter::empty());
    let sail = |from: Vec2, to: Vec2| map.sail(from, to, None, &water, 4.0, |_| false);
    let (outside, inside) = (Vec2::new(0.0, 17.0), Vec2::new(17.0, 17.0));
    assert_eq!(sail(outside, inside), None, "over the wall");
    assert_eq!(sail(Vec2::new(8.5, 17.0), inside), None, "nor from close by");
    // The middle of its cell lies in the garden, the boat does not.
    let beside = Vec2::new(10.2, 17.0);
    let way = sail(beside, outside).expect("a way");
    println!("from beside the wall: {way:.1?}");
    assert!(way.iter().all(|p| p.x < 10.5));
    let out = sail(Vec2::new(12.5, 17.0), outside).expect("a way out");
    println!("from in the garden: {out:.1?}");
    assert!(map.walled(Vec2::new(12.5, 17.0), out[0]));
    let way = sail(Vec2::new(-15.0, -9.0), Vec2::new(-15.0, 9.0)).expect("between the houses");
    let line: Vec<Vec2> = std::iter::once(Vec2::new(-15.0, -9.0)).chain(way.iter().copied()).collect();
    let least = line.windows(2).flat_map(|l| (0..=20).map(|k| l[0].lerp(l[1], k as f64 / 20.0))).flat_map(|p| houses.iter().map(move |h| off(p, h))).fold(f64::INFINITY, f64::min);
    println!("between the houses: {way:.1?}, {least:.1} m from them");
    assert!(least > 1.0);
}
