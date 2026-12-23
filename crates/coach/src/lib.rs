//! Knows how the job is done: the next step for a vehicle, the standing duties of a command post, how to take a test by
//! hand, and a coach that demonstrates all of that. They see the operator's board and give orders, nothing else, so what
//! they complete a person can complete too.

mod drill;
mod guide;
mod post;

use drill::Drill;
pub use guide::{Advice, Guide, Step};
pub use post::Post;

use hd_sim::order::Order;
use hd_sim::view::Board;
use hd_sim::{Refusal, Sim};

/// Does the next step by the book, for every vehicle at once.
pub struct Coach {
    post: Post,
    guide: Guide,
    drill: Drill,
    /// The board the last orders were based on.
    seen: Option<Board>,
    /// Per vehicle: the last step taken, about whom, and when.
    last: Vec<Option<(Step, Option<String>, f64)>>,
    /// Per vehicle: what it is about right now, even when that takes no order.
    pub advice: Vec<Option<Advice>>,
    next: f64,
    /// What it did and which orders were refused, with the reason, for whoever wants to learn from it.
    pub notes: Vec<(f64, String)>,
}

/// Seconds before the same step is ordered again.
const AGAIN: f64 = 4.0;

impl Default for Coach {
    fn default() -> Self {
        Self { post: Post::new(0.0), guide: Guide::default(), drill: Drill::default(), seen: None, last: Vec::new(), advice: Vec::new(), next: 0.0, notes: Vec::new() }
    }
}

impl Coach {
    /// What to do now. Call at least five times a second, in a test ten times.
    pub fn act(&mut self, board: &Board) -> Vec<Order> {
        if board.over || board.time < self.next {
            return Vec::new();
        }
        if board.trial.is_some() {
            return self.drill.orders(board);
        }
        self.next = board.time + 0.2;
        self.last.resize(board.units.len(), None);
        let mut out = Vec::new();
        self.post.act(board, &mut out);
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

    /// Learns the answer to an order.
    pub fn told(&mut self, order: &Order, answer: &Result<(), Refusal>, time: f64) {
        if let Err(why) = answer {
            if let Some(board) = &self.seen {
                self.guide.refused(board, order, why);
            }
            self.notes.push((time, format!("refused {order:?}: {why:?}")));
        }
    }

    /// Plays a whole mission headless.
    pub fn play(&mut self, sim: &mut Sim, seconds: f64) {
        while !sim.over && sim.time < seconds {
            let board = Board::of(sim);
            for order in self.act(&board) {
                let answer = sim.order(order.clone());
                self.told(&order, &answer, sim.time);
            }
            sim.run(if sim.trial.is_some() { 0.1 } else { 0.2 });
        }
    }
}
