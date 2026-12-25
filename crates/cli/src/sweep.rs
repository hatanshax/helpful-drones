//! The same mission in many winds: how reliably does it work out?

use crate::varied::Varied;
use crate::{Cast, Player};
use hd_sim::exam::Verdict;
use hd_sim::log::Part;
use hd_sim::people::Stage;
use hd_sim::physics::Vec3;
use hd_sim::site::Fault;
use hd_sim::{Scenario, Sim};
use std::collections::BTreeMap;
use std::ops::Range;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

struct Run {
    seed: u64,
    time: f64,
    total: f64,
    safe: usize,
    people: usize,
    /// What was dangerous or against the book, and how often; in a test, what the examiner marked.
    marred: BTreeMap<String, usize>,
    /// Nobody was left behind; in a test, it was passed.
    held: bool,
    /// How far any vehicle leaned at worst, degrees.
    lean: Vec<(String, f64)>,
}

/// Has each mission played once per seed by everybody who can play it, or by one alone, on as many threads as rayon has
/// (`RAYON_NUM_THREADS`), and prints every run that was not flawless. It fails if anybody was left behind.
pub fn sweep(sites: &Path, names: &[String], seeds: Range<u64>, cast: Cast) -> Result<(), Fault> {
    let (mut failed, mut played) = (0, 0);
    for name in names {
        let scenario = Scenario::read(sites, name)?;
        let varied = cast.varied.then(|| Varied::of(sites, &scenario)).transpose()?;
        for player in Player::of(&scenario).iter().copied().filter(|p| cast.player.is_none_or(|w| w == *p)) {
            let runs = abreast(seeds.clone(), |i| {
                let seed = scenario.seed + i;
                play(sites, varied.as_ref().map_or_else(|| Scenario { seed, ..scenario.clone() }, |v| v.make(seed)), player, cast.careless)
            })?;
            for r in runs.iter().filter(|r| !r.held || !r.marred.is_empty()) {
                println!("{r}");
            }
            let count = runs.len();
            let (flawless, held) = (runs.iter().filter(|r| r.held && r.marred.is_empty()).count(), runs.iter().filter(|r| r.held).count());
            let mean = |of: fn(&Run) -> f64| runs.iter().map(of).sum::<f64>() / count.max(1) as f64;
            let worst = runs.iter().map(|r| r.total).fold(f64::INFINITY, f64::min);
            let word = if scenario.exam.is_some() { "passed" } else { "with everybody safe" };
            println!(
                "{name} {player:?}: {held} of {count} {word}, {flawless} flawless, {:.2} points on average, {worst:.2} at worst, {:.0} s",
                mean(|r| r.total),
                mean(|r| r.time)
            );
            failed += count - held;
            played += count;
        }
    }
    if failed > 0 { Err(format!("{failed} of {played} runs failed").into()) } else { Ok(()) }
}

/// Many runs at a time, each on one thread alone: to share out the work within a run as well would cost more than it brings.
fn abreast<T: Send>(seeds: Range<u64>, run: impl Fn(u64) -> Result<T, String> + Sync) -> Result<Vec<T>, String> {
    let next = AtomicU64::new(seeds.start);
    let work = || {
        let alone = rayon::ThreadPoolBuilder::new().num_threads(1).use_current_thread().build().map_err(|e| e.to_string())?;
        let mine = std::iter::from_fn(|| Some(next.fetch_add(1, Ordering::Relaxed)).filter(|i| *i < seeds.end));
        mine.map(|i| Ok((i, alone.install(|| run(i))?))).collect::<Result<Vec<_>, String>>()
    };
    let parts = std::thread::scope(|s| {
        let all: Vec<_> = (0..rayon::current_num_threads()).map(|_| s.spawn(work)).collect();
        all.into_iter().map(|part| part.join().expect("a run ends")).collect::<Result<Vec<_>, _>>()
    })?;
    let mut all: Vec<(u64, T)> = parts.into_iter().flatten().collect();
    all.sort_by_key(|(i, _)| *i);
    Ok(all.into_iter().map(|(_, run)| run).collect())
}

fn play(sites: &Path, scenario: Scenario, who: Player, careless: bool) -> Result<Run, String> {
    let mut sim = Sim::build(sites, scenario).map_err(|e| e.to_string())?;
    let mut player = who.sit(&sim, careless)?;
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
    let (total, held) = match &sim.trial {
        Some(t) => {
            t.faults.iter().for_each(|f| *marred.entry(format!("{f:?}")).or_default() += 1);
            (t.marks, t.verdict == Some(Verdict::Passed))
        }
        None => {
            marred.extend(score.losses.iter().filter(|l| matches!(l.part, Part::Safety | Part::Procedure)).map(|l| (l.what.to_owned(), l.count)));
            (score.total, safe == sim.people.len())
        }
    };
    Ok(Run { seed: sim.scenario.seed, time: sim.time, total, safe, people: sim.people.len(), marred, held, lean })
}

impl std::fmt::Display for Run {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let lean: Vec<String> = self.lean.iter().map(|(id, l)| format!("{id} {l:.0}°")).collect();
        let marred: Vec<String> = self.marred.iter().map(|(what, n)| format!("{what} x{n}")).collect();
        write!(f, "seed {:4}  {:6.2} points  {}/{} safe  {:5.0} s  {}  {}", self.seed, self.total, self.safe, self.people, self.time, lean.join(" "), marred.join(", "))
    }
}
