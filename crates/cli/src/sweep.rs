//! The same mission in many winds: how reliably does it work out?

use hd_coach::Coach;
use hd_sim::people::Stage;
use hd_sim::site::Fault;
use hd_sim::{Scenario, Sim};
use rayon::prelude::*;
use std::path::Path;

struct Run {
    seed: u64,
    time: f64,
    total: f64,
    safe: usize,
    people: usize,
    /// What went wrong, in the words of the log.
    marred: Vec<String>,
}

/// Lets the coach play the mission once per seed, on as many threads as rayon has (`RAYON_NUM_THREADS`).
pub fn sweep(sites: &Path, name: &str, runs: u64) -> Result<(), Fault> {
    let scenario = Scenario::read(sites, name)?;
    let mut all = (0..runs)
        .into_par_iter()
        .map(|i| {
            let mut varied = scenario.clone();
            varied.seed = scenario.seed + i;
            play(Sim::build(sites, varied).map_err(|e| e.to_string())?)
        })
        .collect::<Result<Vec<_>, String>>()?;
    all.sort_by_key(|r| r.seed);
    for r in &all {
        println!("seed {:4}  {:6.2} points  {}/{} safe  {:5.0} s  {}", r.seed, r.total, r.safe, r.people, r.time, r.marred.join(", "));
    }
    let whole = all.iter().filter(|r| r.safe == r.people && r.marred.is_empty()).count();
    let mean = all.iter().map(|r| r.total).sum::<f64>() / all.len().max(1) as f64;
    let worst = all.iter().map(|r| r.total).fold(f64::INFINITY, f64::min);
    println!("{whole} of {} runs flawless, {mean:.2} points on average, {worst:.2} at worst", all.len());
    Ok(())
}

fn play(mut sim: Sim) -> Result<Run, String> {
    let mut coach = Coach::default();
    coach.play(&mut sim, 7200.0);
    let score = sim.score();
    Ok(Run {
        seed: sim.scenario.seed,
        time: sim.time,
        total: score.total,
        safe: sim.people.iter().filter(|p| p.stage == Stage::Safe).count(),
        people: sim.people.len(),
        marred: score.losses.iter().map(|l| format!("{} x{}", l.what, l.count)).collect(),
    })
}
