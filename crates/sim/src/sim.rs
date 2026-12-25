//! The simulation root: builds a scenario's world and moves it forward in fixed steps.
//!
//! Loading is the composition point of the domain; stepping only orders the parts:
//! sensing and control, physics, surroundings, then (ten times a second) the operation itself.

use crate::env::fire::Fuel;
use crate::env::quake::Quake;
use crate::env::water::{Breach, Inflow};
use crate::env::{Air, Fires, Plume, Smoke, Water, stream};
use crate::exam::Trial;
use crate::log::{Fact, Log, Mark};
use crate::ops;
use crate::people::{Crew, Person, Staff};
use crate::scenario::{Blaze, Flood, Leak, PersonSpec, Posture, Scenario, Spot};
use crate::site::spec::{Grid, Prop};
use crate::site::{Fault, Site, Skin, Standing, collapse, props};
use crate::surface::Surface;
use crate::twin::{Hall, Twin, inside};
use crate::unit::{Craft, Item, Nozzle, Scene, Unit, Winch};
use crate::{DT, SUBSTEPS, layer};
use hd_physics::{BodyDef, BodyId, Fixed, Hull, Link, Pose, Quat, Touch, Vec2, Vec3, World, power};
use rayon::prelude::*;
use std::path::Path;
use std::sync::Arc;

/// An entry on the shared map, made by an operator.
#[derive(Clone, Debug)]
pub struct Report {
    pub id: usize,
    pub mark: Mark,
    pub at: Vec3,
    pub time: f64,
    /// Whom it turned out to be about.
    pub person: Option<usize>,
    /// A camera has shown them there for certain.
    pub sure: bool,
    /// A detector or a nose has found gas around it.
    pub gas: bool,
    pub gone: bool,
}

/// Something released from a vehicle.
pub struct Drop {
    pub item: Item,
    pub body: BodyId,
    /// Still on the winch line.
    pub hung: bool,
    pub landed: bool,
    pub broken: bool,
    pub taken: bool,
}

/// A crewed helicopter, passing through or fetching somebody.
#[derive(Clone, Debug)]
pub struct Visitor {
    pub line: [Vec3; 2],
    pub start: f64,
    pub seconds: f64,
    pub fetches: bool,
    /// Whom it takes on board, and the place it stops above for that. Settled when it arrives.
    pub lift: Vec<usize>,
    pub over: Option<Vec3>,
}

/// Share of the visit at which the helicopter arrives above people and leaves them again.
const HOIST: [f64; 2] = [0.35, 0.75];
/// In between, its winch lets a rescuer down, waits, and has both of them up.
const WINCH: [f64; 4] = [0.38, 0.50, 0.60, 0.73];
/// How high it stays, m.
const HOVER: f64 = 28.0;
/// Coming to rest against something is no blow, m/s.
pub(crate) const BLOW: f64 = 0.5;

impl Visitor {
    pub fn at(&self, time: f64) -> Option<Vec3> {
        let t = (time - self.start) / self.seconds;
        if !(0.0..=1.0).contains(&t) {
            return None;
        }
        let ease = |x: f64| x * x * (3.0 - 2.0 * x);
        Some(match self.over {
            None => self.line[0].lerp(self.line[1], t),
            Some(p) => {
                let spot = p + Vec3::Z * HOVER;
                if t < HOIST[0] {
                    // Fast at first, gentle at the end.
                    self.line[0].lerp(spot, 1.0 - power(1.0 - t / HOIST[0], 2))
                } else if t < HOIST[1] {
                    spot
                } else {
                    spot.lerp(self.line[1], ease((t - HOIST[1]) / (1.0 - HOIST[1])))
                }
            }
        })
    }

    /// Where the hook hangs while the winch runs, at the height of a rescuer's chest.
    pub fn hook(&self, time: f64) -> Option<Vec3> {
        let t = (time - self.start) / self.seconds;
        let [down, there, up, back] = WINCH;
        let out = ((t - down) / (there - down)).min((back - t) / (back - up)).clamp(0.0, 1.0);
        self.over.filter(|_| out > 0.0).map(|p| p + Vec3::Z * (HOVER + (1.35 - HOVER) * out))
    }

    /// Whether whoever it came for is on the hook.
    pub fn lifting(&self, time: f64) -> bool {
        self.over.is_some() && time > self.start + self.seconds * WINCH[2]
    }

    /// Whether they are on board.
    pub fn hoisted(&self, time: f64) -> bool {
        self.over.is_some() && time > self.start + self.seconds * WINCH[3]
    }
}

pub struct Sim {
    pub scenario: Scenario,
    pub site: Site,
    pub world: World,
    pub air: Air,
    pub water: Option<Water>,
    pub smoke: Option<Smoke>,
    pub fires: Fires,
    pub units: Vec<Unit>,
    pub people: Vec<Person>,
    pub staff: Vec<Staff>,
    pub crews: Vec<Crew>,
    pub twin: Twin,
    pub reports: Vec<Report>,
    pub drops: Vec<Drop>,
    pub log: Log,
    pub trial: Option<Trial>,
    pub quake: Option<(Quake, f64)>,
    pub visitor: Option<Visitor>,
    pub leaks: Vec<Leak>,
    /// Points along the hose stream, for the display.
    pub jet: Vec<Vec3>,
    /// What came down since the mission began.
    pub debris: Vec<Prop>,
    pub quiet_until: f64,
    pub base: Vec3,
    pub time: f64,
    pub over: bool,
    /// Counts changes to terrain or fixed scenery.
    pub scenery: u64,
    /// Contacts that began with a blow since operations last looked: one lasts a single step.
    pub(crate) blows: Vec<Touch>,
    pub(crate) events: Vec<(f64, crate::scenario::Event)>,
    pub(crate) ops: ops::State,
    tick: u64,
}

/// Files worked out ahead of time so that a mission starts at once.
pub struct Prepared;

impl Prepared {
    pub fn ruins(root: &Path, scenario: &str) -> std::path::PathBuf {
        root.join("ruins").join(scenario)
    }
    /// Scenarios without a flood share the river's everyday state.
    pub fn water(root: &Path, s: &Scenario) -> std::path::PathBuf {
        root.join(if s.flood.is_some() { format!("{}.water", s.id) } else { "calm.water".into() })
    }
    pub fn smoke(root: &Path, scenario: &str) -> std::path::PathBuf {
        root.join(format!("{scenario}.smoke"))
    }
}

fn read_state(path: &Path, floats: usize) -> Option<Vec<f32>> {
    let bytes = std::fs::read(path).ok()?;
    (bytes.len() == floats * 4).then(|| bytes.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect())
}

pub fn write_state(path: &Path, state: &[f32]) -> Result<(), Fault> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    Ok(std::fs::write(path, state.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>())?)
}

impl Scenario {
    /// The names of all scenarios below a folder of site bundles, in order.
    pub fn all(sites: &Path) -> Result<Vec<String>, Fault> {
        let mut names = Vec::new();
        for site in std::fs::read_dir(sites).map_err(|e| format!("{}: {e}", sites.display()))? {
            let site = site?.path();
            if !site.join("site.json").exists() {
                continue;
            }
            for file in std::fs::read_dir(&site)? {
                let file = file?.path();
                if file.extension().is_some_and(|e| e == "json")
                    && let (Some(folder), Some(name)) = (site.file_name(), file.file_stem())
                    && name != "site"
                {
                    names.push(format!("{}/{}", folder.to_string_lossy(), name.to_string_lossy()));
                }
            }
        }
        names.sort();
        Ok(names)
    }

    pub fn read(sites: &Path, name: &str) -> Result<Self, Fault> {
        // Of a test one part may be practised on its own: `site/scenario#2`.
        let (path, part) = name.split_once('#').map_or((name, None), |(path, part)| (path, Some(part)));
        let (folder, file) = path.split_once('/').filter(|(a, b)| !a.contains("..") && !b.contains(['/', '\\'])).ok_or_else(|| format!("{name}: expected site/scenario"))?;
        let mut s: Self = crate::site::read_json(&sites.join(folder).join(format!("{file}.json")))?;
        if let Some(part) = part {
            let exam = s.exam.as_mut().ok_or_else(|| format!("{name}: not a test"))?;
            let k = part.parse::<usize>().ok().filter(|k| (1..=exam.parts.len()).contains(k)).ok_or_else(|| format!("{name}: no such part"))?;
            exam.parts = vec![exam.parts.swap_remove(k - 1)];
        }
        s.id = file.into();
        if s.site.is_empty() {
            s.site = folder.into();
        }
        Ok(s)
    }

    /// Refuses what nobody could play: no vehicle, a name used twice, something where the place does not reach.
    fn check(&self, grid: &Grid) -> Result<(), Fault> {
        if self.units.is_empty() {
            return Err("no vehicles".into());
        }
        let people = self.people.iter().map(|p| (p.id.as_str(), p.at, p.building.is_none()));
        let named: Vec<_> = self.units.iter().map(|u| (u.id.as_str(), u.at, true)).chain(self.crews.iter().map(|c| (c.id.as_str(), c.at, true))).chain(people).collect();
        let far = grid.origin + Vec2::new((grid.nx - 1) as f64, (grid.ny - 1) as f64) * grid.cell;
        let places = named.iter().filter(|n| n.2).map(|n| (n.0, n.1)).chain([("base", self.base)]).chain(self.landings.iter().map(|l| ("landings", *l)));
        for (who, at) in places {
            if at.cmplt(grid.origin).any() || at.cmpgt(far).any() {
                return Err(format!("{who}: {at} is outside the place, which reaches from {} to {far}", grid.origin).into());
            }
        }
        match named.iter().enumerate().find(|(i, n)| named[..*i].iter().any(|o| o.0 == n.0)) {
            Some((_, n)) => Err(format!("{}: this name is used twice", n.0).into()),
            None => Ok(()),
        }
    }
}

impl Sim {
    /// Opens `site/scenario` from a folder of site bundles.
    pub fn open(sites: &Path, name: &str) -> Result<Self, Fault> {
        Self::build(sites, Scenario::read(sites, name)?)
    }

    /// Where a line of sight ends: on something solid, or before that on water (true).
    pub fn meets(&self, from: Vec3, way: Vec3, far: f64) -> Option<(Vec3, bool)> {
        self.meets_from(from, way, far, None)
    }

    /// The same from a vehicle, which does not see itself.
    pub fn meets_from(&self, from: Vec3, way: Vec3, far: f64, me: Option<BodyId>) -> Option<(Vec3, bool)> {
        let hit = self.world.ray(from, way, far, layer::SOLID, me).map(|h| h.distance);
        let far = hit.unwrap_or(far);
        let below = |d: f64| {
            let p = from + way * d;
            self.water.as_ref().and_then(|w| w.at(p.truncate())).is_some_and(|h| h.depth > 0.05 && h.level > p.z)
        };
        // Water is level enough to be found by strides, then by halves.
        let stride = 2.0;
        let wet = (1..=(far / stride) as usize + 1).map(|i| (i as f64 * stride).min(far)).find(|d| below(*d));
        if let Some(d) = wet.filter(|_| !below(0.0)) {
            let (mut above, mut under) = ((d - stride).max(0.0), d);
            for _ in 0..12 {
                let mid = (above + under) * 0.5;
                if below(mid) { under = mid } else { above = mid }
            }
            return Some((from + way * under, true));
        }
        hit.map(|d| (from + way * d, false))
    }

    pub fn build(sites: &Path, scenario: Scenario) -> Result<Self, Fault> {
        let root = sites.join(&scenario.site);
        let mut site = Site::load(&root, scenario.ground.as_deref(), &scenario.falls, Some(&Prepared::ruins(&root, &scenario.id)))?;
        scenario.check(&site.spec.grid)?;
        site.sea += scenario.flood.as_ref().map_or(0.0, |f| f.tide);
        let mut world = World::new();
        site.install(&mut world, scenario.weather.rain > 0.5);
        for p in &scenario.props {
            props::install(p, &site.now, site.sea, &mut world);
        }
        world.prepare();

        let air = Air::new(scenario.weather.clone(), scenario.seed);
        let water = site.spec.waters.as_ref().map(|_| flood(&site, scenario.flood.as_ref(), &scenario, &root));
        let (smoke, fires) = match &scenario.blaze {
            Some(b) => {
                let (s, f) = blaze(&site, b, scenario.weather.celsius, Some(&Prepared::smoke(&root, &scenario.id)))?;
                (Some(s), f)
            }
            None => (None, Fires::default()),
        };

        let ground = |p: Vec2| p.extend(site.now.height(p.x, p.y));
        let mut units = Vec::new();
        for u in &scenario.units {
            let mut at = ground(u.at);
            if let Some(h) = water.as_ref().and_then(|w| w.at(u.at)).filter(|_| u.model == crate::unit::Model::Boat) {
                at.z = at.z.max(h.level);
            }
            let mut unit = Unit::new(&mut world, &u.id, u.name.clone(), u.model, at, u.yaw.to_radians(), scenario.corrected, scenario.seed);
            unit.cargo.clone_from(&u.cargo);
            unit.battery_mut().charge = u.charge;
            unit.nozzle = u.hose.map(|from| Nozzle::laid(ground(from), at));
            unit.trim(&mut world);
            if let (Craft::Air(c), Some(pace)) = (&mut unit.craft, scenario.exam.as_ref().filter(|e| e.unit == u.id).and_then(|e| e.pace)) {
                c.pilot.restrain(pace);
            }
            units.push(unit);
        }
        let mut people = scenario.people.iter().map(|p| place(p, &site, &world, water.as_ref())).collect::<Result<Vec<_>, _>>()?;
        let crews = scenario.crews.iter().map(|c| Crew::new(c, ground(c.at))).collect();
        let open = site.buildings.iter().filter(|b| b.spec.open && b.ruin.is_none()).map(|b| Hall { outline: b.outline(), road: false });
        let halls = open.chain(site.spec.tunnels.iter().map(|t| Hall { outline: t.outline(), road: true }));
        let mut twin = Twin::new(
            &world,
            &site.before,
            |p| {
                let tunnel = || site.spec.tunnels.iter().find(|t| inside(&t.outline(), p)).map(|t| t.top());
                site.buildings.iter().find(|b| b.covers(p, 0.4)).map(|b| b.top()).or_else(tunnel)
            },
            halls.collect(),
            site.spec
                .fences
                .iter()
                .flat_map(|f| f.points.windows(2).map(|w| [w[0], w[1]]))
                .chain(site.spec.tunnels.iter().flat_map(|t| t.walls()))
                .chain(site.spec.poles.iter().map(|p| [p.at; 2])),
            site.buildings.iter().flat_map(|b| {
                let [p, q, r, s] = b.outline();
                [[p, q], [q, r], [r, s], [s, p]]
            }),
            site.spec.slabs.iter().map(|s| Hull::cuboid(s.size * 0.5).aabb(&s.pose())),
        );
        for p in &mut people {
            p.solid = shape(p.posture, p.at, p.yaw).map(|f| world.fix(f));
        }
        let staff: Vec<_> =
            scenario.staff.iter().map(|s| Staff { spec: s.clone(), at: s.at.extend(footing(s.at, s.spot, &site, &world, water.as_ref()) + s.seat.unwrap_or(0.0)) }).collect();
        for s in &staff {
            let posture = if s.spec.seat.is_some() { Posture::Sitting } else { Posture::Standing };
            shape(posture, s.at, s.spec.yaw.to_radians()).map(|f| world.fix(f));
        }
        world.prepare();
        twin.reveal(scenario.base, 40.0, 0.0);
        for l in &scenario.landings {
            twin.reveal(*l, 14.0, 0.0);
        }
        let antenna = scenario.antenna.unwrap_or(scenario.base.extend(6.0));
        let base = ground(antenna.truncate()) + Vec3::Z * antenna.z;
        let mut events: Vec<_> = scenario.events.iter().map(|e| (e.at(), e.clone())).collect();
        events.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut log = Log::default();
        log.add(0.0, None, Fact::Started);
        Ok(Self {
            trial: scenario.exam.clone().map(Trial::new),
            ops: ops::State::new(
                units.len(),
                site.buildings.len(),
                scenario.sectors.iter().map(|k| twin.inside(&k.outline)).collect(),
                scenario.blaze.as_ref().and_then(|b| Some(ops::blaze::SizeUp::new(site.buildings.iter().position(|s| s.spec.id == b.building)?, fires.fuels.len()))),
            ),
            leaks: scenario.leaks.clone(),
            scenario,
            site,
            world,
            air,
            water,
            smoke,
            fires,
            units,
            people,
            staff,
            crews,
            twin,
            reports: Vec::new(),
            drops: Vec::new(),
            blows: Vec::new(),
            log,
            quake: None,
            visitor: None,
            jet: Vec::new(),
            debris: Vec::new(),
            quiet_until: -1.0,
            base,
            time: 0.0,
            over: false,
            scenery: 1,
            events,
            tick: 0,
        })
    }

    pub fn unit(&self, id: &str) -> Option<usize> {
        self.units.iter().position(|u| u.id == id)
    }

    /// Ground or water surface height, for people on foot.
    pub fn footing(&self, p: Vec2) -> f64 {
        let g = self.site.now.height(p.x, p.y);
        self.world.ray(p.extend(g + 1.4), -Vec3::Z, 1.6, layer::SOLID, None).map_or(g, |h| h.point.z)
    }

    /// The room for people who walk along `way` past a point on the ground, m: how tall they can be, and how far to the left
    /// and to the right there is something. A half-open shutter makes them stoop; what already bars the way at their hips
    /// does not.
    pub fn room(&self, at: Vec3, way: Vec2) -> [f64; 3] {
        const HIPS: f64 = 0.95;
        const TALL: f64 = 1.95;
        const WIDE: f64 = 1.2;
        let along = (way * 1.5).extend(0.0);
        let clear = |z: f64| self.world.clear(at - along + Vec3::Z * z, at + along + Vec3::Z * z, layer::SOLID, None);
        let heights = (1..=10).map(|k| HIPS + 0.1 * k as f64);
        let tall = if clear(HIPS) { heights.take_while(|z| clear(*z)).last().unwrap_or(HIPS) } else { TALL };
        let aside = |side: Vec2| {
            let from = [-1.0, -0.5, 0.0, 0.5].map(|x| at + (way * x).extend(HIPS));
            from.into_iter().filter_map(|p| self.world.ray(p, side.extend(0.0), WIDE, layer::SOLID, None)).map(|h| h.distance).fold(WIDE, f64::min)
        };
        [tall, aside(way.perp()), aside(-way.perp())]
    }

    /// One step of [`DT`].
    pub fn step(&mut self) {
        self.step_with(|_, _, _| {});
    }

    /// One step, with a hook before each physics sub-step. External autopilots exchange data there.
    pub fn step_with(&mut self, mut hook: impl FnMut(&mut World, &mut [Unit], f64)) {
        self.time += DT;
        self.tick += 1;
        self.air.advance(DT);
        let shake = self.quake.as_ref().map_or(Vec3::ZERO, |(q, start)| q.at(self.time - start));
        {
            let Self { world, units, air, water, smoke, fires, drops, time, .. } = self;
            let scene = Scene { air, water: water.as_ref(), smoke: smoke.as_ref(), fires, time: *time };
            for k in 0..units.len() {
                if let Some(w) = units[k].ward {
                    let other = &units[w.unit];
                    // What has fallen silent does not tell where it goes.
                    let (shown, known) = (other.frame(world).p, (other.link.control > 0.0).then_some(other.nav.pos));
                    units[k].attend(world, w.across, shown, known);
                }
            }
            for u in units.iter_mut() {
                u.think(world, &scene);
            }
            world.step(DT, SUBSTEPS, |w, h| {
                hook(w, units, h);
                for u in units.iter_mut() {
                    u.actuate(w, &scene, h);
                    if shake != Vec3::ZERO && matches!(u.craft, Craft::Ground(_)) {
                        // The ground moves under the tracks: an inertial push, seen from the ground.
                        let id = u.body();
                        let push = -shake * w.body(id).mass();
                        w.body_mut(id).push(push, Vec3::ZERO);
                    }
                }
                for d in drops.iter().filter(|d| !d.taken) {
                    float(w, d, scene.water, scene.air, *time);
                }
            });
            for u in units.iter_mut() {
                u.endure(world, &scene);
            }
        }
        self.blows.extend(self.world.touches().filter(|t| t.approach > BLOW || t.surface == Surface::Skin as u8));
        if let Some(w) = &mut self.water {
            w.advance(DT);
        }
        self.lower();
        self.burn();
        if let Some(mut trial) = self.trial.take() {
            ops::examine(self, &mut trial);
            self.trial = Some(trial);
        }
        if self.tick.is_multiple_of(10) {
            ops::tick(self, 0.1);
        }
    }

    pub fn run(&mut self, seconds: f64) {
        for _ in 0..(seconds / DT).round() as usize {
            self.step();
        }
    }

    fn burn(&mut self) {
        self.jet.clear();
        if let Some(smoke) = &mut self.smoke {
            if self.tick.is_multiple_of(10) {
                self.fires.step(0.1);
                self.air.plumes = if self.fires.power() > 50.0 {
                    // Outdoors the heat is felt above the roof.
                    let hot = self.fires.fuels.iter().max_by(|a, b| a.power.total_cmp(&b.power)).map_or(Vec3::ZERO, |f| f.at);
                    vec![Plume { at: hot + Vec3::Z * 6.0, power: self.fires.power() * 0.35 }]
                } else {
                    Vec::new()
                };
            }
            let sources = self.fires.sources();
            smoke.advance(DT, &sources);
        }
        for u in &self.units {
            let Some(n) = u.nozzle.as_ref().filter(|n| n.open) else { continue };
            let (from, way) = n.muzzle(&u.frame(&self.world));
            let (path, struck) = stream::trace(&self.world, from, way, Some(u.body()));
            self.jet = path;
            if let Some(at) = struck {
                let taken = self.fires.douse(at, stream::RATE * DT);
                if let Some(s) = &mut self.smoke {
                    s.cool(from, at, taken * 0.25 + 1.0);
                }
            }
        }
    }

    /// Lets out winch lines, and unhooks what has reached the ground.
    fn lower(&mut self) {
        for u in &mut self.units {
            let Some(w) = u.winch else { continue };
            let body = u.body();
            let (at, vel) = (self.world.body(body).pose.p, self.world.body(body).vel);
            let d = &mut self.drops[w.drop];
            let parcel = self.world.body(d.body);
            // Unhooks once the load rests, floats, or is about to be dragged along.
            let slow = parcel.vel.length() < 0.8;
            let rest = self.world.touches().any(|t| t.body == d.body && t.normal.z < -0.5);
            let wet = self.water.as_ref().and_then(|w| w.at(parcel.pose.p.truncate())).is_some_and(|h| parcel.pose.p.z < h.level + 0.05);
            let line = (at - parcel.pose.p).length();
            if (rest && slow) || wet || line > 40.0 || vel.truncate().length() > 4.0 || u.harm.is_some() {
                self.world.joints[w.joint].broken = true;
                (d.hung, d.landed) = (false, d.landed || rest || wet);
                u.winch = None;
            } else if let Link::Rope { length } = &mut self.world.joints[w.joint].link {
                *length += 2.0 * DT;
            }
        }
    }

    /// Lets go of an item below or in front of a vehicle.
    pub(crate) fn release(&mut self, k: usize, item: Item) {
        let u = &mut self.units[k];
        let frame = u.frame(&self.world);
        let (at, vel) = match &u.craft {
            Craft::Air(c) => (frame.point(Vec3::new(0.0, 0.0, -c.frame.stance() + 0.05)), self.world.body(c.body).vel),
            Craft::Ground(_) => (frame.point(Vec3::new(0.72, 0.0, 0.12)), Vec3::ZERO),
            Craft::Sea(_) => (frame.point(Vec3::new(0.4, 0.95, 0.3)), self.world.body(u.body()).vel),
        };
        let mut body = BodyDef::default().solid(Arc::new(Hull::cuboid(item.half())), Pose::IDENTITY, Surface::Plastic.material(), item.mass()).build(Pose::new(at, frame.q));
        (body.vel, body.layer) = (vel, layer::PERSON);
        body.mask = layer::SOLID;
        body.damp = (0.05, 0.4);
        let body = self.world.add(body);
        // Buoys are thrown; everything else goes down on a line.
        let hung = u.airborne() && item != Item::LifeBuoy;
        if hung {
            let hook = frame.point(Vec3::new(0.0, 0.0, -0.1));
            let joint = self.world.rope(u.body(), Some(body), hook, at + Vec3::Z * item.half().z, 0.35);
            u.winch = Some(Winch { drop: self.drops.len(), joint });
        }
        self.drops.push(Drop { item, body, hung, landed: false, broken: false, taken: false });
        if let Some(i) = u.cargo.iter().position(|c| *c == item) {
            u.cargo.remove(i);
        }
        u.trim(&mut self.world);
    }
}

/// Buoyancy, current and wind on a floating parcel.
fn float(w: &mut World, d: &Drop, water: Option<&Water>, air: &Air, time: f64) {
    let half = d.item.half();
    let b = w.body_mut(d.body);
    let wind = air.at(b.pose.p, 2.0, 0.0) - b.vel;
    b.push(wind * wind.length() * 0.5 * 1.2 * half.x * half.y * 4.0 * 0.6, Vec3::ZERO);
    let at = b.pose.p.truncate();
    let Some((here, swell)) = water.and_then(|w| w.at(at).map(|here| (here, w.swell(at, time, here.depth)))) else { return };
    let sunk = ((here.level + swell.height - b.pose.p.z) / (2.0 * half.z) + 0.5).clamp(0.0, 1.0);
    if sunk > 0.0 {
        let volume = 8.0 * half.x * half.y * half.z * if d.item == Item::LifeBuoy { 0.55 } else { 0.9 };
        let slip = here.flow.extend(0.0) + swell.motion - b.vel;
        b.push((-swell.slope).extend(1.0) * 1000.0 * hd_physics::G * volume * sunk + slip * (6.0 + 25.0 * slip.length()) * sunk, Vec3::ZERO);
        let spin = b.spin;
        b.twist(-spin * 0.4 * sunk);
    }
}

fn place(p: &PersonSpec, site: &Site, world: &World, water: Option<&Water>) -> Result<Person, Fault> {
    let mut at = p.at;
    let mut yaw = p.yaw.to_radians();
    if let Some(id) = &p.building {
        let b = site.buildings.iter().find(|b| b.spec.id == *id).ok_or_else(|| format!("{}: no building {id}", p.id))?;
        at = b.frame.point(p.at.extend(0.0)).truncate();
        yaw += b.spec.yaw.to_radians();
        if p.spot == Spot::Inside {
            let floor = if b.ruin.is_some() { collapse::DROPPED } else { crate::site::block::HALL_FLOOR };
            return Ok(Person::new(p.clone(), at.extend(b.frame.p.z + floor), yaw));
        }
    }
    Ok(Person::new(p.clone(), at.extend(footing(at, p.spot, site, world, water)), yaw))
}

/// How high somebody is there.
fn footing(at: Vec2, spot: Spot, site: &Site, world: &World, water: Option<&Water>) -> f64 {
    let ground = site.now.height(at.x, at.y);
    match spot {
        Spot::Top => world.ray(at.extend(ground + 40.0), -Vec3::Z, 60.0, layer::SOLID, None).map_or(ground, |h| h.point.z),
        Spot::Water => water.and_then(|w| w.at(at)).map_or(ground, |h| h.level),
        _ => ground,
    }
}

/// A body as something vehicles must not run into. Swimmers give way.
pub(crate) fn shape(posture: Posture, at: Vec3, yaw: f64) -> Option<Fixed> {
    let turn = Quat::from_rotation_z(yaw);
    let (half, middle) = match posture {
        Posture::Standing | Posture::Waving | Posture::Clinging => (Vec3::new(0.16, 0.23, 0.82), Vec3::Z * 0.84),
        Posture::Sitting | Posture::Crouching => (Vec3::new(0.30, 0.24, 0.42), Vec3::Z * 0.44),
        Posture::Lying => (Vec3::new(0.82, 0.22, 0.13), Vec3::Z * 0.15),
        Posture::Floating | Posture::Walking => return None,
    };
    Some(Fixed { hull: Arc::new(Hull::cuboid(half)), pose: Pose::new(at + middle, turn), material: Surface::Skin.material(), layer: layer::PERSON, tag: 0 })
}

/// River, flood plain and open water on a two-metre grid, brought to the state in which the mission begins.
pub fn flood(site: &Site, event: Option<&Flood>, scenario: &Scenario, root: &Path) -> Water {
    let (g, now) = (&site.spec.grid, &site.now);
    let cell = 2.0;
    let (nx, ny) = (((g.nx - 1) as f64 * g.cell / cell) as usize, ((g.ny - 1) as f64 * g.cell / cell) as usize);
    let at = |i: usize| g.origin + Vec2::new((i % nx) as f64 + 0.5, (i / nx) as f64 + 0.5) * cell;
    let bed: Vec<f32> = (0..nx * ny)
        .map(|i| {
            let c = at(i);
            // Never lower than the ground seen by wheels and feet, never leaky through a narrow crest.
            let h = [(-0.5, -0.5), (0.5, -0.5), (-0.5, 0.5), (0.5, 0.5)].map(|(x, y)| now.height(c.x + x, c.y + y));
            (h.iter().sum::<f64>() / 4.0) as f32
        })
        .collect();
    let mut w = Water::new(g.origin, cell, nx, ny, bed);
    let houses: Vec<&Standing> = site.buildings.iter().collect();
    w.rough = (0..nx * ny)
        .into_par_iter()
        .map(|i| {
            let c = at(i);
            // Water gets into houses, slowly.
            if houses.iter().any(|b| b.covers(c, 0.0)) {
                return 0.35;
            }
            match Surface::of(now.surface_at(c.x, c.y)) {
                Surface::Asphalt | Surface::Concrete => 0.016,
                // A natural channel with boulders and willows.
                Surface::Gravel => 0.040,
                Surface::Sand => 0.026,
                Surface::Soil | Surface::Mud => 0.032,
                _ => 0.045,
            }
        })
        .collect();
    let between = |a: Vec2, b: Vec2| (0..nx * ny).filter(move |i| at(*i).cmpge(a.min(b)).all() && at(*i).cmple(a.max(b)).all());
    let waters = site.spec.waters.as_ref().expect("checked by the caller");
    if let Some(river) = &waters.river {
        // Rivers run faster as they rise: speed grows with discharge to the power 0.34 (Leopold & Maddock 1953).
        let rate = event.map_or(river.calm, |e| e.discharge);
        w.inflows = vec![Inflow { cells: between(river.inflow[0], river.inflow[1]).collect(), rate, flow: river.course.normalize() * 0.5 * rate.powf(0.34) }];
    }
    if let Some(level) = read_state(&root.join("water.f32"), g.nx * g.ny) {
        // A cell is wet if most of the samples around its middle are.
        w.pour((0..nx * ny).filter_map(|i| {
            let m = ((at(i) - g.origin) / g.cell).round().as_ivec2();
            let near = (-1..=1).flat_map(|y| (-1..=1).map(move |x| (m.x + x, m.y + y))).filter(|(x, y)| *x < g.nx as i32 && *y < g.ny as i32);
            let wet: Vec<f64> = near.map(|(x, y)| level[y as usize * g.nx + x as usize] as f64).filter(|z| !z.is_nan()).collect();
            (wet.len() >= 5).then(|| (i, wet.iter().sum::<f64>() / wet.len() as f64))
        }));
    }
    w.tide = waters.tide + event.map_or(0.0, |e| e.tide);
    if let Some(shore) = waters.shore {
        w.sea = (0..nx * ny).filter(|i| at(*i).y < shore).collect();
        w.fill(w.tide, (0..nx * ny).filter(|i| at(*i).y < shore + 40.0));
    } else if waters.coast {
        w.sea = w.reached(w.tide);
        w.fill(w.tide, w.sea.clone().into_iter());
    }
    if waters.fall > 0.0 {
        w.drain(waters.fall * 1e-3, waters.river.as_ref().map_or(Vec2::ZERO, |r| r.course.normalize()));
    }
    w.rain = scenario.weather.rain;
    if let Some(b) = event.and_then(|e| e.breach.as_ref()) {
        let cells = between(b.from, b.to).map(|i| (i, w.bed[i])).filter(|c| c.1 as f64 > b.sill).collect();
        w.breaches.push(Breach { start: b.start, duration: b.duration, sill: b.sill, cells });
    }
    w.ruffle(scenario.weather.wind, Air::new(scenario.weather.clone(), 0).way(), scenario.seed);
    w.steady = event.is_none() && waters.river.is_none();
    if w.steady {
        return w;
    }
    let lead = event.map_or(1500.0, |e| e.lead);
    match read_state(&Prepared::water(root, scenario), nx * ny * 3) {
        Some(state) => {
            w.time = lead;
            w.erode();
            w.load(&state);
        }
        None => {
            while w.time < lead {
                w.advance(0.1);
            }
        }
    }
    w.steady = event.is_none();
    w
}

/// The burning building with its smoke, as the crews find it.
pub fn blaze(site: &Site, b: &Blaze, ambient: f64, saved: Option<&Path>) -> Result<(Smoke, Fires), Fault> {
    let house = site.buildings.iter().find(|s| s.spec.id == b.building).ok_or_else(|| format!("no building {}", b.building))?;
    let cell = 0.5;
    let corners = house.outline();
    let lo = corners.iter().fold(Vec2::INFINITY, |a, c| a.min(*c)) - Vec2::new(3.0, 4.0);
    let hi = corners.iter().fold(Vec2::NEG_INFINITY, |a, c| a.max(*c)) + Vec2::new(3.0, 3.0);
    let n = [((hi.x - lo.x) / cell).round() as usize, ((hi.y - lo.y) / cell).round() as usize, 18];
    // A quarter of a cell up, so that the floor slab fills the lowest layer's bottom half at most.
    let origin = lo.extend(house.frame.p.z + 0.05);
    // Smoke finds its way between posts, beams and stacked goods, but not through walls and roofs.
    let walls: Vec<(Hull, Pose, hd_physics::Aabb, bool)> = house
        .parts
        .iter()
        .enumerate()
        .filter(|(_, p)| !matches!(p.skin, Skin::Goods | Skin::Steel))
        .map(|(i, p)| (p.hull(), house.pose_now(i), p.skin == Skin::Glass))
        .filter(|(h, at, _)| {
            let size = h.bound.max - h.bound.min;
            let slim = size.max_element() < 0.3 || (size.min_element() < 0.3 && size.x + size.y + size.z - size.max_element() < 0.6);
            !slim && at.p.z + size.z * 0.5 > house.frame.p.z + 0.2
        })
        .map(|(h, at, glass)| (h.aabb(&at), h, at, glass))
        .map(|(bound, h, at, glass)| (h, at, bound, glass))
        .collect();
    // Catches thin walls wherever they cross a cell, yet leaves a doorway open.
    let probe = Hull::cuboid(Vec3::splat(0.21));
    // Whether anything closes a cell, and whether that is only a window.
    let cells: Vec<Option<bool>> = (0..n[0] * n[1] * n[2])
        .into_par_iter()
        .map(|i| {
            let pose = Pose::at(origin + Vec3::new((i % n[0]) as f64 + 0.5, (i / n[0] % n[1]) as f64 + 0.5, (i / (n[0] * n[1])) as f64 + 0.5) * cell);
            let here = probe.aabb(&pose);
            let there = walls.iter().filter(|(h, at, bound, _)| bound.overlaps(&here) && hd_physics::contact::hulls(&probe, &pose, h, at, 0.0).is_some());
            there.map(|w| w.3).reduce(|a, b| a && b)
        })
        .collect();
    let index = |p: Vec3| {
        let g = (p - origin) / cell;
        (g.z as usize * n[1] + g.y as usize) * n[0] + g.x as usize
    };
    let mut smoke = Smoke::new(origin, cell, n, ambient, |p| cells[index(p)].is_some());
    smoke.glaze(|p| cells[index(p)] == Some(true));
    let mut fires = Fires::default();
    for (i, p) in house.parts.iter().enumerate().filter(|(_, p)| p.skin == Skin::Goods) {
        fires.fuels.push(Fuel::new(house.pose_now(i).p, p.volume()));
    }
    // It begins at the foot of the stack.
    fires.ignite(house.frame.point(b.at.extend(0.4)), b.power);
    let state = saved.and_then(|f| read_state(f, smoke.size()));
    let steps = (b.lead / 0.1) as usize;
    match state {
        Some(s) => {
            (0..steps).for_each(|_| fires.step(0.1));
            smoke.restore(&s);
        }
        None => {
            for _ in 0..steps {
                fires.step(0.1);
                smoke.advance(0.1, &fires.sources());
            }
        }
    }
    Ok((smoke, fires))
}
