//! Times the water solver on the town's river: `cargo run --release -p hd-sim --example river -- [seconds]`

use hd_sim::sim::flood;
use hd_sim::{Scenario, site::Site};
use std::path::Path;
use std::time::Instant;

fn main() {
    let seconds = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(60.0);
    let sites = Path::new("sites");
    let s = Scenario::read(sites, "minase/quake").expect("scenario");
    let site = Site::load(&sites.join("minase"), s.ground.as_deref(), &Default::default(), None).expect("site");
    let mut w = flood(&site, None, &s, &sites.join("minase"));
    let wet = (0..w.nx * w.ny).filter(|i| w.depth_of(*i) > 0.001).count();
    let clock = Instant::now();
    let end = w.time + seconds;
    while w.time < end {
        w.advance(0.1);
    }
    println!("{} cells, {wet} wet: {seconds} s in {:.2} s", w.nx * w.ny, clock.elapsed().as_secs_f64());
}
