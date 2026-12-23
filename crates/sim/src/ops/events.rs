//! What the scenario has in store: aftershocks, crewed helicopters, messages.

use super::help;
use crate::env::Quake;
use crate::log::Fact;
use crate::people::{Person, Stage, Work};
use crate::scenario::{Event, Posture};
use crate::sim::{Sim, Visitor};
use crate::site::props;
use crate::site::spec::Prop;
use hd_physics::{Vec2, Vec3};

/// Announced shaking.
#[derive(Clone, Debug)]
pub struct Shake {
    pub at: f64,
    pub quake: Quake,
    pub debris: Vec<Prop>,
    struck: bool,
}

/// A crewed helicopter that has been here before, and whom it could not take along then.
pub struct Sortie {
    seconds: f64,
    line: [Vec3; 2],
    lift: Vec<String>,
}

/// Seconds from calling it once more until it is back.
const RETURN: f64 = 150.0;

pub fn step(s: &mut Sim) {
    recall(s);
    while s.events.last().is_some_and(|e| e.0 <= s.time) {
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
        Event::Helicopter { at, seconds, line, lift, .. } => {
            s.note(None, Fact::HelicopterDue { seconds: at - s.time });
            let over = lift.iter().filter_map(|id| s.people.iter().find(|p| p.spec.id == *id)).filter(|p| p.stage < Stage::Safe).map(|p| p.at).next();
            s.ops.sortie = (!lift.is_empty()).then(|| Sortie { seconds, line, lift: lift.clone() });
            s.visitor = Some(Visitor { line, start: at, seconds, over, lift });
        }
        Event::Note { text, place, .. } => {
            s.ops.calls.extend(place.map(|p| (s.time, p)));
            s.log.add(s.time, place, Fact::Note { text });
        }
    }
}

/// Whether a helicopter can take somebody: their place has been reported, and nobody else has them.
fn waits(p: &Person, lift: &[String]) -> bool {
    lift.contains(&p.spec.id) && (Stage::Located..Stage::Safe).contains(&p.stage) && p.crew.is_none() && p.aboard.is_none()
}

/// Whoever was found too late for the helicopter is not left behind: it is called once more.
fn recall(s: &mut Sim) {
    let Some(Sortie { seconds, line, lift }) = s.ops.sortie.take_if(|k| s.visitor.is_none() && s.people.iter().any(|p| waits(p, &k.lift))) else { return };
    begin(s, Event::Helicopter { at: s.time + RETURN, warning: RETURN, seconds, line, lift });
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
    let shaky = |p: Vec2, grow: f64| s.site.buildings.iter().any(|b| b.ruin.is_some() && b.covers(p, grow)) || debris.iter().any(|d| (d.at - p).length() < 2.5);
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
    let Some(v) = s.visitor.clone() else { return };
    if s.time < v.start - 15.0 {
        return;
    }
    if s.time > v.start + v.seconds {
        s.visitor = None;
        s.note(None, Fact::HelicopterGone);
        return;
    }
    if let Some(p) = v.at(s.time) {
        for k in 0..s.units.len() {
            let near = s.units[k].airborne() && (s.units[k].nav.pos - p).truncate().length() < 260.0;
            if near && s.ops.fresh("conflict", k, 0, s.time, f64::INFINITY) {
                let unit = s.units[k].id.clone();
                s.note(Some(k), Fact::Conflict { unit });
            }
        }
        if v.lifting(s.time) {
            for i in 0..s.people.len() {
                if !waits(&s.people[i], &v.lift) {
                    continue;
                }
                let q = &mut s.people[i];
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
