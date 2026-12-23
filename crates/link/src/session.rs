//! One program at the controls: takes its requests and answers them.

use crate::ardupilot::ArduPilot;
use crate::host::Line;
use crate::station::Station;
use crate::wire::{Answer, Chart, Depth, Head, Opening, Plan, Request, Step, Truth};
use hd_coach::{Coach, Guide};
use hd_sim::physics::Vec3;
use hd_sim::view::Board;
use hd_sim::{DT, Refusal, Scenario, Sim};
use rayon::prelude::*;
use serde::Serialize;
use std::collections::BTreeSet;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Where programs find their simulation.
#[derive(Clone)]
pub enum Source {
    /// Everyone opens a mission of their own from this folder of sites. It goes as fast as it can, and waits in between.
    Own(PathBuf),
    /// Everyone joins the mission somebody sits at, while there is one. Time passes there by itself.
    Shared(Arc<Mutex<Option<Line>>>),
}

enum Desk {
    Own(Box<Station>),
    Shared(Line),
}

type Fault = Box<dyn std::error::Error + Send + Sync>;

impl Desk {
    fn at<R: Send + 'static>(&mut self, what: impl FnOnce(&mut Station) -> R + Send + 'static) -> Result<R, Fault> {
        match self {
            Self::Own(station) => Ok(what(station)),
            Self::Shared(line) => line.at(what).recv().map_err(|_| "the mission has been closed".into()),
        }
    }

    /// Lets time pass, or waits until it has.
    fn pass(&mut self, seconds: f64) -> Result<(), Fault> {
        let until = self.at(|s| s.sim.time)? + seconds.clamp(0.0, 3600.0) - DT * 0.5;
        match self {
            Self::Own(station) => {
                while station.sim.time < until && !station.sim.over {
                    station.step();
                }
            }
            Self::Shared(_) => {
                while self.at(move |s| s.sim.time < until && !s.sim.over)? {
                    std::thread::sleep(Duration::from_millis(4));
                }
            }
        }
        Ok(())
    }
}

/// Largest picture that is measured.
const FINE: usize = 512;

pub struct Session {
    source: Source,
    /// The address of this computer the program has called.
    here: IpAddr,
    desk: Option<Desk>,
    guide: Guide,
    /// How many facts it has been told.
    told: usize,
    /// Vehicles it has given to somebody outside.
    given: BTreeSet<usize>,
}

impl Session {
    pub fn new(source: Source, here: IpAddr) -> Self {
        Self { source, here, desk: None, guide: Guide::default(), told: 0, given: BTreeSet::new() }
    }

    pub fn answer(&mut self, line: &str) -> Answer {
        let done = serde_json::from_str(line).map_err(Fault::from).and_then(|request| self.serve(request));
        done.map_or_else(|why| Answer::Error(why.to_string()), Answer::Ok)
    }

    fn serve(&mut self, request: Request) -> Result<serde_json::Value, Fault> {
        match request {
            Request::List => tell(self.list()?),
            Request::Scenario { name } => tell(Scenario::read(self.sites()?, &name).map_err(|e| e.to_string())?),
            Request::Open { scenario, seed } => tell(self.open(scenario, seed)?),
            Request::Brief => tell(self.desk()?.at(|s| Opening::of(&s.sim))?),
            Request::Step { seconds, orders } => {
                let desk = self.desk()?;
                let answers: Vec<Option<Refusal>> = desk.at(move |s| orders.into_iter().map(|o| s.sim.order(o).err()).collect())?;
                desk.pass(seconds)?;
                let told = self.told;
                let (facts, board) = self.desk()?.at(move |s| (s.sim.since(told).to_vec(), Board::of(&s.sim)))?;
                self.told += facts.len();
                tell(Step { answers, facts, board })
            }
            Request::Advice => {
                let board = self.desk()?.at(|s| Board::of(&s.sim))?;
                tell((0..board.units.len()).map(|k| self.guide.next(&board, k, false)).collect::<Vec<_>>())
            }
            Request::Chart { layer } => tell(self.desk()?.at(move |s| {
                let t = &s.sim.twin;
                Chart { origin: t.origin, cell: hd_sim::twin::CELL, nx: t.nx, ny: t.ny, values: t.layer(layer, s.sim.water.as_ref()) }
            })?),
            Request::Depth { unit, width, height, fov, reach } => {
                let (width, height) = (width.clamp(1, FINE), height.clamp(1, FINE));
                tell(self.desk()?.at(move |s| find(&s.sim, &unit).map(|k| depth(&s.sim, k, [width, height], fov, reach)))??)
            }
            Request::Truth => tell(self.desk()?.at(|s| Truth::of(&s.sim))?),
            Request::Coach { .. } if matches!(self.source, Source::Shared(_)) => Err("who operates is decided at this station, not from outside".into()),
            Request::Coach { on } => tell(self.desk()?.at(move |s| s.seat(on.then(|| Box::new(Coach::default()) as _)))?),
            Request::Ardupilot { unit, port } => {
                let pilot = port.map(|p| ArduPilot::at(self.here, p)).transpose()?;
                self.hand(&unit, pilot.map(|p| move |s: &mut Station, k| s.pilot(k, Box::new(p))))
            }
            Request::Mirror { unit, real } => self.hand(&unit, real.map(|r| move |s: &mut Station, k| s.mirror(k, r))),
        }
    }

    fn sites(&self) -> Result<&PathBuf, Fault> {
        match &self.source {
            Source::Own(sites) => Ok(sites),
            Source::Shared(_) => Err("a mission is chosen at this station, not from outside".into()),
        }
    }

    /// The simulation in hand; at a shared station the one that is on.
    fn desk(&mut self) -> Result<&mut Desk, Fault> {
        if let Source::Shared(now) = &self.source {
            let line = now.lock().unwrap_or_else(|broken| broken.into_inner()).clone().ok_or("no mission is on")?;
            let same = matches!(&self.desk, Some(Desk::Shared(old)) if old.same(&line));
            if !same {
                self.sit(Desk::Shared(line));
            }
        }
        self.desk.as_mut().ok_or_else(|| "open a mission first".into())
    }

    fn list(&self) -> Result<Vec<Head>, Fault> {
        let sites = self.sites()?;
        let names = Scenario::all(sites).map_err(|e| e.to_string())?;
        let head = |name: String| {
            let s = Scenario::read(sites, &name).ok()?;
            Some(Head { name, title: s.title, brief: s.brief, level: s.level, test: s.exam.is_some() })
        };
        Ok(names.into_iter().filter_map(head).collect())
    }

    fn open(&mut self, plan: Plan, seed: Option<u64>) -> Result<Opening, Fault> {
        let sites = self.sites()?;
        let mut scenario = match plan {
            Plan::Named(name) => Scenario::read(sites, &name).map_err(|e| e.to_string())?,
            Plan::Written(s) => written(sites, *s)?,
        };
        scenario.seed = seed.unwrap_or(scenario.seed);
        let sim = Sim::build(sites, scenario).map_err(|e| e.to_string())?;
        let opening = Opening::of(&sim);
        self.sit(Desk::Own(Box::new(Station::new(sim))));
        Ok(opening)
    }

    fn sit(&mut self, desk: Desk) {
        (self.guide, self.told, self.given) = (Guide::default(), 0, BTreeSet::new());
        self.desk = Some(desk);
    }

    /// Gives a vehicle to somebody outside, or takes it back.
    fn hand(&mut self, unit: &str, to: Option<impl FnOnce(&mut Station, usize) + Send + 'static>) -> Result<serde_json::Value, Fault> {
        let name = unit.to_owned();
        let k = self.desk()?.at(move |s| find(&s.sim, &name))??;
        if to.is_some() {
            self.given.insert(k);
        } else {
            self.given.remove(&k);
        }
        tell(self.desk()?.at(move |s| match to {
            Some(to) => to(s, k),
            None => s.free(k),
        })?)
    }
}

/// A program that leaves, or is cut off, does not leave its vehicles to themselves.
impl Drop for Session {
    fn drop(&mut self) {
        let given = std::mem::take(&mut self.given);
        if let Some(Desk::Shared(line)) = &self.desk {
            line.at(move |s| given.into_iter().for_each(|k| s.free(k)));
        }
    }
}

/// A mission a program has written or changed. What was worked out ahead of time counts only as long as the disaster is the same.
fn written(sites: &Path, mut s: Scenario) -> Result<Scenario, Fault> {
    let plain = |name: &str| !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || "_-".contains(c));
    if !plain(&s.site) || !(s.id.is_empty() || plain(&s.id)) {
        return Err("a mission needs the plain name of a site".into());
    }
    let disaster = |s: &Scenario| serde_json::to_value((&s.ground, &s.falls, &s.flood, &s.blaze));
    let known = Scenario::read(sites, &format!("{}/{}", s.site, s.id));
    if !known.is_ok_and(|k| matches!((disaster(&k), disaster(&s)), (Ok(a), Ok(b)) if a == b)) {
        s.id = format!("{}+", s.id);
    }
    Ok(s)
}

fn tell(what: impl Serialize) -> Result<serde_json::Value, Fault> {
    Ok(serde_json::to_value(what)?)
}

fn find(s: &Sim, unit: &str) -> Result<usize, Fault> {
    s.unit(unit).ok_or_else(|| format!("no vehicle {unit}").into())
}

fn depth(s: &Sim, k: usize, [width, height]: [usize; 2], fov: Option<f64>, reach: f64) -> Depth {
    let u = &s.units[k];
    let (eye, me) = (u.eye.pose(&u.frame(&s.world)), u.body());
    let fov = fov.unwrap_or(u.eye.fov).clamp(0.02, 2.6);
    let up = (fov * 0.5).tan();
    let distance = (0..width * height)
        .into_par_iter()
        .map(|i| {
            let (x, y) = ((i % width) as f64 + 0.5, (i / width) as f64 + 0.5);
            let (h, v) = ((x * 2.0 - width as f64) / height as f64 * up, (1.0 - y * 2.0 / height as f64) * up);
            let way = eye.q * Vec3::new(1.0, -h, v).normalize();
            s.meets_from(eye.p, way, reach, Some(me)).map(|(p, _)| (p - eye.p).length() as f32)
        })
        .collect();
    Depth { at: eye.p, attitude: eye.q, fov, width, height, distance }
}
