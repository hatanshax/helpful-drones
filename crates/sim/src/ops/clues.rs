//! Clues: what showed in a picture or was heard, kept until somebody has looked into it. An operator has two hands and
//! several vehicles; what the recordings hold is not lost because nobody was watching just then.

use crate::sense::camera::{LINES, notice};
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
}

/// How far apart two observations of the same thing may be, m: of a shape, of a knock.
const SAME: [f64; 2] = [4.0, 8.0];
/// How near a person who has been found accounts for it.
const FOUND: [f64; 2] = [5.0, 9.0];
/// Seconds under a close look after which a shape that stays is somebody: laundry never passes for a person that long.
const SURE: f64 = 6.5;
/// Seconds of a close look that settle that there is nobody.
const NOBODY: f64 = 2.5;
/// What a second of looking counts for when something stands in the way, or smoke does.
const HIDDEN: f64 = 0.25;
/// Height of somebody sitting and of the middle of whoever is there, m, and how surely a look through clear air has to
/// recognise them to count as a close one.
const SITTING: f64 = 0.9;
const MIDDLE: f64 = 0.3;
const CLOSE: f64 = 0.85;

#[derive(Clone, Debug, Default)]
pub struct Clues {
    open: Vec<Clue>,
    count: usize,
    /// Where people are who have been found.
    found: Vec<Vec3>,
}

/// Whether a person who has been found accounts for something that shows or is heard at a place.
fn explained(found: &[Vec3], at: Vec3, heard: bool) -> bool {
    found.iter().any(|p| (if heard { (*p - at).truncate().length() } else { (*p - at).length() }) < FOUND[heard as usize])
}

impl Clues {
    pub fn open(&self) -> &[Clue] {
        &self.open
    }

    fn add(&mut self, unit: usize, time: f64, at: Vec3, heard: bool, confidence: f64) {
        if explained(&self.found, at, heard) {
            return;
        }
        match self.open.iter_mut().find(|c| c.heard == heard && (c.at - at).length() < SAME[heard as usize]) {
            Some(c) => {
                // A shape is where it shows now; a knock where it was heard best.
                if !heard || confidence >= c.confidence {
                    c.at = at;
                }
                (c.unit, c.time, c.confidence, c.vain) = (unit, time, c.confidence.max(confidence), 0.0);
            }
            None => {
                self.open.push(Clue { id: self.count, unit, time, at, heard, confidence, shown: 0.0, vain: 0.0 });
                self.count += 1;
            }
        }
    }

    /// Goes through what the camera of vehicle `k` shows now, and through what it no longer does. `clear` tells how much
    /// of the contrast between two points is left.
    pub fn look(&mut self, k: usize, u: &Unit, world: &World, time: f64, dt: f64, clear: impl Fn(Vec3, Vec3) -> f64) {
        for v in &u.watch.sightings {
            self.add(k, time, v.at + u.gnss.error, false, v.confidence);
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
            // What another camera shows this one has to show as well before it counts here.
            if u.watch.sightings.iter().any(|v| (v.at + u.gnss.error - c.at).length() < SAME[0]) {
                c.shown += dt;
            } else if time - c.time > 0.5 && u.eye.project(&pose, at).is_some_and(|p| p.x.abs() < 1.5 && p.y.abs() < 0.85) {
                // Behind leaves, a wall or smoke it takes longer to be sure.
                let open = if world.clear(pose.p, at, walls, Some(u.body())) { clear(pose.p, at) } else { 0.0 };
                c.vain += dt * open.max(HIDDEN);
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

    /// Strikes off what has turned out to be nobody, or somebody whose place is known by now.
    pub fn settle(&mut self, found: Vec<Vec3>) {
        self.open.retain(|c| c.vain < NOBODY && !explained(&found, c.at, c.heard));
        self.found = found;
    }
}
