//! The same mission in many winds: how reliably does it work out?

use crate::Player;
use hd_sim::exam::Verdict;
use hd_sim::log::Part;
use hd_sim::people::Stage;
use hd_sim::physics::Vec3;
use hd_sim::site::Fault;
use hd_sim::{Scenario, Sim};
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::path::Path;

struct Run {
    seed: u64,
    time: f64,
    total: f64,
    safe: usize,
    people: usize,
    /// What was dangerous or against the book, and how often; in a test, what the examiner marked.
    marred: BTreeMap<String, usize>,
    good: bool,
    /// How far any vehicle leaned at worst, degrees.
    lean: Vec<(String, f64)>,
}

/// Has the mission played once per seed, on as many threads as rayon has (`RAYON_NUM_THREADS`).
pub fn sweep(sites: &Path, name: &str, first: u64, runs: u64, who: Player) -> Result<(), Fault> {
    let scenario = Scenario::read(sites, name)?;
    let mut all = (0..runs)
        .into_par_iter()
        .map(|i| {
            let mut varied = scenario.clone();
            varied.seed = scenario.seed + first + i;
            play(Sim::build(sites, varied).map_err(|e| e.to_string())?, who)
        })
        .collect::<Result<Vec<_>, String>>()?;
    all.sort_by_key(|r| r.seed);
    for r in &all {
        let lean: Vec<String> = r.lean.iter().map(|(id, l)| format!("{id} {l:.0}°")).collect();
        let marred: Vec<String> = r.marred.iter().map(|(what, n)| format!("{what} x{n}")).collect();
        println!("seed {:4}  {:6.2} points  {}/{} safe  {:5.0} s  {}  {}", r.seed, r.total, r.safe, r.people, r.time, lean.join(" "), marred.join(", "));
    }
    let good = all.iter().filter(|r| r.good).count();
    let mean = all.iter().map(|r| r.total).sum::<f64>() / all.len().max(1) as f64;
    let worst = all.iter().map(|r| r.total).fold(f64::INFINITY, f64::min);
    let word = if scenario.exam.is_some() { "passed" } else { "flawless" };
    println!("{good} of {} runs {word}, {mean:.2} points on average, {worst:.2} at worst", all.len());
    Ok(())
}

fn play(mut sim: Sim, who: Player) -> Result<Run, String> {
    let mut player = who.sit(sim.scenario.seed);
    let mut lean: Vec<(String, f64)> = sim.units.iter().map(|u| (u.id.clone(), 0.0)).collect();
    while !sim.over && sim.time < 7200.0 {
        let next = sim.time + 0.4;
        player.play(&mut sim, next);
        for (u, most) in sim.units.iter().zip(&mut lean) {
            most.1 = most.1.max((u.frame(&sim.world).q * Vec3::Z).z.clamp(-1.0, 1.0).acos().to_degrees());
        }
    }
    let score = sim.score();
    let safe = sim.people.iter().filter(|p| p.stage == Stage::Safe).count();
    let mut marred = BTreeMap::new();
    let (total, good) = match &sim.trial {
        Some(t) => {
            t.faults.iter().for_each(|f| *marred.entry(format!("{f:?}")).or_default() += 1);
            (t.marks, t.verdict == Some(Verdict::Passed))
        }
        None => {
            marred.extend(score.losses.iter().filter(|l| matches!(l.part, Part::Safety | Part::Procedure)).map(|l| (l.what.to_owned(), l.count)));
            (score.total, safe == sim.people.len() && marred.is_empty())
        }
    };
    Ok(Run { seed: sim.scenario.seed, time: sim.time, total, safe, people: sim.people.len(), marred, good, lean })
}
