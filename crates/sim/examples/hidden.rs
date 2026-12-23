//! How much of each person inside a collapsed building shows from above, for several seeds and leans.
//! `cargo run --release -p hd-sim --example hidden -- minase/quake h34`

use hd_sim::physics::{Vec2, Vec3};
use hd_sim::{Scenario, layer, site::Site};
use rayon::prelude::*;
use std::f64::consts::TAU;
use std::path::Path;

/// Share of the sky from which a spot can be seen, down to 30 degrees above the horizon.
fn open_sky(site: &Site, at: Vec3) -> f64 {
    let mut w = hd_sim::physics::World::new();
    site.install(&mut w, false);
    let mut seen = 0;
    let n = 400;
    for i in 0..n {
        let rise = (0.5 + 0.5 * (i as f64 + 0.5) / n as f64).asin();
        let a = i as f64 * 2.399963 % TAU;
        let way = Vec3::new(a.cos() * rise.cos(), a.sin() * rise.cos(), rise.sin());
        seen += w.ray(at, way, 40.0, layer::SOLID, None).is_none() as usize;
    }
    seen as f64 / n as f64
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let sites = Path::new("sites");
    let s = Scenario::read(sites, &args[0]).expect("scenario");
    let house = &args[1];
    let fall = s.falls[house].clone();
    let person = s.people.iter().find(|p| p.building.as_ref() == Some(house)).expect("somebody inside");
    let tries: Vec<(u64, f64, Vec2)> = (1..=8).flat_map(|seed| [(seed, 0.35, fall.lean), (seed, 0.7, fall.lean), (seed, 0.7, -fall.lean)]).collect();
    let mut rows: Vec<_> = tries
        .into_par_iter()
        .map(|(seed, whole, lean)| {
            let f = hd_sim::site::Fall { seed, whole, lean, ..fall.clone() };
            let site = Site::load(&sites.join(&s.site), s.ground.as_deref(), &[(house.clone(), f)].into(), None).expect("site");
            let b = site.buildings.iter().find(|b| b.spec.id == *house).expect("house");
            let open: Vec<f64> = [-0.7, 0.0, 0.7].map(|x| open_sky(&site, b.frame.point(person.at.extend(0.4)) + b.frame.q * Vec3::X * x)).to_vec();
            (open.iter().sum::<f64>() / 3.0, seed, whole, lean, open)
        })
        .collect();
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (mean, seed, whole, lean, open) in rows {
        println!("open {:.3} {:?}  seed {seed} whole {whole} lean {:.1},{:.1}", mean, open.iter().map(|o| (o * 100.0).round()).collect::<Vec<_>>(), lean.x, lean.y);
    }
}
