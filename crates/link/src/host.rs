//! Runs a simulation on its own thread, in step with the clock, so that whatever shows it never waits for it.

use crate::Frame;
use hd_sim::log::Entry;
use hd_sim::order::Order;
use hd_sim::site::Fault;
use hd_sim::view::Board;
use hd_sim::{DT, Refusal, Sim};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Whoever is at the controls besides the player: the coach, a script, a program on the network.
pub trait Operator: Send {
    /// What to do now, judging by the board alone. Asked ten times per simulated second.
    fn act(&mut self, board: &Board) -> Vec<Order>;
    /// The answer to an order given.
    fn told(&mut self, _order: &Order, _answer: &Result<(), Refusal>, _time: f64) {}
}

/// How a program outside takes part in every physics sub-step.
pub trait Autopilot: Send {
    fn exchange(&mut self, world: &mut hd_sim::physics::World, units: &mut [hd_sim::Unit], time: f64, h: f64);
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    Loading,
    Running,
    Failed(String),
}

type Job = Box<dyn FnOnce(&mut Sim) + Send>;

enum Message {
    Job(Job),
    Seat(Box<dyn Operator>),
    Stand,
    Pilot(Option<Box<dyn Autopilot>>),
    Skip(f64, Sender<()>),
}

struct Shared {
    state: Mutex<State>,
    frames: Mutex<VecDeque<Arc<Frame>>>,
    board: Mutex<Option<Arc<Board>>>,
    facts: Mutex<Vec<Entry>>,
    refused: Mutex<Vec<(Order, Refusal)>>,
    /// Simulated seconds per second, as bits.
    speed: AtomicU64,
    /// What is actually achieved.
    pace: AtomicU64,
    stop: AtomicBool,
}

/// Frames kept for blending: enough to bridge a hiccup of the simulation thread.
const KEPT: usize = 12;
/// How far the display runs behind the simulation, s.
const DELAY: f64 = 0.03;
/// Time that may be made up after a hiccup, s. Anything beyond is dropped.
const ARREARS: f64 = 0.2;

pub struct Host {
    tell: Sender<Message>,
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
    shown: f64,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|broken| broken.into_inner())
}

impl Host {
    /// Loads and starts in the background; see [`Host::state`].
    pub fn start(open: impl FnOnce() -> Result<Sim, Fault> + Send + 'static) -> Self {
        let (tell, hear) = channel();
        let shared = Arc::new(Shared {
            state: Mutex::new(State::Loading),
            frames: Mutex::default(),
            board: Mutex::default(),
            facts: Mutex::default(),
            refused: Mutex::default(),
            speed: AtomicU64::new(1.0_f64.to_bits()),
            pace: AtomicU64::new(1.0_f64.to_bits()),
            stop: AtomicBool::new(false),
        });
        let mine = shared.clone();
        let thread = std::thread::Builder::new().name("simulation".into()).spawn(move || match open() {
            Ok(sim) => run(sim, &mine, &hear),
            Err(why) => *lock(&mine.state) = State::Failed(why.to_string()),
        });
        Self { tell, shared, thread: thread.ok(), shown: 0.0 }
    }

    pub fn state(&self) -> State {
        lock(&self.shared.state).clone()
    }

    /// Simulated seconds per second; zero pauses.
    pub fn set_speed(&self, speed: f64) {
        self.shared.speed.store(speed.clamp(0.0, 16.0).to_bits(), Relaxed);
    }
    pub fn speed(&self) -> f64 {
        f64::from_bits(self.shared.speed.load(Relaxed))
    }
    /// The speed actually reached.
    pub fn pace(&self) -> f64 {
        f64::from_bits(self.shared.pace.load(Relaxed))
    }

    /// Runs something on the simulation thread, between two steps.
    pub fn with<R: Send + 'static>(&self, what: impl FnOnce(&mut Sim) -> R + Send + 'static) -> Receiver<R> {
        let (answer, wait) = channel();
        let job: Job = Box::new(move |sim| {
            let _ = answer.send(what(sim));
        });
        let _ = self.tell.send(Message::Job(job));
        wait
    }

    /// Gives an order. A refusal turns up in [`Host::refused`].
    pub fn order(&self, order: Order) {
        let shared = self.shared.clone();
        let _ = self.tell.send(Message::Job(Box::new(move |sim| {
            if let Err(why) = sim.order(order.clone()) {
                lock(&shared.refused).push((order, why));
            }
        })));
    }
    pub fn refused(&self) -> Vec<(Order, Refusal)> {
        std::mem::take(&mut lock(&self.shared.refused))
    }

    /// Lets somebody else operate as well; `None` sends them away.
    pub fn seat(&self, operator: Option<Box<dyn Operator>>) {
        let _ = self.tell.send(operator.map_or(Message::Stand, Message::Seat));
    }
    pub fn pilot(&self, autopilot: Option<Box<dyn Autopilot>>) {
        let _ = self.tell.send(Message::Pilot(autopilot));
    }

    /// Runs ahead as fast as it can, with everybody at the controls. The answer comes when it is there.
    pub fn skip(&self, seconds: f64) -> Receiver<()> {
        let (answer, wait) = channel();
        let _ = self.tell.send(Message::Skip(seconds, answer));
        wait
    }

    /// The newest board, about ten a second.
    pub fn board(&self) -> Option<Arc<Board>> {
        lock(&self.shared.board).clone()
    }
    /// What happened, from the given entry on.
    pub fn facts(&self, from: usize) -> Vec<Entry> {
        let facts = lock(&self.shared.facts);
        facts[from.min(facts.len())..].to_vec()
    }

    /// The instant to draw after another `dt` seconds of real time. Runs smoothly even when the simulation does not.
    pub fn frame(&mut self, dt: f64) -> Option<Frame> {
        let frames = lock(&self.shared.frames);
        let newest = frames.back()?.time;
        let speed = self.speed();
        let goal = newest - DELAY * speed.max(0.2);
        self.shown += dt * speed;
        let off = goal - self.shown;
        // Follow gently; jump only when far off.
        self.shown = if off.abs() > 0.25 * speed.max(1.0) { goal } else { self.shown + off * (dt * 3.0).min(1.0) };
        let shown = self.shown.clamp(frames[0].time, newest);
        let next = frames.iter().position(|f| f.time >= shown).unwrap_or(frames.len() - 1);
        let (a, b) = (&frames[next.saturating_sub(1)], &frames[next]);
        Some(a.blend(b, if b.time > a.time { (shown - a.time) / (b.time - a.time) } else { 1.0 }))
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        self.shared.stop.store(true, Relaxed);
        let _ = self.tell.send(Message::Stand);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// The simulation and everybody who has a hand in it.
struct Station {
    sim: Sim,
    operator: Option<Box<dyn Operator>>,
    autopilot: Option<Box<dyn Autopilot>>,
    /// When the operator looks at the board next.
    review: f64,
}

impl Station {
    fn step(&mut self) {
        let sim = &mut self.sim;
        if let Some(who) = self.operator.as_mut().filter(|_| sim.time >= self.review) {
            self.review = sim.time + 0.1;
            let board = Board::of(sim);
            for order in who.act(&board) {
                let answer = sim.order(order.clone());
                who.told(&order, &answer, sim.time);
            }
        }
        match &mut self.autopilot {
            Some(who) => {
                let mut time = sim.time;
                sim.step_with(|world, units, h| {
                    time += h;
                    who.exchange(world, units, time, h);
                });
            }
            None => sim.step(),
        }
    }
}

fn run(sim: Sim, shared: &Shared, hear: &Receiver<Message>) {
    let mut last = Instant::now();
    let (mut owed, mut told, mut since) = (0.0_f64, 0, (Instant::now(), sim.time));
    let mut posted = Instant::now();
    let mut station = Station { review: sim.time, sim, operator: None, autopilot: None };
    let publish = |sim: &Sim| {
        let mut frames = lock(&shared.frames);
        if frames.len() == KEPT {
            frames.pop_front();
        }
        frames.push_back(Arc::new(Frame::of(sim)));
    };
    publish(&station.sim);
    *lock(&shared.board) = Some(Arc::new(Board::of(&station.sim)));
    *lock(&shared.state) = State::Running;

    while !shared.stop.load(Relaxed) {
        // Wait for work or for the next step to fall due.
        let speed = f64::from_bits(shared.speed.load(Relaxed));
        let due = if speed > 0.0 { ((DT - owed) / speed).clamp(0.0, 0.02) } else { 0.02 };
        let mut message = hear.recv_timeout(Duration::from_secs_f64(due));
        let mut stepped = false;
        loop {
            match message {
                Ok(Message::Job(job)) => job(&mut station.sim),
                Ok(Message::Seat(who)) => station.operator = Some(who),
                Ok(Message::Stand) => station.operator = None,
                Ok(Message::Pilot(who)) => station.autopilot = who,
                Ok(Message::Skip(seconds, answer)) => {
                    let until = station.sim.time + seconds;
                    while station.sim.time < until && !shared.stop.load(Relaxed) {
                        station.step();
                    }
                    (stepped, last, owed) = (true, Instant::now(), 0.0);
                    lock(&shared.frames).clear();
                    let _ = answer.send(());
                }
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return,
            }
            message = hear.try_recv().map_err(|_| RecvTimeoutError::Timeout);
        }

        let now = Instant::now();
        owed = (owed + (now - last).as_secs_f64() * speed).min(ARREARS * speed.max(1.0));
        last = now;
        // Hand out a picture at least every hundredth of a second, however fast time runs.
        while owed >= DT && now.elapsed().as_secs_f64() < 0.012 {
            station.step();
            owed -= DT;
            stepped = true;
        }
        let sim = &station.sim;
        if stepped {
            publish(sim);
        }
        let news = sim.since(told);
        if !news.is_empty() {
            told += news.len();
            lock(&shared.facts).extend_from_slice(news);
        }
        if posted.elapsed().as_secs_f64() > 0.09 {
            posted = now;
            *lock(&shared.board) = Some(Arc::new(Board::of(sim)));
        }
        let span = since.0.elapsed().as_secs_f64();
        if span > 1.0 {
            shared.pace.store(((sim.time - since.1) / span).to_bits(), Relaxed);
            since = (now, sim.time);
        }
    }
}
