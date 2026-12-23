//! For authors of fire scenarios: what the air inside the burning building is like at the heights that matter.
//! `cargo run --release --example smoke -- SITE/SCENARIO [SECONDS]`, or with `growth` for how the fire spreads by itself.

use hd_sim::physics::{Vec2, Vec3};
use hd_sim::{Scenario, Sim, sim::blaze, site::Site};

fn growth(name: &str) {
    let sites = std::path::Path::new("sites");
    let s = Scenario::read(sites, name).expect("scenario");
    let site = Site::load(&sites.join(&s.site), s.ground.as_deref(), &s.falls, None).expect("site");
    let mut b = s.blaze.expect("a blaze");
    b.lead = 0.0;
    let (_, mut fires) = blaze(&site, &b, s.weather.celsius, None).expect("building");
    println!(
        "goods, from the middle of the building: {}",
        fires
            .fuels
            .iter()
            .map(|f| (f.at - site.buildings.iter().find(|h| h.spec.id == b.building).expect("building").frame.p).to_array().map(|v| (v * 10.0).round() / 10.0))
            .map(|p| format!("{p:?}"))
            .collect::<Vec<_>>()
            .join(" ")
    );
    for i in 0..=30 {
        let burning: Vec<String> = fires.fuels.iter().filter(|f| f.power > 1.0).take(9).map(|f| format!("({:.0},{:.0},{:.0}) {:.0}", f.at.x, f.at.y, f.at.z, f.power)).collect();
        println!("{:4} s {:6.0} kW, {:2} of {} burning: {}", i * 30, fires.power(), fires.fuels.iter().filter(|f| f.power > 1.0).count(), fires.fuels.len(), burning.join(" "));
        (0..300).for_each(|_| fires.step(0.1));
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.get(1).is_some_and(|a| a == "growth") {
        return growth(&args[0]);
    }
    let mut sim = Sim::open(std::path::Path::new("sites"), &args[0]).expect("scenario");
    let until: f64 = args.get(1).map_or(0.0, |s| s.parse().expect("seconds"));
    let house = sim.scenario.blaze.as_ref().expect("a blaze").building.clone();
    let house = sim.site.buildings.iter().position(|b| b.spec.id == house).expect("building");
    let report = |sim: &Sim| {
        let b = &sim.site.buildings[house];
        let h = b.spec.size * 0.5;
        println!("after {:.0} s: {:.0} kW from {} goods", sim.time, sim.fires.power(), sim.fires.fuels.iter().filter(|f| f.power > 1.0).count());
        for z in [0.35, 1.1, 1.8, 3.5, 5.0] {
            println!("  {z} m up: visibility, m, and temperature, C");
            for j in (0..(b.spec.size.y / 2.0) as usize).rev() {
                let row: String = (0..(b.spec.size.x / 2.0) as usize + 2)
                    .map(|i| {
                        let p = b.frame.point(Vec2::new(-h.x - 1.0 + 2.0 * i as f64, -h.y + 1.0 + 2.0 * j as f64).extend(z));
                        let g = sim.smoke.as_ref().expect("smoke").at(Vec3::new(p.x, p.y, p.z));
                        format!("{:4.0}/{:<4.0}", g.visibility().min(999.0), g.celsius)
                    })
                    .collect();
                println!("  {row}");
            }
        }
    };
    report(&sim);
    while until - sim.time > hd_sim::DT {
        sim.run(30.0_f64.min(until - sim.time));
        println!("{:4.0} s: {:.0} kW", sim.time, sim.fires.power());
    }
    if until > 0.0 {
        report(&sim);
    }
}
