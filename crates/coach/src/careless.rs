//! Somebody who follows the book, but every now and then does something thoughtless: a mark where nothing is, a vehicle sent
//! somewhere else, a camera turned away, the crews called back. After all of that a mission has to come right again.

use crate::{Advice, Operator};
use hd_sim::Refusal;
use hd_sim::log::Mark;
use hd_sim::order::Order;
use hd_sim::physics::Vec3;
use hd_sim::rng::Rng;
use hd_sim::view::Board;
use std::f64::consts::PI;

/// Seconds from one lapse to the next, and how far from somebody or some vehicle it strikes, m.
const PAUSE: [f64; 2] = [20.0, 90.0];
const ASIDE: f64 = 40.0;

pub struct Careless {
    player: Box<dyn Operator>,
    rng: Rng,
    next: f64,
    /// The player's and its own.
    notes: Vec<(f64, String)>,
    noted: usize,
}

impl Careless {
    pub fn new(player: Box<dyn Operator>, seed: u64) -> Self {
        Self { player, rng: Rng::fork(seed, "careless"), next: PAUSE[0], notes: Vec::new(), noted: 0 }
    }

    fn lapse(&mut self, b: &Board) -> Option<Order> {
        let rng = &mut self.rng;
        let k = rng.below(b.units.len().max(1));
        let vehicle = b.units.get(k)?;
        let whom = b.people.get(rng.below(b.people.len().max(1))).filter(|_| rng.chance(0.6));
        let at = whom.map_or(vehicle.at, |p| p.at) + Vec3::new(rng.range(-ASIDE, ASIDE), rng.range(-ASIDE, ASIDE), 0.0);
        let unit = vehicle.id.clone();
        Some(match rng.below(12) {
            0 => Order::Pin { mark: Mark::Person, at },
            1 => Order::Pin { mark: Mark::Hazard, at },
            2 => Order::Pin { mark: Mark::Blocked, at },
            3 => Order::Unmark { report: b.reports.get(rng.below(b.reports.len().max(1)))?.id },
            4 => Order::Withdraw { crew: None },
            5 => Order::Quiet { seconds: 60.0 },
            6 => Order::Hold { unit },
            7 => Order::Reach { unit, x: at.x, y: at.y, z: Some(30.0), speed: None, near: None },
            8 => Order::Look { unit, yaw: rng.range(-PI, PI), pitch: rng.range(-1.5, 0.3), fov: None, pan: 0.0 },
            9 => Order::Zoom { unit, by: rng.range(0.2, 5.0) },
            10 => Order::Watch { unit, whom: b.units[(k + 1) % b.units.len()].id.clone(), across: 10.0 },
            _ => Order::Thermal { unit, on: rng.chance(0.5) },
        })
    }
}

impl Operator for Careless {
    fn act(&mut self, board: &Board) -> Vec<Order> {
        let mut out = self.player.act(board);
        let more = &self.player.notes()[self.noted..];
        self.noted += more.len();
        self.notes.extend_from_slice(more);
        if board.time >= self.next {
            self.next = board.time + self.rng.range(PAUSE[0], PAUSE[1]);
            if let Some(order) = self.lapse(board) {
                self.notes.push((board.time, format!("thoughtless: {order:?}")));
                out.push(order);
            }
        }
        out
    }

    fn told(&mut self, order: &Order, answer: &Result<(), Refusal>, time: f64) {
        self.player.told(order, answer, time);
    }

    fn advice(&self, unit: usize) -> Option<&Advice> {
        self.player.advice(unit)
    }

    fn notes(&self) -> &[(f64, String)] {
        &self.notes
    }
}
