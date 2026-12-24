//! The next step by the book for one vehicle: what an instructor beside the operator would say now.
//!
//! A pure function of the board, so it works in every scenario, never knows more than the operator, and can be asked
//! at any moment. An operator who only ever follows it completes a mission; see `tests/missions.rs`.

mod air;
mod ground;
mod picture;
mod place;
mod sea;
mod travel;

use crate::post;
use hd_sim::Refusal;
use hd_sim::order::Order;
use hd_sim::people::Stage;
use hd_sim::physics::Vec3;
use hd_sim::unit::Model;
use hd_sim::view::{Board, PersonView, UnitView};
use place::roofed;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use travel::reopen;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    /// Crews out before the shaking.
    Withdraw,
    /// Down, because a crewed helicopter is coming.
    ClearAir,
    /// Wait for it to leave.
    Grounded,
    /// Fresh batteries and cargo, and waiting for them.
    Service,
    Serviced,
    Check,
    TakeOff,
    GoHome,
    /// Look closer at something that may be a person; report who is in the picture.
    Inspect,
    Report,
    ReportGas,
    /// Take a mark off the map that no longer holds.
    AllClear,
    /// Report where the knocking comes from.
    ReportSound,
    /// Throw a buoy, lower a parcel, after going there.
    Reach,
    Throw,
    Lower,
    /// Go and talk, or look closely; then hear them out.
    Meet,
    Talk,
    Sort,
    Send,
    /// A crew has to close the valve before anybody works there.
    ShutGas,
    /// Look at ground that crews would have to walk on.
    Survey,
    /// Hover above a vehicle that falls silent where it has to go, and pass it on.
    Relay,
    /// Search an area; look at what was missed.
    Search,
    Gap,
    /// Something is in the way: put it on the map and find another way.
    Blocked,
    /// There is no other way: lift the marks and try once more.
    Reopen,
    /// Out of the heat before it does harm, and back when it has cooled.
    CoolOff,
    /// To a collapsed house; everyone quiet.
    Visit,
    Listen,
    /// Once round a building on fire; then its seat by the heat.
    SizeUp,
    FindFire,
    /// The robot with the hose waits outside until that is known, goes where it can hit the fire, water on, water off.
    Stage,
    Advance,
    Douse,
    Shut,
    /// Fetch people by boat, let them climb in, bring them ashore.
    Fetch,
    Alongside,
    Aboard,
    Ashore,
}

#[derive(Clone, Debug, Serialize)]
pub struct Advice {
    pub step: Step,
    /// Whom it is about.
    pub person: Option<String>,
    /// Which area or house.
    pub place: Option<String>,
    /// Where, for a marker in the world.
    pub at: Option<Vec3>,
    /// What doing it takes. Empty when it is under way already or has to be done by hand.
    pub orders: Vec<Order>,
}

impl Advice {
    fn new(step: Step, orders: Vec<Order>) -> Self {
        Self { step, person: None, place: None, at: None, orders }
    }
    fn about(mut self, p: &PersonView) -> Self {
        (self.person, self.at) = (Some(p.id.clone()), Some(p.at));
        self
    }
    fn at(mut self, at: Vec3) -> Self {
        self.at = Some(at);
        self
    }
}

/// How far from where it fell silent a vehicle still needs somebody to pass it on, m.
const SILENCE: f64 = 60.0;
/// Degrees Celsius inside a robot at which it leaves the heat, well before it fails, and below which it may go back in.
const HOT: f64 = 70.0;
const COOL: f64 = 48.0;

/// Seconds for which something is left alone after it could not be done the first time, doubled every time after that
/// as long as there are other things to do: an aircraft always has some, a robot runs out of them.
fn shelf(model: Model, times: i32) -> f64 {
    45.0 * 2_f64.powi(times.min(if matches!(model, Model::Hexa | Model::Quad) { 4 } else { 1 }))
}

/// Seconds after which something that has not worked out makes way for the next best thing.
fn patience(step: Step, model: Model) -> f64 {
    match (step, model) {
        // Whoever lies under rubble does not hear an aircraft.
        (Step::Meet, Model::Hexa | Model::Quad) => 75.0,
        (Step::Meet, _) => 150.0,
        // As long as somebody answers, more is said well before that.
        (Step::Talk, _) => 60.0,
        // Something hides it from here: from another side, later.
        (Step::Inspect, _) => 90.0,
        (Step::Alongside | Step::Aboard, _) => 75.0,
        (Step::Listen, _) => 60.0,
        (Step::Visit, _) => 240.0,
        (Step::SizeUp, _) => 150.0,
        (Step::FindFire, _) => 60.0,
        // Whatever keeps the other one there, it is not the link.
        (Step::Relay, _) => 180.0,
        _ => f64::INFINITY,
    }
}

/// What a vehicle was last told to deal with, and since when.
struct Task {
    step: Step,
    what: String,
    since: f64,
}

/// Gives advice, and remembers what did not work out, so that the next best thing is proposed instead.
#[derive(Default)]
pub struct Guide {
    /// Until when a vehicle leaves a person or place alone, and how often it had to.
    shelved: HashMap<(usize, String), (f64, i32)>,
    tasks: HashMap<usize, Task>,
    /// Robots that have to cool down.
    hot: HashSet<usize>,
    /// Where vehicles on the ground and the water have fallen silent.
    silent: HashMap<usize, Vec3>,
}

/// A vehicle that needs somebody above to pass it on, where, and the bearings from which that place is hidden.
struct Mute<'a> {
    unit: &'a UnitView,
    at: Vec3,
    hidden: &'a [f64],
}

impl Guide {
    /// The next step for vehicle `k`, or `None` when it is busy with the right thing or there is nothing to do.
    /// `assisted` leaves sorting and crews to the command post.
    pub fn next(&mut self, b: &Board, k: usize, assisted: bool) -> Option<Advice> {
        self.listen(b);
        let u = b.units.get(k).filter(|_| !b.over)?;
        if u.harm.is_some() || u.remote {
            return None;
        }
        if !assisted && let Some(a) = command(b) {
            return Some(a);
        }
        // It hears nothing: whoever has only two hands turns to the others.
        if u.control <= 0.0 {
            return None;
        }
        if u.model == Model::Crawler && self.heated(k, u) {
            return Some(ground::cool(b, u));
        }
        if self.tasks.get(&k).is_some_and(|t| t.step == Step::Meet && b.people.iter().any(|p| p.id == t.what && ground::vacant(u, p))) {
            self.shelve(b.time, k, u.model);
        }
        let skip = |what: &str| self.shelved.get(&(k, what.to_owned())).is_some_and(|(until, _)| *until > b.time);
        let advice = match u.model {
            Model::Hexa | Model::Quad => air::next(b, u, &skip, &self.mute(b)),
            Model::Crawler => ground::next(b, u, &skip).or_else(|| reopen(b, u).filter(|_| self.shelved.iter().any(|((i, _), (until, _))| *i == k && *until > b.time))),
            Model::Boat => sea::next(b, u, &skip),
        }?;
        if advice.step == Step::Reopen {
            // What was out of reach is worth another try at once.
            self.shelved.iter_mut().filter(|((i, _), _)| *i == k).for_each(|(_, (until, _))| *until = until.min(b.time + 2.0));
        }
        self.watch(b.time, k, u.model, &advice);
        Some(advice)
    }

    /// What a vehicle was last told to deal with, for as long as that is undone: where, and from which bearings it is hidden.
    fn goal<'a>(&self, b: &'a Board, k: usize) -> Option<(Vec3, &'a [f64])> {
        let what = &self.tasks.get(&k)?.what;
        let person = b.people.iter().find(|p| p.id == *what && p.stage < Stage::Extracting).map(|p| (p.at, &p.hidden[..]));
        person.or_else(|| b.ruins.iter().find(|r| r.id == *what && !r.listened).map(|r| (r.at.extend(b.units[k].at.z), &[][..])))
    }

    /// Notices where vehicles fall silent, and forgets it when they have nothing more to do there.
    fn listen(&mut self, b: &Board) {
        for (k, o) in b.units.iter().enumerate().filter(|(_, o)| o.course.is_some()) {
            let near = |at: &Vec3, p: Vec3| (p - *at).truncate().length() < SILENCE;
            if o.harm.is_none() && o.control <= 0.0 {
                self.silent.entry(k).or_insert(o.at);
            } else if self.silent.get(&k).is_some_and(|at| o.harm.is_some() || !near(at, o.at) && self.goal(b, k).is_none_or(|(p, _)| !near(at, p))) {
                self.silent.remove(&k);
            }
        }
    }

    /// Vehicles that need somebody above them. Under a roof nobody can help.
    fn mute<'a>(&self, b: &'a Board) -> Vec<Mute<'a>> {
        let mut out: Vec<Mute> = self
            .silent
            .iter()
            .map(|(k, at)| {
                let (at, hidden) = self.goal(b, *k).filter(|(p, _)| (*p - *at).truncate().length() < SILENCE).unwrap_or((*at, &[]));
                Mute { unit: &b.units[*k], at, hidden }
            })
            .filter(|m| !roofed(b, m.at.truncate()))
            .collect();
        out.sort_by(|a, c| a.unit.id.cmp(&c.unit.id));
        out
    }

    /// Whether a robot has to leave the heat, or stays out of it until it has cooled.
    fn heated(&mut self, k: usize, u: &UnitView) -> bool {
        if u.warmth > HOT {
            self.hot.insert(k);
        } else if u.warmth < COOL {
            self.hot.remove(&k);
        }
        self.hot.contains(&k)
    }

    /// Notices what takes too long.
    fn watch(&mut self, time: f64, k: usize, model: Model, advice: &Advice) {
        let Some(what) = advice.person.as_ref().or(advice.place.as_ref()) else { return };
        // Coming alongside and taking aboard are one thing.
        let step = if advice.step == Step::Aboard { Step::Alongside } else { advice.step };
        match self.tasks.get(&k) {
            Some(t) if t.step == step && t.what == *what => {
                if time - t.since > patience(step, model) {
                    self.shelve(time, k, model);
                }
            }
            _ => _ = self.tasks.insert(k, Task { step, what: what.clone(), since: time }),
        }
    }

    fn shelve(&mut self, time: f64, k: usize, model: Model) {
        if let Some(t) = self.tasks.remove(&k) {
            let entry = self.shelved.entry((k, t.what)).or_insert((0.0, 0));
            *entry = (time + shelf(model, entry.1), entry.1 + 1);
        }
    }

    /// Learns that a vehicle's order was refused.
    pub fn refused(&mut self, b: &Board, order: &Order, why: &Refusal) {
        if let (Order::Reach { unit, .. } | Order::Go { unit, .. }, Refusal::NoRoute { .. } | Refusal::Outside) = (order, why)
            && let Some(k) = b.units.iter().position(|u| u.id == *unit)
        {
            self.shelve(b.time, k, b.units[k].model);
        }
    }
}

/// Whether something could not be done a moment ago.
type Skip<'a> = &'a dyn Fn(&str) -> bool;

/// What the command post would do.
fn command(b: &Board) -> Option<Advice> {
    if b.shake.is_some_and(|t| t < post::ALARM) {
        return b.crews.iter().any(|c| c.work.recallable()).then(|| Advice::new(Step::Withdraw, vec![Order::Withdraw { crew: None }]));
    }
    if let Some(c) = post::exposed(b).next() {
        return Some(Advice::new(Step::Withdraw, vec![Order::Withdraw { crew: Some(c.id.clone()) }]).at(c.at.extend(0.0)));
    }
    if let Some((p, tag, report)) = b.people.iter().filter(|p| p.tag.is_none() && p.stage < Stage::Safe).find_map(|p| Some((p, post::sort(p)?, p.report?))) {
        return Some(Advice::new(Step::Sort, vec![Order::Triage { report, tag }]).about(p));
    }
    let crew = b.crews.iter().find(|c| c.free)?;
    if let Some(r) = post::leaking(b).next().and_then(|id| b.reports.iter().find(|r| r.id == id)) {
        return Some(Advice::new(Step::ShutGas, vec![Order::Send { crew: crew.id.clone(), report: r.id }]).at(r.at));
    }
    let p = post::waiting(b).into_iter().next()?;
    Some(Advice::new(Step::Send, vec![Order::Send { crew: crew.id.clone(), report: p.report? }]).about(p))
}

fn ready(u: &UnitView) -> Option<Advice> {
    if u.service.is_some() {
        return Some(Advice::new(Step::Serviced, Vec::new()));
    }
    (!u.checked).then(|| Advice::new(Step::Check, vec![Order::Check { unit: u.id.clone() }]))
}
