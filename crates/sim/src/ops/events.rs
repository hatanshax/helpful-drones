//! What the scenario has in store: aftershocks, crewed helicopters, messages.

use super::help;
use crate::env::Quake;
use crate::layer;
use crate::log::Fact;
use crate::people::{Person, Stage, Work};
use crate::scenario::{Event, Posture};
use crate::sim::{Sim, Visitor};
use crate::site::props;
use crate::site::spec::Prop;
use crate::unit::Craft;
use hd_physics::{Vec2, Vec3};

/// Announced shaking.
#[derive(Clone, Debug)]
pub struct Shake {
    pub at: f64,
    pub quake: Quake,
    pub debris: Vec<Prop>,
    struck: bool,
}

/// What comes down hurts whoever is so close, m.
const FALL: f64 = 2.5;

impl Shake {
    /// Whether something is going to come down so close: everybody sees a cracked wall and a leaning pole.
    pub fn threatens(&self, p: Vec2, within: f64) -> bool {
        self.debris.iter().any(|d| (d.at - p).length() < FALL + within)
    }
}

/// How a crewed helicopter came here to fetch somebody: seconds for the visit, and from where to where.
#[derive(Clone, Copy)]
pub struct Sortie {
    seconds: f64,
    line: [Vec3; 2],
}

/// Seconds from calling the helicopter until it is there, and for one visit unless the scenario says something else.
const RETURN: f64 = 150.0;
const VISIT: f64 = 120.0;
/// How far off it appears, and how high above the hills it passes, m.
const AFAR: Vec2 = Vec2::new(420.0, 120.0);
/// Seconds somebody has to be cut off before it is called for them: heat and mistaken marks may pass.
const PATIENCE: f64 = 90.0;
/// Free sky it needs above whoever it hoists, m.
const HOIST: f64 = 40.0;

pub fn step(s: &mut Sim) {
    recall(s);
    // One helicopter at a time.
    while s.events.last().is_some_and(|e| e.0 <= s.time && !(s.visitor.is_some() && matches!(e.1, Event::Helicopter { .. }))) {
        if let Some((_, event)) = s.events.pop() {
            begin(s, event);
        }
    }
    shake(s);
    fly(s);
}

fn begin(s: &mut Sim, event: Event) {
    match event {
        Event::Aftershock { at, peak, seconds, debris, .. } => {
            s.note(None, Fact::ShakeWarning { seconds: at - s.time });
            s.ops.shake = Some(Shake { at, quake: Quake::new(peak, seconds, s.scenario.seed ^ at as u64), debris, struck: false });
        }
        Event::Helicopter { at, warning, seconds, line, lift } => {
            let fetches = !lift.is_empty();
            if fetches {
                s.ops.sortie = Some(Sortie { seconds, line });
            }
            let first = waiting(s).first().filter(|_| fetches).map(|i| s.people[*i].spec.id.clone());
            // It came for them earlier than the scenario had in mind.
            if fetches && first.is_none() && lift.iter().all(|id| s.people.iter().any(|p| p.spec.id == *id && p.stage == Stage::Safe)) {
                return;
            }
            let start = at.max(s.time + warning);
            s.note(None, Fact::HelicopterDue { seconds: start - s.time, person: first });
            s.visitor = Some(Visitor { line, start, seconds, fetches, lift: Vec::new(), over: None });
        }
        Event::Note { text, place, .. } => {
            s.ops.calls.extend(place.map(|p| (s.time, p)));
            s.log.add(s.time, place, Fact::Note { text });
        }
    }
}

/// Whether the scenario leaves somebody to the helicopter.
fn meant(s: &Sim, p: &Person) -> bool {
    s.scenario.events.iter().any(|e| matches!(e, Event::Helicopter { lift, .. } if lift.contains(&p.spec.id)))
}

/// Whether somebody depends on the helicopter: they were meant to, or no crew can get to them and no boat can take them, because
/// there is none, it does not get there, or they have become too weak to climb into it. A leak that keeps crews away gets shut.
pub fn by_air(s: &Sim, p: &Person) -> bool {
    if meant(s, p) {
        return true;
    }
    if p.stage < Stage::Contacted || p.open || p.wants.is_some() {
        return false;
    }
    let afloat = help::afloat(s, p.at);
    let boat = afloat && s.units.iter().any(|u| matches!(u.craft, Craft::Sea(_)) && u.harm.is_none());
    let leak = s.reports.iter().any(|r| r.gas && !r.gone);
    let cut_off = !boat && !leak && p.cut.is_some_and(|t| s.time - t > PATIENCE);
    (cut_off || afloat && !p.conscious()) && s.world.clear(p.at + Vec3::Z * 2.0, p.at + Vec3::Z * HOIST, layer::SOLID, None)
}

/// Whom the helicopter has to fetch, the weakest first: their place has been reported, and nobody else has them.
fn waiting(s: &Sim) -> Vec<usize> {
    let waits = |p: &Person| (Stage::Located..Stage::Safe).contains(&p.stage) && p.crew.is_none() && p.aboard.is_none() && by_air(s, p);
    let mut out: Vec<usize> = (0..s.people.len()).filter(|i| waits(&s.people[*i])).collect();
    out.sort_by_key(|i| s.people[*i].conscious());
    out
}

/// Calls the helicopter for whoever can no longer be helped in another way, and once more for whoever was found too late for it.
fn recall(s: &mut Sim) {
    let soon = s.time + RETURN + VISIT;
    if s.visitor.is_some() || s.events.iter().any(|e| e.0 < soon && matches!(e.1, Event::Helicopter { .. })) {
        return;
    }
    let known = s.ops.sortie;
    let Some(first) = waiting(s).into_iter().find(|i| known.is_some() || !meant(s, &s.people[*i])) else { return };
    let Sortie { seconds, line } = known.unwrap_or_else(|| approach(s, s.people[first].at.truncate()));
    let lift = vec![s.people[first].spec.id.clone()];
    begin(s, Event::Helicopter { at: s.time + RETURN, warning: RETURN, seconds, line, lift });
}

/// Straight over a place against the wind, clear of the hills.
fn approach(s: &Sim, to: Vec2) -> Sortie {
    let out = s.air.way() * AFAR.x;
    let top = (0..=20).map(|k| to + out * (k as f64 * 0.1 - 1.0)).map(|p| s.site.now.height(p.x, p.y)).fold(f64::NEG_INFINITY, f64::max);
    Sortie { seconds: VISIT, line: [to + out, to - out].map(|p| p.extend(top + AFAR.y)) }
}

fn shake(s: &mut Sim) {
    let Some(mut now) = s.ops.shake.take() else { return };
    if s.time < now.at {
        s.ops.shake = Some(now);
        return;
    }
    if s.quake.is_none() {
        s.quake = Some((now.quake.clone(), now.at));
        s.note(None, Fact::Shaken);
    }
    // The strongest motion comes early.
    if !now.struck && s.time > now.at + now.quake.seconds * 0.2 {
        now.struck = true;
        strike(s, &now.debris);
    }
    if s.time > now.at + now.quake.seconds {
        s.quake = None;
        return;
    }
    s.ops.shake = Some(now);
}

/// Weakened structures move again; whoever is still inside or beside them is caught.
fn strike(s: &mut Sim, debris: &[Prop]) {
    let shaky = |p: Vec2, grow: f64| s.site.ruined(p, grow) || debris.iter().any(|d| (d.at - p).length() < FALL);
    let caught: Vec<usize> = (0..s.crews.len()).filter(|k| !matches!(s.crews[*k].work, Work::Hurt) && shaky(s.crews[*k].at.truncate(), 2.0)).collect();
    let buried: Vec<usize> =
        (0..s.people.len()).filter(|i| s.people[*i].stage < Stage::Safe && s.people[*i].spec.building.is_some() && shaky(s.people[*i].at.truncate(), 0.0)).collect();
    for k in caught {
        if let Work::Freeing { person, .. } | Work::Carrying { person } = s.crews[k].work {
            s.people[person].crew = None;
        }
        s.crews[k].work = Work::Hurt;
        let (crew, at) = (s.crews[k].id.clone(), s.crews[k].at.truncate());
        s.log.add(s.time, Some(at), Fact::CrewHurt { crew });
    }
    for i in buried {
        s.people[i].vitality = (s.people[i].vitality - 0.05).max(0.05);
    }
    for p in debris {
        props::install(p, &s.site.now, s.site.sea, &mut s.world);
    }
    s.world.prepare();
    s.debris.extend(debris.iter().cloned());
    s.scenery += 1;
    // What was surveyed near damaged buildings no longer counts.
    let spots: Vec<(Vec2, f64)> =
        s.site.buildings.iter().filter(|b| b.ruin.is_some()).map(|b| (b.spec.at, b.spec.size.length() * 0.5 + 3.0)).chain(debris.iter().map(|d| (d.at, 6.0))).collect();
    for (at, r) in spots {
        s.twin.forget(at, r);
    }
    for d in debris {
        s.twin.refresh(&s.world, Some((d.at, 8.0)));
    }
}

fn fly(s: &mut Sim) {
    let Some(mut v) = s.visitor.take() else { return };
    if s.time > v.start + v.seconds {
        s.note(None, Fact::HelicopterGone);
        return;
    }
    // Until it arrives, others may need it more. Whoever floats drifts on, and it stays above them.
    if v.fetches && s.time < v.start {
        v.lift = waiting(s).into_iter().take(1).collect();
    }
    if !v.lifting(s.time) {
        v.over = v.lift.first().map(|i| s.people[*i].at);
    }
    s.visitor = Some(v.clone());
    if let Some(p) = v.at(s.time) {
        for k in 0..s.units.len() {
            let near = s.units[k].airborne() && (s.units[k].nav.pos - p).truncate().length() < 260.0;
            if near && s.ops.fresh("conflict", k, 0, s.time, f64::INFINITY) {
                let unit = s.units[k].id.clone();
                s.note(Some(k), Fact::Conflict { unit });
            }
        }
        if v.lifting(s.time) {
            for i in v.lift.iter().copied() {
                let q = &mut s.people[i];
                if q.stage == Stage::Safe || q.crew.is_some() || q.aboard.is_some() {
                    continue;
                }
                if let Some(hook) = v.hook(s.time) {
                    (q.at, q.posture) = (hook - Vec3::Z * 0.9, Posture::Sitting);
                }
                q.flown = v.hoisted(s.time);
                if q.flown {
                    help::deliver(s, i);
                } else {
                    help::take(s, i);
                }
            }
        }
    }
}
