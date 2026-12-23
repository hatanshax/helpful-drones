//! Smoke and fire against correlations used in fire engineering.

use hd_physics::Vec3;
use hd_sim::env::fire::{Fires, Fuel};
use hd_sim::env::smoke::{Smoke, Source};

/// A closed room with one door, 10 x 8 x 4 m.
fn room(door: bool) -> Smoke {
    Smoke::new(Vec3::new(-1.0, -1.0, 0.0), 0.5, [26, 20, 12], 20.0, |p| {
        let inside = p.x > 0.0 && p.x < 10.0 && p.y > 0.0 && p.y < 8.0 && p.z < 4.0;
        let shell = p.x > -0.5 && p.x < 10.5 && p.y > -0.5 && p.y < 8.5 && p.z < 4.5;
        let way = door && p.x > 9.5 && p.y > 3.0 && p.y < 5.0 && p.z < 2.0;
        shell && !inside && !way
    })
}

fn burn(s: &mut Smoke, kw: f64, seconds: f64) {
    let source = Source { at: Vec3::new(2.5, 4.0, 0.6), radius: 0.8, heat: kw * 0.67, soot: kw / 20.0 * 0.055 };
    for _ in 0..(seconds * 10.0) as usize {
        s.advance(0.1, &[source]);
    }
}

#[test]
fn smoke_layers_under_the_ceiling_and_leaves_clear_air_below() {
    let mut s = room(true);
    burn(&mut s, 300.0, 60.0);
    let (low, high) = (s.at(Vec3::new(8.0, 4.0, 0.4)), s.at(Vec3::new(8.0, 4.0, 3.4)));
    println!("floor: {:.0} C, {:.1} m visibility; ceiling: {:.0} C, {:.1} m", low.celsius, low.visibility(), high.celsius, high.visibility());
    assert!(high.celsius > low.celsius + 40.0 && high.soot > low.soot * 4.0);
    let (under, through) = (s.clear(Vec3::new(9.0, 4.0, 0.4), Vec3::new(5.0, 4.0, 0.4), false), s.clear(Vec3::new(9.0, 4.0, 3.2), Vec3::new(5.0, 4.0, 3.2), false));
    assert!(under > through * 3.0, "{under} {through}");
}

#[test]
fn soot_is_conserved_while_the_room_is_closed() {
    let mut s = room(false);
    burn(&mut s, 200.0, 20.0);
    let made = 200.0 / 20.0 * 0.055 * 20.0;
    println!("made {made:.1} g, found {:.1} g", s.total_soot());
    assert!((s.total_soot() / made - 1.0).abs() < 0.2);
}

#[test]
fn upper_layer_temperature_is_near_the_mqh_correlation() {
    // McCaffrey, Quintiere and Harkleroad: dT = 6.85 (Q^2 / (A0 sqrt(H0) hk AT))^(1/3), door 2 x 2 m.
    let mut s = room(true);
    burn(&mut s, 500.0, 180.0);
    let (a0, h0, at) = (4.0, 2.0_f64, 2.0 * (80.0 + 40.0 + 32.0) - 4.0);
    let hk = 0.035;
    let want = 6.85 * (500.0_f64.powi(2) / (a0 * h0.sqrt() * hk * at)).cbrt();
    let got = [Vec3::new(5.0, 2.0, 3.2), Vec3::new(8.0, 6.0, 3.2), Vec3::new(5.0, 6.0, 3.2)].iter().map(|p| s.at(*p).celsius - 20.0).sum::<f64>() / 3.0;
    println!("upper layer {got:.0} K above ambient; the correlation gives {want:.0} K");
    assert!(got > want * 0.5 && got < want * 1.8);
}

#[test]
fn goods_light_their_neighbours_and_water_stops_it() {
    let row = || Fires { fuels: (0..6).map(|i| Fuel::new(Vec3::new(i as f64 * 1.3, 0.0, 0.5), 0.7)).collect() };
    let mut free = row();
    free.ignite(Vec3::ZERO, 100.0);
    let mut fought = free.clone();
    for i in 0..7000 {
        free.step(0.1);
        fought.step(0.1);
        if i > 1200 {
            // 6 kg/s from a robot's water cannon, sweeping over the row.
            fought.douse(Vec3::new((i / 25 % 6) as f64 * 1.3, 0.0, 0.5), 0.6);
        }
    }
    let count = |f: &Fires| f.fuels.iter().filter(|f| f.burning.is_some() || f.energy < 600.0).count();
    println!("after 700 s: left alone {} of 6 burning at {:.0} kW; fought {} at {:.0} kW", count(&free), free.power(), count(&fought), fought.power());
    assert!(count(&free) >= 3 && free.power() > 1000.0);
    assert!(fought.power() < 100.0);
}
