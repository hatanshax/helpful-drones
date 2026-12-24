//! What happened, as facts. Scores and lessons are derived from these; wording is left to the display.

use crate::exam::{Fault, Verdict};
use crate::people::{Stage, Tag};
use crate::site::Text;
use crate::unit::{Harm, Item, Why};
use hd_physics::Vec2;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mark {
    Person,
    Hazard,
    Blocked,
    Clear,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "what", rename_all = "snake_case")]
pub enum Fact {
    Started,
    Checked {
        unit: String,
    },
    TookOff {
        unit: String,
        checked: bool,
    },
    Landed {
        unit: String,
        charge: f64,
    },
    Harmed {
        unit: String,
        harm: Harm,
    },
    PropellerLost {
        unit: String,
    },
    LinkLost {
        unit: String,
    },
    LinkBack {
        unit: String,
    },
    Returning {
        unit: String,
        why: Why,
    },
    /// `error` is the distance to the nearest person, for a report of a person.
    Marked {
        report: usize,
        mark: Mark,
        hit: bool,
        error: Option<f64>,
    },
    Progress {
        person: String,
        stage: Stage,
    },
    Spoke {
        person: String,
        line: Text,
    },
    Heard {
        unit: String,
    },
    Supplied {
        person: String,
        item: Item,
    },
    Triaged {
        person: String,
        tag: Tag,
        right: bool,
    },
    Sent {
        crew: String,
        report: usize,
    },
    NothingThere {
        crew: String,
        report: usize,
    },
    Freed {
        person: String,
    },
    HandedOver {
        person: String,
        vitality: f64,
    },
    Faded {
        person: String,
    },
    ShakeWarning {
        seconds: f64,
    },
    Shaken,
    CrewHurt {
        crew: String,
    },
    /// With whom it comes for first, if that is known.
    HelicopterDue {
        seconds: f64,
        person: Option<String>,
    },
    HelicopterGone,
    Conflict {
        unit: String,
    },
    Downwash {
        unit: String,
        person: String,
    },
    JetNear {
        unit: String,
        person: String,
    },
    Bumped {
        unit: String,
        person: String,
    },
    /// Thrown out of the boat.
    Overboard {
        unit: String,
        person: String,
    },
    Gas {
        unit: String,
    },
    /// A crew noticed gas nobody had found yet, and has turned round.
    GasMet {
        crew: String,
    },
    /// A crew walked into gas that had been reported.
    GasIgnored {
        crew: String,
    },
    ValveShut {
        crew: String,
    },
    /// One part of a test is done, with this many marks left.
    PartDone {
        title: Text,
        marks: f64,
    },
    Searched {
        sector: usize,
    },
    /// In vain: somebody is still missing.
    SearchAgain {
        sector: usize,
    },
    Quiet {
        seconds: f64,
    },
    /// All sides of a burning building have been looked at.
    SizedUp {
        unit: String,
    },
    /// A thermal camera shows where it burns.
    FireFound {
        unit: String,
    },
    FireOut,
    Docked {
        fault: Fault,
        points: f64,
    },
    Judged {
        verdict: Verdict,
        marks: f64,
    },
    Note {
        text: Text,
    },
    Over {
        done: bool,
    },
}

#[derive(Clone, Debug, Serialize)]
pub struct Entry {
    pub time: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<Vec2>,
    #[serde(flatten)]
    pub fact: Fact,
}

#[derive(Clone, Debug, Default)]
pub struct Log {
    pub entries: Vec<Entry>,
}

impl Log {
    pub fn add(&mut self, time: f64, at: Option<Vec2>, fact: Fact) {
        self.entries.push(Entry { time, at, fact });
    }
    pub fn count(&self, pick: impl Fn(&Fact) -> bool) -> usize {
        self.entries.iter().filter(|e| pick(&e.fact)).count()
    }
    pub fn first(&self, pick: impl Fn(&Fact) -> bool) -> Option<f64> {
        self.entries.iter().find(|e| pick(&e.fact)).map(|e| e.time)
    }
}

/// Out of 40, 20, 25 and 15.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Score {
    pub lives: f64,
    pub information: f64,
    pub safety: f64,
    pub procedure: f64,
    pub total: f64,
    /// What cost points for safety, dearest first.
    pub losses: Vec<Loss>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Loss {
    pub what: &'static str,
    pub count: usize,
    pub points: f64,
}

impl Fact {
    /// Points this costs for safety, and the name it goes by.
    fn cost(&self) -> Option<(&'static str, f64)> {
        Some(match self {
            Self::CrewHurt { .. } => ("crew_hurt", 10.0),
            Self::Harmed { .. } => ("harmed", 8.0),
            Self::Conflict { .. } => ("conflict", 7.0),
            Self::Bumped { .. } => ("bumped", 5.0),
            Self::Overboard { .. } => ("overboard", 5.0),
            Self::GasIgnored { .. } => ("gas_ignored", 5.0),
            Self::JetNear { .. } => ("jet_near", 3.0),
            Self::Landed { charge, .. } if *charge < 0.12 => ("landed_empty", 3.0),
            Self::PropellerLost { .. } => ("propeller_lost", 2.0),
            Self::Downwash { .. } => ("downwash", 2.0),
            _ => return None,
        })
    }
}

fn losses(log: &Log) -> Vec<Loss> {
    let mut out: Vec<Loss> = Vec::new();
    for (what, points) in log.entries.iter().filter_map(|e| e.fact.cost()) {
        match out.iter_mut().find(|l| l.what == what) {
            Some(l) => (l.count, l.points) = (l.count + 1, l.points + points),
            None => out.push(Loss { what, count: 1, points }),
        }
    }
    out
}

/// What the score needs to know about each person.
pub struct Fate {
    pub id: String,
    pub stage: Stage,
    pub vitality: f64,
    pub start: f64,
    pub knocks: bool,
}

/// Dangers of a place that have to be known before anybody works there.
#[derive(Clone, Copy, Debug, Default)]
pub struct Perils {
    pub leaks: bool,
    pub blaze: bool,
}

pub fn score(log: &Log, people: &[Fate], coverage: &[f64], perils: Perils) -> Score {
    let n = people.len().max(1) as f64;
    let lives = people
        .iter()
        .map(|p| {
            let came = match p.stage {
                Stage::Safe => 1.0,
                Stage::Extracting => 0.7,
                Stage::Supported => 0.5,
                Stage::Contacted => 0.4,
                Stage::Located => 0.25,
                Stage::Suspected => 0.1,
                Stage::Unknown => 0.0,
            };
            came * (0.55 + 0.45 * (p.vitality / p.start).min(1.0))
        })
        .sum::<f64>()
        / n
        * 40.0;

    let good = log.entries.iter().filter(|e| matches!(e.fact, Fact::Marked { hit: true, error: Some(e), .. } if e < 4.0)).count() as f64;
    let wrong = log.count(|f| matches!(f, Fact::Marked { mark: Mark::Person, hit: false, .. })) as f64;
    let sorted = log.count(|f| matches!(f, Fact::Triaged { right: true, .. })) as f64;
    let seen = coverage.iter().sum::<f64>() / coverage.len().max(1) as f64;
    let information = (8.0 * seen + 8.0 * (good / n).min(1.0) + 4.0 * (sorted / n).min(1.0) - 2.0 * wrong).clamp(0.0, 20.0);

    // Whoever stays in the tent harms nobody either: safety and procedure count as far as there was work done.
    let missed = people.iter().filter(|p| p.stage < Stage::Located).count();
    let done = 1.0 - missed as f64 / n;
    let mut losses = losses(log);
    if missed > 0 {
        losses.push(Loss { what: "missed", count: missed, points: 25.0 * (1.0 - done) });
    }
    losses.sort_by(|a, b| b.points.total_cmp(&a.points));
    let safety = (25.0 - losses.iter().map(|l| l.points).sum::<f64>()).max(0.0);

    let flights = log.count(|f| matches!(f, Fact::TookOff { .. }));
    let careful = log.count(|f| matches!(f, Fact::TookOff { checked: true, .. }));
    let ratio = |a: usize, b: usize| if b == 0 { 1.0 } else { a as f64 / b as f64 };
    let knocking = people.iter().any(|p| p.knocks);
    let quiet = !knocking || log.count(|f| matches!(f, Fact::Quiet { .. } | Fact::Heard { .. })) > 0;
    let talked = people.iter().filter(|p| p.stage >= Stage::Contacted).count();
    let sniffed = !perils.leaks || log.count(|f| matches!(f, Fact::Gas { .. })) > 0;
    let sized = !perils.blaze || log.count(|f| matches!(f, Fact::SizedUp { .. })) > 0;
    let kept = 5.0 * ratio(careful, flights) + if quiet { 3.0 } else { 0.0 } + if sniffed && sized { 3.0 } else { 0.0 };
    let procedure = kept * done + 4.0 * talked as f64 / n;
    Score { lives, information, safety, procedure, total: lives + information + safety + procedure, losses }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fate(stage: Stage) -> Fate {
        Fate { id: "somebody".into(), stage, vitality: 1.0, start: 1.0, knocks: false }
    }

    #[test]
    fn staying_in_the_tent_earns_nothing() {
        let idle = score(&Log::default(), &[fate(Stage::Unknown), fate(Stage::Unknown)], &[0.0], Perils::default());
        assert_eq!((idle.total, idle.losses[0].what), (0.0, "missed"));
        let half = score(&Log::default(), &[fate(Stage::Safe), fate(Stage::Unknown)], &[1.0], Perils::default());
        assert_eq!((half.lives, half.safety), (20.0, 12.5));
    }
}
