//! The flood solver against exact solutions.

use hd_physics::Vec2;
use hd_sim::env::Water;
use hd_sim::env::water::Inflow;

fn run(w: &mut Water, seconds: f64) {
    for _ in 0..(seconds * 20.0) as usize {
        w.advance(0.05);
    }
}

#[test]
fn still_water_stays_still_over_rough_ground() {
    let n = 60;
    let bed: Vec<f32> = (0..n * n).map(|i| 1.5 * ((i % n) as f32 * 0.4).sin() * ((i / n) as f32 * 0.3).cos()).collect();
    let mut w = Water::new(Vec2::ZERO, 2.0, n, n, bed);
    w.fill(0.8, 0..n * n);
    let before = w.volume();
    run(&mut w, 60.0);
    let fastest = w.frame().iter().map(|c| c[2].hypot(c[3])).fold(0.0, f32::max);
    assert!(fastest < 2e-3, "spurious current {fastest} m/s");
    assert!((w.volume() / before - 1.0).abs() < 1e-4);
}

#[test]
fn dam_break_matches_ritter() {
    // Frictionless, onto a dry bed: h = (2 sqrt(g h0) - x/t)^2 / 9g.
    let (nx, ny, dx) = (800, 3, 0.5);
    let mut w = Water::new(Vec2::ZERO, dx, nx, ny, vec![0.0; nx * ny]);
    w.rough = vec![0.0; nx * ny];
    w.fill(2.0, (0..nx * ny).filter(|i| i % nx < nx / 2));
    run(&mut w, 15.0);
    let (g, h0, t, dam) = (9.80665_f64, 2.0_f64, w.time, nx as f64 * dx / 2.0);
    let c = (g * h0).sqrt();
    let (mut worst, mut sum) = (0.0_f64, 0.0);
    for (i, cell) in w.frame().iter().enumerate().take(nx) {
        let s = ((i as f64 + 0.5) * dx - dam) / t;
        let exact = if s < -c {
            h0
        } else if s < 2.0 * c {
            (2.0 * c - s).powi(2) / (9.0 * g)
        } else {
            0.0
        };
        let off = (cell[0] as f64 - exact).abs();
        worst = worst.max(off);
        sum += off / nx as f64;
    }
    // A first-order scheme rounds the corner where the rarefaction starts; elsewhere it is close.
    println!("depth error {sum:.4} m on average, {worst:.3} m at worst, of {h0} m");
    assert!(sum < 0.02 && worst < 0.12, "{sum} {worst}");
}

#[test]
fn a_river_settles_at_mannings_depth() {
    // q = h^(5/3) sqrt(S) / n
    let (nx, ny, dx, slope, n) = (300, 5, 2.0, 0.002, 0.03);
    let bed: Vec<f32> = (0..nx * ny).map(|i| ((nx - i % nx) as f64 * dx * slope) as f32).collect();
    let mut w = Water::new(Vec2::ZERO, dx, nx, ny, bed);
    let depth: f64 = 1.5;
    let q = depth.powf(5.0 / 3.0) * f64::sqrt(slope) / n;
    w.inflows.push(Inflow { cells: (0..ny).map(|y| y * nx + 1).collect(), rate: q * ny as f64 * dx, flow: Vec2::ZERO });
    w.sea = (0..ny).map(|y| y * nx + nx - 1).collect();
    w.tide = depth + dx * slope;
    run(&mut w, 1500.0);
    let mid = w.at(Vec2::new(nx as f64 * dx * 0.5, ny as f64 * dx * 0.5)).unwrap();
    println!("depth {:.3} m, speed {:.3} m/s; Manning gives {depth} and {:.3}", mid.depth, mid.flow.x, q / depth);
    assert!((mid.depth / depth - 1.0).abs() < 0.04 && (mid.flow.x / (q / depth) - 1.0).abs() < 0.05);
}
