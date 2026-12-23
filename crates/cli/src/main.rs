//! `hd`: the headless side of Helpful Drones.

mod prepare;

use hd_sim::Sim;
use hd_sim::site::Fault;
use hd_sim::view::Board;
use std::path::PathBuf;
use std::time::Instant;

const HELP: &str = "hd <command> [--sites DIR]

  list                      sites and their scenarios
  prepare [SITE/SCENARIO]   work out collapses, floods and smoke ahead of time (all when omitted)
  pace SITE/SCENARIO        measure how long a simulated second takes
  board SITE/SCENARIO [S]   print the operator's board after S seconds as JSON
  truth SITE/SCENARIO [S]   list where everyone really is, for scenario authors
  demo SITE/SCENARIO        let the coach play the mission and print what happened
  trace SITE/SCENARIO UNIT S  as demo, but print where one vehicle is every five seconds up to S";

fn main() -> Result<(), Fault> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let sites = match args.iter().position(|a| a == "--sites") {
        Some(i) if i + 1 < args.len() => {
            let dir = args.remove(i + 1);
            args.remove(i);
            PathBuf::from(dir)
        }
        _ => PathBuf::from(std::env::var("HD_SITES").unwrap_or_else(|_| "sites".into())),
    };
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words[..] {
        ["list"] => {
            for name in prepare::scenarios(&sites)? {
                let s = hd_sim::Scenario::read(&sites, &name)?;
                println!("{name:28} {} / {}", s.title.ja, s.title.en);
            }
            Ok(())
        }
        ["prepare"] => prepare::scenarios(&sites)?.iter().try_for_each(|n| prepare::prepare(&sites, n)),
        ["prepare", name] => prepare::prepare(&sites, name),
        ["pace", name] => pace(&sites, name),
        ["board", name] => board(&sites, name, 0.0),
        ["board", name, seconds] => board(&sites, name, seconds.parse()?),
        ["truth", name] => truth(&sites, name, 0.0),
        ["truth", name, seconds] => truth(&sites, name, seconds.parse()?),
        ["demo", name] => demo(&sites, name),
        ["trace", name, unit, seconds] => trace(&sites, name, unit, seconds.parse()?),
        _ => {
            println!("{HELP}");
            Ok(())
        }
    }
}

fn pace(sites: &std::path::Path, name: &str) -> Result<(), Fault> {
    let clock = Instant::now();
    let mut sim = Sim::open(sites, name)?;
    println!("loaded in {:.2} s: {} fixed parts, {} bodies", clock.elapsed().as_secs_f64(), sim.world.fixed().len(), sim.world.bodies.len());
    let (seconds, mut worst) = (20.0, 0.0_f64);
    let clock = Instant::now();
    for _ in 0..(seconds / hd_sim::DT) as usize {
        let step = Instant::now();
        sim.step();
        worst = worst.max(step.elapsed().as_secs_f64());
    }
    let spent = clock.elapsed().as_secs_f64();
    println!("{seconds} s simulated in {spent:.2} s: {:.1} times real time, worst step {:.1} ms", seconds / spent, worst * 1e3);
    Ok(())
}

fn board(sites: &std::path::Path, name: &str, seconds: f64) -> Result<(), Fault> {
    let mut sim = Sim::open(sites, name)?;
    sim.run(seconds);
    println!("{}", serde_json::to_string_pretty(&Board::of(&sim))?);
    Ok(())
}

fn truth(sites: &std::path::Path, name: &str, seconds: f64) -> Result<(), Fault> {
    let mut sim = Sim::open(sites, name)?;
    sim.run(seconds);
    let row = |who: &str, p: hd_sim::physics::Vec3| {
        let ground = sim.site.now.height(p.x, p.y);
        let water = sim.water.as_ref().and_then(|w| w.at(p.truncate())).map_or("dry".into(), |h| format!("{:.2} m deep to {:.2}, {:.2} m/s towards {:.0}", h.depth, h.level, h.flow.length(), hd_sim::view::compass(h.flow.y.atan2(h.flow.x))));
        println!("{who:10} ({:7.1}, {:7.1}, {:5.2})  {:5.2} above ground  {water}", p.x, p.y, p.z, p.z - ground);
    };
    sim.people.iter().for_each(|p| row(&p.spec.id, p.at));
    sim.units.iter().for_each(|u| row(&u.id, u.frame(&sim.world).p));
    sim.crews.iter().for_each(|c| row(&c.id, c.at));
    Ok(())
}

fn trace(sites: &std::path::Path, name: &str, unit: &str, seconds: f64) -> Result<(), Fault> {
    let mut coach = hd_coach::Coach::new(name).ok_or_else(|| format!("no demonstration of {name}"))?;
    let mut sim = Sim::open(sites, name)?;
    let k = sim.unit(unit).ok_or_else(|| format!("no unit {unit}"))?;
    while sim.time < seconds && !sim.over {
        let until = (sim.time + 5.0).min(seconds);
        coach.play(&mut sim, until);
        let b = Board::of(&sim);
        let u = &b.units[k];
        let goal = u.route.first().map_or("-".into(), |p| format!("({:.0}, {:.0}, {:.0})", p.x, p.y, p.z));
        println!(
            "{:6.1}  ({:6.1}, {:6.1}, {:5.1}) facing {:3.0}, {:4.1} m/s, height {:4.1}, {:?}{:?} to {goal}, battery {:.0} %, link {:.2} {:.2}, {:?}",
            b.time, u.at.x, u.at.y, u.at.z, u.heading, u.speed, u.height, u.mode, u.course, u.charge * 100.0, u.video, u.control, u.harm
        );
    }
    Ok(())
}

fn demo(sites: &std::path::Path, name: &str) -> Result<(), Fault> {
    let mut coach = hd_coach::Coach::new(name).ok_or_else(|| format!("no demonstration of {name}"))?;
    let mut sim = Sim::open(sites, name)?;
    let clock = Instant::now();
    coach.play(&mut sim, 3600.0);
    let mut refused = coach.refused.iter().peekable();
    for e in &sim.log.entries {
        while let Some((time, why)) = refused.next_if(|r| r.0 <= e.time) {
            println!("{time:7.1}  refused {why}");
        }
        let at = e.at.map_or(String::new(), |p| format!("({:.0}, {:.0})", p.x, p.y));
        println!("{:7.1}  {at:14} {}", e.time, serde_json::to_string(&e.fact)?);
    }
    for p in &sim.people {
        println!("{:8} {:?}, vitality {:.2} of {:.2}", p.spec.id, p.stage, p.vitality, p.spec.vitality);
    }
    println!("{:?}\n{:.0} s played in {:.1} s", sim.score(), sim.time, clock.elapsed().as_secs_f64());
    Ok(())
}
