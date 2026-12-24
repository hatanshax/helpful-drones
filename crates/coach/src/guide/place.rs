//! What the board says about a place and whoever is there.

use super::travel::bound_for;
use hd_sim::log::Mark;
use hd_sim::physics::{Vec2, Vec3};
use hd_sim::scenario::Posture;
use hd_sim::twin::inside;
use hd_sim::unit::Model;
use hd_sim::view::{Board, PersonView, UnitView};

/// Whether everybody missed has been found, where it is known how many that are.
pub(super) fn complete(b: &Board) -> bool {
    b.missing.is_some_and(|n| b.people.len() >= n)
}

/// Whether a place lies in an area under a roof.
pub(super) fn roofed(b: &Board, at: Vec2) -> bool {
    b.sectors.iter().any(|s| s.inside && inside(&s.outline, at))
}

pub(super) fn in_water(p: &PersonView) -> bool {
    matches!(p.posture, Some(Posture::Floating | Posture::Clinging))
}

/// Whether another vehicle is with this person already, or on its way.
pub(super) fn attended(b: &Board, u: &UnitView, p: &PersonView, model: impl Fn(Model) -> bool) -> bool {
    b.units.iter().any(|o| o.id != u.id && o.harm.is_none() && model(o.model) && o.route.last().is_some_and(|r| (r.truncate() - p.at.truncate()).length() < 12.0))
}

/// Whether somebody lies at a collapsed house.
pub(super) fn rubble(b: &Board, p: &PersonView) -> bool {
    b.ruins.iter().any(|r| (r.at - p.at.truncate()).length() < 8.0)
}

/// Whether somebody is a robot's to talk to rather than up on a roof. Who lies in a collapsed house is marked on top of it
/// when seen from the air, and is down inside all the same.
pub(super) fn low(b: &Board, u: &UnitView, p: &PersonView) -> bool {
    p.at.z - u.at.z < 3.0 || p.posture == Some(Posture::Lying) && rubble(b, p)
}

/// Whether a robot is with somebody under rubble, or on its way: it is heard there, an aircraft is not.
pub(super) fn robot(b: &Board, p: &PersonView) -> bool {
    let near = |o: &UnitView| low(b, o, p) && ((o.at - p.at).length() < 14.0 || bound_for(o, p.at.truncate(), 12.0));
    rubble(b, p) && b.units.iter().any(|o| o.model == Model::Crawler && o.harm.is_none() && near(o))
}

/// The wall of a building on fire that somebody inside is nearest to: distance to it and direction out.
pub(super) fn wall(b: &Board, at: Vec2) -> Option<(f64, Vec2)> {
    let f = b.blaze.as_ref().filter(|f| inside(&f.outline, at))?;
    let sides = (0..4).map(|i| {
        let out = -(f.outline[(i + 1) % 4] - f.outline[i]).normalize().perp();
        ((f.outline[i] - at).dot(out), out)
    });
    sides.min_by(|a, c| a.0.total_cmp(&c.0))
}

/// Whether somebody is too deep inside a building for an aircraft to do anything for them.
pub(super) fn buried(b: &Board, at: Vec3) -> bool {
    wall(b, at.truncate()).is_some_and(|(d, _)| d > 2.5)
}

pub(super) fn marked(b: &Board, p: Vec3, far: f64) -> bool {
    b.reports.iter().any(|r| r.mark == Mark::Blocked && (r.at - p).length() < far)
}

/// Whether there is an aircraft to look from above.
pub(super) fn eyes(b: &Board) -> bool {
    b.units.iter().any(|o| matches!(o.model, Model::Hexa | Model::Quad) && o.harm.is_none())
}
