//! Missions nobody has written: a place and its disaster as they are, with people, vehicles, crews and weather drawn by lot.
//! Everybody in them can be saved.

use hd_sim::people::RESPONSIVE;
use hd_sim::physics::{Hull, Pose, Vec2, Vec3};
use hd_sim::rng::Rng;
use hd_sim::scenario::{Call, PersonSpec, Posture, Spot};
use hd_sim::site::Fault;
use hd_sim::twin::{PERCH, inside};
use hd_sim::unit::{Item, Model};
use hd_sim::vehicle::Airframe;
use hd_sim::{Scenario, Sim, layer};
use std::path::Path;
use std::sync::Arc;

/// Seconds there are for it.
const LIMIT: f64 = 3600.0;

pub struct Varied {
    scenario: Scenario,
    /// To see what stands and flows where.
    place: Sim,
}

fn one<T: Copy>(rng: &mut Rng, of: &[T]) -> T {
    of[rng.below(of.len())]
}

impl Varied {
    pub fn of(sites: &Path, scenario: &Scenario) -> Result<Self, Fault> {
        if scenario.exam.is_some() || scenario.people.is_empty() || scenario.sectors.iter().all(|s| s.inside) {
            return Err(format!("{}: only a mission with people to search for can be varied", scenario.id).into());
        }
        Ok(Self { place: Sim::build(sites, scenario.clone())?, scenario: scenario.clone() })
    }

    pub fn make(&self, seed: u64) -> Scenario {
        let rng = &mut Rng::fork(seed, "varied");
        let mut s = Scenario { seed, limit: LIMIT, ..self.scenario.clone() };
        s.says.clear();
        s.weather.wind = rng.range(0.0, 8.0);
        s.weather.gust = s.weather.wind + rng.range(0.0, 4.0);
        s.weather.from = rng.range(0.0, 360.0);
        if rng.chance(0.3) {
            s.events.clear();
        }
        // Into a burning building only those go who have the masks for it.
        if s.blaze.is_none() {
            let left = 1 + rng.below(s.crews.len().max(1));
            s.crews.truncate(left);
        }

        // One vehicle may be missing, but not the one that searches. Under a roof only a robot finds anybody.
        let spare: Vec<usize> = (0..s.units.len()).filter(|i| !s.units[*i].model.flies()).collect();
        if !spare.is_empty() && rng.chance(0.3) {
            s.units.remove(one(rng, &spare));
        }
        for u in s.units.iter_mut().filter(|u| u.model.flies()) {
            u.model = one(rng, &[u.model, Model::Hexa, Model::Quad]);
            let frame = if u.model == Model::Quad { Airframe::quad() } else { Airframe::hexa() };
            u.cargo.clear();
            for _ in 0..rng.below(4) {
                let item = one(rng, &[Item::Relief, Item::LifeBuoy, Item::Medicine, Item::Handset]);
                if u.cargo.iter().map(|i| i.mass()).sum::<f64>() + item.mass() <= frame.payload {
                    u.cargo.push(item);
                }
            }
            u.charge = rng.range(0.5, 1.0);
        }
        let robot = s.units.iter().any(|u| u.model == Model::Crawler);
        let roofed = |p: &PersonSpec| p.building.is_some() || s.sectors.iter().any(|k| k.inside && inside(&k.outline, p.at));
        s.people.retain(|p| rng.chance(0.5) && (robot || !roofed(p)));

        let wanted = s.people.len().max(1) + rng.below(4);
        for _ in 0..2000 {
            if s.people.len() == wanted {
                break;
            }
            let Some((at, spot, posture)) = self.somewhere(rng) else { continue };
            if s.people.iter().all(|p| p.building.is_some() || (p.at - at).length() > 1.5) {
                let id = format!("new{}", s.people.len());
                s.people.push(self.somebody(rng, id, at, spot, posture));
            }
        }
        s.missing = rng.chance(0.5).then_some(s.people.len());
        s
    }

    /// A place in one of the areas to search that shows from the air, and what somebody might do there.
    fn somewhere(&self, rng: &mut Rng) -> Option<(Vec2, Spot, Posture)> {
        let open: Vec<_> = self.scenario.sectors.iter().filter(|s| !s.inside).collect();
        let outline = &open[rng.below(open.len())].outline;
        let (lo, hi) = outline.iter().fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
        let at = Vec2::new(rng.range(lo.x, hi.x), rng.range(lo.y, hi.y));
        let (world, ground) = (&self.place.world, self.place.site.now.height(at.x, at.y));
        let sky = at.extend(ground + 40.0);
        let top = world.ray(sky, -Vec3::Z, 60.0, layer::SOLID | layer::FOLIAGE, None).map_or(ground, |h| h.point.z);
        let deep = self.place.water.as_ref().and_then(|w| w.at(at)).map_or(0.0, |w| w.depth);
        let room = !world.blocked(&Arc::new(Hull::cuboid(Vec3::new(0.5, 0.5, 0.75))), &Pose::at(at.extend(ground + 0.95)), layer::SCENERY);
        let up = [Posture::Standing, Posture::Waving, Posture::Sitting, Posture::Crouching];
        let roof = world.ray(sky, -Vec3::Z, 60.0, layer::SOLID, None).is_some_and(|h| h.point.z == top && (2.0..9.0).contains(&(top - ground)) && h.normal.z > 0.8);
        // In the woods and in narrow alleys an aircraft that comes to look sees nobody.
        let head = at.extend(top + 0.5);
        let shows = (0..8)
            .map(|k| Vec2::from_angle(k as f64 * std::f64::consts::FRAC_PI_4) * PERCH[0])
            .filter(|d| world.clear(head, head + d.extend(PERCH[1]), layer::SOLID | layer::FOLIAGE, None));
        if !inside(outline, at) || shows.count() < 5 {
            None
        } else if roof {
            Some((at, Spot::Top, one(rng, &up)))
        } else if !room || top > ground + 0.3 {
            None
        } else if deep > 0.9 {
            Some((at, Spot::Water, Posture::Clinging))
        } else if deep > 0.1 {
            None
        } else {
            Some((at, Spot::Ground, one(rng, &[up[0], up[1], up[2], up[3], Posture::Lying])))
        }
    }

    fn somebody(&self, rng: &mut Rng, id: String, at: Vec2, spot: Spot, posture: Posture) -> PersonSpec {
        let asks = if spot == Spot::Water { vec![None, Some(Item::LifeBuoy)] } else { vec![None, None, Some(Item::Relief), Some(Item::Medicine), Some(Item::Handset)] };
        PersonSpec {
            id,
            at,
            spot,
            posture,
            building: None,
            yaw: rng.range(0.0, 360.0),
            vitality: rng.range(RESPONSIVE - 0.1, 1.0),
            decline: rng.range(0.0, 0.01),
            call: one(rng, &[None, Some(Call::Shout), Some(Call::Knock)]),
            walks: posture != Posture::Lying && spot == Spot::Ground && rng.chance(0.4),
            needs: one(rng, &asks),
            pinned: if posture == Posture::Lying && rng.chance(0.4) { rng.range(0.2, 2.0) } else { 0.0 },
            ..self.scenario.people[0].clone()
        }
    }
}
