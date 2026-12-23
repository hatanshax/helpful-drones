//! The engine against textbook mechanics.

use hd_physics::*;
use std::sync::Arc;

const G: f64 = 9.80665;

fn cube(half: f64) -> Arc<Hull> {
    Arc::new(Hull::cuboid(Vec3::splat(half)))
}
fn mat(friction: f64, bounce: f64) -> Material {
    Material { friction, bounce, surface: 0 }
}
fn block(half: Vec3, at: Pose, density: f64, m: Material) -> Body {
    let v = 8.0 * half.x * half.y * half.z;
    BodyDef::default().solid(Arc::new(Hull::cuboid(half)), Pose::IDENTITY, m, v * density).build(at)
}
fn floor(w: &mut World, friction: f64) {
    w.terrain = Some(Terrain::flat(200.0, 0.0));
    w.ground = vec![mat(friction, 0.0)];
}
fn run(w: &mut World, seconds: f64) {
    for _ in 0..(seconds * 100.0).round() as usize {
        w.step(0.01, 4, |_, _| {});
    }
}

#[test]
fn free_fall_matches_half_g_t_squared() {
    let mut w = World::new();
    let b = w.add(block(Vec3::splat(0.5), Pose::at(Vec3::new(0.0, 0.0, 100.0)), 500.0, mat(0.5, 0.0)));
    run(&mut w, 2.0);
    let fell = 100.0 - w.body(b).pose.p.z;
    assert!((fell - 0.5 * G * 4.0).abs() < 0.06, "fell {fell}");
}

#[test]
fn cuboid_inertia_is_exact() {
    let p = Hull::cuboid(Vec3::new(1.0, 2.0, 3.0)).mass_props(2.0);
    assert!((p.mass - 96.0).abs() < 1e-9);
    assert!((p.inertia.x_axis.x - 96.0 / 12.0 * (16.0 + 36.0)).abs() < 1e-9);
    assert!((p.inertia.z_axis.z - 96.0 / 12.0 * (4.0 + 16.0)).abs() < 1e-9);
}

#[test]
fn hull_around_points_equals_cuboid() {
    let c = Hull::cuboid(Vec3::new(0.5, 0.3, 0.2));
    let h = Hull::around(&c.verts);
    assert_eq!((h.faces.len(), h.edges.len(), h.dirs.len()), (6, 12, 3));
    assert!((h.mass_props(1.0).mass - 0.24).abs() < 1e-9);
}

#[test]
fn block_slides_only_above_the_friction_angle() {
    for (degrees, slides) in [(28.0_f64, false), (34.0, true)] {
        let mut w = World::new();
        let q = Quat::from_rotation_y(degrees.to_radians());
        w.fix(Fixed { hull: Arc::new(Hull::cuboid(Vec3::new(20.0, 5.0, 0.5))), pose: Pose::new(Vec3::ZERO, q), material: mat(0.6, 0.0), layer: 1, tag: 0 });
        let mut b = block(Vec3::new(0.4, 0.4, 0.1), Pose::new(q * Vec3::new(0.0, 0.0, 0.601), q), 500.0, mat(0.6, 0.0));
        b.sleeps = false;
        let b = w.add(b);
        run(&mut w, 2.0);
        let moved = (w.body(b).pose.p - q * Vec3::new(0.0, 0.0, 0.6)).length();
        // tan(30.96 deg) = 0.6
        let theory = 0.5 * G * (degrees.to_radians().sin() - 0.6 * degrees.to_radians().cos()).max(0.0) * 4.0;
        assert_eq!(moved > 0.05, slides, "{degrees} deg moved {moved}");
        assert!((moved - theory).abs() < 0.05 + theory * 0.05, "{degrees} deg moved {moved}, theory {theory}");
    }
}

#[test]
fn tower_of_ten_stands() {
    let mut w = World::new();
    floor(&mut w, 0.6);
    let ids: Vec<_> = (0..10).map(|i| w.add(block(Vec3::splat(0.25), Pose::at(Vec3::new(0.0, 0.0, 0.25 + 0.5 * i as f64)), 600.0, mat(0.6, 0.0)))).collect();
    run(&mut w, 6.0);
    let top = w.body(ids[9]).pose.p;
    assert!((top.z - 4.75).abs() < 0.06 && top.truncate().length() < 0.02, "top at {top}");
    assert!(w.body(ids[9]).asleep(), "a quiet tower should sleep");
}

#[test]
fn heavy_load_on_light_support() {
    // 100:1 mass ratio, the classic failure of game solvers.
    let mut w = World::new();
    floor(&mut w, 0.6);
    w.add(block(Vec3::splat(0.2), Pose::at(Vec3::new(0.0, 0.0, 0.2)), 100.0, mat(0.6, 0.0)));
    let top = w.add(block(Vec3::splat(0.5), Pose::at(Vec3::new(0.0, 0.0, 0.9)), 640.0, mat(0.6, 0.0)));
    run(&mut w, 4.0);
    assert!((w.body(top).pose.p.z - 0.9).abs() < 0.03, "sank to {}", w.body(top).pose.p.z);
}

#[test]
fn momentum_survives_a_collision() {
    let mut w = World::new();
    w.gravity = Vec3::ZERO;
    let mut a = block(Vec3::splat(0.5), Pose::at(Vec3::new(-3.0, 0.1, 0.0)), 300.0, mat(0.4, 0.5));
    a.vel = Vec3::new(4.0, 0.0, 0.0);
    let (ma, a) = (a.mass(), w.add(a));
    let b = w.add(block(Vec3::splat(0.4), Pose::new(Vec3::new(0.0, 0.0, 0.2), Quat::from_rotation_z(0.4)), 700.0, mat(0.4, 0.5)));
    run(&mut w, 2.0);
    let p = w.body(a).vel * ma + w.body(b).vel * w.body(b).mass();
    assert!((p - Vec3::new(4.0 * ma, 0.0, 0.0)).length() < 1e-6 * ma, "momentum {p}");
    assert!(w.body(b).vel.x > 0.5);
}

#[test]
fn ball_like_block_bounces_to_e_squared_h() {
    let mut w = World::new();
    floor(&mut w, 0.5);
    w.ground = vec![mat(0.5, 0.6)];
    let b = w.add(block(Vec3::splat(0.1), Pose::at(Vec3::new(0.0, 0.0, 2.1)), 500.0, mat(0.5, 0.6)));
    let (mut peak, mut hit) = (0.0_f64, false);
    for _ in 0..200 {
        w.step(0.01, 4, |_, _| {});
        hit |= w.body(b).vel.z > 0.5;
        if hit {
            peak = peak.max(w.body(b).pose.p.z - 0.1);
        }
    }
    assert!((peak - 0.72).abs() < 0.08, "bounced to {peak}, theory 0.72");
}

#[test]
fn pendulum_period() {
    let mut w = World::new();
    let b = w.add(block(Vec3::splat(0.05), Pose::at(Vec3::new(0.1, 0.0, -1.0)), 1000.0, mat(0.5, 0.0)));
    w.join(b, None, Vec3::ZERO, Vec3::Y, Link::Hinge { servo: Servo { angle: 0.0, speed: 0.0, torque: 0.0 } });
    let (mut crossings, mut last) = (Vec::new(), 1.0);
    for i in 0..1000 {
        w.step(0.01, 4, |_, _| {});
        let x = w.body(b).pose.p.x;
        if last > 0.0 && x <= 0.0 {
            crossings.push(i as f64 * 0.01);
        }
        last = x;
    }
    let period = (crossings[3] - crossings[0]) / 3.0;
    let length = (1.0_f64 + 0.01).sqrt();
    let theory = std::f64::consts::TAU * ((length * length + 0.1 * 0.1 / 6.0) / (G * length)).sqrt();
    assert!((period - theory).abs() < 0.02, "period {period}, theory {theory}");
}

#[test]
fn hinge_servo_holds_an_arm_against_gravity() {
    let mut w = World::new();
    let base = w.add(block(Vec3::splat(0.5), Pose::at(Vec3::new(0.0, 0.0, 0.5)), 2000.0, mat(0.8, 0.0)));
    floor(&mut w, 0.8);
    let arm = w.add(block(Vec3::new(0.5, 0.05, 0.05), Pose::at(Vec3::new(1.0, 0.0, 0.9)), 700.0, mat(0.5, 0.0)));
    let need = w.body(arm).mass() * G * 0.5;
    let j = w.join(base, Some(arm), Vec3::new(0.5, 0.0, 0.9), Vec3::Y, Link::Hinge { servo: Servo { angle: -0.5, speed: 1.0, torque: need * 3.0 } });
    run(&mut w, 3.0);
    let angle = w.joints[j].angle(&w.bodies);
    assert!((angle + 0.5).abs() < 0.03, "angle {angle}");
    let theory = need * 0.5_f64.cos();
    assert!((w.joints[j].load.1 - theory).abs() < theory * 0.15, "torque {} theory {theory}", w.joints[j].load.1);
}

#[test]
fn weld_breaks_at_its_rated_load() {
    for (rating, holds) in [(1.3, true), (0.7, false)] {
        let mut w = World::new();
        let b = w.add(block(Vec3::splat(0.2), Pose::at(Vec3::new(0.0, 0.0, 5.0)), 1000.0, mat(0.5, 0.0)));
        let weight = w.body(b).mass() * G;
        w.weld(b, None, Vec3::new(0.0, 0.0, 5.2), weight * rating, 1e9);
        run(&mut w, 1.0);
        assert_eq!((w.body(b).pose.p.z - 5.0).abs() < 0.01, holds, "rating {rating}: z {}", w.body(b).pose.p.z);
    }
}

#[test]
fn rope_catches_a_fall() {
    let mut w = World::new();
    let b = w.add(block(Vec3::splat(0.1), Pose::at(Vec3::new(0.0, 0.0, 9.9)), 1000.0, mat(0.5, 0.0)));
    w.rope(b, None, Vec3::new(0.0, 0.0, 10.0), Vec3::new(0.0, 0.0, 10.0), 3.0);
    run(&mut w, 4.0);
    assert!((w.body(b).pose.p.z - 6.9).abs() < 0.05, "hangs at {}", w.body(b).pose.p.z);
}

#[test]
fn belt_drives_and_climbs_a_step() {
    let mut w = World::new();
    floor(&mut w, 0.9);
    // A 0.16 m step, higher than the axle.
    w.fix(Fixed { hull: Arc::new(Hull::cuboid(Vec3::new(2.0, 2.0, 0.08))), pose: Pose::at(Vec3::new(3.5, 0.0, 0.08)), material: mat(0.9, 0.0), layer: 1, tag: 0 });
    let n = 20;
    let loop_: Vec<Vec2> = (0..n)
        .map(|i| {
            let a = (i as f64 + 0.5) / n as f64 * std::f64::consts::TAU;
            Vec2::new(a.cos() * 0.13 + 0.27 * a.cos().signum(), a.sin() * 0.13)
        })
        .collect();
    let track = Arc::new(Hull::prism(&loop_, 0.05));
    let m = mat(1.0, 0.0);
    let mut b = BodyDef::default()
        .solid(cube(0.1), Pose::IDENTITY, m, 34.0)
        .solid(track.clone(), Pose::at(Vec3::new(0.0, 0.25, 0.0)), m, 6.0)
        .solid(track, Pose::at(Vec3::new(0.0, -0.25, 0.0)), m, 6.0)
        .build(Pose::at(Vec3::new(0.0, 0.0, 0.14)));
    b.colliders.iter_mut().skip(1).for_each(|c| c.belt = Some(Belt { axis: Vec3::Y, speed: 0.8, side_grip: 0.7 }));
    let b = w.add(b);
    run(&mut w, 0.8);
    assert!((w.body(b).vel.x - 0.8).abs() < 0.05, "speed on the flat {}", w.body(b).vel.x);
    run(&mut w, 3.7);
    let p = w.body(b).frame().p;
    assert!(p.z > 0.27 && p.x > 2.0, "should stand on the step, at {p}");
}

#[test]
fn spinning_plate_gains_no_energy() {
    let mut w = World::new();
    w.gravity = Vec3::ZERO;
    let mut b = block(Vec3::new(1.0, 0.4, 0.02), Pose::IDENTITY, 700.0, mat(0.5, 0.0));
    b.spin = Vec3::new(0.2, 9.0, 0.1);
    let e0 = b.energy();
    let b = w.add(b);
    run(&mut w, 10.0);
    let e = w.body(b).energy();
    assert!(e <= e0 * 1.001 && e > e0 * 0.5, "energy {e0} -> {e}");
}

#[test]
fn ray_finds_the_nearest_of_ground_scenery_and_body() {
    let mut w = World::new();
    floor(&mut w, 0.5);
    let i = w.fix(Fixed { hull: cube(1.0), pose: Pose::at(Vec3::new(10.0, 0.0, 1.0)), material: mat(0.5, 0.0), layer: 2, tag: 0 });
    let b = w.add(block(Vec3::splat(0.5), Pose::at(Vec3::new(5.0, 0.0, 1.0)), 500.0, mat(0.5, 0.0)));
    w.prepare();
    let from = Vec3::new(0.0, 0.0, 1.0);
    let hit = w.ray(from, Vec3::X, 100.0, u32::MAX, None).unwrap();
    assert!(hit.struck == Struck::Body(b) && (hit.distance - 4.5).abs() < 1e-6);
    let hit = w.ray(from, Vec3::X, 100.0, u32::MAX, Some(b)).unwrap();
    assert!(hit.struck == Struck::Fixed(i) && (hit.distance - 9.0).abs() < 1e-6);
    let hit = w.ray(from, Vec3::new(1.0, 0.0, -0.1).normalize(), 100.0, 1, Some(b)).unwrap();
    assert!(hit.struck == Struck::Ground && (hit.point.x - 10.0).abs() < 0.01);
    let mut wall = 0.0;
    w.through(from, Vec3::new(20.0, 0.0, 1.0), u32::MAX, |_, d| wall += d);
    assert!((wall - 2.0).abs() < 1e-6, "thickness {wall}");
}

#[test]
fn same_input_same_output() {
    let play = || {
        let mut w = World::new();
        floor(&mut w, 0.6);
        for i in 0..40 {
            let k = i as f64;
            let q = Quat::from_euler(glam::EulerRot::XYZ, k * 0.7, k * 1.3, k * 0.4);
            w.add(block(
                Vec3::new(0.4, 0.15, 0.05 + 0.01 * (i % 7) as f64),
                Pose::new(Vec3::new((i % 5) as f64 * 0.3, (i % 3) as f64 * 0.3, 0.5 + k * 0.25), q),
                600.0,
                mat(0.6, 0.1),
            ));
        }
        run(&mut w, 3.0);
        w.bodies.iter().map(|b| (b.pose.p.to_array(), b.pose.q.to_array())).collect::<Vec<_>>()
    };
    assert_eq!(play(), play());
}

#[test]
fn rubble_heap_settles_without_blowing_up() {
    let mut w = World::new();
    floor(&mut w, 0.6);
    for i in 0..300 {
        let k = i as f64;
        let q = Quat::from_euler(glam::EulerRot::XYZ, k * 0.7, k * 1.3, k * 0.4);
        let half = Vec3::new(0.2 + 0.1 * (i % 9) as f64, 0.06 + 0.02 * (i % 5) as f64, 0.03 + 0.01 * (i % 4) as f64);
        w.add(block(half, Pose::new(Vec3::new((i % 7) as f64 * 0.5 - 1.5, (i % 5) as f64 * 0.5 - 1.0, 0.5 + k * 0.05), q), 600.0, mat(0.6, 0.0)));
    }
    let clock = std::time::Instant::now();
    run(&mut w, 8.0);
    let fastest = w.bodies.iter().map(|b| b.vel.length()).fold(0.0, f64::max);
    let lowest = w.bodies.iter().map(|b| b.pose.p.z).fold(f64::INFINITY, f64::min);
    let asleep = w.bodies.iter().filter(|b| b.asleep()).count();
    println!("300 bodies, 8 s simulated in {:.2} s; fastest {fastest:.3} m/s, lowest {lowest:.3} m, asleep {asleep}", clock.elapsed().as_secs_f64());
    assert!(fastest < 0.5 && lowest > -0.02);
}
