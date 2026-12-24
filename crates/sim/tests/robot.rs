//! The tracked robot, against geometry, statics and comparable machines.

use hd_physics::{Fixed, Hull, Pose, Quat, Terrain, Vec2, Vec3, World};
use hd_sim::vehicle::crawler::STEP;
use hd_sim::vehicle::{Course, Crawler, Fix, Helm, Nav};
use hd_sim::{DT, Rng, SUBSTEPS, Surface, layer};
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

fn put(w: &mut World, hull: Hull, pose: Pose, surface: Surface, layer: u32) {
    w.fix(Fixed { hull: Arc::new(hull), pose, material: surface.material(), layer, tag: 0 });
}

/// A block of these half lengths standing on the ground.
fn block(w: &mut World, at: Vec2, half: Vec3, turn: f64, surface: Surface) {
    put(w, Hull::cuboid(half), Pose::new(at.extend(half.z), Quat::from_rotation_z(turn)), surface, layer::SCENERY);
}

fn robot(w: &mut World, at: Vec2) -> Crawler {
    Crawler::new(w, Pose::at(at.extend(0.10)))
}

fn run(w: &mut World, c: &mut Crawler, seconds: f64) {
    for _ in 0..(seconds / DT) as usize {
        c.think(w, DT);
        w.step(DT, SUBSTEPS, |w, _| c.actuate(w));
    }
}

/// Lets the helm drive with a position that is off by `error`, until something is `done` or the time is up. Tells when it was.
fn steer(w: &mut World, c: &mut Crawler, helm: &mut Helm, error: Vec3, seconds: f64, mut done: impl FnMut(&World, &Pose, &Helm) -> bool) -> Option<f64> {
    for i in 0..(seconds / DT) as usize {
        let (f, vel) = (w.body(c.body).frame(), w.body(c.body).vel);
        if done(w, &f, helm) {
            return Some(i as f64 * DT);
        }
        helm.crawler(c, w, &Nav { pos: f.p + error, vel, q: f.q, fix: Fix::Single, height: 0.0, touching: true }, DT);
        run(w, c, DT);
    }
    None
}

/// Follows a route for a while with a position that is off by `error`; tells the steepest angle on the way.
fn follow(w: &mut World, c: &mut Crawler, to: Vec2, error: Vec3, seconds: f64) -> f64 {
    let mut helm = Helm::default();
    helm.follow(vec![to + error.truncate()], 1.0);
    let mut steepest = 0.0_f64;
    steer(w, c, &mut helm, error, seconds, |_, f, _| {
        steepest = steepest.max((f.q * Vec3::X).z);
        false
    });
    steepest
}

fn place(w: &World, c: &Crawler) -> Vec3 {
    w.body(c.body).frame().p
}

#[test]
fn drives_and_turns() {
    let mut w = ground(Surface::Asphalt, 0.0);
    let mut c = robot(&mut w, Vec2::ZERO);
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
        let mut c = robot(&mut w, Vec2::ZERO);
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
        let pose = Pose::at(Vec3::new(4.5 + 0.28 * i as f64, 0.0, 0.09 + 0.18 * i as f64));
        put(&mut w, Hull::cuboid(Vec3::new(3.0, 1.0, 0.09)), pose, Surface::Concrete, layer::SCENERY);
    }
    let mut c = robot(&mut w, Vec2::ZERO);
    c.lift = [0.6, 0.0];
    c.drive = 0.4;
    run(&mut w, &mut c, 5.0);
    c.lift = [0.0, -0.1];
    run(&mut w, &mut c, 15.0);
    let up = w.body(c.body).pose.q * Vec3::Z;
    println!("on the stairs: {:?}, up {:.2}", place(&w, &c), up.z);
    assert!(place(&w, &c).z > 1.7 && up.z > 0.7);
}

/// Beams, kerbs and fallen poles, straight ahead or aslant: over what it can climb, round what it cannot, and where there is no
/// way round it says so instead of running up against it for ever.
#[test]
fn climbs_a_step_and_tells_when_it_cannot() {
    let (from, goal) = (Vec2::new(-3.0, 0.0), Vec2::new(3.0, 0.0));
    let slab = |w: &mut World, high: f64, turn: f64| block(w, Vec2::from_angle(turn) * 3.0, Vec3::new(3.0, 8.0, high * 0.5), turn, Surface::Concrete);
    let wall = |w: &mut World, high: f64, turn: f64| block(w, Vec2::ZERO, Vec3::new(0.06, 8.0, high * 0.5), turn, Surface::Concrete);
    let beam = |w: &mut World, high: f64, turn: f64| block(w, Vec2::from_angle(turn).perp() * -1.5, Vec3::new(0.055, 1.5, high * 0.5), turn, Surface::Wood);
    let pole = |w: &mut World, high: f64, turn: f64| {
        let ring: Vec<Vec2> = (0..8).map(|i| Vec2::from_angle((i as f64 + 0.5) * std::f64::consts::FRAC_PI_4) * high * 0.5 / (std::f64::consts::PI / 8.0).cos()).collect();
        put(w, Hull::prism(&ring, 6.0), Pose::new(Vec3::Z * high * 0.5, Quat::from_rotation_z(turn)), Surface::Concrete, layer::SCENERY);
    };
    type Kind<'a> = (&'a str, &'a dyn Fn(&mut World, f64, f64), bool);
    let kinds: [Kind; 4] = [("slab", &slab, false), ("wall", &wall, false), ("pole", &pole, false), ("beam", &beam, true)];
    for (name, build, round) in kinds {
        for turn in [0.0, 0.35] {
            for high in [0.11, 0.20, STEP, STEP + 0.06, 0.60] {
                let mut w = ground(Surface::Asphalt, 0.0);
                build(&mut w, high, turn);
                let mut c = robot(&mut w, from);
                let mut helm = Helm::default();
                helm.follow(vec![goal], 1.0);
                let (mut top, mut told) = (0.0_f64, None);
                let there = steer(&mut w, &mut c, &mut helm, Vec3::ZERO, 45.0, |w, f, h| {
                    top = top.max(f.p.z);
                    if h.stuck() {
                        told.get_or_insert(w.time());
                    }
                    (f.p.truncate() - goal).length() < 0.4
                });
                println!("{name} {high:.2} m high, at {turn}: there after {there:.0?} s, {top:.2} m up, told {told:.0?}");
                if high <= STEP || round {
                    assert!(there.is_some());
                    assert_eq!(top > high * 0.8 + 0.09, high <= STEP, "over or round it");
                } else {
                    assert!(there.is_none() && told.is_some_and(|t| t < 40.0));
                }
            }
        }
    }
}

/// Timber, boards, slabs and lumps of concrete all over the place, as thick as they never lie in a mission: three fields in
/// four it crosses by itself, and of the others it tells.
#[test]
fn crosses_debris_or_tells() {
    const HALF: f64 = 7.0;
    let field = |seed: u64| {
        let mut w = ground(Surface::Soil, 0.0);
        let mut rng = Rng::new(seed);
        for _ in 0..70 {
            let at = Vec2::new(rng.range(-HALF, HALF) - 9.0, rng.range(-6.0, 6.0));
            let yaw = rng.range(0.0, std::f64::consts::PI);
            let mut lie = |half: Vec3, off: f64, tilt: f64, s: Surface| {
                let pose = Pose::new(at.extend(half.z + off), Quat::from_rotation_z(yaw) * Quat::from_rotation_y(tilt));
                put(&mut w, Hull::cuboid(half), pose, s, layer::DEBRIS);
            };
            match rng.range(0.0, 1.0) {
                x if x < 0.40 => lie(Vec3::new(rng.range(0.5, 1.6), 0.055, 0.055), rng.range(0.0, 0.08), rng.range(-0.06, 0.06), Surface::Wood),
                x if x < 0.60 => lie(Vec3::new(rng.range(0.4, 1.0), rng.range(0.10, 0.4), 0.015), rng.range(0.0, 0.12), rng.range(-0.15, 0.15), Surface::Wood),
                x if x < 0.80 => lie(Vec3::new(rng.range(0.1, 0.35), rng.range(0.1, 0.3), rng.range(0.05, 0.16)), 0.0, rng.range(-0.2, 0.2), Surface::Concrete),
                x if x < 0.93 => lie(Vec3::new(rng.range(0.5, 1.2), rng.range(0.4, 0.8), 0.06), rng.range(0.02, 0.10), rng.range(-0.12, 0.12), Surface::Concrete),
                _ => lie(Vec3::new(rng.range(0.2, 0.7), rng.range(0.1, 0.4), 0.4), 0.0, 0.0, Surface::Concrete),
            }
        }
        w
    };
    let cross = |seed: u64| {
        let mut w = field(seed);
        let mut c = robot(&mut w, Vec2::new(-18.0, 0.0));
        let mut helm = Helm::default();
        let goal = Vec2::new(0.0, 0.0);
        helm.follow(vec![goal], 1.0);
        let mut told = false;
        let there = steer(&mut w, &mut c, &mut helm, Vec3::ZERO, 150.0, |_, f, h| {
            told |= h.stuck();
            (f.p.truncate() - goal).length() < 0.5
        });
        (seed, there, told)
    };
    let runs: Vec<_> = std::thread::scope(|t| (1..=40).map(|seed| t.spawn(move || cross(seed))).collect::<Vec<_>>().into_iter().map(|r| r.join().expect("a run")).collect());
    let done = runs.iter().filter(|r| r.1.is_some()).count();
    println!("{done} of {} crossed; not {:?}", runs.len(), runs.iter().filter(|r| r.1.is_none()).map(|r| r.0).collect::<Vec<_>>());
    assert!(done >= 28 && runs.iter().all(|r| r.1.is_some() || r.2));
}

/// With something under its belly that holds its tracks up in the air, only its flippers get it off.
#[test]
fn gets_off_what_it_lies_on_with_its_belly() {
    let along = |wide: f64| Vec3::new(0.9, wide, 0.07);
    let cases =
        [("a timber", along(0.06), 0.0), ("a timber aslant", along(0.04), 0.12), ("a lump", Vec3::new(0.10, 0.12, 0.09), 0.0), ("a lump aslant", Vec3::new(0.10, 0.10, 0.08), 0.6)];
    for (name, half, turn) in cases {
        let mut w = ground(Surface::Asphalt, 0.0);
        block(&mut w, Vec2::ZERO, half, turn, Surface::Concrete);
        let mut c = Crawler::new(&mut w, Pose::at(Vec3::Z * (2.0 * half.z + 0.04)));
        run(&mut w, &mut c, 1.0);
        let lay = place(&w, &c);
        let mut helm = Helm::default();
        let goal = Vec2::new(4.0, 0.0);
        helm.follow(vec![goal], 1.0);
        let there = steer(&mut w, &mut c, &mut helm, Vec3::ZERO, 40.0, |_, f, _| (f.p.truncate() - goal).length() < 0.5);
        println!("{name}: lay {:.2} m high, there after {there:.0?} s", lay.z);
        assert!(there.is_some());
    }
}

#[test]
fn rights_itself_with_its_flippers() {
    for (name, lying) in [("on its back", std::f64::consts::PI), ("on its side", 1.8)] {
        let mut w = ground(Surface::Asphalt, 0.0);
        let mut c = Crawler::new(&mut w, Pose::new(Vec3::Z * 0.35, Quat::from_rotation_x(lying)));
        // It does not set out before.
        let mut helm = Helm::default();
        helm.follow(vec![Vec2::new(9.0, 0.0)], 1.0);
        let upright = steer(&mut w, &mut c, &mut helm, Vec3::ZERO, 12.0, |_, f, _| (f.q * Vec3::Z).z > 0.95 && f.p.z < 0.2);
        println!("{name}: upright after {upright:?} s at {:.2}", place(&w, &c));
        assert!(upright.is_some() && place(&w, &c).truncate().length() < 1.2);
    }
}

/// With its belly to a wall, pushing itself over would only press it on. Its tracks take it down.
#[test]
fn comes_down_from_standing_on_end() {
    for route in [vec![], vec![Vec2::new(-4.0, 0.0)]] {
        let mut w = ground(Surface::Asphalt, 0.0);
        block(&mut w, Vec2::new(1.0, 0.0), Vec3::new(0.2, 2.0, 0.8), 0.0, Surface::Concrete);
        // Its tracks against the wall and its tail on the ground.
        let mut c = Crawler::new(&mut w, Pose::new(Vec3::new(0.69, 0.0, 0.36), Quat::from_rotation_y(-1.5)));
        run(&mut w, &mut c, 1.0);
        let nose = (w.body(c.body).frame().q * Vec3::X).z;
        let mut helm = Helm::default();
        if !route.is_empty() {
            helm.follow(route.clone(), 1.0);
        }
        let down = steer(&mut w, &mut c, &mut helm, Vec3::ZERO, 20.0, |_, f, _| (f.q * Vec3::Z).z > 0.95);
        println!("standing with its nose {nose:.2} up and told to go to {route:?}: down after {down:.1?} s");
        assert!(nose > 0.9 && down.is_some());
    }
}

#[test]
fn steers_round_a_wall_though_its_position_is_off() {
    let mut w = ground(Surface::Asphalt, 0.0);
    block(&mut w, Vec2::new(-6.0, 0.6), Vec3::new(0.06, 2.0, 0.55), 0.0, Surface::Concrete);
    let mut c = robot(&mut w, Vec2::new(-10.0, 0.0));
    let steepest = follow(&mut w, &mut c, Vec2::new(-1.0, 0.0), Vec3::new(1.6, -1.2, 2.0), 40.0);
    println!("arrived at {:.2?}, nose never above {steepest:.2}", place(&w, &c));
    assert!((place(&w, &c).truncate() - Vec2::new(-1.0, 0.0)).length() < 0.8 && steepest < 0.3);
}

/// People lie lower than a kerb it would climb, whichever way they lie.
#[test]
fn drives_round_somebody_who_lies_in_the_way() {
    for turn in [0.0, 0.4, 1.2, 1.57] {
        let mut w = ground(Surface::Asphalt, 0.0);
        put(&mut w, Hull::cuboid(Vec3::new(0.82, 0.22, 0.13)), Pose::new(Vec3::new(3.0, 0.1, 0.15), Quat::from_rotation_z(turn)), Surface::Skin, layer::PERSON);
        let mut c = robot(&mut w, Vec2::ZERO);
        let (mut helm, goal) = (Helm::default(), Vec2::new(6.0, 0.0));
        helm.follow(vec![goal], 1.0);
        let mut touched = false;
        steer(&mut w, &mut c, &mut helm, Vec3::ZERO, 25.0, |w, _, _| {
            touched |= w.touches().any(|t| t.surface == Surface::Skin as u8);
            false
        });
        let left = (place(&w, &c).truncate() - goal).length();
        println!("lying at {turn} rad: {left:.2} m from the goal, touched {touched}");
        assert!(left < 0.6 && !touched);
    }
}

/// Where somebody lies is only known to within a metre or two, so its goal may be right beside or even under them. It stops
/// before them, wherever it comes from, and gets away again without a scratch.
#[test]
fn stops_before_somebody_who_lies_at_its_goal() {
    use std::f64::consts::{FRAC_PI_4, PI, TAU};
    let mut far = 0.0_f64;
    for k in 0..48 {
        let (turn, side) = (k as f64 * 0.41, Vec2::from_angle(k as f64 * FRAC_PI_4 * 1.13));
        let goal = side * [0.0, 0.3, 0.6, 0.9, 1.2, 1.5][k % 6];
        let mut w = ground(Surface::Asphalt, 0.0);
        put(&mut w, Hull::cuboid(Vec3::new(0.82, 0.22, 0.13)), Pose::new(Vec3::Z * 0.15, Quat::from_rotation_z(turn)), Surface::Skin, layer::PERSON);
        let mut c = robot(&mut w, Vec2::new(-4.0, 0.0));
        let mut helm = Helm::default();
        let mut touched = false;
        let mut go = |to: Vec2, seconds: f64| {
            helm.follow(vec![to], 1.0);
            steer(&mut w, &mut c, &mut helm, Vec3::ZERO, seconds, |w, _, h| {
                touched |= w.touches().any(|t| t.surface == Surface::Skin as u8);
                h.course == Course::Hold
            })
        };
        let came = go(goal, 30.0);
        let on = go(Vec2::from_angle(k as f64 * TAU / 7.0 + PI) * 4.0, 40.0);
        far = far.max(came.unwrap_or(f64::INFINITY));
        println!("somebody at {turn:.1} rad, goal {goal:.1}: there after {came:.1?} s, away after {on:.1?} s, touched {touched}");
        assert!(came.is_some() && on.is_some() && !touched);
    }
    assert!(far < 20.0);
}

/// Something too narrow to miss: a road cone, a post, whichever part of the robot it stands in front of.
#[test]
fn passes_a_post_wherever_it_stands_in_the_way() {
    for k in -5..=5 {
        let aside = k as f64 * 0.09;
        let mut w = ground(Surface::Asphalt, 0.0);
        block(&mut w, Vec2::new(4.0, aside), Vec3::new(0.12, 0.12, 0.35), 0.0, Surface::Plastic);
        let mut c = robot(&mut w, Vec2::ZERO);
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
            block(&mut w, Vec2::new(4.0, side * (wide * 0.5 + 2.0)), Vec3::new(0.08, 2.0, 1.0), 0.0, Surface::Wood);
        }
        let mut c = robot(&mut w, Vec2::new(0.0, 0.15));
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
            block(&mut w, Vec2::new(-6.0, side * 4.5), Vec3::new(0.08, 4.0, 1.0), 0.0, Surface::Wood);
        }
        let mut c = robot(&mut w, Vec2::new(-12.0, 0.0));
        let mut helm = Helm::default();
        let mut drive = |helm: &mut Helm, off: Vec2, seconds: f64| {
            steer(&mut w, &mut c, helm, off.extend(0.0), seconds, |_, _, _| false);
            place(&w, &c).truncate()
        };
        // In, a round inside, and out again.
        helm.follow(vec![Vec2::new(-3.0, 0.0), Vec2::new(-1.0, 3.0), Vec2::new(-4.0, 3.0), Vec2::new(-4.0, 1.0)], 1.0);
        let inside = drive(&mut helm, Vec2::ZERO, 30.0);
        helm.set(Course::Retrace);
        let out = drive(&mut helm, off, 50.0);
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
    let mut c = robot(&mut w, Vec2::new(-10.0, 0.0));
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
        let mut c = robot(&mut w, Vec2::ZERO);
        c.drive = 1.0;
        run(&mut w, &mut c, 6.0);
        println!("{s:?}: {:.2} m/s, {:.0} W, slip {:.2}", w.body(c.body).vel.x, c.watts, c.slip);
        watts.push(c.watts);
    }
    assert!(watts[1] > watts[0] * 1.4);
}
