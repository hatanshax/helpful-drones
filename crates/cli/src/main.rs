//! `drones`: the headless side of Helpful Drones.

mod prepare;
mod sweep;
mod varied;

use hd_coach::{Careless, Coach, Novice, Operator};
use hd_link::Source;
use hd_sim::people::Stage;
use hd_sim::site::Fault;
use hd_sim::view::Board;
use hd_sim::{Scenario, Sim};
use std::path::PathBuf;
use std::time::Instant;
use varied::Varied;

const HELP: &str = "drones <command> [--sites DIR] [--coach | --novice | --alone] [--careless] [--varied]

  list                      sites and their scenarios
  prepare [SITE/SCENARIO]   work out collapses, floods and smoke ahead of time (all when omitted)
  serve [[HOST:]PORT] [--leashed]
                            let programs play over the network, at 4810 for this computer alone if not given; leashed, it
                            ends when its input is closed, as with whoever has started it
  pace SITE/SCENARIO        measure how long a simulated second takes
  board SITE/SCENARIO [S]   print the operator's board after S seconds as JSON
  truth SITE/SCENARIO [S]   list where everyone really is, for scenario authors
  near SITE/SCENARIO X Y [S]  list what stands within three metres of a place, and the water there
  demo SITE/SCENARIO [SEED] play the mission and print what happened
  sweep [SITE/SCENARIO] N [FROM]
                            play it, or each of them, N times in other gusts, and print what went wrong; an error if anybody
                            was left behind
  trace SITE/SCENARIO UNIT S [SEED [FROM EVERY]]
                            as demo, but print where one vehicle is up to S, every five seconds or as given

Places are in DIR, else in HD_SITES, else in `sites`, here or beside the program.
The coach plays by the book. The novice has one pair of hands, takes their time, and does nothing but the next step; alone, nobody
at the command post sorts people and sends crews for them. A sweep is played by all three unless one is named. Careless, they keep doing
something thoughtless on top of that. Varied, a mission has other people, vehicles, crews and weather, for every seed its own.";

/// Who plays what.
#[derive(Clone, Copy)]
pub struct Cast {
    /// One alone, or if nobody is named the coach, and in a sweep everybody who can.
    player: Option<Player>,
    careless: bool,
    varied: bool,
}

/// Who plays.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Player {
    Coach,
    Novice,
    Alone,
}

impl Player {
    /// Everybody who can play it: a test is steered by hand, and the novice only takes the steps suggested.
    fn of(scenario: &Scenario) -> &'static [Self] {
        if scenario.exam.is_some() { &[Self::Coach] } else { &[Self::Coach, Self::Novice, Self::Alone] }
    }

    fn sit(self, sim: &Sim, careless: bool) -> Result<Box<dyn Operator>, String> {
        if !Self::of(&sim.scenario).contains(&self) || careless && sim.scenario.exam.is_some() {
            return Err(format!("{self:?} cannot take a test{}", if careless { " like that" } else { "" }));
        }
        let seed = sim.scenario.seed;
        let player: Box<dyn Operator> = match self {
            Self::Coach => Box::new(Coach::default()),
            Self::Novice => Box::new(Novice::new(seed)),
            Self::Alone => Box::new(Novice::alone(seed)),
        };
        Ok(if careless { Box::new(Careless::new(player, seed)) } else { player })
    }
}

fn main() -> Result<(), Fault> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let sites = match args.iter().position(|a| a == "--sites") {
        Some(i) if i + 1 < args.len() => {
            let dir = args.remove(i + 1);
            args.remove(i);
            PathBuf::from(dir)
        }
        _ => std::env::var_os("HD_SITES").map_or_else(places, PathBuf::from),
    };
    let mut said = |flag: &str| args.iter().position(|a| a == flag).map(|i| args.remove(i)).is_some();
    let player = [("--coach", Player::Coach), ("--novice", Player::Novice), ("--alone", Player::Alone)].into_iter().find(|(flag, _)| said(flag)).map(|(_, p)| p);
    let cast = Cast { player, careless: said("--careless"), varied: said("--varied") };
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words[..] {
        ["list"] => {
            let mut broken = 0;
            for name in Scenario::all(&sites)? {
                match Scenario::read(&sites, &name) {
                    Ok(s) => println!("{name:28} {} / {}", s.title.ja, s.title.en),
                    Err(e) => {
                        broken += 1;
                        eprintln!("{name:28} {e}");
                    }
                }
            }
            if broken > 0 { Err(format!("{broken} cannot be read").into()) } else { Ok(()) }
        }
        ["prepare"] => Scenario::all(&sites)?.iter().try_for_each(|n| prepare::prepare(&sites, n)),
        ["prepare", name] => prepare::prepare(&sites, name),
        ["serve"] => serve(sites, "4810"),
        ["serve", address] => serve(sites, address),
        ["serve", address, "--leashed"] => {
            std::thread::spawn(|| {
                let _ = std::io::copy(&mut std::io::stdin(), &mut std::io::sink());
                std::process::exit(0);
            });
            serve(sites, address)
        }
        ["pace", name] => pace(&sites, name),
        ["board", name] => board(&sites, name, 0.0),
        ["board", name, seconds] => board(&sites, name, seconds.parse()?),
        ["truth", name] => truth(&sites, name, 0.0),
        ["truth", name, seconds] => truth(&sites, name, seconds.parse()?),
        ["near", name, x, y] => near(&sites, name, hd_sim::physics::Vec2::new(x.parse()?, y.parse()?), 0.0),
        ["near", name, x, y, seconds] => near(&sites, name, hd_sim::physics::Vec2::new(x.parse()?, y.parse()?), seconds.parse()?),
        ["demo", name] => demo(&sites, name, None, cast),
        ["demo", name, seed] => demo(&sites, name, Some(seed.parse()?), cast),
        ["sweep", runs] => sweep::sweep(&sites, &Scenario::all(&sites)?, 0..runs.parse()?, cast),
        ["sweep", name, runs] => sweep::sweep(&sites, &[name.into()], 0..runs.parse()?, cast),
        ["sweep", name, runs, first] => {
            let first: u64 = first.parse()?;
            sweep::sweep(&sites, &[name.into()], first..first + runs.parse::<u64>()?, cast)
        }
        ["trace", name, unit, seconds] => trace(&sites, name, unit, None, [0.0, 5.0, seconds.parse()?], cast),
        ["trace", name, unit, seconds, seed] => trace(&sites, name, unit, Some(seed.parse()?), [0.0, 5.0, seconds.parse()?], cast),
        ["trace", name, unit, seconds, seed, from, every] => trace(&sites, name, unit, Some(seed.parse()?), [from.parse()?, every.parse()?, seconds.parse()?], cast),
        _ => {
            println!("{HELP}");
            Ok(())
        }
    }
}

/// Where the places are when nobody says: here, or beside the program, as in the finished game.
fn places() -> PathBuf {
    let here = PathBuf::from("sites");
    let beside = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.join("sites")));
    beside.filter(|b| !here.is_dir() && b.is_dir()).unwrap_or(here)
}

fn serve(sites: PathBuf, address: &str) -> Result<(), Fault> {
    let listener = hd_link::listen(address)?;
    println!("listening on {}", listener.local_addr()?);
    Ok(hd_link::serve(&listener, &Source::Own(sites))?)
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
        let water = sim.water.as_ref().and_then(|w| w.at(p.truncate())).map_or("dry".into(), |h| {
            format!("{:.2} m deep to {:.2}, {:.2} m/s towards {:.0}", h.depth, h.level, h.flow.length(), hd_sim::view::compass(h.flow.y.atan2(h.flow.x)))
        });
        println!("{who:10} ({:7.1}, {:7.1}, {:5.2})  {:5.2} above ground  {water}", p.x, p.y, p.z, p.z - ground);
    };
    sim.people.iter().for_each(|p| row(&p.spec.id, p.at));
    sim.units.iter().for_each(|u| row(&u.id, u.frame(&sim.world).p));
    sim.crews.iter().for_each(|c| row(&c.id, c.at));
    Ok(())
}

fn near(sites: &std::path::Path, name: &str, at: hd_sim::physics::Vec2, seconds: f64) -> Result<(), Fault> {
    let mut sim = Sim::open(sites, name)?;
    sim.run(seconds);
    let ground = sim.site.now.height(at.x, at.y);
    let around = hd_sim::physics::Aabb { min: (at - 3.0).extend(ground - 1.0), max: (at + 3.0).extend(ground + 12.0) };
    println!("ground at {ground:.2}, {:.2} before", sim.site.before.height(at.x, at.y));
    if let Some(w) = sim.water.as_ref().and_then(|w| w.at(at)) {
        println!("water at {:.2}, {:.2} deep, running {:.2} m/s towards {:.0}°", w.level, w.depth, w.flow.length(), w.flow.x.atan2(w.flow.y).to_degrees().rem_euclid(360.0));
    }
    let row = |kind: &str, b: hd_sim::physics::Aabb, surface: u8, layer: u32| {
        let what = format!("{:?}", hd_sim::Surface::of(surface));
        println!(
            "{kind} {what:8} x {:7.2} to {:7.2}, y {:7.2} to {:7.2}, {:5.2} to {:5.2} above ground, layer {layer}",
            b.min.x,
            b.max.x,
            b.min.y,
            b.max.y,
            b.min.z - ground,
            b.max.z - ground
        );
    };
    for i in sim.world.fixed_near(&around) {
        let f = &sim.world.fixed()[i];
        row("fixed", f.hull.aabb(&f.pose), f.material.surface, f.layer);
    }
    for b in &sim.world.bodies {
        for c in &b.colliders {
            let bounds = c.hull.aabb(&b.pose.then(&c.local));
            if bounds.overlaps(&around) {
                row("loose", bounds, c.material.surface, b.layer);
            }
        }
    }
    Ok(())
}

/// The scenario, in other gusts when a seed is given, and whoever plays it.
fn open(sites: &std::path::Path, name: &str, seed: Option<u64>, cast: Cast) -> Result<(Sim, Box<dyn Operator>), Fault> {
    let mut scenario = Scenario::read(sites, name)?;
    scenario.seed = seed.unwrap_or(scenario.seed);
    if cast.varied {
        scenario = Varied::of(sites, &scenario)?.make(scenario.seed);
    }
    let sim = Sim::build(sites, scenario)?;
    let player = cast.player.unwrap_or(Player::Coach).sit(&sim, cast.careless)?;
    Ok((sim, player))
}

fn trace(sites: &std::path::Path, name: &str, unit: &str, seed: Option<u64>, [from, every, seconds]: [f64; 3], cast: Cast) -> Result<(), Fault> {
    let (mut sim, mut player) = open(sites, name, seed, cast)?;
    let k = sim.unit(unit).ok_or_else(|| format!("no unit {unit}"))?;
    player.play(&mut sim, from);
    while sim.time < seconds && !sim.over {
        let until = (sim.time + every).min(seconds);
        player.play(&mut sim, until);
        let b = Board::of(&sim);
        let u = &b.units[k];
        let goal = u.route.first().map_or("-".into(), |p| format!("({:.1}, {:.1}, {:.1})", p.x, p.y, p.z));
        let real = sim.units[k].frame(&sim.world);
        let met: Vec<String> = sim.world.touches().filter(|t| t.body == sim.units[k].body()).map(|t| format!("{:?} {:.0}", hd_sim::Surface::of(t.surface), t.force)).collect();
        let machine = match &sim.units[k].craft {
            hd_sim::unit::Craft::Sea(c) => {
                let flow = sim.water.as_ref().and_then(|w| w.at(real.p.truncate())).map_or(hd_sim::physics::Vec2::ZERO, |w| w.flow);
                let wind = sim.air.at(real.p + hd_sim::physics::Vec3::Z * 0.5, 0.5, 1.0);
                format!("jets {:4.1} {:4.1} current ({:4.1}, {:4.1}) wind ({:4.1}, {:4.1}) touching {met:?}", c.jets[0], c.jets[1], flow.x, flow.y, wind.x, wind.y)
            }
            hd_sim::unit::Craft::Ground(c) => format!("belts {:4.1} {:4.1} touching {met:?}", c.belts[0], c.belts[1]),
            hd_sim::unit::Craft::Air(_) => String::new(),
        };
        let now = player.advice(k).map_or("-".into(), |a| format!("{:?} {}", a.step, a.person.as_ref().or(a.place.as_ref()).map_or("", String::as_str)));
        println!(
            "{:6.1}  {now:16} {machine} ({:6.1}, {:6.1}, {:5.1}) really ({:6.1}, {:6.1}, {:5.1}) nose {:4.2} up {:4.2} facing {:3.0}, {:4.1} m/s, height {:4.1}, {:?}{:?} to {goal}, battery {:.0} %, link {:.2} {:.2}, noise {:.0} dB, hears {:?}, {:?}",
            b.time,
            u.at.x,
            u.at.y,
            u.at.z,
            real.p.x,
            real.p.y,
            real.p.z,
            (real.q * hd_sim::physics::Vec3::X).z,
            (real.q * hd_sim::physics::Vec3::Z).z,
            u.heading,
            u.speed,
            u.height,
            u.mode,
            u.course,
            u.charge * 100.0,
            u.video,
            u.control,
            u.noise,
            u.hearing.map(|h| h.margin.round()),
            u.harm
        );
    }
    Ok(())
}

fn demo(sites: &std::path::Path, name: &str, seed: Option<u64>, cast: Cast) -> Result<(), Fault> {
    let (mut sim, mut player) = open(sites, name, seed, cast)?;
    let clock = Instant::now();
    player.play(&mut sim, 3600.0);
    let mut notes = player.notes().iter().peekable();
    for e in &sim.log.entries {
        while let Some((time, note)) = notes.next_if(|r| r.0 <= e.time) {
            println!("{time:7.1}      {note}");
        }
        let at = e.at.map_or(String::new(), |p| format!("({:.0}, {:.0})", p.x, p.y));
        println!("{:7.1}  {at:14} {}", e.time, serde_json::to_string(&e.fact)?);
    }
    for p in &sim.people {
        let left = if p.stage < Stage::Safe { format!(", {:?} at ({:.0}, {:.0}, {:.0})", p.posture, p.at.x, p.at.y, p.at.z) } else { String::new() };
        println!("{:8} {:?}, vitality {:.2} of {:.2}{left}", p.spec.id, p.stage, p.vitality, p.spec.vitality);
    }
    match &sim.trial {
        Some(t) => println!("{:?} with {:.0} marks", t.verdict, t.marks),
        None => println!("{:?}", sim.score()),
    }
    println!("{:.0} s played in {:.1} s", sim.time, clock.elapsed().as_secs_f64());
    Ok(())
}
