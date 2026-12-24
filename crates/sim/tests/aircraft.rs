//! Flight behaviour against published figures.
//! Matrice 600 Pro (dji.com/support/product/matrice600-pro): TB47S packs, hover to 10 % charge, 32 min empty
//! and 16 min with 6 kg; 65 km/h. Matrice 350 RTK (enterprise.dji.com/matrice-350-rtk/specs): 55 min at 8 m/s
//! to 0 %; 23 m/s.

use hd_physics::{Pose, Terrain, Vec2, Vec3, World};
use hd_sim::vehicle::rotor::{Blade, Spin, Stream, inflow};
use hd_sim::vehicle::*;
use hd_sim::{DT, SUBSTEPS};

struct Rig {
    world: World,
    craft: Rotorcraft,
    wind: Vec3,
}

impl Rig {
    fn new(frame: Airframe, payload: f64) -> Self {
        let mut world = World::new();
        world.terrain = Some(Terrain::flat(5000.0, 0.0));
        let at = Pose::at(Vec3::Z * (frame.stance() + 0.002));
        let mut craft = Rotorcraft::new(&mut world, frame, at);
        craft.carry(&mut world, payload);
        Self { world, craft, wind: Vec3::ZERO }
    }
    fn nav(&self) -> Nav {
        let b = self.world.body(self.craft.body);
        Nav { pos: b.frame().p, vel: b.vel, q: b.pose.q, fix: Fix::Rtk, height: b.frame().p.z, touching: self.world.touches().any(|t| t.body == self.craft.body) }
    }
    fn run(&mut self, seconds: f64) {
        for _ in 0..(seconds / DT) as usize {
            let nav = self.nav();
            self.craft.think(&nav, DT);
            let around = Around { wind: self.wind, density: 1.225, height: nav.height };
            let craft = &mut self.craft;
            self.world.step(DT, SUBSTEPS, |w, h| craft.actuate(w, &around, h));
        }
    }
    fn up(frame: Airframe, payload: f64, height: f64) -> Self {
        let mut r = Self::new(frame, payload);
        let nav = r.nav();
        r.craft.pilot.take_off(height, &nav);
        r.run(height / 2.5 + 8.0);
        r
    }
    /// Minutes until the charge falls to `floor`, at the present power.
    fn minutes(&mut self, floor: f64) -> f64 {
        self.craft.battery.charge = 1.0;
        let mut t = 0.0;
        while self.craft.battery.charge > floor {
            self.run(1.0);
            t += 1.0;
            assert!(t < 6000.0, "never drains");
        }
        t / 60.0
    }
}

fn near(got: f64, want: f64, tolerance: f64, what: &str) {
    println!("{what}: {got:.2} against {want:.2} ({:+.1} %)", (got / want - 1.0) * 100.0);
    assert!((got / want - 1.0).abs() < tolerance, "{what}: {got} is not within {tolerance} of {want}");
}

#[test]
fn hexa_hover_time_empty() {
    let mut r = Rig::up(Airframe::hexa(), 0.0, 10.0);
    near(r.minutes(0.10), 32.0, 0.08, "hexa hover, empty, min");
}

#[test]
fn hexa_hover_time_loaded() {
    let mut r = Rig::up(Airframe::hexa(), 6.0, 10.0);
    near(r.minutes(0.10), 16.0, 0.08, "hexa hover, 6 kg, min");
}

#[test]
fn quad_endurance_at_eight_metres_per_second() {
    let mut r = Rig::up(Airframe::quad(), 0.0, 20.0);
    r.wind = Vec3::X * -8.0;
    r.run(5.0);
    near(r.minutes(0.005), 55.0, 0.08, "quad at 8 m/s, min");
}

#[test]
fn top_speeds() {
    for (frame, want) in [(Airframe::hexa(), 18.0), (Airframe::quad(), 23.0)] {
        let mut r = Rig::up(frame, 0.0, 20.0);
        let nav = r.nav();
        r.craft.pilot.set_mode(Mode::Hold, &nav);
        (r.craft.pilot.guard, r.craft.pilot.sticks.pitch) = (false, 1.0);
        r.run(25.0);
        near(r.nav().vel.truncate().length(), want, 0.06, "top speed, m/s");
        assert!((r.nav().pos.z - 20.0).abs() < 1.5, "height kept: {}", r.nav().pos.z);
    }
}

#[test]
fn holds_position_in_wind_and_lands_on_the_spot() {
    let mut r = Rig::up(Airframe::hexa(), 0.0, 10.0);
    let nav = r.nav();
    r.craft.pilot.set_mode(Mode::Hold, &nav);
    r.run(2.0);
    let spot = r.nav().pos;
    r.wind = Vec3::new(6.0, 5.0, 0.0);
    r.run(4.0);
    let blown = (r.nav().pos - spot).length();
    r.run(16.0);
    let off = (r.nav().pos - spot).length();
    println!("step gust of 7.8 m/s: {blown:.2} m off after 4 s, {off:.2} m after 20 s");
    assert!(off < 0.35, "{off}");
    let nav = r.nav();
    r.craft.pilot.set_mode(Mode::Home, &nav);
    r.craft.pilot.transit = 15.0;
    r.run(60.0);
    assert!(!r.craft.pilot.live(), "motors stop after landing, at {:?}", r.nav().pos);
    assert!(r.nav().pos.truncate().length() < 0.6, "{:?}", r.nav().pos);
}

/// Loaded to its limit, with a battery at half charge and in gusts, its motors cannot give all that is asked of them. It climbs more
/// slowly for that, and neither leans too far nor lets the wind take it away.
#[test]
fn a_full_load_is_carried_home_through_gusts() {
    for frame in [Airframe::hexa(), Airframe::quad()] {
        let (name, load, tilt) = (frame.name, frame.payload, frame.tilt.to_degrees());
        let mut r = Rig::up(frame, load, 20.0);
        let nav = r.nav();
        r.craft.pilot.follow(vec![Waypoint::new(Vec3::new(60.0, 25.0, 20.0), 8.0)], &nav);
        r.run(25.0);
        r.craft.battery.charge = 0.5;
        let nav = r.nav();
        r.craft.pilot.set_mode(Mode::Home, &nav);
        let (mut lean, mut astray, mut time) = (0.0_f64, 0.0_f64, 0.0_f64);
        while r.craft.pilot.live() && time < 200.0 {
            r.wind = Vec3::new(1.0, 0.6, 0.0) * (7.0 + 3.0 * (0.9 * time).sin() * (0.23 * time).sin());
            r.run(0.1);
            time += 0.1;
            let nav = r.nav();
            lean = lean.max((nav.q * Vec3::Z).z.acos().to_degrees());
            // Of the straight way home.
            astray = astray.max(nav.pos.truncate().perp_dot(Vec2::new(60.0, 25.0).normalize()).abs());
        }
        println!("{name}: home after {time:.0} s, {:.2} m off, leaned {lean:.0} degrees, {astray:.1} m off its way", r.nav().pos.truncate().length());
        assert!(!r.craft.pilot.live() && r.nav().pos.truncate().length() < 0.6 && lean < tilt + 8.0 && astray < 6.0);
    }
}

/// Sent somewhere else in full flight, it comes round without dipping below the height it is to have there.
#[test]
fn a_new_order_on_the_way_is_flown_cleanly() {
    for (name, frame, speed) in [("quad", Airframe::quad(), 5.0), ("quad", Airframe::quad(), 10.0), ("hexa", Airframe::hexa(), 5.0), ("hexa", Airframe::hexa(), 10.0)] {
        let mut r = Rig::up(frame, 0.0, 40.0);
        let send = |r: &mut Rig, to: Vec3, speed: f64| {
            let nav = r.nav();
            r.craft.pilot.follow(vec![Waypoint::new(to, speed)], &nav);
        };
        send(&mut r, Vec3::new(0.0, -80.0, 40.0), speed);
        r.run(5.0);
        let goal = r.nav().pos + Vec3::new(-2.0, 2.0, -7.0);
        send(&mut r, goal, 9.0);
        let (mut low, mut wide) = (f64::INFINITY, 0.0f64);
        for _ in 0..150 {
            r.run(0.1);
            let off = r.nav().pos - goal;
            (low, wide) = (low.min(off.z), wide.max(off.truncate().length()));
        }
        println!("{name} from {speed} m/s: at most {wide:.1} m aside, {:.2} m too low, {:.2} m off in the end", -low, (r.nav().pos - goal).length());
        assert!(low > -0.4 && (r.nav().pos - goal).length() < 0.2);
    }
}

#[test]
fn without_a_fix_it_keeps_height_but_drifts() {
    let mut r = Rig::up(Airframe::hexa(), 0.0, 15.0);
    let nav = r.nav();
    r.craft.pilot.set_mode(Mode::Attitude, &nav);
    r.wind = Vec3::X * 5.0;
    let from = r.nav().pos;
    r.run(20.0);
    let d = r.nav().pos - from;
    println!("attitude mode drift: {d:?}, {:?}", r.nav().vel);
    assert!(d.x > 25.0 && d.y.abs() < 3.0 && d.z.abs() < 1.0);
}

#[test]
fn six_rotors_survive_losing_one_and_four_do_not() {
    let mut r = Rig::up(Airframe::hexa(), 0.0, 20.0);
    r.craft.failed[1] = true;
    r.run(12.0);
    let p = r.nav();
    println!("hexa, one motor out: {:?} v {:?} spin {:?}", p.pos, p.vel, r.world.body(r.craft.body).spin);
    assert!((p.pos.z - 20.0).abs() < 1.0 && p.vel.length() < 0.5 && (p.q * Vec3::Z).z > 0.98);
    let nav = r.nav();
    r.craft.pilot.set_mode(Mode::Land, &nav);
    r.run(30.0);
    assert!(r.nav().pos.z < 1.0 && r.nav().vel.length() < 0.5, "lands: {:?}", r.nav());

    let mut r = Rig::up(Airframe::quad(), 0.0, 20.0);
    r.craft.failed[1] = true;
    r.run(12.0);
    println!("quad, one motor out: {:?} v {:?}", r.nav().pos, r.nav().vel);
    assert!(r.nav().pos.z < 10.0, "a quadcopter comes down: {:?}", r.nav().pos);
}

#[test]
fn induced_velocity_follows_momentum_theory_and_the_vortex_ring() {
    assert!((inflow(0.0, 0.0).0 - 1.0).abs() < 1e-6);
    // Climb: v = -c/2 + sqrt(c^2/4 + 1).
    assert!((inflow(1.0, 0.0).0 - 0.618).abs() < 1e-3);
    // Fast forward flight: v = 1 / speed.
    assert!((inflow(0.0, 5.0).0 - 0.2).abs() < 1e-3);
    // Leishman's curve at the worst descent rate, and the windmill branch.
    assert!((inflow(-1.0, 0.0).0 - 1.816).abs() < 1e-2);
    assert!((inflow(-3.0, 0.0).0 - (1.5 - 1.25_f64.sqrt())).abs() < 1e-3);
    assert!(inflow(-1.0, 0.0).1 > 0.9 && inflow(-1.0, 2.0).1 < 0.05, "sideways flight leaves the ring");
}

#[test]
fn ground_effect_saves_power() {
    let hover = |height: f64| {
        let mut s = Spin { speed: 290.0, inflow: 5.0 };
        let mut last = Default::default();
        for _ in 0..4000 {
            last = s.step(&Blade::FOLDING_21, &Stream { climb: 0.0, slide: Default::default(), density: 1.225, height }, 0.0025);
        }
        last
    };
    let (low, high): (hd_sim::vehicle::rotor::Load, _) = (hover(0.25), hover(10.0));
    println!("thrust at one radius {:.2} N, high up {:.2} N", low.thrust, high.thrust);
    assert!(low.thrust > high.thrust * 1.01 && low.thrust < high.thrust * 1.15);
}

#[test]
fn hard_vertical_descent_meets_its_own_wake() {
    // Raw commands: throttle back until it sinks at about its hover inflow speed.
    let mut r = Rig::up(Airframe::hexa(), 0.0, 120.0);
    let nav = r.nav();
    r.craft.pilot.set_mode(Mode::Hold, &nav);
    r.craft.pilot.sticks.climb = -1.0;
    r.run(10.0);
    println!("sinking at {:.2} m/s with ring intensity {:.2}", r.nav().vel.z, r.craft.ring);
    assert!(r.nav().vel.z < -2.5 && r.craft.ring < 0.8, "the autopilot's sink limit keeps clear of the worst of it");
}
