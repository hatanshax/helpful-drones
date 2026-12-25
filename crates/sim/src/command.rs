//! Carrying out orders: checks what a real vehicle or crew would refuse, then hands over.

use crate::env::Water;
use crate::layer;
use crate::log::{Fact, Mark};
use crate::ops::clues::FOUND;
use crate::ops::{crews, help};
use crate::order::{Order, Refusal, Stop};
use crate::people::Stage;
use crate::scenario::Posture;
use crate::sim::{Report, Sim, attend};
use crate::unit::{Craft, Item, Model, Ward};
use crate::vehicle::coxswain::{berths, lane};
use crate::vehicle::pilot::CEILING;
use crate::vehicle::{Course, Fix, Mode, Nav, Waypoint};
use hd_physics::{Vec2, Vec3, aside};
use std::f64::consts::FRAC_PI_2;

/// Seconds a battery change takes.
const SERVICE: f64 = 30.0;
/// Room an aircraft leaves above whatever may stand on its way, and room it leaves people beyond what its downwash
/// reaches, m.
const CLEARANCE: f64 = 5.0;
const SPARE: f64 = 3.0;
/// Height at which an aircraft sets out if none is given, m.
const FIRST: f64 = 20.0;
/// A step so short needs no climb, and on one a little longer wires would have been seen, m; elsewhere they are strung up to
/// this height above the ground.
const NEXT: [f64; 2] = [5.0, 12.0];
const WIRES: f64 = 12.0;
/// Room a boat leaves people in the water unless it is them it goes to, m.
const WAKE: f64 = 5.0;
/// Half the width of the widest picture, where half its height is one.
const WIDEST: f64 = 4.0;
/// Marks closer together than this are about the same thing, m.
const SAME: f64 = 3.0;
/// From farther away than this nobody has got anywhere near a place, m.
const LOOSE: f64 = 100.0;
/// Farther off than anything there is to see or to hit, m.
const HORIZON: f64 = 1e4;
/// Charge below which no flight starts.
const RESERVE: f64 = 0.20;
/// Radiant heat, kW/m2, and air, C, that a robot is kept out of.
const SEAR: f64 = 5.0;
const SCALD: f64 = 130.0;

type Outcome = Result<(), Refusal>;

/// A height above or below the place of take-off that may be asked for.
fn limited(z: f64) -> f64 {
    z.clamp(-CEILING, CEILING)
}

/// A place to turn a camera or a nozzle to.
fn sight(at: Vec3) -> Vec3 {
    at.clamp(Vec3::splat(-HORIZON), Vec3::splat(HORIZON))
}

impl Sim {
    pub fn order(&mut self, order: Order) -> Outcome {
        if self.over {
            return Err(Refusal::Finished);
        }
        self.allowed(&order)?;
        match order {
            Order::Hands { unit, hands } => {
                let k = self.ready(&unit)?;
                // Pushing up on the ground starts the motors.
                if hands.z > 0.35 && matches!(&self.units[k].craft, Craft::Air(c) if !c.flying()) {
                    self.mode(k, self.support(&unit).unwrap_or(Mode::Hold))?;
                }
                self.units[k].hands(self.time, hands);
                Ok(())
            }
            Order::Check { unit } => {
                let k = self.ready(&unit)?;
                if self.units[k].airborne() {
                    return Err(Refusal::NotLanded);
                }
                self.units[k].checked = true;
                self.note(Some(k), Fact::Checked { unit });
                Ok(())
            }
            Order::TakeOff { unit, height } => {
                let k = self.ready(&unit)?;
                self.cleared(k)?;
                self.launch(k, |c, nav| c.take_off(height.clamp(1.5, CEILING), nav))
            }
            Order::Mode { unit, mode } => {
                let k = self.ready(&unit)?;
                self.mode(k, mode)
            }
            Order::Hold { unit } => {
                let k = self.ready(&unit)?;
                self.mode(k, Mode::Hold)
            }
            Order::Go { unit, mut route, over } => {
                let k = self.ready(&unit)?;
                for s in &mut route {
                    self.within(Vec2::new(s.x, s.y))?;
                    s.z = s.z.map(limited);
                }
                if over && matches!(self.units[k].craft, Craft::Air(_)) {
                    route = self.over(k, &route)?;
                }
                self.go(k, &route)
            }
            Order::Reach { unit, x, y, z, speed, near } => {
                let k = self.ready(&unit)?;
                let (to, z, near) = (Vec2::new(x, y), z.map(limited), near.map(|r| r.clamp(0.0, LOOSE)));
                self.within(to)?;
                let stop = |p: Vec2, z: Option<f64>| Stop { x: p.x, y: p.y, z, speed, heading: None, pause: 0.0 };
                let route = if let Craft::Air(_) = &self.units[k].craft {
                    let at = self.units[k].nav.pos.truncate();
                    let to = to - (to - at).clamp_length_max(near.unwrap_or(0.0));
                    let (base, now) = self.level(k);
                    let low = (self.twin.top(to) + CLEARANCE).max(self.spared(to, to)) - base;
                    self.over(k, &[stop(to, Some(z.unwrap_or(now).max(low)))])?
                } else {
                    self.way(k, to, near)?.into_iter().map(|p| stop(p, None)).collect()
                };
                self.go(k, &route)
            }
            Order::Transit { unit, height } => {
                let k = self.ready(&unit)?;
                let Craft::Air(c) = &mut self.units[k].craft else { return Err(Refusal::NotFitted) };
                c.pilot.transit = height.clamp(15.0, CEILING);
                Ok(())
            }
            Order::Look { unit, yaw, pitch, fov, pan } => {
                let k = self.ready(&unit)?;
                let eye = &mut self.units[k].eye;
                let fov = fov.unwrap_or(eye.want.2);
                eye.aim(yaw, pitch, fov);
                eye.pan = pan;
                (self.units[k].gaze, self.units[k].ward) = (None, None);
                Ok(())
            }
            Order::Zoom { unit, by } => {
                let k = self.ready(&unit)?;
                self.units[k].eye.pan = 0.0;
                self.units[k].zoom(&self.world, by.clamp(0.01, 100.0));
                Ok(())
            }
            Order::Track { unit, at } => {
                let k = self.ready(&unit)?;
                (self.units[k].gaze, self.units[k].ward) = (at.map(sight), None);
                self.units[k].eye.pan = 0.0;
                Ok(())
            }
            Order::Watch { unit, whom, across } => {
                let k = self.ready(&unit)?;
                let other = self.unit(&whom).filter(|i| *i != k).ok_or(Refusal::NoSuch { name: whom })?;
                let u = &mut self.units[k];
                (u.gaze, u.ward) = (None, Some(Ward { unit: other, across: across.clamp(Ward::LEAST, Ward::MOST) }));
                u.eye.pan = 0.0;
                // At once, or a zoom in the same instant would go by where it has looked so far.
                attend(&self.world, &mut self.units, k);
                Ok(())
            }
            Order::Thermal { unit, on } => {
                let k = self.ready(&unit)?;
                self.units[k].eye.thermal = on;
                Ok(())
            }
            Order::Lamp { unit, on } => {
                let k = self.ready(&unit)?;
                self.units[k].lamp = on;
                Ok(())
            }
            Order::Speaker { unit, on } => {
                let k = self.ready(&unit)?;
                self.units[k].speaker = on;
                Ok(())
            }
            Order::Relay { unit, on } => {
                let k = self.ready(&unit)?;
                if !matches!(self.units[k].craft, Craft::Air(_)) {
                    return Err(Refusal::NotFitted);
                }
                self.units[k].relay = on;
                Ok(())
            }
            Order::Guard { unit, on } => {
                let k = self.ready(&unit)?;
                let Craft::Air(c) = &mut self.units[k].craft else { return Err(Refusal::NotFitted) };
                c.pilot.guard = on;
                Ok(())
            }
            Order::Flippers { unit, front, rear } => {
                let k = self.ready(&unit)?;
                let u = &mut self.units[k];
                let Craft::Ground(c) = &mut u.craft else { return Err(Refusal::NotFitted) };
                u.helm.auto_flip = front.is_none() && rear.is_none();
                c.lift = [front.unwrap_or(c.lift[0]).clamp(-1.0, 1.5), rear.unwrap_or(c.lift[1]).clamp(-1.0, 1.5)];
                Ok(())
            }
            Order::Mast { unit, up } => {
                let k = self.ready(&unit)?;
                if self.units[k].model != Model::Crawler {
                    return Err(Refusal::NotFitted);
                }
                self.units[k].mast_goal = up.clamp(0.0, 1.0);
                Ok(())
            }
            Order::Hose { unit, on, at, auto } => {
                let k = self.ready(&unit)?;
                let n = self.units[k].nozzle.as_mut().ok_or(Refusal::NotFitted)?;
                (n.open, n.on, n.auto) = (on && !auto, at.filter(|_| !auto).map(sight), on && auto);
                Ok(())
            }
            Order::Release { unit, item } => {
                let k = self.ready(&unit)?;
                if !self.units[k].cargo.contains(&item) || self.units[k].winch.is_some() {
                    return Err(Refusal::NotCarried);
                }
                self.release(k, item);
                Ok(())
            }
            Order::Service { unit, cargo } => self.service(&unit, cargo),
            Order::Mark { unit, mark, at } => {
                let k = self.ready(&unit)?;
                self.mark(k, mark, at)
            }
            Order::Pin { mark, at } => {
                self.within(at.truncate())?;
                let at = sight(at);
                self.report(mark, at, None);
                Ok(())
            }
            Order::Unmark { report } => {
                self.find(report)?;
                self.reports[report].gone = true;
                Ok(())
            }
            Order::Triage { report, tag } => {
                self.find(report)?;
                let i = self.reports[report].person.ok_or(Refusal::Unassessed)?;
                let p = &mut self.people[i];
                if p.stage < Stage::Contacted {
                    return Err(Refusal::Unassessed);
                }
                p.tag = Some(tag);
                let (person, right, at) = (p.spec.id.clone(), p.condition() == tag, p.at.truncate());
                self.log.add(self.time, Some(at), Fact::Triaged { person, tag, right });
                Ok(())
            }
            Order::Send { crew, report } => {
                self.find(report)?;
                let k = self.crews.iter().position(|c| c.id == crew).ok_or(Refusal::NoSuch { name: crew })?;
                crews::send(self, k, report)
            }
            Order::Withdraw { crew } => {
                if let Some(name) = &crew
                    && !self.crews.iter().any(|c| c.id == *name)
                {
                    return Err(Refusal::NoSuch { name: name.clone() });
                }
                for k in 0..self.crews.len() {
                    if crew.as_ref().is_none_or(|name| self.crews[k].id == *name) {
                        crews::withdraw(self, k);
                    }
                }
                Ok(())
            }
            Order::Quiet { seconds } => {
                let seconds = seconds.clamp(0.0, 180.0);
                self.quiet_until = self.time + seconds;
                self.note(None, Fact::Quiet { seconds });
                Ok(())
            }
            Order::Finish => {
                self.close(true);
                Ok(())
            }
        }
    }

    /// How much a pupil's aircraft helps in the present part of a test.
    fn support(&self, name: &str) -> Option<Mode> {
        let trial = self.trial.as_ref().filter(|t| t.exam.unit == name && t.verdict.is_none())?;
        Some(trial.section().mode.unwrap_or(Mode::Hold))
    }

    /// In a test nothing flies or drives by itself, and what somebody outside flies or drives is not for the operator to move.
    fn allowed(&self, order: &Order) -> Outcome {
        let asked = match order {
            Order::Mode { unit, mode } => Some((unit, Some(*mode))),
            Order::Hold { unit } => Some((unit, Some(Mode::Hold))),
            Order::TakeOff { unit, .. } | Order::Go { unit, .. } | Order::Reach { unit, .. } => Some((unit, None)),
            Order::Hands { unit, .. } => return if self.remote(unit) { Err(Refusal::Remote) } else { Ok(()) },
            _ => None,
        };
        if asked.is_some_and(|(unit, _)| self.remote(unit)) {
            return Err(Refusal::Remote);
        }
        let by_itself = asked.is_some_and(|(unit, mode)| self.support(unit).is_some_and(|help| mode != Some(help) && mode != Some(Mode::Off)));
        if by_itself { Err(Refusal::ByHand) } else { Ok(()) }
    }

    fn remote(&self, name: &str) -> bool {
        self.unit(name).is_some_and(|k| self.units[k].remote)
    }

    /// The vehicle, if it can receive and carry out an order at all.
    fn ready(&self, name: &str) -> Result<usize, Refusal> {
        let k = self.unit(name).ok_or_else(|| Refusal::NoSuch { name: name.into() })?;
        let u = &self.units[k];
        if u.harm.is_some() {
            Err(Refusal::Broken)
        } else if u.service.is_some() {
            Err(Refusal::Busy)
        } else if u.link.control <= 0.0 {
            Err(Refusal::NoLink)
        } else {
            Ok(k)
        }
    }

    /// Nobody is sent beyond the edge of the map, and nothing is marked there.
    fn within(&self, p: Vec2) -> Outcome {
        self.twin.index(p).map(|_| ()).ok_or(Refusal::Outside)
    }

    fn find(&self, report: usize) -> Outcome {
        match self.reports.get(report) {
            Some(r) if !r.gone => Ok(()),
            _ => Err(Refusal::NoSuch { name: report.to_string() }),
        }
    }

    /// Whether crewed aircraft have the airspace to themselves.
    pub fn airspace_closed(&self) -> bool {
        self.visitor.as_ref().is_some_and(|v| self.time > v.start - 15.0 && self.time < v.start + v.seconds)
    }

    /// What has to be in order before leaving the ground.
    fn cleared(&self, k: usize) -> Outcome {
        let u = &self.units[k];
        let Craft::Air(c) = &u.craft else { return Err(Refusal::NotFitted) };
        if c.flying() {
            return Ok(());
        }
        let (gust, limit) = (self.scenario.weather.gust, c.frame.speed * 0.65);
        if self.airspace_closed() {
            Err(Refusal::AirspaceClosed)
        } else if u.battery().charge < RESERVE {
            Err(Refusal::LowBattery)
        } else if u.nav.fix == Fix::None {
            Err(Refusal::NoFix)
        } else if gust > limit {
            Err(Refusal::TooWindy { gust, limit })
        } else {
            Ok(())
        }
    }

    /// Hands the pilot a task, noting where the flight began.
    fn launch(&mut self, k: usize, task: impl FnOnce(&mut crate::vehicle::Pilot, &Nav)) -> Outcome {
        let u = &mut self.units[k];
        let nav = u.nav;
        let Craft::Air(c) = &mut u.craft else { return Err(Refusal::NotFitted) };
        let grounded = !c.flying();
        task(&mut c.pilot, &nav);
        if grounded {
            u.home = c.pilot.home;
        }
        u.free();
        Ok(())
    }

    fn mode(&mut self, k: usize, mode: Mode) -> Outcome {
        let home = self.units[k].home.truncate();
        if mode == Mode::Home && matches!(self.units[k].craft, Craft::Sea(_)) {
            let way = self.way(k, home, None).unwrap_or_else(|_| vec![home]);
            self.units[k].helm.follow(way, 2.5);
            return Ok(());
        }
        match &mut self.units[k].craft {
            Craft::Air(c) => {
                if !c.flying() {
                    // Arming on the ground; anything else needs a take-off first.
                    if !matches!(mode, Mode::Hold | Mode::Attitude) {
                        return if mode == Mode::Off { Ok(()) } else { Err(Refusal::NotFlying) };
                    }
                    self.cleared(k)?;
                } else if mode == Mode::Off && self.units[k].airborne() {
                    return Err(Refusal::NotLanded);
                }
                self.launch(k, |p, nav| p.set_mode(mode, nav))
            }
            Craft::Ground(_) => {
                let helm = &mut self.units[k].helm;
                match mode {
                    Mode::Hold | Mode::Off => helm.set(Course::Hold),
                    Mode::Home => helm.set(Course::Retrace),
                    _ => return Err(Refusal::NotFitted),
                }
                Ok(())
            }
            Craft::Sea(_) => {
                let helm = &mut self.units[k].helm;
                match mode {
                    Mode::Hold => helm.set(Course::Hold),
                    Mode::Off => helm.set(Course::Manual),
                    _ => return Err(Refusal::NotFitted),
                }
                Ok(())
            }
        }
    }

    fn go(&mut self, k: usize, route: &[Stop]) -> Outcome {
        let Some(first) = route.first() else { return self.mode(k, Mode::Hold) };
        let (base, now) = self.level(k);
        let u = &mut self.units[k];
        let nav = u.nav;
        match &mut u.craft {
            Craft::Air(c) => {
                let grounded = !c.flying();
                let most = c.frame.speed;
                let mut points: Vec<Waypoint> = Vec::new();
                if grounded {
                    self.cleared(k)?;
                    points.push(Waypoint::new(nav.pos + Vec3::Z * first.z.unwrap_or(now).max(8.0), 3.0));
                }
                points.extend(route.iter().map(|s| Waypoint {
                    at: Vec3::new(s.x, s.y, base + s.z.unwrap_or(now)),
                    speed: s.speed.unwrap_or((most * 0.55).min(10.0)).clamp(0.3, most),
                    yaw: s.heading.map(|h| FRAC_PI_2 - h.to_radians()),
                    pause: s.pause,
                }));
                self.launch(k, |p, nav| p.follow(points, nav))
            }
            Craft::Ground(_) => {
                u.helm.follow(route.iter().map(|s| Vec2::new(s.x, s.y)).collect(), first.speed.unwrap_or(0.8).clamp(0.1, 1.5));
                Ok(())
            }
            Craft::Sea(_) => {
                u.helm.follow(route.iter().map(|s| Vec2::new(s.x, s.y)).collect(), first.speed.unwrap_or(2.5).clamp(0.2, 4.0));
                Ok(())
            }
        }
    }

    /// What the heights of an aircraft's route count from, and the one it flies at where none is given: its present one, or
    /// well above the ground if that is where it still stands.
    fn level(&self, k: usize) -> (f64, f64) {
        let u = &self.units[k];
        match &u.craft {
            Craft::Air(c) if c.flying() => (u.home.z, u.nav.pos.z - u.home.z),
            _ => (u.nav.pos.z, FIRST),
        }
    }

    /// The same route, but above whatever may stand on the way: up first, then across, and only there down to the height
    /// asked for. There is none over what is higher than it may fly.
    fn over(&self, k: usize, route: &[Stop]) -> Result<Vec<Stop>, Refusal> {
        let (base, now) = self.level(k);
        let mut from = self.units[k].nav.pos;
        let mut out = Vec::new();
        for s in route {
            let to = Vec3::new(s.x, s.y, base + s.z.unwrap_or(now));
            let (here, there) = (from.truncate(), to.truncate());
            let far = (there - here).length();
            if far > NEXT[0] {
                let wires = if far > NEXT[1] { WIRES } else { 0.0 };
                let safe = to.z.max(self.twin.skyline(here, there, wires) + CLEARANCE).max(self.spared(here, there));
                if safe > base + CEILING {
                    return Err(Refusal::NoRoute { look: None });
                }
                let via = |p: Vec2| Stop { x: p.x, y: p.y, z: Some(safe - base), heading: None, pause: 0.0, ..*s };
                out.extend((safe > from.z + 1.0).then(|| via(here)));
                out.extend((safe > to.z + 1.0).then(|| via(there)));
            }
            out.push(Stop { z: Some(to.z - base), ..*s });
            from = to;
        }
        Ok(out)
    }

    /// The height from which the downwash spares everybody known to be on or beside a straight line.
    fn spared(&self, from: Vec2, to: Vec2) -> f64 {
        self.found().filter(|(p, _)| aside(p.truncate(), from, to) < help::WASH[0] + SPARE).map(|(p, _)| p.z + help::WASH[1] + SPARE).fold(f64::NEG_INFINITY, f64::max)
    }

    /// Everybody who has been found and is still there, as the map has them.
    fn found(&self) -> impl Iterator<Item = (Vec3, Posture)> {
        self.people.iter().enumerate().filter(|(_, p)| (Stage::Located..Stage::Safe).contains(&p.stage) && p.aboard.is_none()).map(|(i, p)| (self.placed(i), p.posture))
    }

    /// Whether a robot had better not go there: reported as blocked, or so near a fire that it would not last.
    pub(crate) fn blocked(&self, p: Vec2) -> bool {
        let hot = |p: Vec3| self.fires.flux(p) > SEAR || self.smoke.as_ref().is_some_and(|m| m.at(p).celsius > SCALD);
        self.reports.iter().any(|r| !r.gone && r.mark == Mark::Blocked && (r.at.truncate() - p).length() < 3.0) || self.fires.power() > 0.0 && hot(p.extend(self.footing(p) + 0.4))
    }

    /// How a vehicle on the ground or the water gets to a place, as far as the shared map tells.
    fn way(&self, k: usize, to: Vec2, near: Option<f64>) -> Result<Vec<Vec2>, Refusal> {
        let from = self.units[k].nav.pos.truncate();
        let way = match &self.units[k].craft {
            Craft::Air(_) => None,
            Craft::Ground(_) => self.twin.drive(from, to, near, self.water.as_ref(), |p| self.blocked(p)),
            Craft::Sea(b) => self.water.as_ref().and_then(|w| {
                let sail = |to: Vec2, near: Option<f64>| self.sail(from, to, near, w, b.pace());
                match near {
                    Some(r) if r < 4.0 && (to - from).length() < 12.0 => self.moor(from, to, r, w, b.pace()).or_else(|| sail(to, None)),
                    _ => sail(to, near),
                }
            }),
        };
        way.filter(|w| !w.is_empty()).ok_or(Refusal::NoRoute { look: None })
    }

    /// By boat, well clear of whoever is in the water and not where it is going.
    fn sail(&self, from: Vec2, to: Vec2, near: Option<f64>, w: &Water, pace: f64) -> Option<Vec<Vec2>> {
        let afloat = |(p, posture): (Vec3, Posture)| matches!(posture, Posture::Floating | Posture::Clinging).then(|| p.truncate());
        let others: Vec<Vec2> = self.found().filter_map(afloat).filter(|p| (*p - to).length() > WAKE).collect();
        self.twin.sail(from, to, near, w, pace, |p| self.blocked(p) || others.iter().any(|q| (*q - p).length() < WAKE))
    }

    /// How a boat that is close enough to see it all comes to lie beside somebody: straight, or round what lies between.
    fn moor(&self, from: Vec2, to: Vec2, near: f64, w: &Water, pace: f64) -> Option<Vec<Vec2>> {
        let clear = |a: Vec2, b: Vec2| !self.twin.walled(a, b) && lane(&self.world, w, a, b);
        let around = std::cell::LazyCell::new(|| self.twin.afloat(from, 60.0, w, pace));
        berths(&self.world, w, to, near, from).into_iter().find_map(|spot| {
            if clear(from, spot) {
                return Some(vec![spot]);
            }
            let gates = around.iter().filter(|(p, _)| (*p - spot).length() < 3.0 && clear(*p, spot));
            let gate = gates.min_by(|a, b| a.1.total_cmp(&b.1))?.0;
            let mut way = self.sail(from, gate, None, w, pace)?;
            way.push(spot);
            Some(way)
        })
    }

    /// Whether a vehicle stands where people can work on it.
    pub fn attended(&self, k: usize) -> bool {
        let u = &self.units[k];
        let at = u.nav.pos.truncate();
        let hands = std::iter::once(self.scenario.base).chain(self.scenario.landings.iter().copied()).any(|p| (p - at).length() < 28.0);
        hands && !u.airborne() && u.nav.vel.length() < 0.6
    }

    fn service(&mut self, name: &str, cargo: Vec<Item>) -> Outcome {
        let k = self.unit(name).ok_or_else(|| Refusal::NoSuch { name: name.into() })?;
        if self.units[k].harm.is_some() {
            return Err(Refusal::Broken);
        }
        if !self.attended(k) {
            return Err(Refusal::NotAtBase);
        }
        let limit = self.units[k].capacity();
        if cargo.iter().map(|i| i.mass()).sum::<f64>() > limit {
            return Err(Refusal::TooHeavy { limit });
        }
        if let Craft::Air(c) = &mut self.units[k].craft {
            c.pilot.mode = Mode::Off;
        }
        self.units[k].service = Some((self.time + SERVICE, cargo));
        Ok(())
    }

    /// Turns a spot in the picture into a place on the map.
    fn mark(&mut self, k: usize, mark: Mark, at: Vec2) -> Outcome {
        let u = &self.units[k];
        let pose = u.eye.pose(&u.frame(&self.world));
        let margin = 0.06;
        let boxed =
            u.watch.sightings.iter().filter(|s| at.x > s.frame[0] - margin && at.x < s.frame[2] + margin && at.y > s.frame[1] - margin && at.y < s.frame[3] + margin).min_by(
                |a, b| {
                    let off = |s: &crate::sense::camera::Sighting| (Vec2::new(s.frame[0] + s.frame[2], s.frame[1] + s.frame[3]) * 0.5 - at).length();
                    off(a).total_cmp(&off(b))
                },
            );
        let place = match boxed.filter(|_| mark == Mark::Person) {
            Some(s) => (s.at, s.person),
            None => {
                let shown = at.x.abs() < WIDEST && at.y.abs() <= 1.0 + margin;
                let hit = shown.then(|| self.world.ray(pose.p, u.eye.ray(&pose, at), 600.0, layer::SOLID, Some(u.body()))).flatten().ok_or(Refusal::NothingInView)?;
                (hit.point, self.meant(|at| (at - hit.point).length(), 3.0).filter(|_| mark == Mark::Person))
            }
        };
        // The vehicle knows its own position only as well as its receiver does.
        let error = u.gnss.error;
        self.report(mark, place.0 + error, place.1);
        Ok(())
    }

    /// Whom a mark near them means: somebody nobody has found yet if there is one, and the nearest.
    fn meant(&self, far: impl Fn(Vec3) -> f64, within: f64) -> Option<usize> {
        let near = |i: &usize| self.people[*i].stage < Stage::Safe && far(self.people[*i].at) < within;
        let order = |i: &usize| (self.people[*i].stage >= Stage::Located, far(self.people[*i].at));
        (0..self.people.len()).filter(near).min_by(|a, b| order(a).0.cmp(&order(b).0).then(order(a).1.total_cmp(&order(b).1)))
    }

    /// Who was on the map right there until their report was struck off, wherever they may have drifted since.
    fn struck(&self, at: Vec3) -> Option<usize> {
        let listed = |i: usize| self.reports.iter().any(|r| !r.gone && r.person == Some(i));
        let lost = |i: &usize| (Stage::Located..Stage::Extracting).contains(&self.people[*i].stage) && !listed(*i);
        let far = |i: usize| (self.placed(i) - at).length();
        (0..self.people.len()).filter(lost).filter(|i| far(*i) < SAME).min_by(|a, b| far(*a).total_cmp(&far(*b)))
    }

    /// Adds an entry to the shared map, merging it with one already there.
    pub fn report(&mut self, mark: Mark, at: Vec3, person: Option<usize>) -> usize {
        let flat = at.truncate();
        let seen = person.is_some();
        let person = person.or_else(|| (mark == Mark::Person).then(|| self.struck(at).or_else(|| self.meant(|at| (at.truncate() - flat).length(), 6.0))).flatten());
        if mark == Mark::Person {
            self.ops.clues.answer(at);
        }
        if let Some(r) = self.reports.iter_mut().find(|r| !r.gone && r.mark == mark && r.person == person && (person.is_some() || (r.at - at).length() < SAME)) {
            // Somebody pinned again beside where they are on the map has not moved.
            if seen || person.is_none() || (r.at - at).length() > FOUND[0] {
                (r.at, r.sure) = (at, seen);
            }
            return r.id;
        }
        let id = self.reports.len();
        self.reports.push(Report { id, mark, at, time: self.time, person, sure: seen, gas: false, gone: false });
        let (hit, error) = match mark {
            Mark::Person => (person.is_some(), person.map(|i| (self.people[i].at - at).length())),
            Mark::Hazard => (self.leaks.iter().any(|l| (l.at - flat).length() < l.radius * 1.6) || self.twin.trouble(flat, self.water.as_ref()) || self.fires.flux(at) > 0.5, None),
            Mark::Blocked => (self.twin.trouble(flat, self.water.as_ref()), None),
            Mark::Clear => (!self.twin.trouble(flat, self.water.as_ref()), None),
        };
        self.log.add(self.time, Some(flat), Fact::Marked { report: id, mark, hit, error });
        if let Some(i) = person
            && self.people[i].advance(Stage::Located, self.time)
        {
            self.log.add(self.time, Some(flat), Fact::Progress { person: self.people[i].spec.id.clone(), stage: Stage::Located });
        }
        id
    }

    pub(crate) fn note(&mut self, unit: Option<usize>, fact: Fact) {
        let at = unit.map(|k| self.units[k].nav.pos.truncate());
        self.log.add(self.time, at, fact);
    }

    pub(crate) fn close(&mut self, done: bool) {
        if !self.over {
            self.over = true;
            self.note(None, Fact::Over { done });
        }
    }
}
