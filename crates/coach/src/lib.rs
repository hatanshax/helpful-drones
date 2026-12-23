//! A coach that demonstrates each mission. It sees the operator's board and gives orders, nothing else,
//! so a mission it completes is one a person can complete too.

mod duty;
mod missions;
mod steps;

pub use duty::Duty;
pub use steps::{Lane, Step};

use hd_sim::order::Order;
use hd_sim::view::Board;
use hd_sim::{Refusal, Sim};

/// Several things going on at once: one lane per vehicle, plus the standing duties of a commander.
pub struct Coach {
    duty: Duty,
    lanes: Vec<Lane>,
    next: f64,
    /// Orders that were refused, with the reason, for whoever wants to learn from them.
    pub refused: Vec<(f64, String)>,
}

impl Coach {
    /// The coach for a scenario, if there is a demonstration of it.
    pub fn new(scenario: &str) -> Option<Self> {
        let (duty, lanes) = missions::plan(scenario)?;
        Some(Self { duty, lanes, next: 0.0, refused: Vec::new() })
    }

    /// What to do now. Call at least five times a second.
    pub fn act(&mut self, board: &Board) -> Vec<Order> {
        if board.over || board.time < self.next {
            return Vec::new();
        }
        self.next = board.time + 0.2;
        let mut out = Vec::new();
        self.duty.act(board, &mut out);
        for lane in &mut self.lanes {
            lane.act(board, &mut out);
        }
        out
    }

    /// Learns the answer to an order.
    pub fn told(&mut self, order: &Order, answer: &Result<(), Refusal>, time: f64) {
        self.duty.told(order, answer, time);
        if let Err(why) = answer {
            self.refused.push((time, format!("{order:?}: {why:?}")));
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
            sim.run(0.2);
        }
    }
}
