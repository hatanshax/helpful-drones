//! Knows how the job is done: the next step for a vehicle, the standing duties of a command post, how to take a test by
//! hand, and a coach that demonstrates all of that. They see the operator's board and give orders, nothing else, so what
//! they complete a person can complete too.

mod adviser;
mod careless;
mod drill;
mod guide;
mod novice;
mod place;
mod post;

pub use adviser::Adviser;
pub use careless::Careless;
use drill::Drill;
pub use guide::{Advice, Guide, Step};
pub use novice::{Novice, PATIENCE};
pub use post::Post;

use hd_sim::order::Order;
use hd_sim::view::Board;
use hd_sim::{Refusal, Sim};

/// Looks at the board and gives orders: the coach, somebody new to it, the command post.
pub trait Operator: Send {
    /// What to do now, judging by the board alone. Asked ten times per simulated second in the game.
    fn act(&mut self, board: &Board) -> Vec<Order>;

    /// The answer to an order given.
    fn told(&mut self, _order: &Order, _answer: &Result<(), Refusal>, _time: f64) {}

    /// What a vehicle is about right now, even when that takes no order.
    fn advice(&self, _unit: usize) -> Option<&Advice> {
        None
    }

    /// What they did and which orders were refused, with the reason, for whoever wants to learn from it.
    fn notes(&self) -> &[(f64, String)] {
        &[]
    }

    /// Plays a mission headless up to a time.
    fn play(&mut self, sim: &mut Sim, until: f64) {
        while !sim.over && sim.time < until {
            let board = Board::of(sim);
            for order in self.act(&board) {
                let answer = sim.order(order.clone());
                self.told(&order, &answer, sim.time);
            }
            sim.run(if sim.trial.is_some() { 0.1 } else { 0.2 });
        }
    }
}

/// Does the next step by the book, for every vehicle at once.
pub struct Coach {
    post: Post,
    guide: Guide,
    drill: Drill,
    /// The board the last orders were based on.
    seen: Option<Board>,
    /// Per vehicle: the last step taken, about whom, and when.
    last: Vec<Option<(Step, Option<String>, f64)>>,
    /// Per vehicle: what it is about.
    advice: Vec<Option<Advice>>,
    next: f64,
    notes: Vec<(f64, String)>,
}

/// Seconds before the same step is ordered again.
const AGAIN: f64 = 4.0;

impl Default for Coach {
    fn default() -> Self {
        Self { post: Post::new(0.0), guide: Guide::default(), drill: Drill::default(), seen: None, last: Vec::new(), advice: Vec::new(), next: 0.0, notes: Vec::new() }
    }
}

impl Operator for Coach {
    fn act(&mut self, board: &Board) -> Vec<Order> {
        if board.over || board.time < self.next {
            return Vec::new();
        }
        if board.trial.is_some() {
            return self.drill.orders(board);
        }
        self.next = board.time + 0.2;
        self.last.resize(board.units.len(), None);
        let mut out = Vec::new();
        self.post.duties(board, &mut out);
        self.advice = (0..board.units.len()).map(|k| self.guide.next(board, k, true)).collect();
        for (k, last) in self.last.iter_mut().enumerate() {
            let Some(a) = self.advice[k].clone().filter(|a| !a.orders.is_empty()) else { continue };
            if last.as_ref().is_some_and(|(step, person, t)| *step == a.step && *person == a.person && board.time - t < AGAIN) {
                continue;
            }
            let whom = a.person.as_ref().or(a.place.as_ref()).map_or("", String::as_str);
            self.notes.push((board.time, format!("{}: {:?} {whom}", board.units[k].id, a.step)));
            *last = Some((a.step, a.person, board.time));
            out.extend(a.orders);
        }
        self.seen = Some(board.clone());
        out
    }

    fn told(&mut self, order: &Order, answer: &Result<(), Refusal>, time: f64) {
        if let Err(why) = answer {
            if let Some(board) = &self.seen {
                self.guide.refused(board, order, why);
            }
            self.notes.push((time, format!("refused {order:?}: {why:?}")));
        }
    }

    fn advice(&self, unit: usize) -> Option<&Advice> {
        self.advice.get(unit)?.as_ref()
    }

    fn notes(&self) -> &[(f64, String)] {
        &self.notes
    }
}
