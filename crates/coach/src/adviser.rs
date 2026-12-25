//! The guide beside somebody with only two hands: which vehicles wait for an order, and which are busy with the last one.

use crate::guide::{Advice, Guide, Step};
use hd_sim::Refusal;
use hd_sim::order::Order;
use hd_sim::view::Board;

/// Metres per second above which a vehicle is on its way.
const MOVING: f64 = 0.3;

/// What tells one piece of advice from the next.
type Name = (Step, Option<String>, Option<String>);

/// Whether an order is about the picture and moves nothing else.
fn shows(o: &Order) -> bool {
    matches!(o, Order::Look { .. } | Order::Track { .. } | Order::Thermal { .. } | Order::Lamp { .. } | Order::Mast { .. })
}

fn name(a: &Advice) -> Name {
    (a.step, a.person.clone(), a.place.clone())
}

#[derive(Default)]
pub struct Adviser {
    guide: Guide,
    /// Per vehicle: the next step, if there is one.
    next: Vec<Option<Advice>>,
    /// Per vehicle: the step that has been ordered, for as long as it stays the next one.
    taken: Vec<Option<Name>>,
    /// Per vehicle: whether it is busy doing it.
    busy: Vec<bool>,
}

impl Adviser {
    /// Looks at the board. `assisted` leaves sorting and crews to the command post.
    pub fn look(&mut self, b: &Board, assisted: bool) {
        let n = b.units.len();
        self.next = (0..n).map(|k| self.guide.next(b, k, assisted)).collect();
        self.taken.resize(n, None);
        self.busy = (0..n)
            .map(|k| {
                let Some(a) = &self.next[k] else {
                    self.taken[k] = None;
                    return false;
                };
                if self.taken[k].as_ref().is_some_and(|t| *t != name(a)) {
                    self.taken[k] = None;
                }
                let u = &b.units[k];
                // While the vehicle does what it should, somebody may have turned its camera to something else.
                let astray = u.camera.settled && a.orders.iter().all(shows);
                // Without orders the step is under way, or has to be done by hand. Whoever stopped half-way needs to be told again.
                a.orders.is_empty() || self.taken[k].is_some() && !astray && (u.speed > MOVING || !u.route.is_empty() || u.service.is_some())
            })
            .collect();
    }

    pub fn next(&self, k: usize) -> Option<&Advice> {
        self.next.get(k)?.as_ref()
    }

    /// Whether the next step is being carried out.
    pub fn busy(&self, k: usize) -> bool {
        self.busy.get(k).is_some_and(|b| *b)
    }

    /// Whether a vehicle has something to do and nobody has told it.
    pub fn waits(&self, k: usize) -> bool {
        self.next(k).is_some() && !self.busy(k)
    }

    /// The orders for the next step, which counts as given from now on.
    pub fn take(&mut self, k: usize) -> Vec<Order> {
        let Some(a) = self.next(k).cloned().filter(|a| !a.orders.is_empty()) else { return Vec::new() };
        self.taken[k] = Some(name(&a));
        self.busy[k] = true;
        a.orders
    }

    /// Learns that an order was turned down.
    pub fn refused(&mut self, b: &Board, order: &Order, why: &Refusal) {
        self.guide.refused(b, order, why);
    }
}
