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
    /// A parcel hit the ground too hard to be of use.
    Burst {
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
    /// Where every point that is missing went, dearest first.
    pub losses: Vec<Loss>,
}

/// People brought out in good health; what the command post knows; nobody harmed; all of it by the book.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Part {
    Lives,
    Information,
    Safety,
    Procedure,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Loss {
    pub part: Part,
    pub what: &'static str,
    pub count: usize,
    pub points: f64,
}

/// Charge below which nobody should have landed.
pub const EMPTY: f64 = 0.12;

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
            Self::Landed { charge, .. } if *charge < EMPTY => ("landed_empty", 3.0),
            Self::PropellerLost { .. } => ("propeller_lost", 2.0),
            Self::Downwash { .. } => ("downwash", 2.0),
            _ => return None,
        })
    }
}

/// What was dangerous, each kind once.
fn dangers(log: &Log) -> Vec<Loss> {
    let mut out: Vec<Loss> = Vec::new();
    for (what, points) in log.entries.iter().filter_map(|e| e.fact.cost()) {
        match out.iter_mut().find(|l| l.what == what) {
            Some(l) => (l.count, l.points) = (l.count + 1, l.points + points),
            None => out.push(Loss { part: Part::Safety, what, count: 1, points }),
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

/// How far help has come for somebody.
fn came(p: &Fate) -> f64 {
    match p.stage {
        Stage::Safe => 1.0,
        Stage::Extracting => 0.7,
        Stage::Supported => 0.5,
        Stage::Contacted => 0.4,
        Stage::Located => 0.25,
        Stage::Suspected => 0.1,
        Stage::Unknown => 0.0,
    }
}

/// What the strength somebody has lost since the beginning takes away from that.
fn weaker(p: &Fate) -> f64 {
    0.45 * (1.0 - (p.vitality / p.start).min(1.0))
}

/// Every part starts out full, and whatever is missing has a reason.
pub fn score(log: &Log, people: &[Fate], coverage: &[f64], perils: Perils) -> Score {
    use Part::{Information, Lives, Procedure, Safety};
    let all = people.len().max(1) as f64;
    let (found, missed): (Vec<&Fate>, Vec<&Fate>) = people.iter().partition(|p| p.stage >= Stage::Located);
    let gone = missed.len() as f64 / all;
    let lacking = |had: usize| found.len().saturating_sub(had);
    let never = |pick: fn(&Fact) -> bool| log.count(pick) == 0;
    let mut losses = dangers(log);
    let mut lose = |part: Part, what: &'static str, count: usize, points: f64| {
        if count > 0 && points > 0.0 {
            losses.push(Loss { part, what, count, points });
        }
    };

    // Whoever stays in the tent harms nobody either and makes no mistakes: a person who is missed costs their share of everything.
    lose(Lives, "missed", missed.len(), 40.0 / all * missed.iter().map(|p| 1.0 - came(p) * (1.0 - weaker(p))).sum::<f64>());
    lose(Information, "missed", missed.len(), 12.0 * gone);
    lose(Safety, "missed", missed.len(), 25.0 * gone);
    lose(Procedure, "missed", missed.len(), 15.0 * gone);

    lose(Lives, "left_behind", found.iter().filter(|p| p.stage < Stage::Safe).count(), 40.0 / all * found.iter().map(|p| 1.0 - came(p)).sum::<f64>());
    lose(Lives, "weakened", found.iter().filter(|p| weaker(p) > 0.0).count(), 40.0 / all * found.iter().map(|p| came(p) * weaker(p)).sum::<f64>());

    // With everybody found there is nothing left to search for.
    let unseen = coverage.iter().map(|c| 1.0 - c).sum::<f64>() / coverage.len().max(1) as f64;
    let placed = lacking(log.count(|f| matches!(f, Fact::Marked { mark: Mark::Person, hit: true, error: Some(e), .. } if *e < 4.0)));
    let sorted = lacking(log.count(|f| matches!(f, Fact::Triaged { right: true, .. })));
    let wrong = log.count(|f| matches!(f, Fact::Marked { mark: Mark::Person, hit: false, .. }));
    lose(Information, "unseen", missed.len().min(1), 8.0 * unseen);
    lose(Information, "misplaced", placed, 8.0 / all * placed as f64);
    lose(Information, "unsorted", sorted, 4.0 / all * sorted as f64);
    lose(Information, "false_report", wrong, 2.0 * wrong as f64);

    let (flights, rash) = (log.count(|f| matches!(f, Fact::TookOff { .. })), log.count(|f| matches!(f, Fact::TookOff { checked: false, .. })));
    let deaf = people.iter().any(|p| p.knocks) && never(|f| matches!(f, Fact::Quiet { .. } | Fact::Heard { .. }));
    let danger = 3.0 / (perils.leaks as usize + perils.blaze as usize).max(1) as f64;
    let silent = lacking(people.iter().filter(|p| p.stage >= Stage::Contacted).count());
    lose(Procedure, "unchecked", rash, (1.0 - gone) * 5.0 * rash as f64 / flights.max(1) as f64);
    lose(Procedure, "not_listened", deaf as usize, (1.0 - gone) * 3.0);
    lose(Procedure, "not_sniffed", (perils.leaks && never(|f| matches!(f, Fact::Gas { .. }))) as usize, (1.0 - gone) * danger);
    lose(Procedure, "not_sized_up", (perils.blaze && never(|f| matches!(f, Fact::SizedUp { .. }))) as usize, (1.0 - gone) * danger);
    lose(Procedure, "not_talked", silent, 4.0 / all * silent as f64);

    losses.sort_by(|a, b| b.points.total_cmp(&a.points));
    let left = |part: Part, full: f64| (full - losses.iter().filter(|l| l.part == part).map(|l| l.points).sum::<f64>()).max(0.0);
    let (lives, information, safety, procedure) = (left(Lives, 40.0), left(Information, 20.0), left(Safety, 25.0), left(Procedure, 15.0));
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

    /// After a mission in which everything goes wrong once, the losses account for all that is missing.
    #[test]
    fn every_missing_point_has_a_reason() {
        let mut log = Log::default();
        let facts = [
            Fact::TookOff { unit: "tobi".into(), checked: false },
            Fact::Marked { report: 0, mark: Mark::Person, hit: false, error: Some(30.0) },
            Fact::Marked { report: 1, mark: Mark::Person, hit: true, error: Some(1.0) },
            Fact::Downwash { unit: "tobi".into(), person: "somebody".into() },
        ];
        facts.into_iter().enumerate().for_each(|(i, f)| log.add(i as f64, None, f));
        let people = [Fate { vitality: 0.5, ..fate(Stage::Safe) }, fate(Stage::Located), Fate { knocks: true, ..fate(Stage::Unknown) }];
        let s = score(&log, &people, &[0.5, 1.0], Perils { leaks: true, blaze: true });
        let lost = s.losses.iter().map(|l| l.points).sum::<f64>();
        assert!((s.total + lost - 100.0).abs() < 1e-9, "{s:?}");
        let reasons = [
            "missed",
            "left_behind",
            "weakened",
            "unseen",
            "misplaced",
            "unsorted",
            "false_report",
            "downwash",
            "unchecked",
            "not_listened",
            "not_sniffed",
            "not_sized_up",
            "not_talked",
        ];
        assert!(reasons.iter().all(|r| s.losses.iter().any(|l| l.what == *r)), "{s:?}");
    }
}
