//! Help reaching people: a voice, supplies, a way out on foot, a boat to climb into.

use crate::layer;
use crate::log::Fact;
use crate::people::{Person, Stage, Work};
use crate::scenario::Posture;
use crate::sim::{BLOW, Sim, shape};
use crate::surface::Surface;
use crate::unit::{Craft, Item};
use hd_physics::{Vec2, Vec3};

/// Seconds of talk that make a contact, and between two lines of what they tell.
const GREETING: f64 = 5.0;
/// Average weight of a person, kg.
const WEIGHT: f64 = 62.0;
/// Seconds it takes to climb aboard.
pub const CLIMB: f64 = 3.0;
/// Where a boat's jets come out.
const STERN: Vec3 = Vec3::new(-1.2, 0.0, 0.0);

fn say(s: &mut Sim, i: usize, fact: Fact) {
    let at = s.people[i].at.truncate();
    s.log.add(s.time, Some(at), fact);
}

fn advance(s: &mut Sim, i: usize, stage: Stage) {
    if s.people[i].advance(stage, s.time) {
        if stage == Stage::Contacted {
            // Talking tells where they really are.
            let at = s.people[i].at;
            s.reports.iter_mut().filter(|r| r.person == Some(i)).for_each(|r| r.at = at);
        }
        let person = s.people[i].spec.id.clone();
        say(s, i, Fact::Progress { person, stage });
    }
}

/// Somebody has them and is bringing them out.
pub fn take(s: &mut Sim, i: usize) {
    advance(s, i, Stage::Extracting);
}

/// Where the next person handed over will be seated.
pub fn seat(s: &Sim) -> (Vec2, f64) {
    s.scenario.seat(s.people.iter().filter(|p| p.stage == Stage::Safe && !p.flown).count())
}

/// Handed over to medics, who look after them where they are.
pub fn deliver(s: &mut Sim, i: usize) {
    let p = &mut s.people[i];
    (p.crew, p.aboard) = (None, None);
    p.path.clear();
    p.posture = if p.conscious() { Posture::Sitting } else { Posture::Lying };
    let (person, vitality) = (p.spec.id.clone(), p.vitality);
    advance(s, i, Stage::Safe);
    say(s, i, Fact::HandedOver { person, vitality });
}

/// Handed over at the reception, on a seat or a mat.
pub fn settle(s: &mut Sim, i: usize) {
    let (place, yaw) = seat(s);
    let floor = s.footing(place);
    (s.people[i].at, s.people[i].yaw) = (place.extend(floor), yaw);
    deliver(s, i);
}

/// Conversation through the loudspeaker, and a close look at those who do not answer.
pub fn talk(s: &mut Sim, dt: f64) {
    for i in 0..s.people.len() {
        let p = &s.people[i];
        if p.stage < Stage::Located || p.stage >= Stage::Extracting {
            s.people[i].hail = 0.0;
            continue;
        }
        let ear = p.ear();
        let mut pace = 0.0_f64;
        let mut near = 0.0_f64;
        for u in &s.units {
            if u.harm.is_some() || u.link.control <= 0.0 {
                continue;
            }
            let at = u.frame(&s.world).p;
            let d = (at - ear).length();
            if u.speaker && p.conscious() {
                let reached = match &u.craft {
                    Craft::Ground(_) => d < 9.0,
                    Craft::Sea(_) => d < 30.0,
                    Craft::Air(_) => d < 45.0 && s.world.clear(at, ear, layer::OPAQUE, Some(u.body())),
                };
                if reached {
                    // Rotor noise makes every sentence a repetition.
                    pace = pace.max(if u.airborne() { 0.6 } else { 1.0 });
                }
            }
            // Large enough in the picture, whichever way they lie, to see whether they move and breathe.
            let close = |f: &[f64; 4]| (f[2] - f[0]).max(f[3] - f[1]) > 0.2;
            if !p.conscious() && u.watch.sightings.iter().any(|v| v.person == Some(i) && close(&v.frame)) {
                near = 1.0;
            }
        }
        if p.conscious() && p.kit.contains(&Item::Handset) {
            pace = 1.0;
        }
        let p = &mut s.people[i];
        p.hail = pace;
        p.talked += pace * dt;
        p.watched += near * dt;
        let (talked, told, watched) = (p.talked, p.told, p.watched);
        if talked > GREETING || watched > GREETING {
            advance(s, i, Stage::Contacted);
        }
        if pace > 0.0 && talked > GREETING * told as f64 && told < s.people[i].spec.story.len() {
            let line = s.people[i].spec.story[told].clone();
            s.people[i].told += 1;
            let person = s.people[i].spec.id.clone();
            say(s, i, Fact::Spoke { person, line });
        }
    }
}

/// Parcels that landed within reach.
pub fn supply(s: &mut Sim) {
    for t in s.world.touches() {
        if let Some(d) = s.drops.iter_mut().find(|d| d.body == t.body) {
            d.landed = true;
        }
    }
    // Bottles burst when dropped from more than a storey.
    for t in s.blows.iter().filter(|t| t.approach > 8.0) {
        if let Some(d) = s.drops.iter_mut().find(|d| d.body == t.body && !d.broken && d.item != Item::LifeBuoy) {
            d.broken = true;
            s.log.add(s.time, Some(t.point.truncate()), Fact::Burst { item: d.item });
        }
    }
    for k in 0..s.drops.len() {
        let d = &s.drops[k];
        if d.taken || d.broken || d.hung {
            continue;
        }
        let b = s.world.body(d.body);
        let (at, slow) = (b.pose.p, b.vel.length() < 1.5);
        let floating = s.water.as_ref().and_then(|w| w.at(at.truncate())).is_some_and(|h| at.z < h.level + 0.4);
        if !(d.landed || floating) || !(slow || floating) {
            continue;
        }
        let reach = |p: &Person| (p.at - at).truncate().length() < 2.6 && (p.at.z - at.z).abs() < 2.2;
        let taker = (0..s.people.len())
            .filter(|i| s.people[*i].stage < Stage::Extracting && reach(&s.people[*i]))
            .min_by(|a, b| (s.people[*a].at - at).length().total_cmp(&(s.people[*b].at - at).length()));
        let Some(i) = taker else { continue };
        let item = d.item;
        s.drops[k].taken = true;
        s.world.retire(s.drops[k].body);
        s.people[i].kit.push(item);
        let person = s.people[i].spec.id.clone();
        say(s, i, Fact::Supplied { person, item });
        // Whoever takes a parcel has been found and can be helped.
        advance(s, i, Stage::Supported);
    }
}

/// On along somebody's path at a walk. True at its end.
fn stride(s: &mut Sim, i: usize, dt: f64) -> bool {
    let mut left = 1.0 * dt;
    while left > 0.0 {
        let Some(goal) = s.people[i].path.front().copied() else { break };
        let to = goal - s.people[i].at.truncate();
        let d = to.length();
        let step = d.min(left);
        let flat = if d > 1e-6 { s.people[i].at.truncate() + to / d * step } else { goal };
        let z = s.footing(flat);
        let p = &mut s.people[i];
        if d > 1e-6 {
            p.yaw = to.y.atan2(to.x);
        }
        p.at = flat.extend(z);
        left -= step.max(1e-9);
        if d <= step + 1e-9 {
            p.path.pop_front();
        }
    }
    s.people[i].path.is_empty()
}

/// People who can walk set off once they have been told where to go and the way is known to be safe.
pub fn walk(s: &mut Sim, dt: f64) {
    for i in 0..s.people.len() {
        let p = &s.people[i];
        if p.stage == Stage::Safe {
            // Up from the landing to the others.
            if !p.path.is_empty() && stride(s, i, dt) {
                (s.people[i].posture, s.people[i].yaw) = (Posture::Sitting, s.scenario.seat(0).1);
            }
            continue;
        }
        // Nobody else has a way of their own to go.
        if !p.path.is_empty() && !p.conscious() {
            collapse(s, i);
            continue;
        }
        if !p.spec.walks || p.spec.pinned > 0.0 || !p.conscious() || p.aboard.is_some() || p.crew.is_some() || p.stage < Stage::Contacted {
            continue;
        }
        let from = p.at.truncate();
        if p.path.is_empty() {
            if p.told < p.spec.story.len() || !s.ops.fresh("way", i, 0, s.time, 4.0) {
                continue;
            }
            match crate::ops::crews::way(s, from, s.scenario.base, 5.0, false, None) {
                Ok(path) => {
                    let place = seat(s).0;
                    let p = &mut s.people[i];
                    (p.path, p.posture, p.wants) = (path.into_iter().chain([place]).collect(), Posture::Walking, None);
                    advance(s, i, Stage::Extracting);
                }
                Err(look) => (s.people[i].wants, s.people[i].open) = (look, false),
            }
            continue;
        }
        if stride(s, i, dt) {
            settle(s, i);
        }
    }
}

/// Whoever passes out on the way lies there from now on, and somebody has to come for them after all.
fn collapse(s: &mut Sim, i: usize) {
    let p = &mut s.people[i];
    p.path.clear();
    (p.stage, p.posture, p.open, p.asked) = (Stage::Contacted, Posture::Lying, false, Default::default());
    let at = p.at;
    p.solid = shape(p.posture, at, p.yaw).map(|f| s.world.fix(f));
    s.world.prepare();
    s.reports.iter_mut().filter(|r| r.person == Some(i)).for_each(|r| r.at = at);
}

/// Into the boat, and out of it at a landing.
pub fn board(s: &mut Sim, dt: f64) {
    for k in 0..s.units.len() {
        let Craft::Sea(b) = &s.units[k].craft else { continue };
        let id = b.body;
        let frame = s.world.body(id).frame();
        let vel = s.world.body(id).vel;
        // Ducted jets are safe to approach as long as they only hold the boat in place, and from ahead of them always.
        let calm = b.jets.iter().all(|j| j.abs() < 0.65);
        let full = b.aboard() + WEIGHT > crate::vehicle::Boat::PAYLOAD;
        let seated: Vec<usize> = (0..s.people.len()).filter(|i| s.people[*i].aboard == Some(k)).collect();
        if !seated.is_empty() && (frame.q * Vec3::Z).z < 0.25 {
            spill(s, k, &seated);
            continue;
        }
        for (seat, i) in seated.iter().enumerate() {
            s.people[*i].at = frame.point(seat_of(seat));
        }
        let ashore = s.scenario.landings.iter().any(|l| (*l - frame.p.truncate()).length() < 7.0) && vel.length() < 0.5;
        if ashore && !seated.is_empty() {
            for (n, i) in seated.into_iter().enumerate() {
                disembark(s, i, n);
            }
            if let Craft::Sea(b) = &mut s.units[k].craft {
                b.stow(&mut s.world, Vec::new());
            }
            continue;
        }
        if full || (frame.q * Vec3::Z).z < 0.7 || s.units[k].harm.is_some() {
            continue;
        }
        let mut boarded = false;
        for i in 0..s.people.len() {
            let p = &s.people[i];
            // Across to a pole or a car, or down the boarding ladder from a roof edge.
            let local = frame.inv_point(p.at);
            let beside = local.x.abs() < 2.5 && local.y.abs() < 2.4 && (-1.0..2.6).contains(&local.z) && (calm || local.x > 0.0);
            let still = {
                let flow = if p.posture == Posture::Floating { s.water.as_ref().and_then(|w| w.at(p.at.truncate())).map_or(Vec2::ZERO, |h| h.flow) } else { Vec2::ZERO };
                (vel.truncate() - flow).length() < 0.7
            };
            if !(beside && still) || !p.conscious() || p.stage >= Stage::Extracting || p.spec.pinned > 0.0 {
                s.people[i].climb = 0.0;
                continue;
            }
            s.people[i].climb += dt;
            if s.people[i].climb > CLIMB && !boarded {
                boarded = true;
                let seat = seated.len();
                let load = |b: &crate::vehicle::Boat| {
                    let mut l = b.load.clone();
                    // Keeping upright as the deck tilts, people weigh on it where they sit.
                    l.push((seat_of(seat) + Vec3::Z * 0.05, WEIGHT));
                    l
                };
                if let Craft::Sea(b) = &mut s.units[k].craft {
                    let l = load(b);
                    b.stow(&mut s.world, l);
                }
                let p = &mut s.people[i];
                (p.aboard, p.posture, p.climb) = (Some(k), Posture::Sitting, 0.0);
                advance(s, i, Stage::Located);
                advance(s, i, Stage::Extracting);
            }
        }
    }
}

/// The nth of a boatload is helped onto the bank by the medics and up to those who are there already.
fn disembark(s: &mut Sim, i: usize, n: usize) {
    let (place, yaw) = seat(s);
    deliver(s, i);
    if !s.people[i].conscious() {
        (s.people[i].at, s.people[i].yaw) = (place.extend(s.footing(place)), yaw);
        return;
    }
    let at = s.people[i].at.truncate();
    let bank = s.scenario.landings.iter().copied().min_by(|a, b| (*a - at).length().total_cmp(&(*b - at).length())).unwrap_or(at);
    let spot = bank + (at - bank).normalize_or(Vec2::X).perp() * (n as f64 * 0.9 - 1.0);
    let path = crate::ops::crews::way(s, spot, place, 1.0, false, None).unwrap_or_default();
    let floor = s.footing(spot);
    let p = &mut s.people[i];
    (p.at, p.posture, p.path) = (spot.extend(floor), Posture::Walking, path.into_iter().chain([place]).collect());
}

/// The boat has turned over. Everybody was given a life jacket on boarding.
fn spill(s: &mut Sim, k: usize, seated: &[usize]) {
    let hull = s.units[k].frame(&s.world).p.truncate();
    for (n, i) in seated.iter().enumerate() {
        let out = hull + Vec2::from_angle(n as f64 * 2.1) * 1.7;
        let level = s.water.as_ref().and_then(|w| w.at(out)).map_or(s.site.now.height(out.x, out.y), |w| w.level);
        let p = &mut s.people[*i];
        (p.aboard, p.posture, p.stage, p.at) = (None, Posture::Floating, Stage::Supported, out.extend(level));
        if !p.kit.contains(&Item::LifeBuoy) {
            p.kit.push(Item::LifeBuoy);
        }
        let (unit, person) = (s.units[k].id.clone(), s.people[*i].spec.id.clone());
        say(s, *i, Fact::Overboard { unit, person });
    }
    if let Craft::Sea(b) = &mut s.units[k].craft {
        b.stow(&mut s.world, Vec::new());
    }
}

/// Places on the boat's deck: behind the arch first, so that the bow stays up, then in front of it.
pub fn seat_of(n: usize) -> Vec3 {
    let (row, side) = (n / 2, if n.is_multiple_of(2) { 1.0 } else { -1.0 });
    Vec3::new(row as f64 - 0.45, 0.27 * side, 0.24)
}

/// How far to the side of an aircraft and how far below it its downwash knocks people about, m.
pub const WASH: [f64; 2] = [3.0, 7.0];

/// Vehicles doing harm: downwash, jets, tracks.
pub fn harm(s: &mut Sim) {
    let mut found = Vec::new();
    for (k, u) in s.units.iter().enumerate() {
        let frame = u.frame(&s.world);
        let at = frame.p;
        for (i, p) in s.people.iter().enumerate() {
            if p.stage == Stage::Safe || p.aboard.is_some() || p.crew.is_some() {
                continue;
            }
            let d = at - p.at;
            match &u.craft {
                Craft::Air(c) if c.flying() && d.truncate().length() < WASH[0] && (0.0..WASH[1]).contains(&d.z) => found.push(("wash", k, i)),
                Craft::Sea(b) if p.posture == Posture::Floating && (frame.point(STERN) - p.at).truncate().length() < 1.4 && b.jets.iter().any(|j| j.abs() > 0.35) => {
                    found.push(("jet", k, i))
                }
                _ => {}
            }
        }
    }
    for t in s.blows.iter().filter(|t| t.surface == Surface::Skin as u8 && t.other.is_none()) {
        // Tracks hurt however slowly they come, while a boat has to come alongside.
        if let Some(k) = s.units.iter().position(|u| u.owns(t.body) && (t.approach > BLOW || matches!(u.craft, Craft::Ground(_))))
            && let Some(i) = (0..s.people.len()).min_by(|a, b| (s.people[*a].at - t.point).length().total_cmp(&(s.people[*b].at - t.point).length()))
        {
            found.push(("bump", k, i));
        }
    }
    for (what, k, i) in found {
        if !s.ops.fresh(what, k, i, s.time, 20.0) {
            continue;
        }
        let (unit, person) = (s.units[k].id.clone(), s.people[i].spec.id.clone());
        say(
            s,
            i,
            match what {
                "wash" => Fact::Downwash { unit, person },
                "jet" => Fact::JetNear { unit, person },
                _ => Fact::Bumped { unit, person },
            },
        );
    }
}

/// Notes when someone stops responding.
pub fn fade(s: &mut Sim) {
    for i in 0..s.people.len() {
        let p = &s.people[i];
        if !p.conscious() && p.spec.vitality > crate::people::RESPONSIVE && p.stage < Stage::Safe && p.stage >= Stage::Located && s.ops.fresh("fade", i, 0, s.time, f64::INFINITY) {
            let person = p.spec.id.clone();
            say(s, i, Fact::Faded { person });
        }
        // Whoever is being carried, rows or walks no longer lies in anyone's way.
        let gone = s.people[i].aboard.is_some() || s.people[i].stage >= Stage::Extracting || s.crews.iter().any(|c| matches!(c.work, Work::Carrying { person } if person == i));
        if gone && let Some(f) = s.people[i].solid.take() {
            s.world.unfix(f);
        }
    }
}

/// Whether a boat can come alongside: deep water within reach, and not too far down.
pub fn afloat(s: &Sim, p: Vec3) -> bool {
    let Some(w) = &s.water else { return false };
    (0..8).any(|k| {
        let turn = k as f64 * std::f64::consts::FRAC_PI_4;
        w.at(p.truncate() + Vec2::new(turn.cos(), turn.sin()) * 1.8).is_some_and(|h| h.depth > 0.5 && (-0.9..2.2).contains(&(p.z - h.level)))
    })
}
