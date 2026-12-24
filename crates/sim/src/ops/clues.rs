//! Clues: what showed in a picture or was heard, kept until somebody has looked into it. An operator has two hands and
//! several vehicles; what the recordings hold is not lost because nobody was watching just then.

use crate::sense::camera::{LINES, notice};
use crate::twin::{SIDES, toward};
use crate::unit::{Hearing, Unit};
use hd_physics::{Vec3, World};

/// Something that may be a person.
#[derive(Clone, Debug)]
pub struct Clue {
    pub id: usize,
    /// The vehicle that came across it last, and when.
    pub unit: usize,
    pub time: f64,
    pub at: Vec3,
    /// Knocking heard from below rather than a shape.
    pub heard: bool,
    /// How sure the detector was at best, 0 to 1.
    pub confidence: f64,
    /// Seconds for which a camera close on the spot has shown it, and since then for which none did.
    shown: f64,
    vain: f64,
    /// Sides, a bit each, from which an aircraft found something in the way that is not on the map; and seconds it has looked
    /// at that something.
    pub barred: u32,
    dim: f64,
    /// How many people had been found around there when it showed beside them.
    beside: usize,
}

/// How far apart two observations of the same thing may be, m: of a shape, of a knock.
const SAME: [f64; 2] = [4.0, 8.0];
/// How near a person who has been found accounts for it.
pub const FOUND: [f64; 2] = [5.0, 9.0];
/// Metres that full certainty of the detector makes up for when it is about which of several shapes somebody is.
const PLAIN: f64 = 4.0;
/// Seconds under a close look after which a shape that stays is somebody: laundry never passes for a person that long.
const SURE: f64 = 6.5;
/// Seconds of a close look that settle that there is nobody.
const NOBODY: f64 = 2.5;
/// What a second of looking counts for when something stands in the way that is not on the map, or smoke does; and how sure
/// the detector must have been for that to count for nothing.
pub const HIDDEN: f64 = 0.25;
const CERTAIN: f64 = 0.6;
/// Seconds after which an aircraft with something in the way tries another side.
const GLANCE: f64 = 1.5;
/// Height of somebody sitting and of the middle of whoever is there, m, and how surely a look through clear air has to
/// recognise them to count as a close one.
const SITTING: f64 = 0.9;
const MIDDLE: f64 = 0.3;
const CLOSE: f64 = 0.85;

#[derive(Clone, Debug, Default)]
pub struct Clues {
    open: Vec<Clue>,
    count: usize,
    /// Where people have been found, and where those of them are who may show in a picture.
    found: Vec<Vec3>,
    about: Vec<Vec3>,
}

/// How many people who have been found are where something shows or is heard.
fn around(found: &[Vec3], at: Vec3, heard: bool) -> usize {
    found.iter().filter(|p| (if heard { (**p - at).truncate().length() } else { (**p - at).length() }) < FOUND[heard as usize]).count()
}

impl Clues {
    pub fn open(&self) -> &[Clue] {
        &self.open
    }

    /// Which of the shapes in one picture, each with how sure the detector is, are people who have been found: everybody
    /// accounts for one, the nearest, or one that is not much further and clearly more of a person.
    pub fn known(&self, shapes: &[(Vec3, f64)]) -> Vec<bool> {
        let mut known = vec![false; shapes.len()];
        for p in &self.about {
            let far = |i: usize| (shapes[i].0 - *p).length();
            let unlike = |i: usize| far(i) - PLAIN * shapes[i].1;
            if let Some(i) = (0..shapes.len()).filter(|i| !known[*i] && far(*i) < FOUND[0]).min_by(|a, b| unlike(*a).total_cmp(&unlike(*b))) {
                known[i] = true;
            }
        }
        known
    }

    fn add(&mut self, unit: usize, time: f64, at: Vec3, heard: bool, confidence: f64) {
        let beside = around(&self.found, at, heard);
        // Whose knocking it is cannot be told apart.
        if heard && beside > 0 {
            return;
        }
        match self.open.iter_mut().find(|c| c.heard == heard && (c.at - at).length() < SAME[heard as usize]) {
            Some(c) => {
                // A shape is where it shows now; a knock where it was heard best.
                if !heard || confidence >= c.confidence {
                    c.at = at;
                }
                (c.unit, c.time, c.confidence, c.vain, c.beside) = (unit, time, c.confidence.max(confidence), 0.0, beside);
            }
            None => {
                self.open.push(Clue { id: self.count, unit, time, at, heard, confidence, shown: 0.0, vain: 0.0, barred: 0, dim: 0.0, beside });
                self.count += 1;
            }
        }
    }

    /// Goes through what the camera of vehicle `k` shows now, and through what it no longer does. `clear` tells how much
    /// of the contrast between two points is left, `least` what a second of looking at a place counts for whatever stands in
    /// the way, given the sides from which it has been tried.
    #[allow(clippy::too_many_arguments)]
    pub fn look(&mut self, k: usize, u: &Unit, world: &World, time: f64, dt: f64, clear: impl Fn(Vec3, Vec3) -> f64, least: impl Fn(Vec3, u32) -> f64) {
        let mut shapes: Vec<(Vec3, f64)> = u.watch.sightings.iter().filter(|v| !v.known).map(|v| (v.at + u.gnss.error, v.confidence)).collect();
        // Of several close together the clearest says where it is.
        shapes.sort_by(|a, b| a.1.total_cmp(&b.1));
        for (at, confidence) in &shapes {
            self.add(k, time, *at, false, *confidence);
        }
        if !u.watching() {
            return;
        }
        let pose = u.eye.pose(&u.frame(world));
        let walls = crate::layer::OPAQUE | crate::layer::FOLIAGE;
        for c in self.open.iter_mut().filter(|c| !c.heard) {
            let at = c.at + Vec3::Z * MIDDLE;
            // From further away laundry and warm stones do pass for people.
            let lines = SITTING * LINES / ((at - pose.p).length() * 2.0 * (u.eye.fov * 0.5).tan());
            if notice(lines, u.eye.thermal, false) < CLOSE {
                continue;
            }
            let around = |spread: usize| (0..=2 * spread).fold(0, |bits, i| bits | 1 << ((toward((pose.p - at).truncate()) + SIDES + i - spread) % SIDES));
            // What another camera shows this one has to show as well before it counts here.
            if shapes.iter().any(|s| (s.0 - c.at).length() < SAME[0]) {
                c.shown += dt;
                c.barred &= !around(1);
            } else if time - c.time > 0.5 && u.eye.project(&pose, at).is_some_and(|p| p.x.abs() < 1.5 && p.y.abs() < 0.85) {
                // Behind leaves or smoke it takes longer to be sure, and from the wrong side of a house or a rack for ever.
                let open = if world.clear(pose.p, at, walls, Some(u.body())) { clear(pose.p, at) } else { 0.0 };
                if u.airborne() {
                    c.dim = if open < HIDDEN { c.dim + dt } else { 0.0 };
                    if c.dim > GLANCE {
                        (c.barred, c.dim) = (c.barred | around(2), 0.0);
                    }
                }
                c.vain += dt * if c.confidence < CERTAIN { open.max(least(at, c.barred)) } else { open };
                c.shown = 0.0;
            }
            if c.shown > SURE {
                c.confidence = c.confidence.max(CLOSE);
            }
        }
    }

    /// Knocking from under rubble: which way, and about how far.
    pub fn hark(&mut self, k: usize, u: &Unit, time: f64, h: &Hearing) {
        if let Some(range) = h.range {
            let at = u.nav.pos + Vec3::new(h.bearing.cos(), h.bearing.sin(), 0.0) * range;
            self.add(k, time, at, true, (h.margin / 20.0).min(1.0));
        }
    }

    /// Strikes off what led to a report. What still shows there and is nobody known makes a new clue.
    pub fn answer(&mut self, at: Vec3) {
        self.open.retain(|c| (c.at - at).length() >= SAME[c.heard as usize]);
    }

    /// Strikes off what has turned out to be nobody, or somebody whose place is known by now.
    pub fn settle(&mut self, found: Vec<Vec3>, about: Vec<Vec3>) {
        self.open.retain_mut(|c| {
            let now = around(&found, c.at, c.heard);
            let more = now > c.beside;
            c.beside = now;
            c.vain < NOBODY && !more
        });
        (self.found, self.about) = (found, about);
    }
}
