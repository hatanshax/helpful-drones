//! Bounding-volume hierarchy over boxes, rebuilt when its contents change.

use crate::math::*;

struct Node {
    bound: Aabb,
    /// Leaf: first item and count. Branch: right child and zero (left child is the next node).
    at: u32,
    count: u32,
}

#[derive(Default)]
pub struct Bvh {
    nodes: Vec<Node>,
    items: Vec<u32>,
}

const LEAF: usize = 4;

impl Bvh {
    pub fn build(bounds: &[Aabb]) -> Self {
        let mut items: Vec<u32> = (0..bounds.len() as u32).collect();
        let mut nodes = Vec::with_capacity(bounds.len());
        if !items.is_empty() {
            split(bounds, &mut items, 0, &mut nodes);
        }
        Self { nodes, items }
    }

    pub fn overlaps(&self, query: &Aabb, mut hit: impl FnMut(u32)) {
        self.walk(|b| b.overlaps(query), &mut hit);
    }

    /// Visits items whose bound the ray enters. The callback returns the distance still of interest.
    pub fn ray(&self, bounds: &[Aabb], from: Vec3, dir: Vec3, max: f64, mut hit: impl FnMut(u32, f64) -> f64) {
        let inv = dir.recip();
        let mut far = max;
        // Nodes the ray enters, and where.
        let mut stack = [(0u32, 0.0f64); 64];
        let mut top = self.nodes.first().is_some_and(|n| n.bound.ray(from, inv, far).is_some()) as usize;
        while top > 0 {
            top -= 1;
            let (i, begins) = stack[top];
            if begins > far {
                continue;
            }
            let n = &self.nodes[i as usize];
            if n.count > 0 {
                for item in &self.items[n.at as usize..(n.at + n.count) as usize] {
                    if bounds[*item as usize].ray(from, inv, far).is_some() {
                        far = hit(*item, far);
                    }
                }
                continue;
            }
            let enter = |k: u32| self.nodes[k as usize].bound.ray(from, inv, far).unwrap_or(f64::INFINITY);
            let (l, r) = ((i + 1, enter(i + 1)), (n.at, enter(n.at)));
            // The nearer child last, which is first to be looked at, so `far` shrinks early.
            let (last, first) = if l.1 <= r.1 { (r, l) } else { (l, r) };
            for child in [last, first] {
                if child.1 < f64::INFINITY {
                    stack[top] = child;
                    top += 1;
                }
            }
        }
    }

    fn walk(&self, test: impl Fn(&Aabb) -> bool, hit: &mut impl FnMut(u32)) {
        if self.nodes.is_empty() {
            return;
        }
        let mut stack = [0u32; 64];
        let mut top = 1;
        while top > 0 {
            top -= 1;
            let i = stack[top] as usize;
            let n = &self.nodes[i];
            if !test(&n.bound) {
                continue;
            }
            if n.count == 0 {
                stack[top] = n.at;
                stack[top + 1] = i as u32 + 1;
                top += 2;
            } else {
                for k in n.at..n.at + n.count {
                    hit(self.items[k as usize]);
                }
            }
        }
    }
}

fn split(bounds: &[Aabb], items: &mut [u32], base: usize, nodes: &mut Vec<Node>) {
    let bound = items.iter().fold(Aabb::EMPTY, |a, i| a.union(&bounds[*i as usize]));
    let me = nodes.len();
    nodes.push(Node { bound, at: base as u32, count: items.len() as u32 });
    if items.len() <= LEAF {
        return;
    }
    let centres = Aabb::of(items.iter().map(|i| bounds[*i as usize].centre()));
    let span = centres.max - centres.min;
    let axis = if span.x >= span.y && span.x >= span.z {
        0
    } else if span.y >= span.z {
        1
    } else {
        2
    };
    const BINS: usize = 12;
    let bin = |i: &u32| {
        let c = bounds[*i as usize].centre()[axis] - centres.min[axis];
        ((c / span[axis].max(1e-12) * BINS as f64) as usize).min(BINS - 1)
    };
    let mut boxes = [Aabb::EMPTY; BINS];
    let mut counts = [0usize; BINS];
    for i in items.iter() {
        let b = bin(i);
        boxes[b] = boxes[b].union(&bounds[*i as usize]);
        counts[b] += 1;
    }
    let mut best = (f64::INFINITY, 0);
    for cut in 1..BINS {
        let side = |r: std::ops::Range<usize>| {
            let (b, n) = r.fold((Aabb::EMPTY, 0), |(b, n), k| (b.union(&boxes[k]), n + counts[k]));
            if n == 0 { f64::INFINITY } else { b.half_area() * n as f64 }
        };
        let cost = side(0..cut) + side(cut..BINS);
        if cost < best.0 {
            best = (cost, cut);
        }
    }
    let mid = if best.0.is_finite() {
        // Stable partition keeps the build deterministic.
        let (l, r): (Vec<u32>, Vec<u32>) = items.iter().partition(|i| bin(i) < best.1);
        let m = l.len();
        items[..m].copy_from_slice(&l);
        items[m..].copy_from_slice(&r);
        m
    } else {
        items.len() / 2
    };
    let (l, r) = items.split_at_mut(mid);
    split(bounds, l, base, nodes);
    let right = nodes.len();
    split(bounds, r, base + mid, nodes);
    nodes[me].at = right as u32;
    nodes[me].count = 0;
}
