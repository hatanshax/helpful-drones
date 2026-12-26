//! The next step by the book for one vehicle: what an instructor beside the operator would say now.
//!
//! A pure function of the board, so it works in every scenario, never knows more than the operator, and can be asked
//! at any moment. An operator who only ever follows it completes a mission; see `tests/missions.rs`.

mod air;
mod ground;
mod picture;
mod sea;
mod search;
mod travel;

use crate::place::roofed;
use crate::post;
use hd_sim::Refusal;
use hd_sim::order::Order;
use hd_sim::people::Stage;
use hd_sim::physics::Vec3;
use hd_sim::unit::Model;
use hd_sim::view::{Board, PersonView, UnitView};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::f64::consts::PI;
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
    /// Find out whether there is anything about a marked hazard, and take a mark off the map that does not hold.
    Verify,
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
    /// What it goes by when it does not work out.
    fn what(&self) -> Option<String> {
        let gap = self.at.filter(|_| self.step == Step::Gap).map(|at| search::name(at.truncate()));
        gap.or_else(|| self.person.clone()).or_else(|| self.place.clone())
    }
}

/// How far from where it fell silent a vehicle still needs somebody to pass it on, m.
const SILENCE: f64 = 60.0;
/// Degrees Celsius inside a robot at which it leaves the heat, well before it fails, and below which it may go back in.
const HOT: f64 = 70.0;
const COOL: f64 = 48.0;
/// How far down a camera looks where the vehicle goes, rad: from the ground, and from the air.
const AHEAD: [f64; 2] = [-0.2, -0.35];
/// Seconds before somebody is sent once more where there was no way.
const RESEND: f64 = 20.0;

/// Seconds for which something is left alone after it could not be done the first time, doubled every time after that
/// as long as there are other things to do: an aircraft always has some, a robot runs out of them.
fn shelf(model: Model, times: i32) -> f64 {
    45.0 * (1 << times.min(if model.flies() { 4 } else { 1 })) as f64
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
        // What does not show from beside it shows from nowhere.
        (Step::Gap, Model::Crawler | Model::Boat) => 40.0,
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
    /// Until when no crew is sent to a report, because there was no way.
    unsent: HashMap<usize, f64>,
    /// What a vehicle was last told that goes by no name, and until when it is not told again, because that was refused: whoever
    /// has only two hands would do nothing else.
    said: HashMap<usize, (Step, f64)>,
    mute: BTreeMap<usize, Mute>,
}

/// A vehicle on the ground or the water that has fallen silent where it has something to do: somebody above has to pass it on.
struct Mute {
    unit: String,
    fell: Vec3,
    /// Where it has to go near there, and the bearings from which that place is hidden.
    at: Vec3,
    hidden: Vec<f64>,
}

impl Guide {
    /// The next step for vehicle `k`, or `None` when it is busy with the right thing or there is nothing to do.
    /// `assisted` leaves sorting and crews to the command post.
    pub fn next(&mut self, b: &Board, k: usize, assisted: bool) -> Option<Advice> {
        let u = b.units.get(k).filter(|_| !b.over)?;
        if u.harm.is_some() || u.remote {
            self.mute.remove(&k);
            return None;
        }
        if !assisted && let Some(a) = command(b, |report| self.unsent.get(&report).is_some_and(|until| *until > b.time)) {
            return Some(a);
        }
        let advice = self.advise(b, k, u).filter(|a| self.said.get(&k).is_none_or(|(step, until)| *step != a.step || *until <= b.time));
        if let Some(a) = &advice {
            match a.what() {
                None => _ = self.said.insert(k, (a.step, 0.0)),
                Some(_) => _ = self.said.remove(&k),
            }
        }
        self.listen(b, k, u, advice.as_ref());
        // What hears nothing cannot be told anything: whoever has only two hands turns to the others.
        advice.filter(|_| u.control > 0.0)
    }

    /// What it should do, whether it hears that or not.
    fn advise(&mut self, b: &Board, k: usize, u: &UnitView) -> Option<Advice> {
        if u.model == Model::Crawler && self.heated(k, u) {
            return Some(look_ahead(u, ground::cool(b, u)));
        }
        if self.tasks.get(&k).is_some_and(|t| t.step == Step::Meet && b.people.iter().any(|p| p.id == t.what && ground::vacant(u, p))) {
            self.shelve(b.time, k, u.model);
        }
        let skip = |what: &str| self.shelved.get(&(k, what.to_owned())).is_some_and(|(until, _)| *until > b.time);
        let waits = || self.shelved.iter().any(|((i, _), (until, _))| *i == k && *until > b.time);
        let last = || reopen(b, u).filter(|_| waits()).or_else(|| search::gaps(b, u, &skip));
        let advice = match u.model {
            Model::Hexa | Model::Quad => air::next(b, u, &skip, &self.mute),
            Model::Crawler => ground::next(b, u, &skip).or_else(last),
            Model::Boat => sea::next(b, u, &skip).or_else(last),
        }?;
        if advice.step == Step::Reopen {
            // What was out of reach is worth another try at once.
            self.shelved.iter_mut().filter(|((i, _), _)| *i == k).for_each(|(_, (until, _))| *until = until.min(b.time + 2.0));
        }
        let advice = look_ahead(u, advice);
        self.watch(b.time, k, u, &advice);
        Some(advice)
    }

    /// Notices where a vehicle falls silent, and forgets it once nothing it has to do there takes another order. Under a roof
    /// nobody can help.
    fn listen(&mut self, b: &Board, k: usize, u: &UnitView, advice: Option<&Advice>) {
        let fell = self.mute.remove(&k).map(|m| m.fell).or((u.control <= 0.0 && u.course.is_some()).then_some(u.at));
        let (Some(fell), Some(a)) = (fell, advice) else { return };
        let near = |p: &Vec3| (*p - fell).truncate().length() < SILENCE;
        let goal = a.at.filter(|p| (a.person.is_some() || a.place.is_some()) && near(p));
        let at = goal.unwrap_or(fell);
        if (goal.is_some() || !a.orders.is_empty() && (near(&u.at) || u.control <= 0.0)) && !roofed(b, at.truncate()) {
            let hidden = b.people.iter().find(|p| a.person.as_ref() == Some(&p.id)).map_or_else(Vec::new, |p| p.hidden.clone());
            self.mute.insert(k, Mute { unit: u.id.clone(), fell, at, hidden });
        }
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
    fn watch(&mut self, time: f64, k: usize, u: &UnitView, advice: &Advice) {
        if advice.step == Step::Gap && !u.route.is_empty() {
            // It is given its time from when somebody is there.
            self.tasks.remove(&k);
            return;
        }
        let Some(what) = advice.what() else { return };
        // Coming alongside and taking aboard are one thing.
        let step = if advice.step == Step::Aboard { Step::Alongside } else { advice.step };
        match self.tasks.get(&k) {
            Some(t) if t.step == step && t.what == what => {
                if time - t.since > patience(step, u.model) {
                    self.shelve(time, k, u.model);
                }
            }
            _ => _ = self.tasks.insert(k, Task { step, what, since: time }),
        }
    }

    fn shelve(&mut self, time: f64, k: usize, model: Model) {
        if let Some(t) = self.tasks.remove(&k) {
            let entry = self.shelved.entry((k, t.what)).or_insert((0.0, 0));
            *entry = (time + shelf(model, entry.1), entry.1 + 1);
        }
    }

    /// Learns that an order was refused.
    pub fn refused(&mut self, b: &Board, order: &Order, why: &Refusal) {
        match (order, why) {
            (Order::Reach { unit, .. } | Order::Go { unit, .. }, Refusal::NoRoute { .. } | Refusal::Outside) => {
                let Some(k) = b.units.iter().position(|u| u.id == *unit) else { return };
                match self.said.get_mut(&k) {
                    Some((_, until)) => *until = b.time + RESEND,
                    None => self.shelve(b.time, k, b.units[k].model),
                }
            }
            (Order::Send { report, .. }, Refusal::NoRoute { .. }) => _ = self.unsent.insert(*report, b.time + RESEND),
            _ => {}
        }
    }
}

/// Whether something could not be done a moment ago.
type Skip<'a> = &'a dyn Fn(&str) -> bool;

/// Whoever steers by a picture has to see where that goes. With something else to do a camera no longer looks all round, and on the
/// way elsewhere no longer back at what it was on or off to the side where somebody zoomed in. A mark on the map is no reason to stop looking.
fn look_ahead(u: &UnitView, mut a: Advice) -> Advice {
    let marks = |o: &Order| matches!(o, Order::Pin { .. } | Order::Unmark { .. });
    let aims = |o: &Order| matches!(o, Order::Look { .. } | Order::Track { .. });
    let moves = |o: &Order| matches!(o, Order::Reach { .. } | Order::Go { .. } | Order::Mode { .. });
    let pitch = AHEAD[usize::from(u.model.flies())];
    let round = u.camera.pan != 0.0 && !matches!(a.step, Step::Search | Step::Gap);
    let back = u.camera.on.is_some()
        && matches!(a.step, Step::GoHome | Step::ClearAir | Step::CoolOff | Step::Visit | Step::Verify | Step::Ashore | Step::Fetch | Step::Alongside | Step::Blocked);
    let aside = u.camera.pan == 0.0
        && u.camera.on.is_none()
        && !matches!(a.step, Step::Search | Step::Gap)
        && a.orders.iter().any(moves)
        && (u.camera.yaw.abs() > 0.25 || (u.camera.pitch - pitch).abs() > 0.35 || picture::narrow(u, picture::WIDE));
    if (round || back || aside) && !a.orders.iter().all(marks) && !a.orders.iter().any(aims) {
        a.orders.push(Order::Look { unit: u.id.clone(), yaw: 0.0, pitch, fov: Some(PI), pan: 0.0 });
    }
    a
}

/// What the command post would do. To some reports there was no way for a crew a moment ago.
fn command(b: &Board, unsent: impl Fn(usize) -> bool) -> Option<Advice> {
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
    if let Some(r) = post::leaking(b).find(|id| !unsent(*id)).and_then(|id| b.reports.iter().find(|r| r.id == id)) {
        return Some(Advice::new(Step::ShutGas, vec![Order::Send { crew: crew.id.clone(), report: r.id }]).at(r.at));
    }
    let p = post::waiting(b).into_iter().find(|p| p.report.is_some_and(|id| !unsent(id)))?;
    Some(Advice::new(Step::Send, vec![Order::Send { crew: crew.id.clone(), report: p.report? }]).about(p))
}

fn ready(u: &UnitView) -> Option<Advice> {
    if u.service.is_some() {
        return Some(Advice::new(Step::Serviced, Vec::new()));
    }
    (!u.checked).then(|| Advice::new(Step::Check, vec![Order::Check { unit: u.id.clone() }]))
}
