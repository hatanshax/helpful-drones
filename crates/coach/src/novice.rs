//! Somebody who plays for the first time. They know two keys, the next step and the next vehicle, have one pair of hands, and think
//! before they press anything. If the guide's word is not enough for them, it is not good enough.

use crate::adviser::Adviser;
use crate::{Advice, Operator, Post};
use hd_sim::Refusal;
use hd_sim::order::Order;
use hd_sim::rng::Rng;
use hd_sim::view::Board;

/// Seconds the command post leaves the sorting to the player.
pub const PATIENCE: f64 = 25.0;
/// Seconds to read a step and decide, and to turn to another vehicle.
const THINK: [f64; 2] = [1.0, 5.0];
const TURN: [f64; 2] = [0.6, 3.0];

pub struct Novice {
    /// Sorts people and sends crews, unless they do that themselves.
    post: Option<Post>,
    adviser: Adviser,
    /// The vehicle in hand.
    hand: usize,
    /// When they will do something next.
    ready: f64,
    rng: Rng,
    seen: Option<Board>,
    notes: Vec<(f64, String)>,
}

impl Novice {
    pub fn new(seed: u64) -> Self {
        Self { post: Some(Post::new(PATIENCE)), adviser: Adviser::default(), hand: 0, ready: 0.0, rng: Rng::fork(seed, "novice"), seen: None, notes: Vec::new() }
    }

    /// With nobody at the command post to help.
    pub fn alone(seed: u64) -> Self {
        Self { post: None, ..Self::new(seed) }
    }
}

impl Operator for Novice {
    fn act(&mut self, b: &Board) -> Vec<Order> {
        let mut out = Vec::new();
        if let Some(post) = &mut self.post {
            post.duties(b, &mut out);
        }
        self.adviser.look(b, self.post.is_some());
        let n = b.units.len();
        if b.time >= self.ready {
            if self.adviser.waits(self.hand) {
                let a = self.adviser.next(self.hand).expect("something waits");
                let whom = a.person.as_ref().or(a.place.as_ref()).map_or("", String::as_str);
                self.notes.push((b.time, format!("{}: {:?} {whom}", b.units[self.hand].id, a.step)));
                out.extend(self.adviser.take(self.hand));
                self.ready = b.time + self.rng.range(THINK[0], THINK[1]);
            } else if (0..n).any(|k| self.adviser.waits(k)) {
                self.hand = (self.hand + 1) % n;
                self.ready = b.time + self.rng.range(TURN[0], TURN[1]);
            }
        }
        self.seen = Some(b.clone());
        out
    }

    fn told(&mut self, order: &Order, answer: &Result<(), Refusal>, time: f64) {
        if let (Err(why), Some(board)) = (answer, &self.seen) {
            self.adviser.refused(board, order, why);
            self.notes.push((time, format!("refused {order:?}: {why:?}")));
        }
    }

    fn advice(&self, unit: usize) -> Option<&Advice> {
        self.adviser.next(unit)
    }

    fn notes(&self) -> &[(f64, String)] {
        &self.notes
    }
}
