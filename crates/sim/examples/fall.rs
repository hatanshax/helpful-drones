//! Drops one sample house and writes its parts, standing and fallen, as JSON for inspection.
//! `cargo run --release -p hd-sim --example fall -- out.json [seed] [whole]`

use hd_physics::Vec2;
use hd_sim::site::{Building, Fall, Kind, Roof, Skin, Void, house::house};

fn main() {
    let mut args = std::env::args().skip(1);
    let out = args.next().unwrap_or_else(|| "/dev/null".into());
    let seed = args.next().and_then(|s| s.parse().ok()).unwrap_or(1);
    let whole = args.next().and_then(|s| s.parse().ok()).unwrap_or(0.5);
    let b = Building {
        id: "sample".into(),
        kind: Kind::House,
        at: Vec2::ZERO,
        yaw: 0.0,
        size: Vec2::new(9.1, 7.28),
        floors: 2,
        roof: Roof::Gable,
        wall: Skin::PlasterBeige,
        skin: Skin::TileGrey,
        seed,
        open: true,
        name: None,
    };
    let fall = Fall {
        shake: 9.0,
        lean: Vec2::new(1.4, -0.5),
        voids: vec![Void { at: Vec2::new(-0.4, 0.4), yaw: 0.0, half: Vec2::new(1.1, 0.55) }],
        crawlway: vec![Vec2::new(-1.8, -6.0), Vec2::new(-1.8, 0.4), Vec2::new(-0.4, 0.4)],
        whole,
        seed,
    };
    let clock = std::time::Instant::now();
    let parts = fall.prepare(house(&b, true));
    let poses = fall.run(&parts);
    let top = poses.iter().map(|p| p.p.z).fold(0.0, f64::max);
    eprintln!(
        "{} parts, {:.0} kg, fell in {:.1} s of computing; highest part now at {top:.1} m",
        parts.len(),
        parts.iter().map(|p| p.mass).sum::<f64>(),
        clock.elapsed().as_secs_f64()
    );
    let row = |p: &hd_physics::Pose| serde_json::json!([p.p.x, p.p.y, p.p.z, p.q.w, p.q.x, p.q.y, p.q.z]);
    let list: Vec<_> = parts
        .iter()
        .zip(&poses)
        .map(|(p, q)| serde_json::json!({"shape": p.shape, "skin": p.skin, "role": p.role, "half": [p.half.x, p.half.y, p.half.z], "before": row(&p.pose), "after": row(q)}))
        .collect();
    std::fs::write(out, serde_json::to_vec(&list).expect("plain data")).expect("writable output");
}
