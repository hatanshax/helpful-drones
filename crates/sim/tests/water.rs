//! The flood solver against exact solutions.

use hd_physics::{Vec2, power};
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
            power(2.0 * c - s, 2) / (9.0 * g)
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
    let depth: f64 = 1.5;
    let q = depth.powf(5.0 / 3.0) * f64::sqrt(slope) / n;
    let mouth = |w: &mut Water| {
        w.sea = (0..ny).map(|y| y * nx + nx - 1).collect();
        w.tide = depth + dx * slope;
    };
    let on = |w: &mut Water| {
        w.edge = (0..ny).map(|y| y * nx + nx - 1).collect();
        w.fall = slope;
    };
    // Whether it ends in the sea or runs on past the edge of the map.
    for (way, end) in [("into the sea", &mouth as &dyn Fn(&mut Water)), ("off the map", &on)] {
        let bed: Vec<f32> = (0..nx * ny).map(|i| ((nx - i % nx) as f64 * dx * slope) as f32).collect();
        let mut w = Water::new(Vec2::ZERO, dx, nx, ny, bed);
        w.inflows.push(Inflow { cells: (0..ny).map(|y| y * nx + 1).collect(), rate: q * ny as f64 * dx, flow: Vec2::ZERO });
        end(&mut w);
        run(&mut w, 1500.0);
        for x in [0.5, 0.95] {
            let here = w.at(Vec2::new(nx as f64 * dx * x, ny as f64 * dx * 0.5)).unwrap();
            println!("{way}, {:.0} m along: depth {:.3} m, speed {:.3} m/s; Manning gives {depth} and {:.3}", nx as f64 * dx * x, here.depth, here.flow.x, q / depth);
            assert!((here.depth / depth - 1.0).abs() < 0.04 && (here.flow.x / (q / depth) - 1.0).abs() < 0.05);
        }
    }
}

#[test]
fn what_flows_in_upstream_leaves_downstream() {
    // A channel wider than the strip that feeds it, running east between low banks.
    let (nx, ny, dx) = (150, 21, 2.0);
    let bed: Vec<f32> = (0..nx * ny).map(|i| (nx - i % nx) as f32 * 0.01 + if (5..16).contains(&(i / nx)) { 0.0 } else { 4.0 }).collect();
    let mut w = Water::new(Vec2::ZERO, dx, nx, ny, bed);
    w.inflows.push(Inflow { cells: (8..13).map(|y| y * nx).collect(), rate: 60.0, flow: Vec2::X * 2.0 });
    w.drain(0.005, Vec2::X);
    run(&mut w, 900.0);
    let cells = w.frame();
    for x in [20, 75, 140] {
        let through: f64 = (0..ny).map(|y| cells[y * nx + x]).map(|c| (c[0] * c[2]) as f64 * dx).sum();
        println!("{:.0} m along: {through:.1} of 60 m3/s", x as f64 * dx);
        assert!((through / 60.0 - 1.0).abs() < 0.03);
    }
}

#[test]
fn the_sea_comes_in_only_where_it_can() {
    // Two hollows below the tide: a bay that is open to the west, and one behind a bank.
    let (nx, ny) = (20, 10);
    let bed: Vec<f32> = (0..nx * ny).map(|i| if i / nx == 5 && i % nx != 10 { -1.0 } else { 2.0 }).collect();
    let mut w = Water::new(Vec2::ZERO, 2.0, nx, ny, bed);
    w.bed[5 * nx + 19] = 2.0;
    let mut sea = w.reached(0.0);
    sea.sort_unstable();
    assert_eq!(sea, (0..10).map(|x| 5 * nx + x).collect::<Vec<_>>());
}
