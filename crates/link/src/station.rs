//! A simulation and everybody who has a hand in it.

use crate::operators::Operator;
use hd_sim::physics::World;
use hd_sim::view::Board;
use hd_sim::{Sim, Unit};

/// A program that flies or drives one vehicle and takes part in every physics sub-step.
pub trait Autopilot: Send {
    fn exchange(&mut self, world: &World, unit: &mut Unit, time: f64, h: f64);
}

pub struct Station {
    pub sim: Sim,
    operator: Option<Box<dyn Operator>>,
    /// By the place of their vehicle in the list.
    autopilots: Vec<(usize, Box<dyn Autopilot>)>,
    /// When the operator looks at the board next.
    review: f64,
}

impl Station {
    pub fn new(sim: Sim) -> Self {
        Self { review: sim.time, sim, operator: None, autopilots: Vec::new() }
    }

    /// Lets somebody else operate as well; `None` sends them away.
    pub fn seat(&mut self, operator: Option<Box<dyn Operator>>) {
        self.operator = operator;
        self.review = self.sim.time;
    }

    /// Hands a vehicle to another autopilot; `None` gives it back.
    pub fn pilot(&mut self, unit: usize, autopilot: Option<Box<dyn Autopilot>>) {
        self.autopilots.retain(|a| a.0 != unit);
        if let Some(who) = autopilot {
            self.autopilots.push((unit, who));
        } else if self.sim.units[unit].remote {
            self.sim.units[unit].drive(None);
        }
    }

    pub fn step(&mut self) {
        let sim = &mut self.sim;
        if let Some(who) = self.operator.as_mut().filter(|_| sim.time >= self.review) {
            self.review = sim.time + 0.1;
            let board = Board::of(sim);
            for order in who.act(&board) {
                let answer = sim.order(order.clone());
                who.told(&order, &answer, sim.time);
            }
        }
        let mut time = sim.time;
        sim.step_with(|world, units, h| {
            time += h;
            for (k, who) in &mut self.autopilots {
                who.exchange(world, &mut units[*k], time, h);
            }
        });
    }
}
