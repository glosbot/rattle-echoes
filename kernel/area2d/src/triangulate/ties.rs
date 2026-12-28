// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Makes one closed way of a border: ties holes to the rest and changes over where corners touch.

use super::{Beyond, Cutter, NONE, Node};
use crate::boxes::Box2;
use crate::lines::{area_of, before, between, cross_inside, turn};
use num::Vec2;
use std::cmp::Ordering;

impl Cutter {
    fn is_hole(&self, border: usize) -> bool {
        let corners = self.border.starts[border]..self.border.starts[border + 1];
        let places = &self.border.at[corners.start as usize..corners.end as usize];
        let first = places.iter().fold(places[0], |best, &p| if before(p, best) { p } else { best });
        let count = places.len();
        let (mut left, mut right) = (false, false);
        for i in (0..count).filter(|&i| places[i] == first) {
            let previous = (1..count).map(|k| places[(i + count - k) % count]).find(|&p| p != first);
            let next = (1..count).map(|k| places[(i + k) % count]).find(|&p| p != first);
            if let (Some(previous), Some(next)) = (previous, next) {
                let side = turn(previous, first, next);
                left |= side > 0;
                right |= side < 0;
            }
        }
        // Both happens where the loop runs out and back on itself around this corner.
        if left != right { right } else { area_of(places) < 0.0 }
    }

    /// Where corners share a place and one lies inside the area as the other sees it, the way changes over from one
    /// to the other. After that no corner sees another one's edges between its own.
    pub(super) fn tie_touching_corners(&mut self) {
        for node in 0..self.nodes.len() as u32 {
            let next = self.nodes[node as usize].next;
            if self.nodes[node as usize].alive && self.place(node) == self.place(next) {
                self.cut(node);
            }
        }
        self.cut_lines_outside();
        let mut order: Vec<u32> = (0..self.border.at.len() as u32).collect();
        order.sort_unstable_by(|&a, &b| self.compare(a, b));
        let mut first = 0;
        while first < order.len() {
            let place = self.border.at[order[first] as usize];
            let count = order[first..].iter().take_while(|&&i| self.border.at[i as usize] == place).count();
            let mut here: Vec<u32> = order[first..first + count].to_vec();
            here.retain(|&node| self.nodes[node as usize].alive);
            first += count;
            let mut i = 0;
            while i < here.len() {
                match (i + 1..here.len()).find(|&j| self.nested(here[i], here[j])) {
                    Some(j) => {
                        here.push(self.tie(here[i], here[j]));
                        here.retain(|&node| self.nodes[node as usize].alive);
                        i = 0;
                    }
                    None => i += 1,
                }
            }
        }
    }

    /// Where a loop runs out and back on itself away from the area, nothing lies between the two ways. That is cut off
    /// now, because later it would look like a line that sticks into the area.
    fn cut_lines_outside(&mut self) {
        for tip in 0..self.nodes.len() as u32 {
            let mut node = tip;
            if !self.nodes[tip as usize].alive || !self.leads_outside(tip) {
                continue;
            }
            loop {
                let (previous, next) = self.around(node);
                if self.place(previous) != self.place(next) {
                    break;
                }
                // First the end, then one of the two neighbours that now follow each other in one place.
                self.cut(node);
                if !self.nodes[next as usize].alive {
                    break;
                }
                self.cut(previous);
                if !self.nodes[next as usize].alive {
                    break;
                }
                node = next;
            }
        }
    }

    /// Is this the end of a way out and back that leaves the area where its two halves part?
    fn leads_outside(&self, tip: u32) -> bool {
        let (mut i, mut j) = self.around(tip);
        let (mut end, mut here) = (self.place(tip), self.place(i));
        if here != self.place(j) {
            return false;
        }
        while i != j && self.nodes[j as usize].next != i {
            (i, j) = (self.nodes[i as usize].previous, self.nodes[j as usize].next);
            let (p, n) = (self.place(i), self.place(j));
            if p != n {
                return !faces(p, here, n, end, true);
            }
            (end, here) = (here, p);
        }
        true
    }

    fn compare(&self, a: u32, b: u32) -> Ordering {
        let (p, q) = (self.border.at[a as usize], self.border.at[b as usize]);
        // Adding zero turns -0 into 0, which counts as the same place.
        (p.x + 0.0).total_cmp(&(q.x + 0.0)).then((p.y + 0.0).total_cmp(&(q.y + 0.0))).then(a.cmp(&b))
    }

    /// Two nodes in one place: does each lie inside the area as the other sees it?
    fn nested(&self, one: u32, other: u32) -> bool {
        let sees = |a: u32, b: u32, edges: bool| {
            let (previous, next) = self.around(b);
            [previous, next].map(|n| self.faces(a, self.place(n), edges))
        };
        sees(one, other, true) == [true; 2]
            && sees(other, one, true) == [true; 2]
            && sees(one, other, false) != [false; 2]
    }

    pub(super) fn tie_holes(&mut self) {
        let mut holes = Vec::new();
        for border in 0..self.group.len() {
            let first = self.border.starts[border];
            if self.is_hole(border) {
                let corners = first..self.border.starts[border + 1];
                holes.push(
                    corners.fold(first, |best, i| if self.compare(i, best) == Ordering::Less { i } else { best }),
                );
            } else {
                let group = self.group_of(first);
                self.has_outer[group] = true;
            }
        }
        // From left to right. Then a corner further left that sees the hole's first corner is always tied already.
        holes.sort_unstable_by(|&a, &b| self.compare(a, b));
        for hole in holes {
            let group = self.group_of(hole);
            if self.has_outer[group] {
                continue;
            }
            if let Some((from, to)) = self.find_tie(hole) {
                self.tie(from, to);
            } else {
                self.has_outer[group] = true;
                self.fault = f64::INFINITY;
            }
        }
        for first in 0..self.nodes.len() as u32 {
            let mut node = first;
            while self.nodes[node as usize].alive && self.nodes[node as usize].ring == NONE {
                self.nodes[node as usize].ring = first;
                node = self.nodes[node as usize].next;
            }
        }
    }

    /// A node of the loops with an outer border and a node of the hole that a double edge may connect.
    fn find_tie(&mut self, hole: u32) -> Option<(u32, u32)> {
        if let Some(found) = self.find_view(hole, true, usize::MAX) {
            return Some(found);
        }
        // Only for a hole that leaves the outer border: any corner of it that sees another loop.
        let border = self.border.loop_of[hole as usize] as usize;
        let mut corners = self.border.starts[border]..self.border.starts[border + 1];
        if let Some(found) = corners.find_map(|corner| self.find_view(corner, false, 50)) {
            return Some(found);
        }
        let alive = |corner: u32| self.nodes_of(corner).find(|&node| self.nodes[node as usize].alive);
        let to = alive(hole)?;
        let mut near = self.border.places.near(self.border.at[hole as usize]).map(|corner| corner as u32);
        let from = near.find_map(|c| alive(c).filter(|_| self.has_outer[self.group_of(c)]))?;
        self.fault = self.fault.max((self.place(to) - self.place(from)).length().max(f64::MIN_POSITIVE));
        Some((from, to))
    }

    pub(super) fn nodes_of(&self, corner: u32) -> impl Iterator<Item = u32> + '_ {
        std::iter::successors(Some(corner), |&node| Some(self.nodes[node as usize].twin).filter(|&twin| twin != NONE))
    }

    /// Does the area at this node lie in the direction of `target`? With `edges` its two edges count as inside.
    fn faces(&self, node: u32, target: Vec2, edges: bool) -> bool {
        let (previous, next) = self.around(node);
        faces(self.place(previous), self.place(node), self.place(next), target, edges)
    }

    /// The nearest node of the loops with an outer border that sees this corner of a hole. `left`: only among those
    /// further left.
    fn find_view(&self, corner: u32, left: bool, tries: usize) -> Option<(u32, u32)> {
        let to = self.border.at[corner as usize];
        let facing = |corner: u32, target: Vec2| {
            self.nodes_of(corner).filter(|&node| self.nodes[node as usize].alive).find(|&node| {
                let (previous, next) = self.around(node);
                // A corner on one of its edges is reached along that edge.
                let on_edge = |end: u32| between(target, self.place(node), self.place(end));
                self.faces(node, target, false) || on_edge(previous) || on_edge(next)
            })
        };
        let mut own = Vec::new();
        self.border.places.visit(&Box2 { low: to, high: to }, &mut |other| {
            if !self.has_outer[self.group_of(other as u32)] {
                own.push(other as u32);
            }
            true
        });
        own.sort_unstable();
        let others = self.border.places.near(to).map(|other| other as u32).filter(|&other| {
            let from = self.border.at[other as usize];
            from != to && (!left || before(from, to)) && self.has_outer[self.group_of(other)]
        });
        others.take(tries).find_map(|other| {
            let from = self.border.at[other as usize];
            let start = facing(other, to)?;
            let end = own.iter().find_map(|&corner| facing(corner, from))?;
            if self.sees(from, to) { Some((start, end)) } else { None }
        })
    }

    fn sees(&self, from: Vec2, to: Vec2) -> bool {
        let mut free = !self.ties.iter().any(|&(a, b)| cross_inside(from, to, a, b));
        self.border.edges.visit(&Box2::around(&[from, to]), &mut |i| {
            let [a, b] = self.border.edge(i);
            let blocked = cross_inside(from, to, a, b)
                || between(a, from, to)
                || between(to, a, b) && turn(a, b, from) < 0
                || between(from, a, b) && turn(a, b, to) < 0;
            free &= !blocked;
            free
        });
        free
    }

    /// Changes the way: from the first node to the other, along there, and at its end back to a new node beside the
    /// first one, which is the answer. That joins two loops, or it splits one in two.
    fn tie(&mut self, from: u32, to: u32) -> u32 {
        let number = self.ties.len() as u32;
        self.ties.push((self.place(from), self.place(to)));
        self.tie_edge.push(NONE);
        let groups = [from, to].map(|node| self.group_of(self.nodes[node as usize].corner));
        self.group[groups[1]] = groups[0] as u32;
        self.has_outer[groups[0]] |= self.has_outer[groups[1]];

        let (end, after) = (self.nodes[to as usize].previous, self.nodes[from as usize].next);
        let (back, home) = (self.nodes.len() as u32, self.nodes.len() as u32 + 1);
        let node = |beside: u32, previous, next, beyond| {
            let Node { corner, twin, .. } = self.nodes[beside as usize];
            Node { corner, previous, next, beyond, alive: true, stamp: 0, twin, waiting: NONE, ring: NONE }
        };
        let new = [node(to, end, home, Beyond::Tie(number)), node(from, back, after, self.nodes[from as usize].beyond)];
        self.nodes.extend(new);
        self.nodes[end as usize].next = back;
        self.nodes[after as usize].previous = home;
        let start = &mut self.nodes[from as usize];
        (start.next, start.beyond, start.twin) = (to, Beyond::Tie(number), home);
        let other = &mut self.nodes[to as usize];
        (other.previous, other.twin) = (from, back);
        if self.place(from) == self.place(to) {
            self.cut(to);
            self.cut(back);
            return home;
        }
        // A double edge along a border edge encloses nothing with it. That way out and back is cut off now, because
        // later it would look like a line that sticks into the area.
        for node in [from, home, to, back] {
            let (previous, next) = self.around(node);
            let (p, here, n) = (self.place(previous), self.place(node), self.place(next));
            if turn(p, here, n) == 0 && (p - here).dot(n - here) > 0.0 {
                self.cut(node);
            }
        }
        home
    }
}

/// Does what lies left of the way from p over `here` to n lie in the direction of `target`? With `edges` the way counts.
fn faces(p: Vec2, here: Vec2, n: Vec2, target: Vec2, edges: bool) -> bool {
    let corner = turn(p, here, n);
    let (left_of_next, left_of_previous) = (turn(here, n, target), turn(p, here, target));
    if corner > 0 {
        left_of_next > 0 && left_of_previous > 0 || edges && left_of_next >= 0 && left_of_previous >= 0
    } else if corner < 0 {
        left_of_next > 0 || left_of_previous > 0 || edges && (left_of_next == 0 || left_of_previous == 0)
    } else if (p - here).dot(n - here) < 0.0 {
        left_of_next > 0 || edges && left_of_next == 0
    } else {
        // The end of a line that sticks into the area.
        true
    }
}
