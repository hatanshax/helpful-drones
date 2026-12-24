//! What reaches the operator from the vehicles: link, picture, sound, gas, and changes worth a line in the log.

use crate::env::sound::{self, Cry, Noise};
use crate::log::{Fact, Mark};
use crate::ops::clues::HIDDEN;
use crate::people::Stage;
use crate::sense::camera::Target;
use crate::sim::Sim;
use crate::twin::SIDES;
use crate::unit::{Craft, Harm, Hop, Model, Why};
use hd_physics::{Vec3, power};

/// Seconds of silence beside a ruin after which nobody can be said to have been overheard: people knock in bursts and
/// rest in between.
pub const LISTEN: f64 = 10.0;
/// Share of the lower explosive limit at which a detector sounds, %.
pub const ALARM: f64 = 10.0;
/// How far around a detector a marked hazard is taken to be the leak it smells, m.
const WHIFF: f64 = 16.0;

#[derive(Clone, Default)]
pub struct Before {
    flying: bool,
    lost: bool,
    harm: Option<Harm>,
    failed: usize,
    duty: Option<Why>,
}

pub fn radio(s: &mut Sim, dt: f64) {
    // Whoever flies within reach of the antenna passes on the others. There is one hop at most: two that are both out of
    // reach would keep each other up.
    let hops: Vec<(usize, Hop)> = s.units.iter().enumerate().filter(|(_, u)| u.relay && u.airborne() && u.harm.is_none()).map(|(k, u)| (k, u.hop(&s.world, s.base))).collect();
    for (k, u) in s.units.iter_mut().enumerate() {
        u.listen_for(&s.world, s.base, hops.iter().filter(|(by, _)| *by != k).map(|(_, hop)| hop), dt);
    }
}

pub fn sight(s: &mut Sim, dt: f64) {
    let targets: Vec<Option<Target>> = s.people.iter().map(|p| (p.stage < Stage::Safe && p.aboard.is_none() && p.crew.is_none()).then(|| p.target())).collect();
    let far = s.scenario.weather.visibility;
    let Sim { units, people, reports, world, twin, smoke, time, ops, .. } = s;
    let smoke = smoke.as_ref();
    for (k, u) in units.iter_mut().enumerate() {
        let thermal = u.eye.thermal;
        // Koschmieder: contrast falls to 5 % at the meteorological visibility. Heat gets through mist better.
        let fog = if thermal { 1.4 } else { 3.0 } / far;
        let clear = |a: Vec3, b: Vec3| (-fog * (b - a).length()).exp() * smoke.map_or(1.0, |m| m.clear(a, b, thermal));
        let lit = if u.lamp { 1.0 } else { 0.97 };
        u.look(world, &targets, dt, |a, b| clear(a, b) * lit);
        let error = u.gnss.error;
        let shapes: Vec<(Vec3, f64)> = u.watch.sightings.iter().map(|v| (v.at + error, v.confidence)).collect();
        for (v, known) in u.watch.sightings.iter_mut().zip(ops.clues.known(&shapes)) {
            v.known = known;
            if let Some(i) = v.person.filter(|_| v.confidence > 0.5) {
                people[i].sighted = true;
                // Marked by hand, they are now put where they really are.
                if people[i].stage == Stage::Located {
                    reports.iter_mut().filter(|r| r.person == Some(i) && !r.sure).for_each(|r| (r.at, r.sure) = (v.at + error, true));
                }
            }
        }
        let least = |at: Vec3, barred: u32| match u.craft {
            Craft::Ground(_) => HIDDEN * f64::from(twin.faces(u.nav.pos.truncate(), at.truncate())),
            // There is no side left to look from.
            _ => f64::from((twin.hidden(at) | barred).count_ones() as usize == SIDES),
        };
        ops.clues.look(k, u, world, *time, dt, clear, least);
        if !u.watching() {
            continue;
        }
        let pose = u.eye.pose(&u.frame(world));
        twin.observe(world, &u.eye, &pose, u.body(), *time, clear);
    }
}

pub fn sound(s: &mut Sim) {
    let time = s.time;
    let cries: Vec<Cry> = s
        .people
        .iter()
        .enumerate()
        .filter_map(|(who, p)| Some(Cry { who, at: p.at + Vec3::Z * 0.4, level: p.calling(time)?, knock: p.spec.call == Some(crate::scenario::Call::Knock) }))
        .collect();
    let mut noises: Vec<Noise> = s.units.iter().map(|u| Noise { from: Some(u.body()), at: u.frame(&s.world).p, level: u.loudness().0, aloft: u.airborne() }).collect();
    let quiet = time < s.quiet_until;
    noises.extend(s.crews.iter().filter_map(|c| Some(Noise { from: None, at: c.at + Vec3::Z, level: c.loudness(quiet)?, aloft: false })));
    noises.extend(s.visitor.as_ref().and_then(|v| v.at(time)).map(|at| Noise { from: None, at, level: 118.0, aloft: true }));
    let w = &s.scenario.weather;
    let ambient = sound::ambient(w.rain, w.wind);
    let mut found = Vec::new();
    for (k, u) in s.units.iter_mut().enumerate() {
        u.hark(&s.world, &cries, &noises, ambient);
        if u.model == Model::Crawler && u.harm.is_none() {
            let at = u.frame(&s.world).p.truncate();
            for (t, b) in s.ops.listened.iter_mut().zip(&s.site.buildings).filter(|(t, b)| b.ruin.is_some() && **t < LISTEN) {
                *t = if (b.spec.at - at).length() < u.earshot { *t + 0.1 } else { 0.0 };
            }
        }
        if u.link.video > 0.1
            && u.harm.is_none()
            && let Some(h) = u.hearing.filter(|h| h.margin > sound::CLEAR)
            && let Some(i) = h.person
        {
            found.push((k, i));
            s.ops.clues.hark(k, u, time, &h);
        }
    }
    for (k, i) in found {
        if s.ops.fresh("heard", k, i, time, f64::INFINITY) {
            let unit = s.units[k].id.clone();
            s.note(Some(k), Fact::Heard { unit });
        }
        s.people[i].advance(Stage::Suspected, time);
    }
}

/// Propane is heavier than air: only what drives along the ground smells it.
pub fn gas(s: &mut Sim) {
    let mut alarms = Vec::new();
    for (k, u) in s.units.iter_mut().enumerate() {
        let at = u.frame(&s.world).p.truncate();
        u.gas = s.leaks.iter().map(|l| 120.0 * (-2.5 * power((l.at - at).length() / l.radius, 2)).exp()).fold(0.0, f64::max) * (-u.around.height / 0.8).exp();
        if u.gas > ALARM {
            alarms.push(k);
        }
    }
    for k in alarms {
        let at = s.units[k].nav.pos.truncate();
        s.reports.iter_mut().filter(|r| r.mark == Mark::Hazard && (r.at.truncate() - at).length() < WHIFF).for_each(|r| r.gas = true);
        if s.ops.fresh("gas", k, 0, s.time, 60.0) {
            let unit = s.units[k].id.clone();
            s.note(Some(k), Fact::Gas { unit });
        }
    }
}

/// Turns changes of state into log entries, and finishes work on vehicles at the command post.
pub fn changes(s: &mut Sim) {
    for k in 0..s.units.len() {
        let done = s.units[k].service.as_ref().is_some_and(|(t, _)| *t <= s.time);
        if done && let Some((_, cargo)) = s.units[k].service.take() {
            let u = &mut s.units[k];
            u.cargo = cargo;
            u.battery_mut().charge = 1.0;
            u.checked = false;
            if let Craft::Air(c) = &mut u.craft {
                c.failed.fill(false);
            }
            u.trim(&mut s.world);
            s.ops.before[k].failed = 0;
        }
        let u = &s.units[k];
        let (id, charge) = (u.id.clone(), u.battery().charge);
        let now = Before {
            flying: u.airborne(),
            lost: u.link.silent > 2.0,
            harm: u.harm,
            failed: if let Craft::Air(c) = &u.craft { c.failed.iter().filter(|f| **f).count() } else { 0 },
            duty: u.duty,
        };
        let had = std::mem::replace(&mut s.ops.before[k], now.clone());
        let checked = u.checked;
        let mut say = |fact| s.log.add(s.time, Some(s.units[k].nav.pos.truncate()), fact);
        if now.harm.is_some() && had.harm.is_none() {
            say(Fact::Harmed { unit: id.clone(), harm: now.harm.unwrap_or(Harm::Crashed) });
        }
        if now.failed > had.failed {
            say(Fact::PropellerLost { unit: id.clone() });
        }
        if now.flying && !had.flying {
            say(Fact::TookOff { unit: id.clone(), checked });
        }
        if had.flying && !now.flying && now.harm.is_none() {
            say(Fact::Landed { unit: id.clone(), charge });
        }
        if now.lost && !had.lost && now.harm.is_none() {
            say(Fact::LinkLost { unit: id.clone() });
        }
        if had.lost && !now.lost {
            say(Fact::LinkBack { unit: id.clone() });
        }
        if let Some(why) = now.duty.filter(|_| now.duty != had.duty) {
            say(Fact::Returning { unit: id.clone(), why });
        }
        // A flight ends when the rotors stop; the next one needs its own check.
        if had.flying && !now.flying {
            s.units[k].checked = false;
        }
        if s.units[k].model == Model::Crawler {
            let u = &mut s.units[k];
            let step = (u.mast_goal - u.mast).clamp(-0.05, 0.05);
            if step.abs() > 1e-6 {
                u.mast += step;
                u.trim(&mut s.world);
            }
        }
    }
}
