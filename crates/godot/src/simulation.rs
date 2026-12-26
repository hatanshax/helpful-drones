//! The one class the game talks to.

use crate::axes::{flat, place, point, solid, view};
use crate::convert::{to_value, to_variant};
use crate::layout::{Batch, FINE, Layout, STRIDE, Strip};
use godot::builtin::{Aabb, PackedByteArray, PackedFloat32Array, PackedVector2Array, PackedVector3Array, VarArray, VarDictionary, Vector2, Vector3, vdict};
use godot::prelude::*;
use half::f16;
use hd_coach::{Adviser, Coach, Operator, PATIENCE, Post};
use hd_link::frame::{Act, Figure, Frame, Machine};
use hd_link::{Host, Line, Source, State};
use hd_sim::exam::Trial;
use hd_sim::order::Order;
use hd_sim::physics::{Terrain, Vec3};
use hd_sim::site::Credit;
use hd_sim::view::Board;
use hd_sim::{Scenario, Sim, layer};
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// Pictures of the surroundings, made on the simulation thread when something changed.
#[derive(Default)]
struct Pictures {
    water: Option<Vec<u8>>,
    smoke: Option<Vec<u8>>,
    twin: Option<Vec<u8>>,
    debris: Option<Vec<Batch>>,
    seen: Seen,
}

/// What the display already has.
#[derive(Clone, Copy, Default)]
struct Seen {
    water: f64,
    smoke: f64,
    twin: u64,
    twin_at: f64,
    debris: usize,
}

/// Longest wait for an answer the player is waiting for, too.
const PROMPT: Duration = Duration::from_millis(250);

#[derive(GodotClass)]
#[class(base=RefCounted, init)]
struct Simulation {
    host: Option<Host>,
    /// The way in for programs outside; empty while no mission is on.
    door: Arc<Mutex<Option<Line>>>,
    pictures: Option<Receiver<Pictures>>,
    seen: Seen,
    board: Option<Arc<Board>>,
    /// The board as it was last handed out.
    shown: Option<Arc<Board>>,
    adviser: Adviser,
    boom: Probe,
    roof: Probe,
}

/// A question about what is in the way that is asked again and again. The answer is that to the time before, so that nobody waits.
struct Probe {
    asked: Option<Receiver<f64>>,
    free: f64,
}

impl Default for Probe {
    fn default() -> Self {
        Self { asked: None, free: 1.0 }
    }
}

impl Probe {
    /// How much of the way from one point to another is free, 0 to 1.
    fn ask(&mut self, host: &Host, from: Vec3, to: Vec3) -> f64 {
        if let Some(answer) = &self.asked {
            let Ok(free) = answer.try_recv() else { return self.free };
            self.free = free;
        }
        let far = (to - from).length().max(1e-6);
        self.asked = Some(host.with(move |s| s.world.ray(from, (to - from) / far, far, layer::SOLID, None).map_or(1.0, |h| (h.distance / far).clamp(0.0, 1.0))));
        self.free
    }
}

#[godot_api]
impl Simulation {
    /// Heads of all scenarios below a folder of sites, as dictionaries, in order of file name.
    #[func]
    fn list(sites: GString) -> VarArray {
        let sites = PathBuf::from(sites.to_string());
        Scenario::all(&sites)
            .unwrap_or_default()
            .iter()
            .filter_map(|n| {
                let s = Scenario::read(&sites, n).inspect_err(|e| godot_warn!("{n}: {e}")).ok()?;
                let mut v = serde_json::to_value(&s).ok()?;
                let o = v.as_object_mut()?;
                // The menu needs no answers to the mission.
                for secret in ["people", "falls", "events", "leaks", "props"] {
                    o.remove(secret);
                }
                o.insert("name".into(), n.as_str().into());
                Some(to_variant(&v))
            })
            .collect()
    }

    /// Name and credit of every site in a folder that was made from other people's work.
    #[func]
    fn credits(sites: GString) -> VarArray {
        Credit::all(&PathBuf::from(sites.to_string())).iter().filter_map(|c| Some(to_variant(&serde_json::to_value(c).ok()?))).collect()
    }

    /// Loads in the background; watch [`Self::state`].
    #[func]
    fn open(&mut self, sites: GString, name: GString) {
        let (sites, name) = (PathBuf::from(sites.to_string()), name.to_string());
        self.adviser = Adviser::default();
        (self.pictures, self.seen) = (None, Seen { water: -1.0, smoke: -1.0, ..Default::default() });
        (self.board, self.shown) = (None, None);
        let host = Host::start(move || Sim::open(&sites, &name));
        self.admit(Some(host.line()));
        self.host = Some(host);
    }

    #[func]
    fn close(&mut self) {
        self.admit(None);
        self.host = None;
    }

    /// Lets programs join whatever mission is on, at `HOST:PORT` or at a port for this computer alone. Tells where, or
    /// nothing if that failed.
    #[func]
    fn listen(&self, at: GString) -> GString {
        let source = Source::Shared(self.door.clone());
        let begin = || {
            let listener = hd_link::listen(&at.to_string())?;
            let address = listener.local_addr()?;
            std::thread::Builder::new().name("door".into()).spawn(move || hd_link::serve(&listener, &source))?;
            Ok::<_, std::io::Error>(address)
        };
        begin().map_or_else(
            |why| {
                godot_error!("cannot listen at {at}: {why}");
                GString::new()
            },
            |address| address.to_string().as_str().into(),
        )
    }

    /// `none`, `loading`, `running` or what went wrong.
    #[func]
    fn state(&self) -> GString {
        match self.host.as_ref().map(|h| h.state()) {
            None => "none".into(),
            Some(State::Loading) => "loading".into(),
            Some(State::Running) => "running".into(),
            Some(State::Failed(why)) => why.as_str().into(),
        }
    }

    /// All that stays put, once running. Takes a moment.
    #[func]
    fn scenery(&self) -> VarDictionary {
        let Some(Ok((layout, mut d))) = self.host.as_ref().map(|h| h.with(|s| (Layout::of(s), about(s))).recv()) else { return VarDictionary::new() };
        let mut out = d.dictionary();
        out.set("batches", &batches(&layout.batches));
        out.set("paint", &vdict! { "nx" => layout.fine[0] as i64, "ny" => layout.fine[1] as i64, "cell" => FINE, "data" => &layout.paint.iter().flatten().flat_map(|v| v.to_le_bytes()).collect::<PackedByteArray>() });
        out.set("woods", &PackedByteArray::from(layout.woods));
        out.set("grown", &PackedByteArray::from(layout.grown));
        out.set("marks", &strip(&layout.marks));
        out.set("wires", &strip(&layout.wires));
        out
    }

    /// The instant to draw, `delta` seconds after the previous one.
    #[func]
    fn frame(&mut self, delta: f64) -> VarDictionary {
        self.host.as_mut().and_then(|h| h.frame(delta)).map_or_else(VarDictionary::new, |f| frame(&f))
    }

    /// Water, smoke, map and debris, each only when it changed since the last call.
    #[func]
    fn pictures(&mut self) -> VarDictionary {
        let mut out = VarDictionary::new();
        let Some(host) = &self.host else { return out };
        if let Some(ready) = &self.pictures {
            let Ok(p) = ready.try_recv() else { return out };
            self.seen = p.seen;
            self.pictures = None;
            for (key, data) in [("water", p.water), ("smoke", p.smoke), ("twin", p.twin)] {
                if let Some(data) = data {
                    out.set(key, &PackedByteArray::from(data));
                }
            }
            if let Some(d) = p.debris {
                out.set("debris", &batches(&d));
            }
        }
        let seen = self.seen;
        self.pictures = Some(host.with(move |s| picture(s, seen)));
        out
    }

    /// What the control station knows, vehicles that have fallen silent as they were last heard: a new dictionary each time, so
    /// ask only when [`Self::renewed`].
    #[func]
    fn board(&mut self) -> VarDictionary {
        let Some(board) = self.host.as_ref().and_then(|h| h.board()) else { return VarDictionary::new() };
        self.board = Some(board.clone());
        let shown = match &self.shown {
            Some(last) if board.units.iter().any(|u| u.control <= 0.0) => Arc::new(board.held(last)),
            _ => board,
        };
        self.shown = Some(shown.clone());
        serde_json::to_value(&*shown).map_or_else(|_| VarDictionary::new(), |v| to_variant(&v).to())
    }

    /// Whether there is a newer board than the one last handed out. Orders change it even while time stands still.
    #[func]
    fn renewed(&self) -> bool {
        self.host.as_ref().and_then(|h| h.board()).is_some_and(|new| self.board.as_ref().is_none_or(|old| !Arc::ptr_eq(&new, old)))
    }

    #[func]
    fn facts(&self, from: i64) -> VarArray {
        let Some(host) = &self.host else { return VarArray::new() };
        host.facts(from.max(0) as usize).iter().filter_map(|e| serde_json::to_value(e).ok()).map(|v| to_variant(&v)).collect()
    }

    /// Gives an order. False if it makes no sense; refusals come through [`Self::refused`].
    #[func]
    fn order(&self, order: VarDictionary) -> bool {
        match (serde_json::from_value::<Order>(to_value(&order.to_variant())), &self.host) {
            (Ok(order), Some(host)) => {
                host.order(order);
                true
            }
            (Err(why), _) => {
                godot_error!("order {order}: {why}");
                false
            }
            _ => false,
        }
    }

    /// Orders turned down since the last call, each as `order` and `refusal`.
    #[func]
    fn refused(&mut self) -> VarArray {
        let Some(host) = &self.host else { return VarArray::new() };
        let plain = |v: serde_json::Result<serde_json::Value>| v.map_or(Variant::nil(), |v| to_variant(&v));
        let turned = host.refused();
        if let Some(board) = &self.board {
            turned.iter().for_each(|(order, why)| self.adviser.refused(board, order, why));
        }
        turned.iter().map(|(o, r)| vdict! { "order" => &plain(serde_json::to_value(o)), "refusal" => &plain(serde_json::to_value(r)) }.to_variant()).collect()
    }

    /// Simulated seconds per second; zero pauses.
    #[func]
    fn set_speed(&self, speed: f64) {
        if let Some(h) = &self.host {
            h.set_speed(speed);
        }
    }
    #[func]
    fn pace(&self) -> f64 {
        self.host.as_ref().map_or(0.0, |h| h.pace())
    }

    /// Who else is at the controls: `coach` demonstrates the mission, `post` sorts people and sends crews, empty nobody.
    #[func]
    fn staff(&self, who: GString) {
        let Some(h) = &self.host else { return };
        h.seat(match who.to_string().as_str() {
            "coach" => Some(Box::new(Coach::default()) as Box<dyn Operator>),
            "post" => Some(Box::new(Post::new(PATIENCE))),
            _ => None,
        });
    }

    /// The next step by the book for every vehicle: `step`, `person`, `place`, `at` and `orders`, and whether it is `busy`
    /// with that already; empty where there is none.
    #[func]
    fn advise(&mut self, assisted: bool) -> VarArray {
        let Some(board) = &self.board else { return VarArray::new() };
        self.adviser.look(board, assisted);
        let step = |k: usize| -> Option<VarDictionary> {
            let a = self.adviser.next(k)?;
            let mut out: VarDictionary = to_variant(&serde_json::to_value(a).ok()?).to();
            if let Some(at) = a.at {
                out.set("at", point(at));
            }
            out.set("busy", self.adviser.busy(k));
            Some(out)
        };
        (0..board.units.len()).map(|k| step(k).unwrap_or_default().to_variant()).collect()
    }

    /// Has a vehicle do its next step.
    #[func]
    fn take(&mut self, unit: i64) {
        if let (Some(host), Ok(k)) = (&self.host, usize::try_from(unit)) {
            self.adviser.take(k).into_iter().for_each(|order| host.order(order));
        }
    }

    /// How much of the way from one point to another is free, 0 to 1: for a camera on a boom. The answer is that to the
    /// call before, so that nobody waits for it.
    #[func]
    fn free_way(&mut self, from: Vector3, to: Vector3) -> f64 {
        self.host.as_ref().map_or(1.0, |host| self.boom.ask(host, place(from), place(to)))
    }

    /// Whether there is something above a place, likewise.
    #[func]
    fn covered(&mut self, at: Vector3) -> bool {
        self.host.as_ref().is_some_and(|host| self.roof.ask(host, place(at), place(at) + Vec3::Z * 25.0) < 0.98)
    }

    /// How much of each of many ways is free, leaves in the way as well. It waits for the answer: for choosing a place to stand.
    #[func]
    fn free_ways(&self, from: PackedVector3Array, to: PackedVector3Array) -> PackedFloat64Array {
        let Some(host) = &self.host else { return PackedFloat64Array::new() };
        let ways: Vec<_> = from.as_slice().iter().zip(to.as_slice()).map(|(a, b)| (place(*a), place(*b) - place(*a))).collect();
        let answer = host.with(move |s| {
            let free = |(a, way): (Vec3, Vec3)| {
                let far = way.length().max(1e-6);
                s.world.ray(a, way / far, far, layer::SOLID | layer::FOLIAGE, None).map_or(1.0, |h| (h.distance / far).clamp(0.0, 1.0))
            };
            ways.into_iter().map(free).collect::<Vec<f64>>()
        });
        answer.recv_timeout(PROMPT).unwrap_or_default().into()
    }

    /// What a line of sight meets first: `at`, and whether it is `water`. Empty if it meets nothing.
    #[func]
    fn pick(&self, from: Vector3, to: Vector3) -> VarDictionary {
        let Some(host) = &self.host else { return VarDictionary::new() };
        let (a, way) = (place(from), place(to) - place(from));
        let far = way.length().max(1e-6);
        let answer = host.with(move |s| s.meets(a, way / far, far)).recv_timeout(PROMPT);
        answer.ok().flatten().map_or_else(VarDictionary::new, |(at, water)| vdict! { "at" => point(at), "water" => water })
    }

    /// Runs ahead without drawing, together with whoever is at the controls. Without `wait` the board tells when it is there.
    #[func]
    fn skip(&self, seconds: f64, wait: bool) {
        if let Some(done) = self.host.as_ref().map(|h| h.skip(seconds))
            && wait
        {
            let _ = done.recv();
        }
    }
}

impl Simulation {
    fn admit(&self, line: Option<Line>) {
        *self.door.lock().unwrap_or_else(PoisonError::into_inner) = line;
    }
}

/// Static facts, gathered on the simulation thread and turned into variants on the caller's.
struct About {
    plain: serde_json::Value,
    now: Terrain,
    before: Terrain,
    water: Option<(hd_sim::physics::Vec2, f64, [usize; 2])>,
    waves: Vec<f32>,
    smoke: Option<(hd_sim::physics::Vec3, f64, [usize; 3], Vec<u8>)>,
    twin: (hd_sim::physics::Vec2, f64, [usize; 2]),
    /// Of a test: points along every leg of every part.
    course: Vec<Vec<Vec<hd_sim::physics::Vec3>>>,
}

fn about(s: &Sim) -> About {
    let text = |v: &hd_sim::site::Text| serde_json::json!({ "ja": v.ja, "en": v.en });
    About {
        plain: serde_json::json!({
            "scenario": s.scenario,
            "site": { "id": s.site.spec.id, "name": text(&s.site.spec.name), "geo": s.site.spec.geo, "waters": s.site.spec.waters, "places": s.site.spec.places, "roads": s.site.spec.roads, "far": s.site.spec.far, "folder": s.site.root, "grid": s.site.spec.grid },
            "buildings": s.site.buildings.iter().map(|b| serde_json::json!({
                "id": b.spec.id, "outline": b.outline(), "ruined": b.ruin.is_some(), "kind": b.spec.kind, "name": b.spec.name, "at": b.frame.p, "yaw": b.spec.yaw, "size": b.spec.size, "floors": b.spec.floors,
            })).collect::<Vec<_>>(),
            "staff": s.staff.iter().map(|k| serde_json::json!({ "look": k.spec.look, "at": k.at, "yaw": k.spec.yaw, "seated": k.spec.seat.is_some(), "talks": k.spec.talks })).collect::<Vec<_>>(),
            "units": s.units.iter().map(|u| serde_json::json!({ "id": u.id, "model": u.model, "name": text(&u.name), "nozzle": u.nozzle.is_some(), "mount": u.eye.mount })).collect::<Vec<_>>(),
        }),
        now: s.site.now.clone(),
        before: s.site.before.clone(),
        water: s.water.as_ref().map(|w| (w.origin, w.cell, [w.nx, w.ny])),
        waves: s.water.as_ref().map_or(Vec::new(), |w| w.ripples.iter().flat_map(|r| [r.k.x as f32, -r.k.y as f32, r.omega as f32, r.amp as f32, r.phase as f32]).collect()),
        smoke: s.smoke.as_ref().map(|k| (k.origin, k.cell, k.n, k.daylight())),
        twin: (s.twin.origin, hd_sim::twin::CELL, [s.twin.nx, s.twin.ny]),
        course: s.trial.as_ref().map_or(Vec::new(), |t| Trial::lines(&t.exam)),
    }
}

impl About {
    fn dictionary(&mut self) -> VarDictionary {
        let mut d: VarDictionary = to_variant(&self.plain).to();
        let g = &self.now;
        d.set(
            "ground",
            &vdict! {
                "origin" => flat(g.origin), "cell" => g.cell, "nx" => g.nx as i64, "ny" => g.ny as i64,
                "heights" => &PackedFloat32Array::from(&g.heights[..]), "before" => &PackedFloat32Array::from(&self.before.heights[..]), "surface" => &PackedByteArray::from(&g.surface[..]),
            },
        );
        if let Some((o, cell, n)) = self.water {
            d.set("water", &vdict! { "origin" => flat(o), "cell" => cell, "nx" => n[0] as i64, "ny" => n[1] as i64, "waves" => &PackedFloat32Array::from(&self.waves[..]) });
        }
        if let Some((o, cell, n, daylight)) = &self.smoke {
            d.set("smoke", &vdict! { "origin" => point(*o), "cell" => *cell, "nx" => n[0] as i64, "ny" => n[1] as i64, "nz" => n[2] as i64, "daylight" => &PackedByteArray::from(&daylight[..]) });
        }
        let leg = |l: &Vec<_>| l.iter().map(|p| point(*p)).collect::<PackedVector3Array>().to_variant();
        let part = |p: &Vec<Vec<_>>| p.iter().map(leg).collect::<VarArray>().to_variant();
        d.set("course", &self.course.iter().map(part).collect::<VarArray>());
        let (o, cell, n) = self.twin;
        d.set("twin", &vdict! { "origin" => flat(o), "cell" => cell, "nx" => n[0] as i64, "ny" => n[1] as i64 });
        d
    }
}

fn batches(list: &[Batch]) -> VarArray {
    list.iter()
        .map(|b| {
            let (lo, hi) = (point(b.lo), point(b.hi));
            let (min, max) = (Vector3::new(lo.x, lo.y, hi.z), Vector3::new(hi.x, hi.y, lo.z));
            vdict! { "name" => b.name.as_str(), "count" => (b.data.len() / STRIDE) as i64, "data" => &PackedFloat32Array::from(&b.data[..]), "bounds" => Aabb::new(min, max - min) }
                .to_variant()
        })
        .collect()
}

fn strip(s: &Strip) -> VarDictionary {
    vdict! {
        "at" => &s.at.iter().map(|p| point(*p)).collect::<PackedVector3Array>(),
        "normal" => &s.normal.iter().map(|p| point(*p)).collect::<PackedVector3Array>(),
        "uv" => &s.uv.iter().map(|p| Vector2::new(p.x as f32, p.y as f32)).collect::<PackedVector2Array>(),
    }
}

fn picture(s: &mut Sim, seen: Seen) -> Pictures {
    let mut out = Pictures { seen, ..Default::default() };
    // Calm rivers look the same all day; floods are drawn anew ten times a second.
    if let Some(w) = s.water.as_ref().filter(|w| seen.water < 0.0 || (!w.steady && (s.time - seen.water).abs() > 0.095)) {
        out.water = Some(w.frame().into_iter().flat_map(|c| c.map(|v| f16::from_f32(v).to_le_bytes())).flatten().collect());
        out.seen.water = s.time;
    }
    if let Some(k) = s.smoke.as_ref().filter(|_| seen.smoke < 0.0 || (s.time - seen.smoke).abs() > 0.095) {
        out.smoke = Some(k.frame().into_flattened());
        out.seen.smoke = s.time;
    }
    if s.twin.version != seen.twin && (seen.twin == 0 || (s.time - seen.twin_at).abs() > 0.45) {
        out.twin = Some(s.twin.picture(s.water.as_ref()).into_flattened());
        (out.seen.twin, out.seen.twin_at) = (s.twin.version, s.time);
    }
    if s.debris.len() != seen.debris {
        out.debris = Some(Layout::debris(s));
        out.seen.debris = s.debris.len();
    }
    out
}

fn frame(f: &Frame) -> VarDictionary {
    vdict! {
        "time" => f.time,
        "units" => &f.units.iter().map(|u| machine(u).to_variant()).collect::<VarArray>(),
        "people" => &f.people.iter().map(|p| figure(p).to_variant()).collect::<VarArray>(),
        "crews" => &f.crews.iter().map(|c| vdict! { "at" => point(c.at), "yaw" => c.yaw, "room" => &c.room.map_or(Variant::nil(), |r| Vector3::new(r[0] as f32, r[1] as f32, r[2] as f32).to_variant()), "act" => match c.act {
            Act::Stand => "stand", Act::Walk => "walk", Act::Run => "run", Act::Kneel => "kneel", Act::Carry => "carry", Act::Down => "down",
        }, "on" => &c.on.map_or(Variant::nil(), |p| point(p).to_variant()) }.to_variant()).collect::<VarArray>(),
        "parcels" => &f.parcels.iter().map(|p| vdict! { "item" => &to_variant(&serde_json::to_value(p.item).unwrap_or_default()), "pose" => solid(&p.pose), "taken" => p.taken }.to_variant()).collect::<VarArray>(),
        "flames" => &f.flames.iter().map(|p| vdict! { "id" => p.id as i64, "at" => point(p.at), "radius" => p.radius, "power" => p.power, "charred" => p.charred }.to_variant()).collect::<VarArray>(),
        "vent" => &f.vent.map_or(Variant::nil(), |v| vdict! { "at" => point(v.at), "spread" => Vector2::new(v.spread.x as f32, v.spread.y as f32), "soot" => v.soot, "heat" => v.heat }.to_variant()),
        "visitor" => &f.visitor.map_or(Variant::nil(), |p| point(p).to_variant()),
        "hook" => &f.hook.map_or(Variant::nil(), |p| point(p).to_variant()),
        "stream" => &f.stream.iter().map(|p| point(*p)).collect::<PackedVector3Array>(),
        "shake" => point(f.shake),
        "wind" => point(f.wind),
    }
}

fn machine(m: &Machine) -> VarDictionary {
    vdict! {
        "pose" => solid(&m.pose.0),
        "error" => point(m.error),
        "eye" => view(&m.eye.0),
        "fov" => m.fov,
        "spins" => &m.spins.iter().map(|s| *s as f32).collect::<PackedFloat32Array>(),
        "flippers" => &m.flippers.iter().map(|s| *s as f32).collect::<PackedFloat32Array>(),
        "belts" => Vector2::new(m.belts[0] as f32, m.belts[1] as f32),
        "jets" => Vector2::new(m.jets[0] as f32, m.jets[1] as f32),
        "mast" => m.mast,
        "lamp" => m.lamp,
        "thermal" => m.thermal,
        "broken" => m.broken,
        "height" => m.height,
        "push" => m.push,
        "hook" => &m.hook.map_or(Variant::nil(), |p| point(p).to_variant()),
        "laden" => m.laden,
        "nozzle" => Vector2::new(m.nozzle[0] as f32, m.nozzle[1] as f32),
        "hose" => &m.hose.iter().map(|p| point(*p)).collect::<PackedVector3Array>(),
    }
}

fn figure(p: &Figure) -> VarDictionary {
    vdict! {
        "at" => point(p.at),
        "yaw" => p.yaw,
        "posture" => &to_variant(&serde_json::to_value(p.posture).unwrap_or_default()),
        "awake" => p.awake,
        "calling" => p.calling,
        "buoy" => p.buoy,
        "climb" => p.climb,
        "aboard" => p.aboard.map_or(-1, |k| k as i64),
        "carried" => p.carried.map_or(-1, |k| k as i64),
        "flown" => p.flown,
    }
}
