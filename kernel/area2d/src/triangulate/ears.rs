// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Cuts triangles off a closed way, one ear after the other, the shortest cut first.

use super::{Beyond, Cutter, NONE, Node};
use crate::boxes::Box2;
use crate::lines::{height, turn};
use num::Vec2;
use std::cmp::{Ordering, Reverse};

/// An ear that something stands in the way of, in a chain of those that wait for the same node.
pub struct Waiting {
    node: u32,
    stamp: u32,
    next: u32,
}

/// A node that may be cut off, first those without a fault and with a short cut.
#[derive(Clone, Copy)]
pub struct Ear {
    fault: f64,
    cost: f64,
    node: u32,
    stamp: u32,
}

impl Ord for Ear {
    fn cmp(&self, other: &Ear) -> Ordering {
        let costs = self.fault.total_cmp(&other.fault).then(self.cost.total_cmp(&other.cost));
        costs.then(self.node.cmp(&other.node)).then(self.stamp.cmp(&other.stamp))
    }
}

impl PartialOrd for Ear {
    fn partial_cmp(&self, other: &Ear) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Ear {
    fn eq(&self, other: &Ear) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Ear {}

impl Cutter {
    pub(super) fn cut_ears(&mut self) {
        self.enter_all();
        // The number of finished corners when the faults of all nodes were last compared.
        let mut compared = 0;
        loop {
            if let Some(Reverse(ear)) = self.queue.pop() {
                let node = &self.nodes[ear.node as usize];
                if !node.alive || node.stamp != ear.stamp {
                    continue;
                }
                let obstacle = if ear.cost < 0.0 { None } else { self.obstacle(ear.node, true) };
                if let Some(other) = obstacle {
                    let next = self.nodes[other as usize].waiting;
                    self.nodes[other as usize].waiting = self.waiting.len() as u32;
                    self.waiting.push(Waiting { node: ear.node, stamp: ear.stamp, next });
                } else {
                    self.cut(ear.node);
                }
            } else if let Some(Reverse(ear)) = self.folds.pop() {
                let node = &self.nodes[ear.node as usize];
                if node.alive && node.stamp == ear.stamp {
                    self.cut(ear.node);
                }
            } else if !self.stuck {
                self.stuck = true;
                self.enter_all();
                compared = self.corners.len();
            } else if let Some(Reverse(ear)) = self.bad.pop() {
                let node = &self.nodes[ear.node as usize];
                if !node.alive || node.stamp != ear.stamp {
                    continue;
                }
                // Cuts since then may have changed its fault, and that of others.
                let fault = self.fault_of(ear.node);
                if fault > ear.fault {
                    self.bad.push(Reverse(Ear { fault, ..ear }));
                } else if fault > 0.0 && compared < self.corners.len() {
                    self.bad.clear();
                    self.enter_all();
                    compared = self.corners.len();
                } else {
                    self.fault = self.fault.max(fault);
                    self.cut(ear.node);
                }
            } else {
                return;
            }
        }
    }

    fn enter_all(&mut self) {
        for node in 0..self.nodes.len() as u32 {
            self.enter(node);
        }
    }

    /// Puts a node into the queue when it may be an ear.
    fn enter(&mut self, node: u32) {
        let n = &self.nodes[node as usize];
        if !n.alive {
            return;
        }
        let (a, b, c) = (self.place(n.previous), self.place(node), self.place(n.next));
        let stamp = n.stamp;
        let ear = |fault, cost| Reverse(Ear { fault, cost, node, stamp });
        if a == b || b == c {
            // Two nodes in one place become one.
            self.queue.push(ear(0.0, -1.0));
            return;
        }
        if self.stuck && self.fault > 0.0 {
            // The rules for good ears need a sound border.
        } else if turn(a, b, c) > 0 {
            self.queue.push(ear(0.0, (c - a).dot(c - a)));
        } else if a == c {
            self.folds.push(ear(0.0, (b - a).dot(b - a)));
        }
        if self.stuck {
            self.bad.push(ear(self.fault_of(node), (c - a).dot(c - a)));
        }
    }

    /// A node that must stay outside the triangle of `node` and its neighbours but does not. `strict`: nothing may
    /// lie on the new edge either.
    fn obstacle(&self, node: u32, strict: bool) -> Option<u32> {
        let (previous, next) = self.around(node);
        let (a, b, c) = (self.place(previous), self.place(node), self.place(next));
        let ring = self.nodes[node as usize].ring;
        if !self.crossings.is_empty() {
            let found = self.crossing(previous).chain(self.crossing(node)).next();
            if found.is_some() {
                return found;
            }
        }
        let mut found = None;
        self.border.places.visit(&Box2::around(&[a, b, c]), &mut |corner| {
            let p = self.border.at[corner];
            if p == a || p == b || p == c {
                return true;
            }
            let (first, second, new) = (turn(a, b, p), turn(b, c, p), turn(c, a, p));
            if first < 0 || second < 0 || new < 0 || new == 0 && !strict {
                return true;
            }
            // Where it only touches an old edge, its own edges must not lead inside.
            let leads_inside = |to: u32| {
                let to = self.place(to);
                (first > 0 || turn(a, b, to) > 0) && (second > 0 || turn(b, c, to) > 0)
            };
            found = self.nodes_of(corner as u32).find(|&other| {
                let n = &self.nodes[other as usize];
                n.alive && n.ring == ring && (leads_inside(n.previous) || leads_inside(n.next))
            });
            found.is_none()
        });
        found
    }

    /// The starts of the border edges that cross the one from `start` and are still there.
    fn crossing(&self, start: u32) -> impl Iterator<Item = u32> + '_ {
        let Node { corner, beyond, ring, .. } = self.nodes[start as usize];
        let first = self.crossings.partition_point(|pair| pair.0 < corner);
        let pairs = self.crossings[first..].iter().take_while(move |pair| beyond == Beyond::Border && pair.0 == corner);
        pairs.flat_map(|pair| self.nodes_of(pair.1)).filter(move |&other| {
            let n = &self.nodes[other as usize];
            n.alive && n.ring == ring && n.beyond == Beyond::Border
        })
    }

    /// How far does the triangle of a node and its neighbours reach over the rest of the border? 0 when that is not
    /// more than what had to be accepted before.
    fn fault_of(&self, node: u32) -> f64 {
        let (previous, next) = self.around(node);
        let (a, b, c) = (self.place(previous), self.place(node), self.place(next));
        let side = turn(a, b, c);
        if side == 0 || self.fault == 0.0 && side > 0 && self.obstacle(node, false).is_none() {
            return 0.0;
        }
        let mut fault = f64::MIN_POSITIVE;
        if side < 0 {
            fault = fault.max(height(a, b, c).min(height(b, c, a)).min(height(c, a, b)));
        } else {
            let mut start = next;
            while start != previous {
                let end = self.nodes[start as usize].next;
                fault = fault.max(depth(self.place(start), self.place(end), [a, b, c]));
                start = end;
            }
        }
        if fault > self.fault { fault } else { 0.0 }
    }

    /// Makes the triangle of a node and its neighbours and takes the node out.
    pub(super) fn cut(&mut self, node: u32) {
        let (previous, next) = self.around(node);
        let first = self.corners.len() as u32;
        for n in [previous, node, next] {
            self.corners.push(self.nodes[n as usize].corner);
            self.across.push(NONE);
        }
        self.connect(first, self.nodes[previous as usize].beyond);
        self.connect(first + 1, self.nodes[node as usize].beyond);
        self.nodes[node as usize].alive = false;
        if self.nodes[next as usize].next == previous {
            self.connect(first + 2, self.nodes[next as usize].beyond);
            self.nodes[previous as usize].alive = false;
            self.nodes[next as usize].alive = false;
            return;
        }
        self.nodes[previous as usize].next = next;
        self.nodes[previous as usize].beyond = Beyond::Triangle(first + 2);
        self.nodes[next as usize].previous = previous;
        for n in [previous, next] {
            self.nodes[n as usize].stamp += 1;
            self.enter(n);
        }
        for n in [previous, node, next] {
            let mut i = std::mem::replace(&mut self.nodes[n as usize].waiting, NONE);
            while i != NONE {
                let Waiting { node, stamp, next } = self.waiting[i as usize];
                if self.nodes[node as usize].stamp == stamp {
                    self.enter(node);
                }
                i = next;
            }
        }
    }

    fn connect(&mut self, edge: u32, beyond: Beyond) {
        let other = match beyond {
            Beyond::Border => return,
            Beyond::Triangle(other) => other,
            Beyond::Tie(tie) => {
                let first = std::mem::replace(&mut self.tie_edge[tie as usize], edge);
                if first == NONE {
                    return;
                }
                first
            }
        };
        self.across[edge as usize] = other;
        self.across[other as usize] = edge;
    }
}

/// How deep the way from p to q leads into a triangle that turns counter-clockwise.
fn depth(p: Vec2, q: Vec2, triangle: [Vec2; 3]) -> f64 {
    let [a, b, c] = triangle;
    if !Box2::around(&[p, q]).touches(&Box2::around(&triangle)) {
        return 0.0;
    }
    // The distances from the three sides, at p and at q. In between they change evenly, and the smallest one counts.
    let sides = [(a, b), (b, c), (c, a)].map(|(a, b)| {
        let along = (b - a) / (b - a).length();
        (along.cross(p - a), along.cross(q - a))
    });
    let least = |t: f64| sides.iter().map(|(at_p, at_q)| at_p + (at_q - at_p) * t).fold(f64::INFINITY, f64::min);
    let mut depth = least(0.0).max(least(1.0)).max(0.0);
    for (i, j) in [(0, 1), (1, 2), (2, 0)] {
        let (at_p, at_q) = (sides[i].0 - sides[j].0, sides[i].1 - sides[j].1);
        if at_p * at_q < 0.0 {
            depth = depth.max(least(at_p / (at_p - at_q)));
        }
    }
    depth
}
