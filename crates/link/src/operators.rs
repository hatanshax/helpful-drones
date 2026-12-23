//! Who can sit at the controls besides the player.

use hd_coach::{Coach, Post};
use hd_sim::Refusal;
use hd_sim::order::Order;
use hd_sim::view::Board;

/// Looks at the board and gives orders: the coach, the command post, a program.
pub trait Operator: Send {
    /// What to do now, judging by the board alone. Asked ten times per simulated second.
    fn act(&mut self, board: &Board) -> Vec<Order>;
    /// The answer to an order given.
    fn told(&mut self, _order: &Order, _answer: &Result<(), Refusal>, _time: f64) {}
}

impl Operator for Coach {
    fn act(&mut self, board: &Board) -> Vec<Order> {
        Self::act(self, board)
    }
    fn told(&mut self, order: &Order, answer: &Result<(), Refusal>, time: f64) {
        Self::told(self, order, answer, time);
    }
}

impl Operator for Post {
    fn act(&mut self, board: &Board) -> Vec<Order> {
        let mut out = Vec::new();
        Self::act(self, board, &mut out);
        out
    }
}
