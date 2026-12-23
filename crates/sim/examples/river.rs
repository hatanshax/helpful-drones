//! Follows a scenario's water and writes depth and speed for inspection:
//! `cargo run --release -p hd-sim --example river -- minase/flood out.f32 [seconds] [discharge]`

use hd_sim::sim::flood;
use hd_sim::{Scenario, site::Site};
use std::path::Path;
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let sites = Path::new("sites");
    let mut s = Scenario::read(sites, &args[0]).expect("scenario");
    if let (Some(f), Some(t)) = (&mut s.flood, args.get(2)) {
        f.lead = t.parse().expect("seconds");
        if let Some(q) = args.get(3) {
            f.discharge = q.parse().expect("m3/s");
        }
    }
    // An unknown name keeps saved states out of the way.
    s.id = "trial".into();
    let site = Site::load(&sites.join(&s.site), s.ground.as_deref(), &Default::default(), None).expect("site");
    let clock = Instant::now();
    let w = flood(&site, s.flood.as_ref(), &s, &sites.join(&s.site));
    println!("{} x {} cells, {:.0} s of water in {:.1} s, {:.0} m3", w.nx, w.ny, w.time, clock.elapsed().as_secs_f64(), w.volume());
    std::fs::write(&args[1], w.frame().into_iter().flatten().flat_map(f32::to_le_bytes).collect::<Vec<u8>>()).expect("writable output");
}
