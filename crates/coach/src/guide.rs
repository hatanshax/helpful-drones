//! The next step by the book for one vehicle: what an instructor beside the operator would say now.
//!
//! A pure function of the board, so it works in every scenario, never knows more than the operator, and can be asked
//! at any moment. An operator who only ever follows it completes a mission; see `tests/missions.rs`.

use crate::post;
use hd_sim::Refusal;
use hd_sim::log::{EMPTY, Mark};
use hd_sim::order::{Order, Stop};
use hd_sim::people::Stage;
use hd_sim::physics::{Vec2, Vec3};
use hd_sim::scenario::Posture;
use hd_sim::twin::{PERCH, beside, inside};
use hd_sim::unit::{Item, LOOKOUT, Model};
use hd_sim::vehicle::{Course, Mode};
use hd_sim::view::{Board, ClueView, PersonView, RuinView, SectorView, UnitView};
use serde::Serialize;
use std::collections::{HashMap, HashSet};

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

/// Seconds before a crewed helicopter arrives by which every aircraft has to be down.
const DOWN: f64 = 30.0;
/// Heights above people in metres: to talk from, to throw a buoy from, to lower a parcel from. All well clear of the downwash.
const TALK: f64 = PERCH[1];
const THROW: f64 = 11.0;
const LOWER: f64 = 13.0;
/// Height for searching and the distance between two lanes.
const SEARCH: f64 = 38.0;
const LANE: f64 = 34.0;
/// Distance from the walls and height of a lap round a building.
const LAP: f64 = 10.0;
const LOW: f64 = 9.0;
/// How far from the wall and how much above them to talk to people behind a window.
const OUTSIDE: f64 = 11.0;
const SILL: f64 = 6.0;
/// Share of an area that counts as searched.
const DONE: f64 = 0.9;
/// How sure a detector has to be of a person before their place is reported without a closer look.
const SURE: f64 = 0.6;
/// How close to the middle of a ruin a robot stops to listen, and how far it drives to somebody before it goes on searching, m.
const EARSHOT: f64 = 13.0;
const NEARBY: f64 = 60.0;
/// How far from where it fell silent a vehicle still needs somebody to pass it on, m.
const SILENCE: f64 = 60.0;
/// How close a robot has been to a mark, looking at it, when it is clear that nobody is there, m.
const VACANT: f64 = 3.0;
/// Narrow enough to judge someone's condition from the talking height, rad.
const CLOSE_UP: f64 = 0.30;
const WIDE: f64 = 0.96;
/// Degrees Celsius inside a robot at which it leaves the heat, well before it fails, and below which it may go back in.
const HOT: f64 = 70.0;
const COOL: f64 = 48.0;
/// As wide as a robot's camera goes, rad, and how fast it turns to look all round indoors, rad/s.
const NEAR: f64 = 1.18;
const PAN: f64 = 1.2;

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
            return Some(cool(b, u));
        }
        if self.tasks.get(&k).is_some_and(|t| t.step == Step::Meet && b.people.iter().any(|p| p.id == t.what && vacant(u, p))) {
            self.shelve(b.time, k, u.model);
        }
        let skip = |what: &str| self.shelved.get(&(k, what.to_owned())).is_some_and(|(until, _)| *until > b.time);
        let advice = match u.model {
            Model::Hexa | Model::Quad => air(b, u, &skip, &self.mute(b)),
            Model::Crawler => ground(b, u, &skip).or_else(|| reopen(b, u).filter(|_| self.shelved.iter().any(|((i, _), (until, _))| *i == k && *until > b.time))),
            Model::Boat => sea(b, u, &skip),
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

/// Whether everybody missed has been found, where it is known how many that are.
fn complete(b: &Board) -> bool {
    b.missing.is_some_and(|n| b.people.len() >= n)
}

/// Whether a place lies in an area under a roof.
fn roofed(b: &Board, at: Vec2) -> bool {
    b.sectors.iter().any(|s| s.inside && inside(&s.outline, at))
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

/// Out by the shortest way, and wait there.
fn cool(b: &Board, u: &UnitView) -> Advice {
    let (unit, home) = (u.id.clone(), u.home.truncate());
    if let Some(a) = barred(b, u, 1.6, Order::Hold { unit: unit.clone() }) {
        return a;
    }
    let mut orders: Vec<Order> = shut(u).into_iter().collect();
    if (u.at.truncate() - home).length() > 4.0 && (u.stuck || !bound_for(u, home, 3.0)) {
        orders.push(Order::Reach { unit, x: home.x, y: home.y, z: None, speed: Some(1.4), near: Some(2.0) });
    }
    Advice::new(Step::CoolOff, orders).at(u.home)
}

fn ready(u: &UnitView) -> Option<Advice> {
    if u.service.is_some() {
        return Some(Advice::new(Step::Serviced, Vec::new()));
    }
    (!u.checked).then(|| Advice::new(Step::Check, vec![Order::Check { unit: u.id.clone() }]))
}

/// Somebody or something in the picture that is not on the map yet.
fn report(b: &Board, u: &UnitView) -> Option<Advice> {
    if u.gas > 10.0 && !b.reports.iter().any(|r| r.mark == Mark::Hazard && (r.at - u.at).length() < 20.0) {
        return Some(Advice::new(Step::ReportGas, vec![Order::Pin { mark: Mark::Hazard, at: u.at }]).at(u.at));
    }
    // Struck off the map by mistake: no crew can be sent to them any more.
    if let Some(p) = b.people.iter().find(|p| p.report.is_none() && p.crew.is_none() && p.stage < Stage::Extracting) {
        return Some(Advice::new(Step::Report, vec![Order::Pin { mark: Mark::Person, at: p.at }]).about(p));
    }
    // Reported just as the valve was being shut: the detector on the spot says so.
    if u.model == Model::Crawler
        && u.gas < 1.0
        && let Some(r) = b.reports.iter().find(|r| r.mark == Mark::Hazard && !r.gas && (r.at - u.at).length() < 5.0)
    {
        return Some(Advice::new(Step::AllClear, vec![Order::Unmark { report: r.id }]).at(r.at));
    }
    if let Some(s) = u.sightings.iter().filter(|s| s.confidence > SURE && !s.known).max_by(|a, b| a.confidence.total_cmp(&b.confidence)) {
        // Where on the map and not where in the picture: that has moved on by the time somebody presses a key.
        return Some(Advice::new(Step::Report, vec![Order::Pin { mark: Mark::Person, at: s.at }]).at(s.at));
    }
    // Out of the picture by now, but the recording has them.
    let c = b.clues.iter().find(|c| !c.heard && c.confidence > SURE && own(b, u, c))?;
    Some(Advice::new(Step::Report, vec![Order::Pin { mark: Mark::Person, at: c.at }]).at(c.at))
}

/// Whether it is for this vehicle to deal with a clue: it came across it, or whichever did is out of action.
fn own(b: &Board, u: &UnitView, c: &ClueView) -> bool {
    c.unit == u.id || b.units.iter().any(|o| o.id == c.unit && o.harm.is_some())
}

/// A faint shape: worth a closer look before anybody is sent there.
fn inspect(b: &Board, u: &UnitView, skip: Skip) -> Option<Advice> {
    let place = |at: Vec3| b.clues.iter().find(|c| !c.heard && (c.at - at).length() < 4.0).map(name);
    let (s, place) = u
        .sightings
        .iter()
        .filter(|s| s.confidence <= SURE && s.at.z > -50.0 && !s.known)
        .map(|s| (s, place(s.at)))
        .filter(|(_, place)| !place.as_ref().is_some_and(|n| skip(n)))
        .max_by(|a, b| a.0.confidence.total_cmp(&b.0.confidence))?;
    Some(Advice { place, ..Advice::new(Step::Inspect, approach(b, u, s.at)).at(s.at) })
}

/// What a clue goes by among the places.
fn name(c: &ClueView) -> String {
    format!("clue {}", c.id)
}

/// The camera close on something, and a robot near enough to it: under a roof also on that side of a rack from which it shows.
fn approach(b: &Board, u: &UnitView, at: Vec3) -> Vec<Order> {
    let on = u.camera.on.is_some_and(|p| (p - at).length() < 2.0) && u.camera.fov < CLOSE_UP * 1.4;
    let mut orders = if on { Vec::new() } else { watch(u, at, CLOSE_UP) };
    let far = !bound_for(u, at.truncate(), 5.5) && (u.at - at).length() > 5.5;
    if u.model == Model::Crawler && (far || !on && roofed(b, at.truncate())) {
        orders.push(Order::Reach { unit: u.id.clone(), x: at.x, y: at.y, z: None, speed: Some(1.0), near: Some(4.0) });
    }
    orders
}

/// Back to a faint shape that showed in passing: the nearest that no other vehicle is on its way to.
fn recheck(b: &Board, u: &UnitView, skip: Skip, here: impl Fn(&ClueView) -> bool) -> Option<Advice> {
    let taken = |c: &ClueView| b.units.iter().any(|o| o.id != u.id && o.harm.is_none() && o.camera.on.is_some_and(|p| (p - c.at).length() < 2.0));
    let far = |c: &ClueView| (c.at.truncate() - u.at.truncate()).length();
    let c = b.clues.iter().filter(|c| !c.heard && c.confidence <= SURE && here(c) && !taken(c) && !skip(&name(c))).min_by(|a, c| far(a).total_cmp(&far(c)))?;
    let mut orders = approach(b, u, c.at);
    if u.flying {
        let here = away(u, c.at);
        let side = beside(here, &c.hidden);
        if !bound_for(u, c.at.truncate(), 11.0) && !(u.route.is_empty() && far(c) < 13.0 && side == here) {
            orders.extend(thermal(u, false));
            orders.push(Order::Go { unit: u.id.clone(), route: vec![stop(u, c.at.truncate() + side * PERCH[0], c.at.z + TALK, 9.0)], over: true });
        }
    }
    Some(Advice { place: Some(name(c)), ..Advice::new(Step::Inspect, orders).at(c.at) })
}

fn in_water(p: &PersonView) -> bool {
    matches!(p.posture, Some(Posture::Floating | Posture::Clinging))
}

/// Whether another vehicle is with this person already, or on its way.
fn attended(b: &Board, u: &UnitView, p: &PersonView, model: impl Fn(Model) -> bool) -> bool {
    b.units.iter().any(|o| o.id != u.id && o.harm.is_none() && model(o.model) && o.route.last().is_some_and(|r| (r.truncate() - p.at.truncate()).length() < 12.0))
}

/// Whether somebody lies at a collapsed house.
fn rubble(b: &Board, p: &PersonView) -> bool {
    b.ruins.iter().any(|r| (r.at - p.at.truncate()).length() < 8.0)
}

/// Whether somebody is a robot's to talk to rather than up on a roof. Who lies in a collapsed house is marked on top of it
/// when seen from the air, and is down inside all the same.
fn low(b: &Board, u: &UnitView, p: &PersonView) -> bool {
    p.at.z - u.at.z < 3.0 || p.posture == Some(Posture::Lying) && rubble(b, p)
}

/// Whether a robot is with somebody under rubble, or on its way: it is heard there, an aircraft is not.
fn robot(b: &Board, p: &PersonView) -> bool {
    let near = |o: &UnitView| low(b, o, p) && ((o.at - p.at).length() < 14.0 || bound_for(o, p.at.truncate(), 12.0));
    rubble(b, p) && b.units.iter().any(|o| o.model == Model::Crawler && o.harm.is_none() && near(o))
}

fn bound_for(u: &UnitView, at: Vec2, near: f64) -> bool {
    u.route.last().is_some_and(|r| (r.truncate() - at).length() < near)
}

fn away(u: &UnitView, p: Vec3) -> Vec2 {
    (u.at.truncate() - p.truncate()).normalize_or(Vec2::NEG_Y)
}

fn stop(u: &UnitView, at: Vec2, z: f64, speed: f64) -> Stop {
    Stop { x: at.x, y: at.y, z: Some(z - u.home.z), speed: Some(speed), heading: None, pause: 0.0 }
}

/// The camera on a place, wide open or close up.
fn watch(u: &UnitView, at: Vec3, fov: f64) -> Vec<Order> {
    vec![Order::Look { unit: u.id.clone(), yaw: u.camera.yaw, pitch: u.camera.pitch, fov: Some(fov), pan: 0.0 }, Order::Track { unit: u.id.clone(), at: Some(at) }]
}

/// The other kind of picture, if it does not show already.
fn thermal(u: &UnitView, on: bool) -> Option<Order> {
    (u.camera.thermal != on).then(|| Order::Thermal { unit: u.id.clone(), on })
}

/// Looking steeply ahead, wide open, as for searching.
fn scan(u: &UnitView, route: Vec<Stop>) -> Vec<Order> {
    let id = &u.id;
    let mut out = vec![Order::Look { unit: id.clone(), yaw: 0.0, pitch: -1.15, fov: Some(WIDE), pan: 0.0 }, Order::Go { unit: id.clone(), route, over: true }];
    out.extend(thermal(u, false));
    if u.speaker {
        out.push(Order::Speaker { unit: id.clone(), on: false });
    }
    out
}

fn air(b: &Board, u: &UnitView, skip: Skip, mute: &[Mute]) -> Option<Advice> {
    let id = &u.id;
    let closing = b.airspace_closed || b.helicopter.is_some_and(|t| t < u.back + DOWN);
    let homing = matches!(u.mode, Some(Mode::Home | Mode::Land));
    let go_home = |step| Some(Advice::new(step, vec![Order::Mode { unit: id.clone(), mode: Mode::Home }]));
    let task = errand(b, u, skip, mute);
    if !u.flying {
        if u.service.is_some() {
            return ready(u);
        }
        let short = missing(b, u);
        if task.is_none() && short.is_empty() {
            return None;
        }
        if u.attended && (u.charge < 0.5 || !short.is_empty()) {
            let mut cargo = u.cargo.clone();
            cargo.extend(short);
            while cargo.iter().map(|i| i.mass()).sum::<f64>() > u.capacity {
                cargo.remove(0);
            }
            return Some(Advice::new(Step::Service, vec![Order::Service { unit: id.clone(), cargo }]));
        }
        if closing {
            return Some(Advice::new(Step::Grounded, Vec::new()));
        }
        return ready(u).or_else(|| {
            Some(Advice::new(Step::TakeOff, vec![Order::TakeOff { unit: id.clone(), height: if task.as_ref().is_some_and(|t| t.step == Step::SizeUp) { LOW } else { 25.0 } }]))
        });
    }
    if homing {
        return None;
    }
    if closing {
        return go_home(Step::ClearAir);
    }
    if u.charge < u.bingo + EMPTY {
        return go_home(Step::GoHome);
    }
    report(b, u).or(task).or_else(|| if u.route.is_empty() { go_home(Step::GoHome) } else { None })
}

/// Cargo somebody asks for and no aircraft carries.
fn missing(b: &Board, u: &UnitView) -> Vec<Item> {
    let mut out: Vec<Item> =
        b.people.iter().filter(|p| p.stage < Stage::Extracting && p.crew.is_none()).filter_map(|p| p.needs).filter(|n| !b.units.iter().any(|o| o.cargo.contains(n))).collect();
    out.dedup();
    out.truncate(((u.capacity - u.cargo.iter().map(|i| i.mass()).sum::<f64>()) / 1.0) as usize);
    out
}

/// What there is to do in the air. Holds only advice without orders while the right thing is under way.
fn errand(b: &Board, u: &UnitView, skip: Skip, mute: &[Mute]) -> Option<Advice> {
    let id = &u.id;
    let here = u.at.truncate();
    let flier = |m| matches!(m, Model::Hexa | Model::Quad);
    // Whom nobody has had a proper look at yet, marked by hand or from a shape that would not go away, shows from above as well,
    // unless they lie under rubble.
    let shows = |p: &PersonView| p.posture.is_some() || !rubble(b, p);
    let seen = || b.people.iter().filter(|p| shows(p) && p.stage < Stage::Extracting && !buried(b, p.at) && !attended(b, u, p, flier) && !robot(b, p) && !skip(&p.id));
    let near = |a: &&PersonView, c: &&PersonView| (a.at.truncate() - here).length().total_cmp(&(c.at.truncate() - here).length());
    if u.winch {
        return Some(Advice::new(Step::Lower, Vec::new()));
    }
    if let Some(a) = size_up(b, u, skip) {
        return Some(a);
    }

    // Something to hold on to comes before everything else; then what they cannot do without.
    let float =
        seen().filter(|p| in_water(p) && !p.kit.contains(&Item::LifeBuoy) && u.cargo.contains(&Item::LifeBuoy)).min_by(near).map(|p| (p, Item::LifeBuoy, THROW, Step::Throw));
    let parcel = || {
        seen()
            .filter_map(|p| Some((p, p.needs.filter(|n| u.cargo.contains(n) && *n != Item::LifeBuoy)?)))
            .min_by(|a, c| near(&a.0, &c.0))
            .map(|(p, item)| (p, item, LOWER, Step::Lower))
    };
    if let Some((p, item, height, step)) = float.or_else(parcel) {
        let spot = if item == Item::LifeBuoy {
            // It is light and wide: let go upwind and let the wind bring it.
            let upwind = Vec2::from_angle((90.0 - u.from).to_radians());
            p.at.truncate() + upwind * (0.062 * u.wind * u.wind).min(5.0) + away(u, p.at) * 0.4
        } else {
            p.at.truncate() + away(u, p.at) * 1.7
        };
        let off = (here - spot).length();
        let above = u.at.z - p.at.z;
        if off < 1.3 && u.speed < 0.8 && (above - height).abs() < 1.5 {
            return Some(Advice::new(step, vec![Order::Release { unit: id.clone(), item }]).about(p));
        }
        let under_way = bound_for(u, spot, 1.0);
        let mut route = Vec::new();
        if off > 12.0 {
            // Across at a safe height, then straight down.
            route.push(stop(u, spot, (p.at.z + 26.0).max(u.at.z.min(p.at.z + SEARCH)), 11.0));
        }
        route.push(stop(u, spot, p.at.z + height, 3.0));
        let orders = if under_way { Vec::new() } else { vec![Order::Track { unit: id.clone(), at: Some(p.at) }, Order::Go { unit: id.clone(), route, over: true }] };
        return Some(Advice::new(Step::Reach, orders).about(p));
    }

    // Only who talks to this vehicle needs it to stay.
    let hears = |p: &PersonView| p.talking && u.speaker && (p.at - u.at).length() < 45.0;
    if let Some(p) = seen().filter(|p| p.stage < Stage::Contacted || hears(p)).min_by(near) {
        if hears(p) {
            // Hear them out.
            return Some(Advice::new(Step::Talk, Vec::new()).about(p));
        }
        let (spot, height) = perch(b, u, p);
        let there = (here - spot).length() < 5.0 && (u.at.z - p.at.z - height).abs() < 4.0;
        if u.route.is_empty() && there && u.speaker && u.camera.on.is_some() && u.camera.fov < CLOSE_UP * 1.3 && u.speed < 1.5 {
            if p.hail > 0.0 || u.sightings.iter().any(|s| (s.at - p.at).length() < 4.0) {
                return Some(Advice::new(Step::Talk, Vec::new()).about(p));
            }
            // Something is in the way: try from another side.
            let out = spot - p.at.truncate();
            let turned = Vec2::from_angle(if height < TALK { 0.35 } else { 1.9 }).rotate(out.normalize_or(Vec2::NEG_Y));
            let side = p.at.truncate() + if height < TALK { turned } else { beside(turned, &p.hidden) } * out.length();
            return Some(Advice::new(Step::Meet, vec![Order::Go { unit: id.clone(), route: vec![stop(u, side, p.at.z + height, 5.0)], over: true }]).about(p));
        }
        if bound_for(u, p.at.truncate(), 11.0) || bound_for(u, spot, 6.0) && u.speaker {
            return Some(Advice::new(Step::Meet, Vec::new()).about(p));
        }
        let mut orders = watch(u, p.at + Vec3::Z * if height < TALK { 1.2 } else { 0.4 }, CLOSE_UP);
        // Glass is a wall to a thermal camera.
        orders.extend(thermal(u, false));
        orders.push(Order::Speaker { unit: id.clone(), on: true });
        orders.push(Order::Go { unit: id.clone(), route: vec![stop(u, spot, p.at.z + height, 10.0)], over: true });
        return Some(Advice::new(Step::Meet, orders).about(p));
    }

    // Ground that people or crews are waiting to have looked at.
    let lost = |p: &&PersonView| (Stage::Contacted..Stage::Extracting).contains(&p.stage) && p.crew.is_none() && !p.open && !p.boat;
    if let Some((p, at)) =
        b.people.iter().filter(lost).filter_map(|p| Some((p, p.wants.filter(|at| !roofed(b, *at))?))).min_by(|a, c| (a.1 - here).length().total_cmp(&(c.1 - here).length()))
    {
        let height = p.at.z.max(u.home.z) + SEARCH - 4.0;
        let on = p.at.truncate() - at;
        let mut route = vec![stop(u, at, height, 9.0)];
        if on.length() > 12.0 {
            route.push(stop(u, at + on.clamp_length_max(70.0), height, 7.0));
        }
        let orders = if bound_for(u, Vec2::new(route[route.len() - 1].x, route[route.len() - 1].y), 6.0) || bound_for(u, at, 6.0) { Vec::new() } else { scan(u, route) };
        return Some(Advice::new(Step::Survey, orders).about(p).at(at.extend(u.home.z)));
    }

    if let Some(a) = relay(b, u, skip, mute) {
        return Some(a);
    }
    if complete(b) {
        return None;
    }
    // Where somebody has called from first, then the nearest; but finishing what was begun.
    let open = || b.sectors.iter().filter(|s| s.seen < DONE && !s.inside);
    if let Some(s) = b.sectors.iter().filter(|s| !s.inside).find(|s| u.route.last().is_some_and(|r| (r.truncate() - middle(s)).length() < reach(s))) {
        if let Some(a) = inspect(b, u, skip) {
            return Some(a);
        }
        let wide = if u.camera.on.is_some() { u.camera.settled } else { u.camera.fov < WIDE * 0.8 };
        let orders = if wide { vec![Order::Look { unit: id.clone(), yaw: 0.0, pitch: -1.15, fov: Some(WIDE), pan: 0.0 }] } else { Vec::new() };
        return Some(Advice { place: Some(s.name.en.clone()), ..Advice::new(Step::Search, orders) });
    }
    if let Some(a) = recheck(b, u, skip, |c| !roofed(b, c.at.truncate())) {
        return Some(a);
    }
    let called = |s: &SectorView| b.calls.iter().any(|c| inside(&s.outline, c.at));
    let Some(open) = open().min_by(|a, c| called(c).cmp(&called(a)).then((middle(a) - here).length().total_cmp(&(middle(c) - here).length()))) else {
        return again(b, u);
    };
    let place = Some(open.name.en.clone());
    if open.seen < 0.6 {
        return Some(Advice { place, at: Some(middle(open).extend(u.home.z)), ..Advice::new(Step::Search, scan(u, lanes(u, open, false))) });
    }
    let at = Some(open.gaps.first()?.extend(u.home.z));
    Some(Advice { place, at, ..Advice::new(Step::Gap, scan(u, tour(u, open.gaps.clone()))) })
}

/// Above the nearest vehicle that falls silent where it has to go, unless another aircraft is there.
fn relay(b: &Board, u: &UnitView, skip: Skip, mute: &[Mute]) -> Option<Advice> {
    let far = |m: &Mute| (m.at - u.at).truncate().length();
    let above = |o: &UnitView, m: &Mute| o.flying && o.harm.is_none() && ((o.at - m.at).truncate().length() < 2.0 * PERCH[0] || bound_for(o, m.at.truncate(), 2.0 * PERCH[0]));
    let taken = |m: &Mute| b.units.iter().any(|o| o.id != u.id && above(o, m));
    let m = mute.iter().filter(|m| !skip(&m.unit.id) && !taken(m)).min_by(|a, c| far(a).total_cmp(&far(c)))?;
    let spot = m.at.truncate() + beside(away(u, m.at), m.hidden) * PERCH[0];
    let there = u.route.is_empty() && (u.at.truncate() - spot).length() < 5.0 && (u.at.z - m.at.z - TALK).abs() < 4.0;
    let orders = if there || bound_for(u, spot, 5.0) {
        Vec::new()
    } else {
        let mut orders = watch(u, m.at, WIDE);
        orders.push(Order::Go { unit: u.id.clone(), route: vec![stop(u, spot, m.at.z + TALK, 11.0)], over: true });
        orders
    };
    Some(Advice { place: Some(m.unit.id.clone()), ..Advice::new(Step::Relay, orders).at(m.at) })
}

/// A building on fire is looked at from all sides before anything else; then its heat shows from above where it burns.
fn size_up(b: &Board, u: &UnitView, skip: Skip) -> Option<Advice> {
    let f = b.blaze.as_ref()?;
    let id = &u.id;
    let here = u.at.truncate();
    let middle = f.outline.iter().sum::<Vec2>() / 4.0;
    let busy = |step: Step| Some(Advice { place: Some(format!("{step:?}")), at: Some(middle.extend(u.home.z)), ..Advice::new(step, Vec::new()) });
    if f.sides.contains(&false) && !skip("SizeUp") {
        // Both ends of every side, a little way off, so that corners are cut.
        let ends: Vec<Vec2> = (0..4)
            .flat_map(|i| {
                let (a, c) = (f.outline[i], f.outline[(i + 1) % 4]);
                let out = -(c - a).normalize().perp() * LAP;
                [a + out, c + out]
            })
            .collect();
        if ends.iter().any(|p| bound_for(u, *p, 1.0)) {
            return busy(Step::SizeUp);
        }
        // Along the nearest side first, then on in the same sense to the last one that is missing.
        let n = ends.len();
        let first = (0..n).filter(|i| !f.sides[i / 2]).min_by(|i, j| (ends[*i] - here).length().total_cmp(&(ends[*j] - here).length()))?;
        let lap = (0..n).map(|i| if first % 2 == 0 { (first + i) % n } else { (first + n - i) % n });
        let mut lap: Vec<usize> = lap.collect();
        let last = lap.iter().rposition(|i| !f.sides[i / 2])?;
        // From farther away it comes in over whatever stands before the building, and to the first corner only.
        let over = (ends[first] - here).length() > LAP;
        lap.truncate(if over { 1 } else { last + 1 });
        let route = lap.into_iter().map(|i| stop(u, ends[i], u.home.z + LOW, if over { 9.0 } else { 4.0 })).collect();
        let mut orders = watch(u, middle.extend(u.home.z + 2.5), WIDE);
        orders.extend(thermal(u, false));
        orders.push(Order::Go { unit: id.clone(), route, over });
        return busy(Step::SizeUp).map(|a| Advice { orders, ..a });
    }
    if f.burning && f.hot.is_empty() && !skip("FindFire") {
        let roof = middle.extend(f.top);
        let spot = middle + away(u, roof) * 9.0;
        let z = f.top + 15.0;
        if bound_for(u, spot, 4.0) || ((here - spot).length() < 4.0 && (u.at.z - z).abs() < 3.0 && u.camera.thermal) {
            return busy(Step::FindFire);
        }
        let mut orders = watch(u, roof, WIDE);
        orders.extend(thermal(u, true));
        orders.push(Order::Go { unit: id.clone(), route: vec![stop(u, spot, z, 6.0)], over: true });
        return busy(Step::FindFire).map(|a| Advice { orders, ..a });
    }
    None
}

/// The wall of a building on fire that somebody inside is nearest to: distance to it and direction out.
fn wall(b: &Board, at: Vec2) -> Option<(f64, Vec2)> {
    let f = b.blaze.as_ref().filter(|f| inside(&f.outline, at))?;
    let sides = (0..4).map(|i| {
        let out = -(f.outline[(i + 1) % 4] - f.outline[i]).normalize().perp();
        ((f.outline[i] - at).dot(out), out)
    });
    sides.min_by(|a, c| a.0.total_cmp(&c.0))
}

/// Whether somebody is too deep inside a building for an aircraft to do anything for them.
fn buried(b: &Board, at: Vec3) -> bool {
    wall(b, at.truncate()).is_some_and(|(d, _)| d > 2.5)
}

/// Where to talk to somebody from, and how far above them: from overhead, or from outside their window.
fn perch(b: &Board, u: &UnitView, p: &PersonView) -> (Vec2, f64) {
    let at = p.at.truncate();
    wall(b, at).map_or_else(|| (at + beside(away(u, p.at), &p.hidden) * PERCH[0], TALK), |(d, out)| (at + out * (d + OUTSIDE), SILL))
}

fn middle(s: &SectorView) -> Vec2 {
    s.outline.iter().sum::<Vec2>() / s.outline.len().max(1) as f64
}

fn reach(s: &SectorView) -> f64 {
    let m = middle(s);
    s.outline.iter().map(|p| (*p - m).length()).fold(0.0, f64::max)
}

/// Back and forth over an area, along its longer side or across it, beginning at the nearest corner.
fn lanes(u: &UnitView, s: &SectorView, crosswise: bool) -> Vec<Stop> {
    let n = s.outline.len();
    let along = (0..n).map(|i| s.outline[(i + 1) % n] - s.outline[i]).max_by(|a, b| a.length().total_cmp(&b.length())).unwrap_or(Vec2::X).normalize_or(Vec2::X);
    let along = if crosswise { along.perp() } else { along };
    let across = along.perp();
    let span = |d: Vec2| s.outline.iter().map(|p| p.dot(d)).fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)));
    let ((a0, a1), (c0, c1)) = (span(along), span(across));
    let count = ((c1 - c0) / LANE).ceil().max(1.0) as usize;
    let gap = (c1 - c0) / count as f64;
    // Turn a little inside; the camera sees past the edge.
    let trim = ((a1 - a0) * 0.5).min(14.0);
    let here = u.at.truncate();
    let (flip_a, flip_c) = (here.dot(along) > (a0 + a1) * 0.5, here.dot(across) > (c0 + c1) * 0.5);
    let mut out = Vec::new();
    for i in 0..count {
        let lane = if flip_c { c1 - gap * (i as f64 + 0.5) } else { c0 + gap * (i as f64 + 0.5) };
        let ends = [a0 + trim, a1 - trim];
        let ends = if (i % 2 == 1) != flip_a { [ends[1], ends[0]] } else { ends };
        out.extend(ends.map(|e| stop(u, along * e + across * lane, u.home.z + SEARCH, 8.0)));
    }
    out
}

/// Over what was missed, from one place to the next, with a moment above each.
fn tour(u: &UnitView, mut left: Vec<Vec2>) -> Vec<Stop> {
    const ROUND: f64 = 9.0;
    let (mut at, mut out) = (u.at.truncate(), Vec::new());
    while let Some(k) = (0..left.len()).min_by(|i, j| (left[*i] - at).length().total_cmp(&(left[*j] - at).length())) {
        let next = left.swap_remove(k);
        if (next - at).length() < ROUND {
            // It has just been there. From another side, what hides behind a wall shows itself.
            out.push(stop(u, next + away(u, next.extend(0.0)) * ROUND, u.home.z + SEARCH - 6.0, 8.0));
        }
        out.push(Stop { pause: 1.0, ..stop(u, next, u.home.z + SEARCH - 6.0, 8.0) });
        at = next;
    }
    out
}

/// The second search. One look finds nine out of ten: rather than wait on the ground, an aircraft with nothing else to do
/// flies the area where most may have been missed once more, across the first lanes. Where a robot has yet to listen, last.
/// Before that it goes wherever nobody has looked at all.
fn again(b: &Board, u: &UnitView) -> Option<Advice> {
    let robot = b.units.iter().any(|o| o.model == Model::Crawler && o.harm.is_none());
    let hush = |s: &SectorView| robot && b.ruins.iter().any(|r| !r.listened && inside(&s.outline, r.at));
    let rest = || b.sectors.iter().filter(|s| s.seen < 0.995 && !s.inside);
    let s = rest().min_by(|a, c| hush(a).cmp(&hush(c)).then(a.seen.total_cmp(&c.seen)))?;
    let mut route = tour(u, rest().filter(|s| !hush(s)).flat_map(|s| s.gaps.iter().copied()).collect());
    route.extend(lanes(u, s, true).into_iter().map(|p| Stop { speed: Some(6.0), ..p }));
    Some(Advice { place: Some(s.name.en.clone()), at: Some(middle(s).extend(u.home.z)), ..Advice::new(Step::Search, scan(u, route)) })
}

fn ground(b: &Board, u: &UnitView, skip: Skip) -> Option<Advice> {
    let id = &u.id;
    let here = u.at.truncate();
    if let Some(a) = ready(u).or_else(|| report(b, u)) {
        return Some(a);
    }
    if let Some(a) = barred(b, u, 1.6, Order::Mode { unit: id.clone(), mode: Mode::Home }) {
        return Some(a);
    }
    if u.course == Some(Course::Retrace) && !u.stuck && marked(b, u.at, 5.0) {
        return Some(Advice::new(Step::Blocked, Vec::new()));
    }
    let bound = |at: Vec2, near: f64| !u.stuck && bound_for(u, at, near);
    // Whoever has been found is looked after first, then the fire, then everything else. Only deep inside a burning building
    // it is the other way round: a robot that does not fight its way in does not come back.
    let burning = u.nozzle.is_some_and(|n| n.attack.is_some()) || unscouted(b);
    let skip: Skip = &|what| skip(what) || burning && b.people.iter().any(|p| p.id == what && buried(b, p.at));
    if let Some(p) = company(b, u, NEARBY, skip).filter(|p| p.stage == Stage::Located) {
        return Some(meet(b, u, p));
    }
    if let Some(a) = fight(u) {
        return Some(a);
    }
    if let Some(c) = b.clues.iter().find(|c| c.heard && own(b, u, c)) {
        return Some(Advice::new(Step::ReportSound, vec![Order::Pin { mark: Mark::Person, at: c.at }]).at(c.at));
    }
    if let Some(p) = company(b, u, NEARBY, skip) {
        return Some(meet(b, u, p));
    }
    if let Some(a) = indoors(b, u, skip) {
        return Some(a);
    }
    // Without anybody in the air it looks for itself.
    if let Some(a) = recheck(b, u, skip, |_| true).filter(|_| !eyes(b)) {
        return Some(a);
    }
    // Where somebody is missed first, then the nearest; but not turning back halfway.
    let ruins = || b.ruins.iter().filter(|r| !r.listened && !complete(b) && !skip(&r.id));
    let called = |r: &RuinView| b.calls.iter().any(|c| (c.at - r.at).length() < 12.0);
    let next = || ruins().min_by(|a, c| called(c).cmp(&called(a)).then((a.at - here).length().total_cmp(&(c.at - here).length())));
    let Some(ruin) = ruins().find(|r| bound(r.at, EARSHOT)).or_else(next) else {
        // Nothing left to look for: then to whoever still waits, however far it is.
        return company(b, u, f64::INFINITY, skip).filter(|p| p.stage == Stage::Located).map(|p| meet(b, u, p));
    };
    let place = Some(ruin.id.clone());
    let at = Some(ruin.at.extend(u.at.z));
    let d = (ruin.at - here).length();
    let nearer = |near: f64| vec![Order::Reach { unit: id.clone(), x: ruin.at.x, y: ruin.at.y, z: None, speed: Some(1.4), near: Some(near) }];
    if d < EARSHOT && u.route.is_empty() {
        // Next to a helicopter there is nothing to hear.
        let orders = if b.quiet <= 0.0 && b.visitor.is_none() {
            vec![Order::Hold { unit: id.clone() }, Order::Speaker { unit: id.clone(), on: false }, Order::Quiet { seconds: 14.0 }]
        } else if u.earshot > 6.0 && u.earshot < d && d > 6.0 {
            nearer((d - 4.0).max(4.0))
        } else {
            Vec::new()
        };
        return Some(Advice { place, at, ..Advice::new(Step::Listen, orders) });
    }
    let orders = if bound(ruin.at, EARSHOT) { Vec::new() } else { nearer(EARSHOT - 4.0) };
    Some(Advice { place, at, ..Advice::new(Step::Visit, orders) })
}

fn marked(b: &Board, p: Vec3, far: f64) -> bool {
    b.reports.iter().any(|r| r.mark == Mark::Blocked && (r.at - p).length() < far)
}

/// A vehicle that gets no further: what is in its way goes on the map, `reach` metres ahead, and it backs out. Told once,
/// the map keeps every plan away from there. Stuck again beside the mark, it goes back out once more, and stuck on the way
/// back, only a new plan helps.
fn barred(b: &Board, u: &UnitView, reach: f64, back: Order) -> Option<Advice> {
    let nose = Vec2::from_angle((90.0 - u.heading).to_radians());
    // A boat works its way across a stream sideways: what counts is where it wants to go.
    let way = u.route.first().filter(|_| u.model == Model::Boat).map_or(nose, |p| (p.truncate() - u.at.truncate()).normalize_or(nose));
    let ahead = (u.at.truncate() + way * reach).extend(u.at.z);
    let new = !marked(b, ahead, 3.0);
    let pin = new.then_some(Order::Pin { mark: Mark::Blocked, at: ahead });
    (u.stuck && (new || u.course == Some(Course::Route))).then(|| Advice::new(Step::Blocked, pin.into_iter().chain([back]).collect()).at(ahead))
}

/// With something left undone and no way to it, the marks that shut every way are lifted: better to try again than to wait.
fn reopen(b: &Board, u: &UnitView) -> Option<Advice> {
    let shut: Vec<_> = b.reports.iter().filter(|r| r.mark == Mark::Blocked).collect();
    let last = shut.last().filter(|_| u.route.is_empty())?;
    Some(Advice::new(Step::Reopen, shut.iter().map(|r| Order::Unmark { report: r.id }).collect()).at(last.at))
}

/// Somebody within a robot's earshot, or not `far` to drive. Who stands at a window of a burning house is spoken to from
/// the air, and so is, much sooner than a robot could be there, whoever lies in the open.
fn company<'a>(b: &'a Board, u: &UnitView, far: f64, skip: Skip) -> Option<&'a PersonView> {
    let window = |p: &PersonView| eyes(b) && wall(b, p.at.truncate()).is_some() && !buried(b, p.at);
    let above = b.units.iter().any(|o| o.flying && o.harm.is_none() && !matches!(o.mode, Some(Mode::Home | Mode::Land)));
    let open = |p: &PersonView| above && wall(b, p.at.truncate()).is_none() && !rubble(b, p) && (p.at - u.at).length() > 14.0;
    b.people
        .iter()
        .filter(|p| (p.stage == Stage::Located || p.talking) && !skip(&p.id) && !window(p) && !open(p))
        .filter(|p| (p.at.truncate() - u.at.truncate()).length() < far && !in_water(p) && low(b, u, p))
        .min_by(|a, c| (a.at - u.at).length().total_cmp(&(c.at - u.at).length()))
}

/// Whether a robot stands where somebody was marked, looks for them there, and nothing of them shows.
fn hidden(u: &UnitView, p: &PersonView) -> bool {
    u.route.is_empty() && u.camera.settled && u.camera.on.is_some_and(|c| (c - p.at).length() < 1.5) && !u.sightings.iter().any(|s| (s.at - p.at).length() < 3.0)
}

/// Whether nobody is where they were marked: a robot has looked from right beside it.
fn vacant(u: &UnitView, p: &PersonView) -> bool {
    u.model == Model::Crawler && p.hail <= 0.0 && (p.at - u.at).length() < VACANT && hidden(u, p)
}

/// Drives up to somebody and talks to them.
fn meet(b: &Board, u: &UnitView, p: &PersonView) -> Advice {
    let id = &u.id;
    if (p.at - u.at).length() < 14.0 && !u.speaker {
        return Advice::new(Step::Talk, vec![Order::Speaker { unit: id.clone(), on: true }]).about(p);
    }
    if p.hail > 0.0 {
        // They can hear it: stay and listen to them.
        return Advice::new(Step::Talk, if u.route.is_empty() { Vec::new() } else { vec![Order::Hold { unit: id.clone() }] }).about(p);
    }
    // Who does not answer may still be seen to breathe, if they fill enough of the picture.
    let far = (p.at - u.at).length();
    let fov = (2.0 * (1.5 / far.max(1.0)).atan()).clamp(CLOSE_UP, NEAR);
    let watched = u.camera.on.is_some_and(|c| (c - p.at).length() < 1.5) && u.camera.fov < 1.3 * fov;
    let there = u.route.is_empty();
    // Nothing shows of them from here: closer, round whatever is in the way.
    let hidden = watched && hidden(u, p);
    let mut orders: Vec<Order> = shut(u).into_iter().collect();
    if buried(b, p.at) {
        // Only heat shows through the smoke.
        orders.extend(thermal(u, true));
    }
    if u.stuck || hidden || !bound_for(u, p.at.truncate(), 10.5) {
        let near = if hidden { (far - 2.0).clamp(1.5, 6.0) } else { 6.0 };
        orders.push(Order::Reach { unit: id.clone(), x: p.at.x, y: p.at.y, z: None, speed: Some(1.2), near: Some(near) });
    }
    // On the way there is only something to look at if they have been seen before.
    if !watched && (there || p.posture.is_some()) {
        orders.extend(watch(u, p.at + Vec3::Z * 0.2, fov));
    }
    Advice::new(Step::Meet, orders).about(p)
}

/// Whether there is an aircraft to look from above.
fn eyes(b: &Board) -> bool {
    b.units.iter().any(|o| matches!(o.model, Model::Hexa | Model::Quad) && o.harm.is_none())
}

/// Nobody goes into a burning building before all sides of it have been looked at and the seat of the fire is known, as long as
/// there is somebody to do that.
fn unscouted(b: &Board) -> bool {
    eyes(b) && b.blaze.as_ref().is_some_and(|f| f.sides.contains(&false) || f.burning && f.hot.is_empty())
}

/// The water off, if it runs or may start to.
fn shut(u: &UnitView) -> Option<Order> {
    u.nozzle.is_some_and(|n| n.open || n.auto).then(|| Order::Hose { unit: u.id.clone(), on: false, at: None, auto: false })
}

/// With the hose: water on whatever burns, from a place where the robot can stand it.
fn fight(u: &UnitView) -> Option<Advice> {
    let id = &u.id;
    let n = u.nozzle?;
    // Left to itself, the nozzle has shut already.
    let Some(a) = n.attack else { return shut(u).filter(|_| n.open).map(|off| Advice::new(Step::Shut, vec![off])) };
    let mut orders: Vec<Order> = thermal(u, true).into_iter().collect();
    // The stream goes from one place to the next by itself, and all of that fits into one picture.
    if u.camera.on.is_none_or(|c| (c - u.at).angle_between(a.at - u.at) > NEAR * 0.3) {
        orders.extend(watch(u, a.at, NEAR));
    }
    let step = if a.ready {
        if !u.route.is_empty() {
            orders.push(Order::Hold { unit: id.clone() });
        }
        if !n.auto {
            orders.push(Order::Hose { unit: id.clone(), on: true, at: None, auto: true });
        }
        Step::Douse
    } else {
        if u.stuck || !bound_for(u, a.stand, 0.8) {
            orders.push(Order::Reach { unit: id.clone(), x: a.stand.x, y: a.stand.y, z: None, speed: Some(1.2), near: None });
        }
        Step::Advance
    };
    Some(Advice::new(step, orders).at(a.at))
}

/// Searching under a roof: from one place to the next where most of what is left can be seen, looking all round, for as long as
/// there is such a place. An aisle nobody has looked into is only a small part of a hall.
fn indoors(b: &Board, u: &UnitView, skip: Skip) -> Option<Advice> {
    let id = &u.id;
    let (s, gap) = b.sectors.iter().filter(|s| s.inside && !skip(&s.name.en)).find_map(|s| Some((s, *s.gaps.first()?)))?;
    let place = Some(s.name.en.clone());
    let at = Some(gap.extend(u.at.z));
    if unscouted(b) && inside(&s.outline, gap) {
        return Some(Advice { place, at, ..Advice::new(Step::Stage, if u.route.is_empty() { Vec::new() } else { vec![Order::Hold { unit: id.clone() }] }) });
    }
    if let Some(a) = inspect(b, u, skip).or_else(|| recheck(b, u, skip, |c| own(b, u, c) && inside(&s.outline, c.at.truncate()))) {
        return Some(a);
    }
    // The smoke stays long after the fire is out, and only heat shows through it.
    let smoky = b.blaze.is_some();
    let mut orders: Vec<Order> = thermal(u, smoky).into_iter().collect();
    if !u.lamp {
        orders.push(Order::Lamp { unit: id.clone(), on: true });
    }
    // Smoke gathers under the roof: the camera stays below it.
    if smoky && u.mast > LOOKOUT + 0.1 {
        orders.push(Order::Mast { unit: id.clone(), up: LOOKOUT });
    }
    if u.camera.pan == 0.0 {
        orders.push(Order::Look { unit: id.clone(), yaw: u.camera.yaw, pitch: -0.1, fov: Some(NEAR), pan: PAN });
    }
    if u.stuck || (gap - u.at.truncate()).length() > 1.2 && !bound_for(u, gap, 1.0) {
        orders.push(Order::Reach { unit: id.clone(), x: gap.x, y: gap.y, z: None, speed: Some(1.0), near: None });
    }
    Some(Advice { place, at, ..Advice::new(Step::Search, orders) })
}

/// People one trip can take besides those already on board.
const SEATS: usize = 3;

fn sea(b: &Board, u: &UnitView, skip: Skip) -> Option<Advice> {
    let id = &u.id;
    let here = u.at.truncate();
    if let Some(a) = ready(u).or_else(|| report(b, u)) {
        return Some(a);
    }
    if let Some(a) = barred(b, u, 2.5, Order::Hold { unit: id.clone() }) {
        return Some(a);
    }
    let boat = |m| m == Model::Boat;
    let waiting = b
        .people
        .iter()
        .filter(|p| p.boat && (p.posture.is_some() || !eyes(b)) && p.stage < Stage::Extracting && p.responds != Some(false) && !p.open && !attended(b, u, p, boat) && !skip(&p.id))
        .min_by(|a, c| (!in_water(a)).cmp(&!in_water(c)).then((a.at.truncate() - here).length().total_cmp(&(c.at.truncate() - here).length())));
    let next = waiting.filter(|_| u.aboard < SEATS);
    let Some(p) = next else {
        if u.aboard == 0 {
            return None;
        }
        let shore = b.landings.iter().copied().chain([b.base]).min_by(|a, c| (*a - here).length().total_cmp(&(*c - here).length()))?;
        let orders =
            if !u.stuck && bound_for(u, shore, 9.0) { Vec::new() } else { vec![Order::Reach { unit: id.clone(), x: shore.x, y: shore.y, z: None, speed: Some(3.0), near: None }] };
        return Some(Advice::new(Step::Ashore, orders).at(shore.extend(u.at.z)));
    };
    let d = (p.at.truncate() - here).length();
    let mut orders = Vec::new();
    if !u.speaker {
        orders.push(Order::Speaker { unit: id.clone(), on: true });
    }
    let bound = |near: f64| !u.stuck && bound_for(u, p.at.truncate(), near);
    // Whoever is in the water needs an arm's length more: the current throws the bow about.
    let beside = if in_water(p) { 2.1 } else { 1.7 };
    let step = if d < beside + 0.4 {
        Step::Aboard
    } else if d > 10.0 {
        let spot = p.at.truncate() + away(u, p.at) * 6.0;
        if !bound(8.5) {
            orders.push(Order::Reach { unit: id.clone(), x: spot.x, y: spot.y, z: None, speed: Some(3.2), near: None });
        }
        Step::Fetch
    } else {
        if !bound(beside + 0.6) {
            orders.push(Order::Reach { unit: id.clone(), x: p.at.x, y: p.at.y, z: None, speed: Some(0.8), near: Some(beside) });
        }
        Step::Alongside
    };
    Some(Advice::new(step, orders).about(p))
}
