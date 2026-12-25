//! From the air: seeing first, then things to hold on to, then a voice, and searching for whoever is still missing.

use super::picture::{CLOSE_UP, SWIMMER, WIDE, inspect, recheck, report, thermal, watch};
use super::travel::{away, stop};
use super::{Advice, Mute, Skip, Step, ready};
use crate::place::{attended, bound_for, buried, complete, in_water, robot, roofed, rubble, wall};
use hd_sim::log::EMPTY;
use hd_sim::order::{Order, Stop};
use hd_sim::people::Stage;
use hd_sim::physics::{Vec2, Vec3};
use hd_sim::twin::{PERCH, beside, inside};
use hd_sim::unit::{Item, Model};
use hd_sim::vehicle::Mode;
use hd_sim::view::{Board, PersonView, SectorView, UnitView};
use std::collections::BTreeMap;

/// Seconds before a crewed helicopter arrives by which every aircraft has to be down.
const DOWN: f64 = 30.0;
/// Heights above people in metres: to talk from, to throw a buoy from, to lower a parcel from. All well clear of the downwash.
pub(super) const TALK: f64 = PERCH[1];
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
/// How far down the camera looks while searching, and how far off that still does, rad.
const STEEP: f64 = -1.15;
const ASKEW: f64 = 0.3;

pub(super) fn next(b: &Board, u: &UnitView, skip: Skip, mute: &BTreeMap<usize, Mute>) -> Option<Advice> {
    let id = &u.id;
    let closing = b.airspace_closed || b.helicopter.is_some_and(|t| t < u.back + DOWN);
    let homing = matches!(u.mode, Some(Mode::Home | Mode::Land));
    let go_home = |step| Some(Advice::new(step, vec![Order::Mode { unit: id.clone(), mode: Mode::Home }]));
    let task = errand(b, u, skip, mute);
    if !u.flying {
        if u.service.is_some() {
            return ready(u);
        }
        let load = load(b, u);
        if task.is_none() && load.is_none() {
            return None;
        }
        if u.attended && (u.charge < 0.5 || load.is_some()) {
            return Some(Advice::new(Step::Service, vec![Order::Service { unit: id.clone(), cargo: load.unwrap_or_else(|| u.cargo.clone()) }]));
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

/// The camera steeply ahead and wide open, as for searching.
fn ahead(u: &UnitView) -> Order {
    Order::Look { unit: u.id.clone(), yaw: 0.0, pitch: STEEP, fov: Some(WIDE), pan: 0.0 }
}

/// Brings it back there after a closer look, or after somebody has turned it away. What is still turning gets its time.
fn straighten(u: &UnitView) -> Vec<Order> {
    let c = &u.camera;
    let astray = c.on.is_some() || c.yaw.abs() > ASKEW || (c.pitch - STEEP).abs() > ASKEW || c.fov < WIDE * 0.8;
    if c.settled && astray { vec![ahead(u)] } else { Vec::new() }
}

fn scan(u: &UnitView, route: Vec<Stop>) -> Vec<Order> {
    let id = &u.id;
    let mut out = vec![ahead(u), Order::Go { unit: id.clone(), route, over: true }];
    out.extend(thermal(u, false));
    if u.speaker {
        out.push(Order::Speaker { unit: id.clone(), on: false });
    }
    out
}

/// What to load so that somebody gets what no aircraft has for them: that, with whatever else was asked for, and of the rest
/// on board as much as still fits.
fn load(b: &Board, u: &UnitView) -> Option<Vec<Item>> {
    let asked: Vec<Item> = b.people.iter().filter(|p| p.stage < Stage::Extracting && p.crew.is_none()).filter_map(|p| p.needs).collect();
    let carried = |i: &Item| b.units.iter().any(|o| o.model.flies() && o.harm.is_none() && o.cargo.contains(i));
    let fits = |cargo: &[Item], i: &Item| cargo.iter().map(|c| c.mass()).sum::<f64>() + i.mass() <= u.capacity;
    let (mut cargo, rest): (Vec<Item>, Vec<Item>) = u.cargo.iter().partition(|i| asked.contains(i));
    let kept = cargo.len();
    for i in asked.into_iter().filter(|i| !carried(i)) {
        if !cargo.contains(&i) && fits(&cargo, &i) {
            cargo.push(i);
        }
    }
    if cargo.len() == kept {
        return None;
    }
    for i in rest {
        if fits(&cargo, &i) {
            cargo.push(i);
        }
    }
    Some(cargo)
}

/// What there is to do in the air. Holds only advice without orders while the right thing is under way.
fn errand(b: &Board, u: &UnitView, skip: Skip, mute: &BTreeMap<usize, Mute>) -> Option<Advice> {
    let id = &u.id;
    let here = u.at.truncate();
    // Whom nobody has had a proper look at yet, marked by hand or from a shape that would not go away, shows from above as well,
    // unless they lie under rubble.
    let shows = |p: &PersonView| p.posture.is_some() || !rubble(b, p);
    let seen = || b.people.iter().filter(|p| shows(p) && p.stage < Stage::Extracting && !buried(b, p.at) && !attended(b, u, p, Model::flies) && !robot(b, p) && !skip(&p.id));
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
        let close = if in_water(p) { SWIMMER } else { CLOSE_UP };
        let there = (here - spot).length() < 5.0 && (u.at.z - p.at.z - height).abs() < 4.0;
        let watched = u.camera.on.is_some_and(|on| (on - p.at).length() < 3.0) && u.camera.fov < close * 1.3;
        if u.route.is_empty() && there && u.speaker && watched && u.speed < 1.5 {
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
        let mut orders = watch(u, p.at + Vec3::Z * if height < TALK { 1.2 } else { 0.4 }, close);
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
        let under_way = bound_for(u, Vec2::new(route[route.len() - 1].x, route[route.len() - 1].y), 6.0) || bound_for(u, at, 6.0);
        let orders = if under_way { straighten(u) } else { scan(u, route) };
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
        return Some(Advice { place: Some(s.name.en.clone()), ..Advice::new(Step::Search, straighten(u)) });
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

/// Above the nearest vehicle that has fallen silent where it has something to do, unless another aircraft is there.
fn relay(b: &Board, u: &UnitView, skip: Skip, mute: &BTreeMap<usize, Mute>) -> Option<Advice> {
    let far = |m: &Mute| (m.at - u.at).truncate().length();
    let above = |o: &UnitView, m: &Mute| o.flying && o.harm.is_none() && ((o.at - m.at).truncate().length() < 2.0 * PERCH[0] || bound_for(o, m.at.truncate(), 2.0 * PERCH[0]));
    let taken = |m: &Mute| b.units.iter().any(|o| o.id != u.id && above(o, m));
    let m = mute.values().filter(|m| !skip(&m.unit) && !taken(m)).min_by(|a, c| far(a).total_cmp(&far(c)))?;
    let spot = m.at.truncate() + beside(away(u, m.at), &m.hidden) * PERCH[0];
    let there = u.route.is_empty() && (u.at.truncate() - spot).length() < 5.0 && (u.at.z - m.at.z - TALK).abs() < 4.0;
    let mut orders: Vec<Order> = (!u.relay).then(|| Order::Relay { unit: u.id.clone(), on: true }).into_iter().collect();
    if !there && !bound_for(u, spot, 5.0) {
        orders.extend(watch(u, m.at, WIDE));
        orders.push(Order::Go { unit: u.id.clone(), route: vec![stop(u, spot, m.at.z + TALK, 11.0)], over: true });
    }
    Some(Advice { place: Some(m.unit.clone()), ..Advice::new(Step::Relay, orders).at(m.at) })
}

/// A building on fire is looked at from all sides before anything else; then its heat shows from above where it burns.
fn size_up(b: &Board, u: &UnitView, skip: Skip) -> Option<Advice> {
    let f = b.blaze.as_ref()?;
    let id = &u.id;
    let here = u.at.truncate();
    let middle = f.outline.iter().sum::<Vec2>() / 4.0;
    let does = |step: Step, orders: Vec<Order>| Some(Advice { place: Some(format!("{step:?}")), at: Some(middle.extend(u.home.z)), ..Advice::new(step, orders) });
    // Once it is on its way there, only the camera may have to be brought back.
    let back = |at: Vec3| {
        let astray = u.camera.on.is_none_or(|on| (on - at).length() > 2.0) || u.camera.fov < WIDE * 0.8;
        if u.camera.settled && astray { watch(u, at, WIDE) } else { Vec::new() }
    };
    if f.sides.contains(&false) && !skip("SizeUp") {
        let face = middle.extend(u.home.z + 2.5);
        // Both ends of every side, a little way off, so that corners are cut.
        let ends: Vec<Vec2> = (0..4)
            .flat_map(|i| {
                let (a, c) = (f.outline[i], f.outline[(i + 1) % 4]);
                let out = -(c - a).normalize().perp() * LAP;
                [a + out, c + out]
            })
            .collect();
        if ends.iter().any(|p| bound_for(u, *p, 1.0)) {
            return does(Step::SizeUp, back(face));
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
        let mut orders = watch(u, face, WIDE);
        orders.extend(thermal(u, false));
        orders.push(Order::Go { unit: id.clone(), route, over });
        return does(Step::SizeUp, orders);
    }
    if f.burning && f.hot.is_empty() && !skip("FindFire") {
        let roof = middle.extend(f.top);
        let spot = middle + away(u, roof) * 9.0;
        let z = f.top + 15.0;
        if bound_for(u, spot, 4.0) || ((here - spot).length() < 4.0 && (u.at.z - z).abs() < 3.0 && u.camera.thermal) {
            let mut orders = back(roof);
            orders.extend(thermal(u, true));
            return does(Step::FindFire, orders);
        }
        let mut orders = watch(u, roof, WIDE);
        orders.extend(thermal(u, true));
        orders.push(Order::Go { unit: id.clone(), route: vec![stop(u, spot, z, 6.0)], over: true });
        return does(Step::FindFire, orders);
    }
    None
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
