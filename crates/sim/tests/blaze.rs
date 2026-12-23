//! A warehouse on fire as the vehicles find it.

use hd_physics::{Vec2, Vec3};
use hd_sim::Sim;
use hd_sim::order::{Order, Stop};
use hd_sim::view::Board;
use std::path::Path;

fn open() -> Sim {
    Sim::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sites"), "minase/fire").expect("scenario loads")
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
